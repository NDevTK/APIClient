/* UI Events §3.5.1 Interface KeyboardEvent, with the legacy members of §7.2.1, §7.2.2 and §6.1.2:

     [Exposed=Window]
     interface KeyboardEvent : UIEvent {
       constructor(DOMString type, optional KeyboardEventInit eventInitDict = {});
       const unsigned long DOM_KEY_LOCATION_STANDARD = 0x00;   // LEFT 0x01, RIGHT 0x02, NUMPAD 0x03
       readonly attribute DOMString key;       readonly attribute DOMString code;
       readonly attribute unsigned long location;
       readonly attribute boolean ctrlKey, shiftKey, altKey, metaKey;
       readonly attribute boolean repeat;      readonly attribute boolean isComposing;
       boolean getModifierState(DOMString keyArg);
       readonly attribute unsigned long charCode;  readonly attribute unsigned long keyCode;
       undefined initKeyboardEvent(...);
     }; */

/* charCode and keyCode come from the dictionary and never from `key`, since the standard defines no such
   relation. The key modifier state is ui_event.c's, shared with MouseEvent. The rest is a slot record under a
   private Symbol, which is the brand and which the heap delta holds.

   Named residual. Not covered: charCode and keyCode are long in Chrome 159. Next diff builds: IDL_LONG for the
   two members. Absence shows as: `new KeyboardEvent("k", {keyCode: -1}).keyCode` answering 4294967295. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/keyboard_event.h"
#include "core/events/ui_event.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol of the slot record */
static JSClassID g_ke_class;    /* carries each realm's prototype; no object has this class */
static int       g_ready;
static int       g_ctor_stepid = -1;
static int       g_modifier_state_id = -1;
static int       g_init_kb_id = -1;

JSValue keyboard_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_ke_class);

    DCHECK(!JS_IsNull(proto),
           "KeyboardEvent.prototype was asked for in a realm that never ran keyboard_event_install_protos");
    return proto;   /* owned */
}

static JSValue ke_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a KeyboardEvent's slots were asked for before keyboard_event_init ran");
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

bool keyboard_event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = ke_slots(ctx, v);
    bool ok = JS_IsObject(slots);

    JS_FreeValue(ctx, slots);
    return ok;
}

/* `key` or `code` off the converted dictionary, the empty string when absent. Unknown input is kept as itself:
   the slot holds it until a read of the attribute hands it on. Owned, or JS_EXCEPTION. */
static JSValue ke_dict_str(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = idl_dict_get(ctx, init, name);

    if (JS_IsUndefined(v)) {
        JS_FreeValue(ctx, v);
        return JS_NewString(ctx, "");
    }
    DCHECKF(JS_IsString(v) || concolic_is(v),
            "KeyboardEventInit's `%s` is neither a string nor unknown external input — the declaration "
            "converts it and Web IDL §3.2.17 Dictionary types' member loop crosses an unknown one, so those "
            "are the two states that exist here and a third means the conversion was skipped",
            name);
    return v;
}

