/* UI Events §3.2.1 Interface UIEvent, with the legacy members of §7.1.1, §7.1.2 and §6.1.1:

     [Exposed=Window]
     interface UIEvent : Event {
       constructor(DOMString type, optional UIEventInit eventInitDict = {});
       readonly attribute Window? view;  readonly attribute long detail;
       readonly attribute unsigned long which;
       readonly attribute InputDeviceCapabilities? sourceCapabilities;
       undefined initUIEvent(DOMString typeArg, optional boolean bubblesArg = false,
         optional boolean cancelableArg = false, optional Window? viewArg = null, optional long detailArg = 0);
     }; */

/* sourceCapabilities is Input Device Capabilities' ("Extensions to the UIEvent interface and UIEventInit
   dictionary"), and null says that no input device was responsible.

   The key modifier state of §3.5.3 is here too, since MouseEvent and KeyboardEvent both have it: one record of
   the active modifiers' names, from which ctrlKey and its siblings are read, so an attribute and
   getModifierState cannot differ. The slots are a record under a private Symbol, which is the brand and which
   the heap delta holds. */

/* Named residual. Not covered: Chrome 159's `which`. There it is `button` + 1 of a MouseEvent and `keyCode` of
   a KeyboardEvent, as UI Events §7.1.1 describes it, 0 of any other event, and no dictionary member sets it.
   Here it is the dictionary's member, so it is 0 on a person's click. Next diff builds: that read in js_ue_get,
   without the `which` row of UI_EVENT_INIT_MEMBERS. Absence shows as: jQuery UI, which starts a drag only where
   `which` is 1, ignoring a mousedown. */

/* Named residual. Not covered: a sourceCapabilities for the events of a device. Chrome 159 gives a person's
   mousedown, mouseup and click an InputDeviceCapabilities whose firesTouchEvents is false; here it is null.
   Next diff builds: that object in the init dictionaries of core/input. Absence shows as:
   `e.sourceCapabilities.firesTouchEvents` throwing in a click handler. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/events/event.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/ui_event.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol of the slot record */
/* Carries each realm's prototype; no object has this class. */
static JSClassID g_ui_class;
static int       g_ready;
static int       g_ctor_stepid = -1;
static int       g_init_ui_id = -1;

/* UI Events §3.5.3's members, each with the key modifier name it sets.

   Named residual. Not covered: Chrome 159's set. It has no FnLock, Hyper, Super or SymbolLock, neither as a
   member nor as a name, and it answers `Accel` as Control. Next diff builds: this table and
   EVENT_MODIFIER_INIT_MEMBERS without those four, and that alias in ui_event_get_modifier_state. Absence shows
   as: `new KeyboardEvent("k", {ctrlKey: true}).getModifierState("Accel")` answering false. */
static const struct { const char *member; const char *modifier; } UI_MODIFIER[] = {
    { "ctrlKey",            "Control" },
    { "shiftKey",           "Shift" },
    { "altKey",             "Alt" },
    { "metaKey",            "Meta" },
    { "modifierAltGraph",   "AltGraph" },
    { "modifierCapsLock",   "CapsLock" },
    { "modifierFn",         "Fn" },
    { "modifierFnLock",     "FnLock" },
    { "modifierHyper",      "Hyper" },
    { "modifierNumLock",    "NumLock" },
    { "modifierScrollLock", "ScrollLock" },
    { "modifierSuper",      "Super" },
    { "modifierSymbol",     "Symbol" },
    { "modifierSymbolLock", "SymbolLock" },
};
#define UI_MODIFIER_N ((unsigned)(sizeof(UI_MODIFIER) / sizeof(UI_MODIFIER[0])))

JSValue ui_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_ui_class);

    DCHECK(!JS_IsNull(proto),
           "UIEvent.prototype was asked for in a realm that never ran ui_event_install_protos — a realm whose "
           "intrinsics were not all installed answers a derived interface's chain out of another document");
    return proto;   /* owned */
}

