/* WheelEvent, Pointer Events 4 §12.1 "WheelEvent interface". Its five members hang off a private Symbol, whose
   property writes a flow's delta captures. DOM §4.5's createEvent names no WheelEvent, so create_event.c has no
   row for it. */

/* Named residual. Not covered: Chromium's `wheelDelta`, `wheelDeltaX` and `wheelDeltaY`, and the last two as
   members of WheelEventInit. Chrome 159 gives them the deltas of the init, and turns a `wheelDeltaY` given
   alone into a `deltaY` of the opposite sign. Next diff builds: the three attributes here and the two
   dictionary members. Absence shows as: a page that scrolls or zooms by `e.wheelDelta` computes NaN. */

/* Named residual. Not covered: §12.3's `wheel` event, which nothing dispatches. Next diff builds: the wheel in
   core/input, sent by the host's scroll before it moves the page, and moving it only where no listener
   canceled. Absence shows as: a map or a carousel that listens to `wheel` never hears one. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/mouse_event.h"
#include "core/events/ui_event.h"
#include "core/events/wheel_event.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the slots' key, a private Symbol */
static JSClassID g_we_class;    /* for its prototype slot in each realm; no object wears it */
static int       g_ready;
static int       g_ctor_stepid = -1;

/* The slot of each attribute's magic. */
enum {
    WE_DELTA_X,
    WE_DELTA_Y,
    WE_DELTA_Z,
    WE_DELTA_MODE,
    WE_MOMENTUM,
};
static const char *const WE_SLOT[] = { "deltaX", "deltaY", "deltaZ", "deltaMode", "momentum" };

static JSValue wheel_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_we_class);

    DCHECK(!JS_IsNull(proto),
           "WheelEvent.prototype was asked for in a realm that never ran wheel_event_install_protos");
    return proto;   /* owned */
}

static JSValue we_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a WheelEvent's slots were asked for before wheel_event_init ran");
    if (!JS_IsObject(ev))
        return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &slots, ev, k) <= 0)   /* an own slot, never a lookup */
        slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

/* Places the five members on an event whose MouseEvent half is built. `init` is the converted dictionary. A
   number that is an unknown is stored as itself (ui_event_dict_num); `momentum` has already forked in the
   conversion. Returns -1 with the exception live. */
static int we_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots;
    JSAtom k;

    DCHECK(g_ready, "a WheelEvent was minted before wheel_event_init declared the interface — the slot key it "
                    "hangs its state off is made there");
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    /* The un-initialized values are for a call with no dictionary. */
    JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_DELTA_X],
                      ui_event_dict_num(ctx, init, "deltaX", JS_NewFloat64(ctx, 0.0)));
    JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_DELTA_Y],
                      ui_event_dict_num(ctx, init, "deltaY", JS_NewFloat64(ctx, 0.0)));
    JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_DELTA_Z],
                      ui_event_dict_num(ctx, init, "deltaZ", JS_NewFloat64(ctx, 0.0)));
    /* An `unsigned long`, which the conversion has made of it: -1 reads back as 4294967295. */
    JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_DELTA_MODE],
                      ui_event_dict_num(ctx, init, "deltaMode", JS_NewUint32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_MOMENTUM], JS_NewBool(ctx, idl_dict_bool(ctx, init, "momentum")));
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

/* Web IDL §3.7.6's check of the receiver, a TypeError since it is page input. The prototype itself has no slots. */
static JSValue js_we_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = we_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(WE_SLOT) / sizeof(WE_SLOT[0])),
           "a WheelEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a WheelEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, WE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    return v;
}

/* ---- the constructor ----------------------------------------------------------------------------------------
 *
 * `constructor(DOMString type, optional WheelEventInit eventInitDict = {})`. WheelEventInit inherits
 * MouseEventInit inherits EventModifierInit inherits UIEventInit inherits EventInit, which is why this list
 * splices all three shared macros and appends its own five at LEVEL 4 — the depth mouse_event.h names as the
 * one a `: MouseEventInit` dictionary must use. Web IDL §3.2.17 "Dictionary types" reads the INHERITED members
 * first and each dictionary's own LEXICOGRAPHICALLY among themselves, so these five sort deltaMode, deltaX,
 * deltaY, deltaZ, momentum whatever order they are about — and the order is observable, because a page pins it
 * by throwing from one member's getter. */
static const IdlArgType WE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember WE_INIT[] = {
    UI_EVENT_INIT_MEMBERS,
    EVENT_MODIFIER_INIT_MEMBERS,
    MOUSE_EVENT_INIT_MEMBERS,
    { "deltaMode", IDL_UNSIGNED_LONG, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "deltaX", IDL_DOUBLE, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "deltaY", IDL_DOUBLE, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "deltaZ", IDL_DOUBLE, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "momentum", IDL_BOOLEAN, false, NULL, 4, NULL, IDL_DEFAULT_FALSE },
};

