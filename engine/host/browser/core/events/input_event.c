/* THE InputEvent INTERFACE — UI Events §3.4.1 Interface InputEvent, with Input Events Level 2 §6.1 Interface
 * InputEvent's partial interface (dataTransfer, getTargetRanges) and partial dictionary (dataTransfer,
 * targetRanges).
 *
 *     interface InputEvent : UIEvent {
 *       readonly attribute USVString? data; readonly attribute boolean isComposing;
 *       readonly attribute DOMString inputType; readonly attribute DataTransfer? dataTransfer;
 *       sequence<StaticRange> getTargetRanges();
 *     };
 *
 * Each attribute returns the value it was initialized to, and getTargetRanges() returns the event's target
 * ranges, set from the dictionary's targetRanges. The state is an own slot record under a private Symbol, so it
 * time-travels with its flow and is a brand a page cannot forge. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/clipboard/data_transfer.h"
#include "core/dom/abstract_range.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/input_event.h"
#include "core/events/ui_event.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol this interface's slot record hangs off */
static JSClassID g_ie_class;             /* exists for its per-realm prototype slot; nothing wears it */
static int       g_ready;
static int       g_ctor_stepid = -1;
static int       g_target_ranges_id = -1;

static JSValue input_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_ie_class);

    DCHECK(!JS_IsNull(proto), "InputEvent.prototype was asked for in a realm that never ran input_event_install_protos");
    return proto;   /* owned */
}

static JSValue ie_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots = JS_UNDEFINED;

    DCHECK(g_ready, "an InputEvent's slots were asked for before input_event_init ran");
    if (!JS_IsObject(ev))
        return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_GetOwnSlot(ctx, &slots, ev, k) <= 0)
        slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

bool input_event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = ie_slots(ctx, v);
    bool ok = JS_IsObject(slots);

    JS_FreeValue(ctx, slots);
    return ok;
}

/* A member of the converted dictionary, or `absent` when the page did not supply it. `absent` is taken over. */
static JSValue ie_member(JSContext *ctx, JSValueConst init, const char *name, JSValue absent)
{
    JSValue v = idl_dict_get(ctx, init, name);

    if (JS_IsUndefined(v))
        return absent;
    JS_FreeValue(ctx, absent);
    return v;
}

/* The target ranges: a copy of the converted `sequence<StaticRange>`, so the list is the event's own. */
static JSValue ie_target_ranges_of(JSContext *ctx, JSValueConst init)
{
    JSValue src = ie_member(ctx, init, "targetRanges", JS_UNDEFINED), out = JS_NewArray(ctx), len;
    uint32_t i, n = 0;

    if (JS_IsException(out) || !JS_IsObject(src)) {
        JS_FreeValue(ctx, src);
        return out;
    }
    len = JS_GetPropertyStr(ctx, src, "length");
    CHECK(JS_ToUint32(ctx, &n, len) == 0, "a converted sequence<StaticRange> has no length");
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue r = JS_GetPropertyUint32(ctx, src, i);

        DCHECK(static_range_is_value(ctx, r), "InputEventInit's targetRanges holds an element that is not a StaticRange — "
                                   "the declaration's sequence conversion brands each one");
        JS_DefinePropertyValueUint32(ctx, out, i, r, JS_PROP_C_W_E);
    }
    JS_FreeValue(ctx, src);
    return out;
}

/* The five slots, on an event whose Event and UIEvent halves are built. Returns -1 with the throw live. */
static int ie_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots = idl_slots_new(ctx), dt, ranges;
    JSAtom k;

    if (JS_IsException(slots))
        return -1;
    ranges = ie_target_ranges_of(ctx, init);
    if (JS_IsException(ranges)) {
        JS_FreeValue(ctx, slots);
        return -1;
    }
    dt = ie_member(ctx, init, "dataTransfer", JS_NULL);
    DCHECK(JS_IsNull(dt) || data_transfer_is(ctx, dt),
           "an InputEvent's dataTransfer is neither null nor a DataTransfer — InputEventInit's member brands it");
    JS_SetPropertyStr(ctx, slots, "data", ie_member(ctx, init, "data", JS_NULL));
    JS_SetPropertyStr(ctx, slots, "isComposing", JS_NewBool(ctx, idl_dict_bool(ctx, init, "isComposing")));
    JS_SetPropertyStr(ctx, slots, "inputType", ie_member(ctx, init, "inputType", JS_NewString(ctx, "")));
    JS_SetPropertyStr(ctx, slots, "dataTransfer", dt);
    JS_SetPropertyStr(ctx, slots, "targetRanges", ranges);
    k = JS_ValueToAtom(ctx, g_key);
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

