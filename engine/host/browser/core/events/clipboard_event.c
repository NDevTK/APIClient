/* Clipboard API §5.1 Clipboard event interfaces: a page's events by the constructor, the user agent's by
 * core/editing/clipboard_commands.c. The slot is an own property under a private Symbol, so the event's state time-travels
 * with its flow. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/clipboard/data_transfer.h"
#include "core/events/clipboard_event.h"
#include "core/events/event.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol this interface's slot record hangs off */
static JSClassID g_ce_class;             /* exists for its per-realm prototype slot; nothing wears it */
static int       g_ready;
static int       g_ctor_stepid = -1;

/* An event over this realm's prototype holding `data` (borrowed), a DataTransfer or null. */
static JSValue ce_new(JSContext *ctx, JSValueConst type, bool bubbles, bool cancelable, bool composed, bool trusted,
                      JSValueConst data)
{
    JSValue proto = JS_GetClassProto(ctx, g_ce_class), slots = idl_slots_new(ctx), ev;
    JSAtom k;

    DCHECK(!JS_IsNull(proto), "a ClipboardEvent was made in a realm that never ran clipboard_event_install_protos");
    DCHECK(JS_IsNull(data) || data_transfer_is(ctx, data), "a ClipboardEvent's clipboardData is no DataTransfer");
    CHECK(!JS_IsException(slots), "ClipboardEvent: OOM building the slot record");
    ev = event_new_derived(ctx, proto, type, bubbles, cancelable, composed, trusted);
    if (JS_IsException(ev)) {
        JS_FreeValue(ctx, slots);
        return ev;
    }
    JS_SetPropertyStr(ctx, slots, "clipboardData", JS_DupValue(ctx, data));
    k = JS_ValueToAtom(ctx, g_key);
    JS_SetProperty(ctx, ev, k, slots);
    JS_FreeAtom(ctx, k);
    return ev;
}

JSValue clipboard_event_new_to_fire(JSContext *ctx, const char *type, JSValueConst clipboard_data)
{
    JSValue t = JS_NewString(ctx, type), ev;

    CHECK(!JS_IsException(t), "ClipboardEvent: OOM naming an event");
    ev = ce_new(ctx, t, true, true, true, /*trusted*/ true, clipboard_data);
    JS_FreeValue(ctx, t);
    CHECK(!JS_IsException(ev), "ClipboardEvent: OOM creating an event");
    return ev;
}

/* Web IDL §3.7.6 Attributes makes a receiver that is not a ClipboardEvent a TypeError. */
static JSValue js_ce_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = JS_UNDEFINED, v;
    JSAtom k;

    (void)magic;
    if (JS_IsObject(this_val)) {
        k = JS_ValueToAtom(ctx, g_key);
        if (JS_GetOwnSlot(ctx, &slots, this_val, k) <= 0) slots = JS_UNDEFINED;
        JS_FreeAtom(ctx, k);
    }
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a ClipboardEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, "clipboardData");
    JS_FreeValue(ctx, slots);
    return v;
}

static const IdlArgType CE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember CE_INIT[] = {
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },
    { "clipboardData", IDL_INTERFACE_NULLABLE, false, NULL, 1, NULL, IDL_DEFAULT_NULL,
      .iface_is = data_transfer_is, .iface_name = "DataTransfer" },
};

static JSValue js_ce_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue data, ev;

    (void)this_val; (void)magic;
    DCHECK(argc >= 1, "the ClipboardEvent constructor body ran with no type argument, which its declaration requires");
    data = JS_IsUndefined(init) ? JS_NULL : idl_dict_get(ctx, init, "clipboardData");
    ev = ce_new(ctx, argv[0], idl_dict_bool(ctx, init, "bubbles"), idl_dict_bool(ctx, init, "cancelable"),
                idl_dict_bool(ctx, init, "composed"), /*trusted*/ false, JS_IsUndefined(data) ? JS_NULL : (JSValueConst)data);
    JS_FreeValue(ctx, data);
    return ev;
}

static const JSCFunctionListEntry js_ce_proto[] = {
    JS_CGETSET_MAGIC_DEF("clipboardData", js_ce_get, NULL, 0),
};

void clipboard_event_init(JSContext *ctx)
{
    JSClassDef d = { "ClipboardEvent" };

    DCHECK(!g_ready, "clipboard_event_init ran twice; the interface is declared once per agent");
    g_key = JS_NewPrivateSymbol(ctx, "clipboardEventSlots");
    CHECK(!JS_IsException(g_key), "the ClipboardEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_ce_class);
    JS_NewClass(JS_GetRuntime(ctx), g_ce_class, &d);
    g_ctor_stepid = idl_method_id_dict(ctx, CE_CTOR_ARGS, 2, CE_INIT, (int)(sizeof(CE_INIT) / sizeof(CE_INIT[0])),
                                       js_ce_ctor, 0);
    idl_optional_from(1);
    g_ready = 1;
    agent_state_flag("event", &g_ready, "Clipboard API §5.1 Clipboard event interfaces' declaration latch");
    agent_state_class("event", &g_ce_class,
                      "Clipboard API §5.1 Clipboard event interfaces' class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key, "the private Symbol a ClipboardEvent's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "ClipboardEvent's `constructor(DOMString type, optional ClipboardEventInit eventInitDict = {})`");
    realm_declare_intrinsic(clipboard_event_install_protos);
}

void clipboard_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for ClipboardEvent before clipboard_event_init declared it");
    prev = JS_GetClassProto(ctx, g_ce_class);
    DCHECK(JS_IsNull(prev), "clipboard_event_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "ClipboardEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "ClipboardEvent");
    idl_install_members(ctx, proto, js_ce_proto);
    JS_SetClassProto(ctx, g_ce_class, JS_DupValue(ctx, proto));
    ctor = idl_step_constructor(ctx, "ClipboardEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the ClipboardEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "ClipboardEvent", ctor);
    JS_FreeValue(ctx, global);
}

void clipboard_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "ClipboardEvent was released in an agent that never declared it");
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_ce_class = 0;
    g_ctor_stepid = -1;
}