/* The slot record, read as an own slot: a lookup would walk the prototype chain. Owned; undefined for anything
   else. */
static JSValue ue_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a UIEvent's slots were asked for before ui_event_init ran");
    if (!JS_IsObject(ev))
        return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &slots, ev, k) <= 0)
        slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

bool ui_event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = ue_slots(ctx, v);
    bool ok = JS_IsObject(slots);

    JS_FreeValue(ctx, slots);
    return ok;
}

int32_t ui_event_dict_i32(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = idl_dict_get(ctx, init, name);
    int32_t n = 0;

    /* The conversion made it a Number, or the read below refuses the unknown it left. */
    if (!JS_IsUndefined(v))
        JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

uint32_t ui_event_dict_u32(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = idl_dict_get(ctx, init, name);
    uint32_t n = 0;

    if (!JS_IsUndefined(v))
        JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

double ui_event_dict_f64(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = idl_dict_get(ctx, init, name);
    double n = 0.0;

    if (!JS_IsUndefined(v))
        JS_ToFloat64(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* No conversion: the member is the Number its declared type produced, or an unknown derived from the page's
   input, which a slot can hold and a C scalar cannot. */
JSValue ui_event_dict_num_at(JSContext *ctx, JSValueConst init, const char *name, JSValue uninitialized,
                             const char *file, int line)
{
    JSValue v = idl_dict_get(ctx, init, name);

    if (JS_IsUndefined(v)) {
        JS_FreeValue(ctx, v);
        return uninitialized;
    }
    JS_FreeValue(ctx, uninitialized);
    DCHECKF(JS_IsNumber(v) || concolic_is(v),
            "the numeric dictionary member `%s` read at %s:%d is neither a Number nor unknown external input. "
            "Web IDL §3.2.17 Dictionary types step 4.1.4.1 converts a present member BY ITS DECLARED TYPE and "
            "core/idl_args.h's idl_concolic_rule answers IDL_CONCOLIC_CROSSES for every numeric one, so a "
            "member that came through that loop is the conversion's own Number or the unknown it crossed as "
            "itself, and nothing else. Two things put a third shape here and both are defects elsewhere. "
            "(1) This object never went through §3.2.17 — fix whoever built it. (2) The IdlDictMember list "
            "this operation registered does not declare `%s` a numeric type — fix the declaration",
            name, file, line, name);
    return v;
}

/* The dictionary's `view`, branded by its conversion. An absent dictionary (DOM §2.5 create an event) has no
   default placed, and the un-initialized value is null too. Owned. */
static JSValue ue_view_of_dict(JSContext *ctx, JSValueConst init)
{
    JSValue v = idl_dict_get(ctx, init, "view");

    if (JS_IsUndefined(v)) {
        JS_FreeValue(ctx, v);
        return JS_NULL;
    }
    /* Unknown input has passed no brand: the member loop hands it on as itself. */
    IDL_DCHECK_MEMBER(JS_IsNull(v) || window_proxy_is_window(ctx, v), v, "view",
                      "`Window?` with a `= null` default — UI Events §3.2.1.2 UIEventInit writes "
                      "`Window? view = null` — branded per member by IdlDictMember::iface_is over "
                      "IDL_INTERFACE_NULLABLE, with the predicate core/frame/window_proxy.h owns");
    return v;
}

JSContext *ui_event_view_realm(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = ue_slots(ctx, ev), view;
    JSContext *realm;
    bool own_global;

    DCHECK(JS_IsObject(slots),
           "a UIEvent's `view` was asked for as a realm on something with no UIEvent slots — the interface that "
           "declares the member reading it brand-checks its own receiver first, which is what makes this "
           "impossible");
    view = JS_GetPropertyStr(ctx, slots, "view");
    JS_FreeValue(ctx, slots);
    if (JS_IsNull(view)) {
        JS_FreeValue(ctx, view);
        return NULL;
    }
    /* A WindowProxy names a navigable, so this is its active document's realm. window_proxy_realm refuses a
       navigable that another instance holds. */
    if (window_proxy_is(view)) {
        realm = window_proxy_realm(ctx, view);
        JS_FreeValue(ctx, view);
        DCHECK(realm != NULL,
               "a WindowProxy this agent holds resolved to no realm — window_proxy_realm materializes the "
               "active document's realm and crashes for a peer's, so a NULL here is a third state neither of "
               "those two produces");
        return realm;
    }
    /* Named residual. Not covered: a realm's own global read through another realm's prototype, which the
       assert below refuses and a release build answers from the reader's realm. Next diff builds:
       realm_of_global (core/realm.h) here. Absence shows as: a frame's `pageX` getter called on the parent's
       click stopping a dev build. */
    own_global = window_proxy_is_window(ctx, view);
    JS_FreeValue(ctx, view);
    DCHECK(own_global,
           "a UIEvent's `view` is a Window that is neither a WindowProxy nor THIS realm's global, and a bare "
           "global carries no route back to the realm it belongs to. It reaches here when a `view` set in one "
           "realm is read through another realm's prototype. THE MISSING PRIMITIVE IS A Window -> JSContext MAP "
           "FOR A REALM'S OWN GLOBAL — a WindowProxy already has one (window_proxy_realm) because it names a "
           "navigable, and a global does not. Answering with the RUNNING realm would report the reader's "
           "viewport as the event's Window's, which is the one-fact-answered-from-one-place defect itself");
    return ctx;
}

/* The active modifiers' names as the keys of a record with no prototype, so a name the page asks for is never
   looked up in Object.prototype. Owned, or JS_EXCEPTION. */
static JSValue ui_modifiers_of(JSContext *ctx, JSValueConst init)
{
    JSValue mods = idl_slots_new(ctx);
    unsigned i;

    if (JS_IsException(mods))
        return mods;
    for (i = 0; i < UI_MODIFIER_N; i++)
        if (idl_dict_bool(ctx, init, UI_MODIFIER[i].member))
            JS_SetPropertyStr(ctx, mods, UI_MODIFIER[i].modifier, JS_TRUE);
    return mods;
}

/* Writes the slots of an event whose Event half is built. Returns 0, or -1 with the throw live. */
static int ui_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots, view, mods, source;
    JSAtom k;

    DCHECK(g_ready, "a UIEvent was minted before ui_event_init declared the interface — the slot key it hangs "
                    "its state off is made there");
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    /* Branded by the dictionary's conversion, so this read and sourceCapabilities' cannot throw. */
    view = ue_view_of_dict(ctx, init);
    mods = ui_modifiers_of(ctx, init);
    if (JS_IsException(mods)) {
        JS_FreeValue(ctx, view);
        JS_FreeValue(ctx, slots);
        JS_FreeAtom(ctx, k);
        return -1;
    }
    source = input_device_capabilities_of_dict(ctx, init, "sourceCapabilities");
    JS_SetPropertyStr(ctx, slots, "view", view);
    JS_SetPropertyStr(ctx, slots, "detail",
                      ui_event_dict_num(ctx, init, "detail", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "which",
                      ui_event_dict_num(ctx, init, "which", JS_NewUint32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "sourceCapabilities", source);
    JS_SetPropertyStr(ctx, slots, "modifiers", mods);
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

JSValue ui_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init, bool trusted)
{
    JSValue ev = event_new_derived(ctx, proto, type,
                                   idl_dict_bool(ctx, init, "bubbles"),
                                   idl_dict_bool(ctx, init, "cancelable"),
                                   idl_dict_bool(ctx, init, "composed"), trusted);

    if (JS_IsException(ev))
        return ev;
    if (ui_init_slots(ctx, ev, init) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

JSValue ui_event_new(JSContext *ctx)
{
    JSValue type = JS_NewString(ctx, ""), ev;

    if (JS_IsException(type))
        return type;
    /* DOM §2.5 create an event: every attribute at its un-initialized value, which an absent dictionary gives. */
    ev = ui_event_new_derived(ctx, ui_event_proto(ctx), type, JS_UNDEFINED, /*trusted*/ true);
    JS_FreeValue(ctx, type);
    return ev;
}

/* ---- the attributes ----------------------------------------------------------------------------------------- */

enum { UE_VIEW = 0, UE_DETAIL, UE_WHICH, UE_SOURCE_CAPABILITIES };
static const char *const UE_SLOT[] = { "view", "detail", "which", "sourceCapabilities" };

static JSValue js_ue_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = ue_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(UE_SLOT) / sizeof(UE_SLOT[0])),
           "a UIEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a UIEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, UE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    if (magic == UE_VIEW) {   /* script gets a Window as its WindowProxy */
        JSValue sv = JS_DupValue(ctx, window_proxy_script_value(ctx, v));
        JS_FreeValue(ctx, v);
        return sv;
    }
    return v;
}

bool ui_event_modifier_state(JSContext *ctx, JSValueConst ev, const char *name)
{
    JSValue slots = ue_slots(ctx, ev), mods, v;
    bool on;

    DCHECK(name != NULL && *name, "the internal key modifier state was queried with no key modifier name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return false;
    }
    mods = JS_GetPropertyStr(ctx, slots, "modifiers");
    JS_FreeValue(ctx, slots);
    DCHECK(JS_IsObject(mods), "a UIEvent carried no internal key modifier state — every one is built with the "
                              "record, empty when the dictionary set no modifier");
    v = JS_GetPropertyStr(ctx, mods, name);
    JS_FreeValue(ctx, mods);
    on = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return on;
}

JSValue ui_event_get_modifier_state(JSContext *ctx, JSValueConst ev, JSValueConst key_arg)
{
    const char *name;
    bool on;

    DCHECK(ui_event_is(ctx, ev),
           "the shared getModifierState body was reached on something with no UIEvent slots — the interface "
           "that declares the member brand-checks its own receiver first, which is what makes that impossible");
    /* A name that is no active modifier answers false.

       Named residual. Not covered: an unknown `keyArg`, whose bytes are refused here. Next diff builds: a fork over
       its equality with each modifier name. Absence shows as: `e.getModifierState(unknown)` stopping a dev build. */
    name = JS_ToCString(ctx, key_arg);
    if (!name)
        return JS_EXCEPTION;
    on = ui_event_modifier_state(ctx, ev, name);
    JS_FreeCString(ctx, name);
    return JS_NewBool(ctx, on);
}

/* ---- UI Events §6.1.1 Initializers for interface UIEvent -------------------------------------------------- */

/* Named residual. Not covered: an unknown detailArg, whose number is refused in the body. Next diff builds: the
   argument placed on the slot as a value, as ui_event_dict_num does for the constructor. Absence shows as:
   `e.initUIEvent("x", true, true, window, unknown)` stopping a dev build. */
static const IdlArgType UE_INIT_UI_ARGS[5] = {
    IDL_DOMSTRING, IDL_BOOLEAN, IDL_BOOLEAN, IDL_INTERFACE_NULLABLE, IDL_LONG,
};

bool ui_event_reinit(JSContext *ctx, JSValueConst ev, JSValueConst type, bool bubbles, bool cancelable,
                     JSValue view)
{
    JSValue slots;

    DCHECK(ui_event_is(ctx, ev),
           "the shared legacy-initializer prefix was reached on something with no UIEvent slots — the interface "
           "that declares the member brand-checks its own receiver first, which is what makes that impossible");
    if (!event_reinit(ctx, ev, type, bubbles, cancelable)) {
        JS_FreeValue(ctx, view);
        return false;
    }
    slots = ue_slots(ctx, ev);
    DCHECK(JS_IsObject(slots), "a legacy initializer passed its brand check and then found no UIEvent slots");
    JS_SetPropertyStr(ctx, slots, "view", view);
    JS_FreeValue(ctx, slots);
    return true;
}

void ui_event_state_to_init(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots = ue_slots(ctx, ev);
    unsigned i;

    DCHECK(JS_IsObject(slots), "a UIEvent's state was read from something with no UIEvent slots");
    JS_SetPropertyStr(ctx, (JSValue)init, "detail", JS_GetPropertyStr(ctx, slots, "detail"));
    JS_FreeValue(ctx, slots);
    for (i = 0; i < UI_MODIFIER_N; i++)
        if (ui_event_modifier_state(ctx, ev, UI_MODIFIER[i].modifier))
            JS_SetPropertyStr(ctx, (JSValue)init, UI_MODIFIER[i].member, JS_TRUE);
}

void ui_event_set_detail(JSContext *ctx, JSValueConst ev, int32_t detail)
{
    JSValue slots = ue_slots(ctx, ev);

    DCHECK(JS_IsObject(slots), "a UIEvent's `detail` was written on something with no UIEvent slots");
    JS_SetPropertyStr(ctx, slots, "detail", JS_NewInt32(ctx, detail));
    JS_FreeValue(ctx, slots);
}

void ui_event_set_modifier_state(JSContext *ctx, JSValueConst ev, const char *name, bool on)
{
    JSValue slots = ue_slots(ctx, ev), mods;

    DCHECK(name != NULL && *name, "the internal key modifier state was written with no key modifier name");
    DCHECK(JS_IsObject(slots), "the internal key modifier state was written on something with no UIEvent slots");
    mods = JS_GetPropertyStr(ctx, slots, "modifiers");
    JS_FreeValue(ctx, slots);
    DCHECK(JS_IsObject(mods), "a UIEvent carried no internal key modifier state — every one is built with the "
                              "record, empty when the dictionary set no modifier");
    /* An inactive modifier has no key, as in ui_modifiers_of. */
    if (on) {
        JS_SetPropertyStr(ctx, mods, name, JS_TRUE);
    } else {
        JSAtom a = JS_NewAtom(ctx, name);

        DCHECK(a != JS_ATOM_NULL, "a key modifier name could not be interned");
        JS_DeleteProperty(ctx, mods, a, 0);
        JS_FreeAtom(ctx, a);
    }
    JS_FreeValue(ctx, mods);
}

static JSValue js_ue_init_ui_event(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    JSValue view;
    int32_t detail = 0;

    (void)magic;
    if (!ui_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "initUIEvent called on something that is not a UIEvent");
    DCHECK(argc >= 1, "initUIEvent's body ran with no typeArg");
    /* The declaration has branded viewArg and placed its null default. ui_event_reinit consumes `view`. */
    DCHECK(argc > 3, "initUIEvent's `viewArg` declares §6.1.1's own `= null`, so §3.6 step 16.1 extends the "
                     "conversion to it and the body is handed the position for every call");
    view = JS_DupValue(ctx, argv[3]);
    if (argc > 4 && JS_ToInt32(ctx, &detail, argv[4]) < 0) {
        JS_FreeValue(ctx, view);
        return JS_EXCEPTION;
    }
    if (!ui_event_reinit(ctx, this_val, argv[0],
                         argc > 1 && JS_ToBool(ctx, argv[1]), argc > 2 && JS_ToBool(ctx, argv[2]), view))
        return JS_UNDEFINED;
    ui_event_set_detail(ctx, this_val, detail);
    return JS_UNDEFINED;
}

/* ---- the constructor -------------------------------------------------------------------------------------- */

static const IdlArgType UE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember UE_INIT[] = { UI_EVENT_INIT_MEMBERS };

static JSValue js_ue_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    DCHECK(argc >= 1, "the UIEvent constructor body ran with no type argument");
    /* An event the page constructs is untrusted. */
    return ui_event_new_derived(ctx, ui_event_proto(ctx), argv[0], argc > 1 ? argv[1] : JS_UNDEFINED,
                                /*trusted*/ false);
}

/* ---- install ---------------------------------------------------------------------------------------------- */

static const JSCFunctionListEntry js_ue_proto[] = {
    JS_CGETSET_MAGIC_DEF("view", js_ue_get, NULL, UE_VIEW),
    JS_CGETSET_MAGIC_DEF("detail", js_ue_get, NULL, UE_DETAIL),
    JS_CGETSET_MAGIC_DEF("which", js_ue_get, NULL, UE_WHICH),
    JS_CGETSET_MAGIC_DEF("sourceCapabilities", js_ue_get, NULL, UE_SOURCE_CAPABILITIES),
};

void ui_event_init(JSContext *ctx)
{
    JSClassDef d = { "UIEvent" };

    DCHECK(!g_ready, "ui_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "uiEventSlots");
    CHECK(!JS_IsException(g_key), "the UIEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_ui_class);
    JS_NewClass(JS_GetRuntime(ctx), g_ui_class, &d);
    g_init_ui_id = idl_method_id(ctx, UE_INIT_UI_ARGS, 5, js_ue_init_ui_event, 0);
    idl_optional_from(1);   /* every argument but typeArg */
    idl_arg_iface(3, window_proxy_is_window, "Window");
    idl_arg_default(3, IDL_DEFAULT_NULL, NULL);
    g_ctor_stepid = idl_method_id_dict(ctx, UE_CTOR_ARGS, 2, UE_INIT,
                                       (int)(sizeof(UE_INIT) / sizeof(UE_INIT[0])), js_ue_ctor, 0);
    idl_optional_from(1);   /* eventInitDict is optional */
    /* The class of `sourceCapabilities`; `view` carries a predicate of its own. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    /* Released by core/platform.c's `event` row, through event_free. */
    agent_state_flag("event", &g_ready,
                     "UI Events §3.2.1 Interface UIEvent's declaration latch");
    agent_state_class("event", &g_ui_class,
                      "UI Events §3.2.1 Interface UIEvent's class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key,
                      "the private Symbol UI Events §3.2.1 Interface UIEvent's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "UI Events §3.2.1 Interface UIEvent's `constructor(DOMString type, optional UIEventInit "
                   "eventInitDict = {})`");
    agent_state_id("event", &g_init_ui_id,
                   "UI Events §6.1.1 Initializers for interface UIEvent's `initUIEvent(typeArg, bubblesArg, "
                   "cancelableArg, viewArg, detailArg)`");
    realm_declare_intrinsic(ui_event_install_protos);
}

void ui_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for UIEvent before ui_event_init declared it");
    prev = JS_GetClassProto(ctx, g_ui_class);
    DCHECK(JS_IsNull(prev), "ui_event_install_protos ran twice in one realm — §3.7 gives a realm ONE "
                            "UIEvent.prototype, and a second leaves every event already chained to the first "
                            "answering out of a discarded object");
    JS_FreeValue(ctx, prev);
    base = event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "UIEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "UIEvent");
    idl_install_members(ctx, proto, js_ue_proto);
    idl_install_method(ctx, proto, "initUIEvent", g_init_ui_id);
    JS_SetClassProto(ctx, g_ui_class, JS_DupValue(ctx, proto));

    /* Web IDL §3.7.1's interface object, on this realm's global. */
    ctor = idl_step_constructor(ctx, "UIEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the UIEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "UIEvent", ctor);
    JS_FreeValue(ctx, global);
}

void ui_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "UI Events §3.2.1 Interface UIEvent was released in an agent that never declared it — "
                    "event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_ui_class = 0;
    g_ctor_stepid = g_init_ui_id = -1;
}