static JSValue input_event_new_derived(JSContext *ctx, JSValueConst type, JSValueConst init, bool trusted)
{
    JSValue ev = ui_event_new_derived(ctx, input_event_proto(ctx), type, init, trusted);

    if (JS_IsException(ev))
        return ev;
    if (ie_init_slots(ctx, ev, init) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

JSValue input_event_new_to_fire(JSContext *ctx, const char *type, const char *input_type, JSValueConst data,
                                JSValueConst ranges, JSValueConst data_transfer, JSValueConst view)
{
    JSValue init, t, ev;
    bool before = strcmp(type, "beforeinput") == 0;

    DCHECK(g_ready, "a user agent InputEvent was minted before input_event_init declared the interface");
    DCHECK(before || strcmp(type, "input") == 0, "UI Events §3.4.3 defines two InputEvent types, beforeinput and input");
    DCHECK(input_type != NULL && *input_type, "a user agent InputEvent states its Input Events Level 2 inputType");
    DCHECK(JS_IsNull(data) || JS_IsString(data), "an InputEvent's data is a string or null");
    DCHECK(window_proxy_is_window(ctx, view), "an InputEvent's view is the target document's relevant global object");
    init = idl_slots_new(ctx);
    if (JS_IsException(init))
        return init;
    /* §3.4.3.1 and §3.4.3.2: both bubble and are composed; only beforeinput is cancelable. */
    JS_SetPropertyStr(ctx, init, "bubbles", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "cancelable", JS_NewBool(ctx, before));
    JS_SetPropertyStr(ctx, init, "composed", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "view", JS_DupValue(ctx, view));
    JS_SetPropertyStr(ctx, init, "data", JS_DupValue(ctx, data));
    JS_SetPropertyStr(ctx, init, "inputType", JS_NewString(ctx, input_type));
    JS_SetPropertyStr(ctx, init, "targetRanges", JS_DupValue(ctx, ranges));
    JS_SetPropertyStr(ctx, init, "dataTransfer", JS_DupValue(ctx, data_transfer));
    t = JS_NewString(ctx, type);
    if (JS_IsException(t)) {
        JS_FreeValue(ctx, init);
        return t;
    }
    ev = input_event_new_derived(ctx, t, init, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    JS_FreeValue(ctx, init);
    return ev;
}

/* ---- the members ------------------------------------------------------------------------------------------ */

enum { IE_DATA = 0, IE_IS_COMPOSING, IE_INPUT_TYPE, IE_DATA_TRANSFER };
static const char *const IE_SLOT[] = { "data", "isComposing", "inputType", "dataTransfer" };

static JSValue js_ie_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = ie_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(IE_SLOT) / sizeof(IE_SLOT[0])),
           "an InputEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "an InputEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, IE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    return v;
}

/* Input Events Level 2 §6.1.3 Methods: getTargetRanges() returns the target ranges. A `sequence<T>` return is
   a new Array per call (Web IDL §3.2.21 Sequences — sequence<T>). */
static JSValue js_ie_get_target_ranges(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                       int magic)
{
    JSValue slots = ie_slots(ctx, this_val), src, out, len;
    uint32_t i, n = 0;

    (void)argc; (void)argv; (void)magic;
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "InputEvent.getTargetRanges called on something that is not one");
    }
    src = JS_GetPropertyStr(ctx, slots, "targetRanges");
    JS_FreeValue(ctx, slots);
    DCHECK(JS_IsArray(src), "an InputEvent holds no target ranges list — its construction places one");
    out = JS_NewArray(ctx);
    if (JS_IsException(out)) {
        JS_FreeValue(ctx, src);
        return out;
    }
    len = JS_GetPropertyStr(ctx, src, "length");
    CHECK(JS_ToUint32(ctx, &n, len) == 0, "an InputEvent's target ranges list has no length");
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, src, i), JS_PROP_C_W_E);
    JS_FreeValue(ctx, src);
    return out;
}

/* InputEventInit : UIEventInit, so its own members sit at level 2 in lexicographic order; Input Events Level 2's
   partial dictionary members are members of the dictionary itself and sort among them. */