static JSValue js_we_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue ev;

    (void)magic;
    DCHECK(argc >= 1, "the WheelEvent constructor body ran with no type argument — Web IDL §3.6 step 5 is the "
                      "declaration's and throws before any body is entered");
    ev = mouse_event_new_derived(ctx, wheel_event_proto(ctx), argv[0], argc > 1 ? argv[1] : JS_UNDEFINED,
                                 /*trusted*/ false);
    if (JS_IsException(ev))
        return ev;
    if (we_init_slots(ctx, ev, argc > 1 ? argv[1] : JS_UNDEFINED) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

static const JSCFunctionListEntry js_we_proto[] = {
    JS_CGETSET_MAGIC_DEF("deltaX", js_we_get, NULL, WE_DELTA_X),
    JS_CGETSET_MAGIC_DEF("deltaY", js_we_get, NULL, WE_DELTA_Y),
    JS_CGETSET_MAGIC_DEF("deltaZ", js_we_get, NULL, WE_DELTA_Z),
    JS_CGETSET_MAGIC_DEF("deltaMode", js_we_get, NULL, WE_DELTA_MODE),
    JS_CGETSET_MAGIC_DEF("momentum", js_we_get, NULL, WE_MOMENTUM),
};

/* §12.1's constants, on the prototype and on the interface object. */
static const JSCFunctionListEntry js_we_consts[] = {
    JS_PROP_INT32_DEF("DOM_DELTA_PIXEL", 0x00, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOM_DELTA_LINE", 0x01, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOM_DELTA_PAGE", 0x02, IDL_CONSTANT_PROP_FLAGS),
};

void wheel_event_init(JSContext *ctx)
{
    JSClassDef d = { "WheelEvent" };

    DCHECK(!g_ready, "wheel_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "wheelEventSlots");
    CHECK(!JS_IsException(g_key), "the WheelEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_we_class);
    JS_NewClass(JS_GetRuntime(ctx), g_we_class, &d);
    g_ctor_stepid = idl_method_id_dict(ctx, WE_CTOR_ARGS, 2, WE_INIT,
                                       (int)(sizeof(WE_INIT) / sizeof(WE_INIT[0])), js_we_ctor, 0);
    idl_optional_from(1);   /* `constructor(DOMString type, optional WheelEventInit eventInitDict = {})` */
    /* The brand of UIEventInit's `sourceCapabilities`. The dictionary's other interface members state their own. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    /* Declared under the `event` row, whose release reaches this file (core/agent_state.h). */
    agent_state_flag("event", &g_ready,
                     "Pointer Events 4 §12.1 WheelEvent interface's declaration latch");
    agent_state_class("event", &g_we_class,
                      "Pointer Events 4 §12.1 WheelEvent interface's class, held for its per-realm prototype "
                      "slot");
    agent_state_value("event", &g_key,
                      "the private Symbol Pointer Events 4 §12.1 WheelEvent interface's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "Pointer Events 4 §12.1 WheelEvent interface's `constructor(DOMString type, optional "
                   "WheelEventInit eventInitDict = {})`");
    realm_declare_intrinsic(wheel_event_install_protos);
}

void wheel_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for WheelEvent before wheel_event_init declared it");
    prev = JS_GetClassProto(ctx, g_we_class);
    DCHECK(JS_IsNull(prev), "wheel_event_install_protos ran twice in one realm — Web IDL §3.7 \"Interfaces\" "
                            "gives a realm ONE WheelEvent.prototype, and a second leaves every event already "
                            "chained to the first answering out of a discarded object");
    JS_FreeValue(ctx, prev);
    base = mouse_event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "WheelEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "WheelEvent");
    JS_SetPropertyFunctionList(ctx, proto, js_we_proto, (int)(sizeof(js_we_proto) / sizeof(js_we_proto[0])));
    JS_SetPropertyFunctionList(ctx, proto, js_we_consts,
                               (int)(sizeof(js_we_consts) / sizeof(js_we_consts[0])));
    JS_SetClassProto(ctx, g_we_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "WheelEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the WheelEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    JS_SetPropertyFunctionList(ctx, ctor, js_we_consts,
                               (int)(sizeof(js_we_consts) / sizeof(js_we_consts[0])));
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "WheelEvent", ctor);
    JS_FreeValue(ctx, global);
}

void wheel_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "Pointer Events 4 §12.1 WheelEvent interface was released in an agent that never declared "
                    "it — event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_we_class = 0;
    g_ctor_stepid = -1;
}
