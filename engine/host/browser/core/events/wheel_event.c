/* WheelEvent, Pointer Events 4 §12.1 "WheelEvent interface". Its five members hang off a private Symbol, whose
   property writes a flow's delta captures. DOM §4.5's createEvent names no WheelEvent, so create_event.c has no
   row for it. */

/* `wheelDelta`, `wheelDeltaX` and `wheelDeltaY` are Chromium's (third_party/blink/renderer/core/events/wheel_event.idl),
   each a `long`. Chrome 159.0.8154.112 gives a wheel's own event 120 for a notch, of the sign opposite to its delta,
   and an event a page constructs its deltas truncated, of their own sign; `wheelDelta` is `wheelDeltaY` unless that
   is 0. */

/* Named residual. Not covered: `wheelDeltaX` and `wheelDeltaY` as members of WheelEventInit, of which Chrome 159
   turns a `wheelDeltaY` given with no `deltaY` into a `deltaY` of the opposite sign. Next diff builds: the two
   dictionary members. Absence shows as: a page that constructs a wheel event by `wheelDeltaY` reads 0. */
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
    WE_WHEEL_DELTA_X,
    WE_WHEEL_DELTA_Y,
    WE_WHEEL_DELTA,   /* no slot: computed from the two above */
};
static const char *const WE_SLOT[] = { "deltaX", "deltaY", "deltaZ", "deltaMode", "momentum", "wheelDeltaX", "wheelDeltaY" };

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

/* A constructed event's legacy delta: `init`'s `name` as an int32, and an unknown as itself. Owned. */
static JSValue we_truncated(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = ui_event_dict_num(ctx, init, name, JS_NewInt32(ctx, 0));
    int32_t n = 0;

    if (!JS_IsNumber(v)) return v;
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return JS_NewInt32(ctx, n);
}

/* Places the five members on an event whose MouseEvent half is built. `init` is the converted dictionary. A
   number that is an unknown is stored as itself (ui_event_dict_num); `momentum` has already forked in the
   conversion. A trusted event's legacy deltas are the ones its record states. Returns -1 with the exception live. */
static int we_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init, bool trusted)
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
    if (trusted) {
        JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_WHEEL_DELTA_X], JS_GetPropertyStr(ctx, init, "wheelDeltaX"));
        JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_WHEEL_DELTA_Y], JS_GetPropertyStr(ctx, init, "wheelDeltaY"));
    } else {
        JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_WHEEL_DELTA_X], we_truncated(ctx, init, "deltaX"));
        JS_SetPropertyStr(ctx, slots, WE_SLOT[WE_WHEEL_DELTA_Y], we_truncated(ctx, init, "deltaY"));
    }
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

JSValue wheel_event_new_trusted(JSContext *ctx, JSValueConst init)
{
    JSValue type = JS_NewString(ctx, "wheel"), ev;

    if (JS_IsException(type))
        return type;
    ev = mouse_event_new_derived(ctx, wheel_event_proto(ctx), type, init, /*trusted*/ true);
    JS_FreeValue(ctx, type);
    if (!JS_IsException(ev) && we_init_slots(ctx, ev, init, /*trusted*/ true) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

/* Web IDL §3.7.6's check of the receiver, a TypeError since it is page input. The prototype itself has no slots. */
static JSValue js_we_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = we_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && (magic == WE_WHEEL_DELTA || magic < (int)(sizeof(WE_SLOT) / sizeof(WE_SLOT[0]))),
           "a WheelEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a WheelEvent attribute was read on something that is not one");
    }
    if (magic == WE_WHEEL_DELTA) {
        int32_t y = 0;

        v = JS_GetPropertyStr(ctx, slots, WE_SLOT[WE_WHEEL_DELTA_Y]);
        if (JS_IsNumber(v)) JS_ToInt32(ctx, &y, v);
        magic = JS_IsNumber(v) && y == 0 ? WE_WHEEL_DELTA_X : WE_WHEEL_DELTA_Y;
        JS_FreeValue(ctx, v);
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
    if (we_init_slots(ctx, ev, argc > 1 ? argv[1] : JS_UNDEFINED, /*trusted*/ false) < 0) {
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
    JS_CGETSET_MAGIC_DEF("wheelDeltaX", js_we_get, NULL, WE_WHEEL_DELTA_X),
    JS_CGETSET_MAGIC_DEF("wheelDeltaY", js_we_get, NULL, WE_WHEEL_DELTA_Y),
    JS_CGETSET_MAGIC_DEF("wheelDelta", js_we_get, NULL, WE_WHEEL_DELTA),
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
    idl_install_members(ctx, proto, js_we_proto);
    idl_install_members(ctx, proto, js_we_consts);
    JS_SetClassProto(ctx, g_we_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "WheelEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the WheelEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    idl_install_members(ctx, ctor, js_we_consts);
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