static const IdlArgType IE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember IE_INIT[] = {
    UI_EVENT_INIT_MEMBERS,
    { "data", IDL_DOMSTRING_NULLABLE, false, NULL, 2, NULL, IDL_DEFAULT_NULL },
    { "dataTransfer", IDL_INTERFACE_NULLABLE, false, NULL, 2, NULL, IDL_DEFAULT_NULL,
      .iface_is = data_transfer_is, .iface_name = "DataTransfer" },
    { "inputType", IDL_DOMSTRING, false, NULL, 2, NULL, IDL_DEFAULT_STRING, "" },
    { "isComposing", IDL_BOOLEAN, false, NULL, 2 },
    { "targetRanges", IDL_SEQUENCE_INTERFACE, false, NULL, 2,
      .iface_is = static_range_is_value, .iface_name = "StaticRange" },
};

static JSValue js_ie_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)this_val; (void)magic;
    DCHECK(argc >= 1, "the InputEvent constructor body ran with no type argument — Web IDL §3.6 step 5 is the "
                      "declaration's and throws before any body is entered");
    return input_event_new_derived(ctx, argv[0], argc > 1 ? argv[1] : JS_UNDEFINED, /*trusted*/ false);
}

/* ---- install ---------------------------------------------------------------------------------------------- */

static const JSCFunctionListEntry js_ie_proto[] = {
    JS_CGETSET_MAGIC_DEF("data", js_ie_get, NULL, IE_DATA),
    JS_CGETSET_MAGIC_DEF("isComposing", js_ie_get, NULL, IE_IS_COMPOSING),
    JS_CGETSET_MAGIC_DEF("inputType", js_ie_get, NULL, IE_INPUT_TYPE),
    JS_CGETSET_MAGIC_DEF("dataTransfer", js_ie_get, NULL, IE_DATA_TRANSFER),
};

void input_event_init(JSContext *ctx)
{
    JSClassDef d = { "InputEvent" };

    DCHECK(!g_ready, "input_event_init ran twice — the interface is declared once per agent");
    g_key = JS_NewPrivateSymbol(ctx, "inputEventSlots");
    CHECK(!JS_IsException(g_key), "the InputEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_ie_class);
    JS_NewClass(JS_GetRuntime(ctx), g_ie_class, &d);
    g_target_ranges_id = idl_method_id(ctx, NULL, 0, js_ie_get_target_ranges, 0);
    g_ctor_stepid = idl_method_id_dict(ctx, IE_CTOR_ARGS, 2, IE_INIT, (int)(sizeof(IE_INIT) / sizeof(IE_INIT[0])),
                                       js_ie_ctor, 0);
    idl_optional_from(1);
    /* UIEventInit's `sourceCapabilities`; `view`, `dataTransfer` and `targetRanges` state their own predicates. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    agent_state_flag("event", &g_ready, "UI Events §3.4.1 Interface InputEvent's declaration latch");
    agent_state_class("event", &g_ie_class,
                      "UI Events §3.4.1 Interface InputEvent's class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key, "the private Symbol UI Events §3.4.1 Interface InputEvent's slots hang off");
    agent_state_id("event", &g_ctor_stepid,
                   "UI Events §3.4.1 Interface InputEvent's `constructor(DOMString type, optional InputEventInit "
                   "eventInitDict = {})`");
    agent_state_id("event", &g_target_ranges_id,
                   "Input Events Level 2 §6.1 Interface InputEvent's `getTargetRanges()`");
    realm_declare_intrinsic(input_event_install_protos);
}

void input_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for InputEvent before input_event_init declared it");
    prev = JS_GetClassProto(ctx, g_ie_class);
    DCHECK(JS_IsNull(prev), "input_event_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = ui_event_proto(ctx);   /* `interface InputEvent : UIEvent`, this realm's */
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "InputEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "InputEvent");
    idl_install_members(ctx, proto, js_ie_proto);
    idl_install_method(ctx, proto, "getTargetRanges", g_target_ranges_id);
    JS_SetClassProto(ctx, g_ie_class, JS_DupValue(ctx, proto));
    ctor = idl_step_constructor(ctx, "InputEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the InputEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "InputEvent", ctor);
    JS_FreeValue(ctx, global);
}

void input_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "UI Events §3.4.1 Interface InputEvent was released in an agent that never declared it");
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_ie_class = 0;
    g_ctor_stepid = g_target_ranges_id = -1;
}