/* Writes the slots of an event whose Event and UIEvent halves are built. Returns 0, or -1 with the throw live. */
static int ke_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots, key_v, code_v;
    JSAtom k;

    DCHECK(g_ready, "a KeyboardEvent was minted before keyboard_event_init declared the interface — the slot "
                    "key it hangs its state off is made there");
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    key_v = ke_dict_str(ctx, init, "key");
    code_v = ke_dict_str(ctx, init, "code");
    if (JS_IsException(key_v) || JS_IsException(code_v)) {
        JS_FreeValue(ctx, key_v);
        JS_FreeValue(ctx, code_v);
        JS_FreeValue(ctx, slots);
        JS_FreeAtom(ctx, k);
        return -1;
    }
    JS_SetPropertyStr(ctx, slots, "key", key_v);
    JS_SetPropertyStr(ctx, slots, "code", code_v);
    JS_SetPropertyStr(ctx, slots, "location",
                      ui_event_dict_num(ctx, init, "location", JS_NewUint32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "repeat", JS_NewBool(ctx, idl_dict_bool(ctx, init, "repeat")));
    JS_SetPropertyStr(ctx, slots, "isComposing", JS_NewBool(ctx, idl_dict_bool(ctx, init, "isComposing")));
    JS_SetPropertyStr(ctx, slots, "charCode",
                      ui_event_dict_num(ctx, init, "charCode", JS_NewUint32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "keyCode",
                      ui_event_dict_num(ctx, init, "keyCode", JS_NewUint32(ctx, 0)));
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

static JSValue keyboard_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init,
                                          bool trusted)
{
    JSValue ev = ui_event_new_derived(ctx, proto, type, init, trusted);

    if (JS_IsException(ev))
        return ev;
    if (ke_init_slots(ctx, ev, init) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

JSValue keyboard_event_new(JSContext *ctx)
{
    JSValue type = JS_NewString(ctx, ""), ev;

    if (JS_IsException(type))
        return type;
    /* DOM §2.5 create an event: every attribute at its un-initialized value, which an absent dictionary gives. */
    ev = keyboard_event_new_derived(ctx, keyboard_event_proto(ctx), type, JS_UNDEFINED, /*trusted*/ true);
    JS_FreeValue(ctx, type);
    return ev;
}

JSValue keyboard_event_new_trusted(JSContext *ctx, const char *type, JSValueConst init)
{
    JSValue t, ev;

    DCHECK(g_ready, "a user agent KeyboardEvent was minted before keyboard_event_init declared the interface");
    DCHECK(type != NULL && *type, "a user agent KeyboardEvent was given no type");
    DCHECK(JS_IsObject(init), "a user agent KeyboardEvent is built from a KeyboardEventInit record");
    t = JS_NewString(ctx, type);
    if (JS_IsException(t))
        return t;
    ev = keyboard_event_new_derived(ctx, keyboard_event_proto(ctx), t, init, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    return ev;
}

/* ---- the attributes ----------------------------------------------------------------------------------------- */

enum { KE_KEY = 0, KE_CODE, KE_LOCATION, KE_REPEAT, KE_IS_COMPOSING, KE_CHAR_CODE, KE_KEY_CODE };
static const char *const KE_SLOT[] = {
    "key", "code", "location", "repeat", "isComposing", "charCode", "keyCode",
};

static JSValue js_ke_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = ke_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(KE_SLOT) / sizeof(KE_SLOT[0])),
           "a KeyboardEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a KeyboardEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, KE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    return v;
}

/* The modifier attributes, by key modifier name (UI Events §3.5.3). */
enum { KE_CTRL = 0, KE_SHIFT, KE_ALT, KE_META };
static const char *const KE_MODIFIER[] = { "Control", "Shift", "Alt", "Meta" };

static JSValue js_ke_get_modifier(JSContext *ctx, JSValueConst this_val, int magic)
{
    DCHECK(magic >= 0 && magic < (int)(sizeof(KE_MODIFIER) / sizeof(KE_MODIFIER[0])),
           "a KeyboardEvent modifier attribute was declared with a magic the modifier table does not name");
    if (!keyboard_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx,
                                 "a KeyboardEvent modifier attribute was read on something that is not one");
    return JS_NewBool(ctx, ui_event_modifier_state(ctx, this_val, KE_MODIFIER[magic]));
}

static JSValue js_ke_get_modifier_state(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic)
{
    (void)magic;
    if (!keyboard_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "KeyboardEvent.getModifierState called on something that is not one");
    DCHECK(argc >= 1, "getModifierState's body ran with no keyArg");
    return ui_event_get_modifier_state(ctx, this_val, argv[0]);
}

/* ---- UI Events §6.1.2 Initializers for interface KeyboardEvent ------------------------------------------------- */

/* The argument list has no detail, code, repeat, isComposing, charCode or keyCode, and the event keeps what it
   has of them. Its modifiers come as ctrl, alt, shift, meta.

   Named residual. Not covered: what Chrome 159 does beside this. There the call leaves `key` as it was,
   although the IDL has a keyArg, sets `detail` to 0, and clears `repeat` and the modifiers the call has no
   argument for. Next diff builds: those four here. Absence shows as: `new KeyboardEvent("k", {key: "a"})`
   answering "b" after `initKeyboardEvent("z", true, true, window, "b")`. */
static const IdlArgType KE_INIT_KB_ARGS[10] = {
    IDL_DOMSTRING, IDL_BOOLEAN, IDL_BOOLEAN, IDL_INTERFACE_NULLABLE,
    IDL_DOMSTRING, IDL_UNSIGNED_LONG,
    IDL_BOOLEAN, IDL_BOOLEAN, IDL_BOOLEAN, IDL_BOOLEAN,
};

static const struct { int arg; int modifier; } KE_INIT_KB_MODIFIERS[] = {
    { 6, KE_CTRL }, { 7, KE_ALT }, { 8, KE_SHIFT }, { 9, KE_META },
};

static JSValue js_ke_init_keyboard_event(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                         int magic)
{
    JSValue view, key_v, slots;
    uint32_t location = 0;
    unsigned i;

    (void)magic;
    if (!keyboard_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "initKeyboardEvent called on something that is not a KeyboardEvent");
    DCHECK(argc >= 1, "initKeyboardEvent's body ran with no typeArg");
    /* The declaration has branded viewArg and placed its null default. ui_event_reinit consumes `view`. */
    DCHECK(argc > 3, "initKeyboardEvent's `viewArg` declares §6.1.2's own `= null`, so §3.6 step 16.1 extends "
                     "the conversion to it and the body is handed the position for every call");
    view = JS_DupValue(ctx, argv[3]);
    /* The string is made before anything is written, so a failed allocation leaves the event as it was. An
       unknown keyArg goes to the slot as itself. */
    key_v = (argc > 4 && !JS_IsUndefined(argv[4])) ? JS_DupValue(ctx, argv[4]) : JS_NewString(ctx, "");
    if (JS_IsException(key_v)) {
        JS_FreeValue(ctx, view);
        return key_v;
    }
    /* Named residual. Not covered: an unknown locationArg, whose number is refused here. Next diff builds: the
       argument placed on the slot as a value, as ui_event_dict_num does for the constructor. Absence shows as:
       `e.initKeyboardEvent("k", true, true, window, "a", unknown)` stopping a dev build. */
    if (argc > 5 && !JS_IsUndefined(argv[5]))
        JS_ToUint32(ctx, &location, argv[5]);
    /* An event being dispatched is left alone. */
    if (!ui_event_reinit(ctx, this_val, argv[0], argc > 1 && JS_ToBool(ctx, argv[1]),
                         argc > 2 && JS_ToBool(ctx, argv[2]), view)) {
        JS_FreeValue(ctx, key_v);
        return JS_UNDEFINED;
    }
    slots = ke_slots(ctx, this_val);
    DCHECK(JS_IsObject(slots),
           "initKeyboardEvent passed its brand check and then found no KeyboardEvent slot record");
    JS_SetPropertyStr(ctx, slots, "key", key_v);
    JS_SetPropertyStr(ctx, slots, "location", JS_NewUint32(ctx, location));
    JS_FreeValue(ctx, slots);
    for (i = 0; i < sizeof(KE_INIT_KB_MODIFIERS) / sizeof(KE_INIT_KB_MODIFIERS[0]); i++)
        ui_event_set_modifier_state(ctx, this_val, KE_MODIFIER[KE_INIT_KB_MODIFIERS[i].modifier],
                                    KE_INIT_KB_MODIFIERS[i].arg < argc &&
                                    JS_ToBool(ctx, argv[KE_INIT_KB_MODIFIERS[i].arg]));
    return JS_UNDEFINED;
}

/* ---- the constructor -------------------------------------------------------------------------------------- */

/* In Web IDL §3.2.17's read order: the inherited dictionaries' members first, then this one's own, sorted, at
   level 3. The inherited levels are ui_event.h's lists. */
static const IdlArgType KE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember KE_INIT[] = {
    UI_EVENT_INIT_MEMBERS,
    EVENT_MODIFIER_INIT_MEMBERS,
    { "charCode", IDL_UNSIGNED_LONG, false, NULL, 3 }, { "code", IDL_DOMSTRING, false, NULL, 3 },
    { "isComposing", IDL_BOOLEAN, false, NULL, 3 }, { "key", IDL_DOMSTRING, false, NULL, 3 },
    { "keyCode", IDL_UNSIGNED_LONG, false, NULL, 3 }, { "location", IDL_UNSIGNED_LONG, false, NULL, 3 },
    { "repeat", IDL_BOOLEAN, false, NULL, 3 },
};

static JSValue js_ke_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    DCHECK(argc >= 1, "the KeyboardEvent constructor body ran with no type argument — §3.6 step 5 is the "
                      "declaration's and throws before any body is entered");
    /* An event the page constructs is untrusted. */
    return keyboard_event_new_derived(ctx, keyboard_event_proto(ctx), argv[0],
                                      argc > 1 ? argv[1] : JS_UNDEFINED, /*trusted*/ false);
}

/* ---- install ------------------------------------------------------------------------------------------------ */

static const JSCFunctionListEntry js_ke_proto[] = {
    JS_CGETSET_MAGIC_DEF("key", js_ke_get, NULL, KE_KEY),
    JS_CGETSET_MAGIC_DEF("code", js_ke_get, NULL, KE_CODE),
    JS_CGETSET_MAGIC_DEF("location", js_ke_get, NULL, KE_LOCATION),
    JS_CGETSET_MAGIC_DEF("repeat", js_ke_get, NULL, KE_REPEAT),
    JS_CGETSET_MAGIC_DEF("isComposing", js_ke_get, NULL, KE_IS_COMPOSING),
    JS_CGETSET_MAGIC_DEF("charCode", js_ke_get, NULL, KE_CHAR_CODE),
    JS_CGETSET_MAGIC_DEF("keyCode", js_ke_get, NULL, KE_KEY_CODE),
    JS_CGETSET_MAGIC_DEF("ctrlKey", js_ke_get_modifier, NULL, KE_CTRL),
    JS_CGETSET_MAGIC_DEF("shiftKey", js_ke_get_modifier, NULL, KE_SHIFT),
    JS_CGETSET_MAGIC_DEF("altKey", js_ke_get_modifier, NULL, KE_ALT),
    JS_CGETSET_MAGIC_DEF("metaKey", js_ke_get_modifier, NULL, KE_META),
};

/* A constant is on the prototype and on the interface object (Web IDL §3.7.5), so both install this table. */
static const JSCFunctionListEntry js_ke_consts[] = {
    JS_PROP_INT32_DEF("DOM_KEY_LOCATION_STANDARD", 0x00, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOM_KEY_LOCATION_LEFT", 0x01, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOM_KEY_LOCATION_RIGHT", 0x02, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOM_KEY_LOCATION_NUMPAD", 0x03, IDL_CONSTANT_PROP_FLAGS),
};

void keyboard_event_init(JSContext *ctx)
{
    JSClassDef d = { "KeyboardEvent" };
    static const IdlArgType MODIFIER_STATE_ARGS[1] = { IDL_DOMSTRING };

    DCHECK(!g_ready, "keyboard_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "keyboardEventSlots");
    CHECK(!JS_IsException(g_key), "the KeyboardEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_ke_class);
    JS_NewClass(JS_GetRuntime(ctx), g_ke_class, &d);
    /* MouseEvent declares its own getModifierState, so calling either on the other's event is a TypeError. */
    g_modifier_state_id = idl_method_id(ctx, MODIFIER_STATE_ARGS, 1, js_ke_get_modifier_state, 0);
    g_init_kb_id = idl_method_id(ctx, KE_INIT_KB_ARGS, 10, js_ke_init_keyboard_event, 0);
    idl_optional_from(1);   /* every argument but typeArg */
    idl_arg_iface(3, window_proxy_is_window, "Window");
    idl_arg_default(3, IDL_DEFAULT_NULL, NULL);
    g_ctor_stepid = idl_method_id_dict(ctx, KE_CTOR_ARGS, 2, KE_INIT,
                                       (int)(sizeof(KE_INIT) / sizeof(KE_INIT[0])), js_ke_ctor, 0);
    idl_optional_from(1);   /* eventInitDict is optional */
    /* The class of `sourceCapabilities`; `view` carries a predicate of its own. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    /* Released by core/platform.c's `event` row, through event_free. */
    agent_state_flag("event", &g_ready,
                     "UI Events §3.5.1 Interface KeyboardEvent's declaration latch");
    agent_state_class("event", &g_ke_class,
                      "UI Events §3.5.1 Interface KeyboardEvent's class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key,
                      "the private Symbol UI Events §3.5.1 Interface KeyboardEvent's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "UI Events §3.5.1 Interface KeyboardEvent's `constructor(DOMString type, optional "
                   "KeyboardEventInit eventInitDict = {})`");
    agent_state_id("event", &g_modifier_state_id,
                   "UI Events §3.5.1 Interface KeyboardEvent's `getModifierState(DOMString keyArg)` — this "
                   "interface's OWN declaration of it, which is what makes calling MouseEvent's on a KeyboardEvent "
                   "a TypeError");
    agent_state_id("event", &g_init_kb_id,
                   "UI Events §6.1.2 Initializers for interface KeyboardEvent's `initKeyboardEvent(...)`");
    realm_declare_intrinsic(keyboard_event_install_protos);
}

void keyboard_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for KeyboardEvent before keyboard_event_init declared it");
    prev = JS_GetClassProto(ctx, g_ke_class);
    DCHECK(JS_IsNull(prev), "keyboard_event_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = ui_event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "KeyboardEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "KeyboardEvent");
    JS_SetPropertyFunctionList(ctx, proto, js_ke_proto, (int)(sizeof(js_ke_proto) / sizeof(js_ke_proto[0])));
    JS_SetPropertyFunctionList(ctx, proto, js_ke_consts,
                               (int)(sizeof(js_ke_consts) / sizeof(js_ke_consts[0])));
    idl_install_method(ctx, proto, "getModifierState", g_modifier_state_id);
    idl_install_method(ctx, proto, "initKeyboardEvent", g_init_kb_id);
    JS_SetClassProto(ctx, g_ke_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "KeyboardEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the KeyboardEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    JS_SetPropertyFunctionList(ctx, ctor, js_ke_consts,
                               (int)(sizeof(js_ke_consts) / sizeof(js_ke_consts[0])));
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "KeyboardEvent", ctor);
    JS_FreeValue(ctx, global);
}

void keyboard_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "UI Events §3.5.1 Interface KeyboardEvent was released in an agent that never declared it — "
                    "event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_ke_class = 0;
    g_ctor_stepid = g_modifier_state_id = g_init_kb_id = -1;
}
