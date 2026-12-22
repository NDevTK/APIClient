/* HTML §6.5.1 The ToggleEvent interface.

     [Exposed=Window]
     interface ToggleEvent : Event {
       constructor(DOMString type, optional ToggleEventInit eventInitDict = {});
       readonly attribute DOMString oldState;
       readonly attribute DOMString newState;
       readonly attribute Element? source;
     };
     dictionary ToggleEventInit : EventInit {
       DOMString oldState = "";
       DOMString newState = "";
       Element? source = null;
     };

   Its own attributes are a slot record under a private Symbol, which is also the brand. The record is written
   as a property, so a flow's heap delta holds it. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/html/toggle_event.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key;         /* the private Symbol of the slot record */
static JSClassID g_te_class;    /* carries each realm's prototype; no object has this class */
static int       g_ready;
static int       g_ctor_stepid = -1;

static void toggle_event_install_realm(JSContext *ctx);

static JSValue te_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_te_class);

    DCHECK(!JS_IsNull(proto),
           "ToggleEvent.prototype was asked for in a realm that never ran its per-realm install");
    return proto;   /* owned */
}

/* oldState and newState return the values they are initialized to. source returns the result of retargeting its
   value against this's currentTarget (DOM §4.8). `magic` is the member. */
enum { TE_OLD_STATE = 0, TE_NEW_STATE, TE_SOURCE };
static const char *const TE_SLOT_NAME[] = { "oldState", "newState", "source" };

static JSValue js_te_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSAtom k;
    JSValue slots, v;

    DCHECK(g_ready, "a ToggleEvent attribute was read before toggle_event_init ran");
    DCHECK(magic >= TE_OLD_STATE && magic <= TE_SOURCE,
           "a ToggleEvent accessor was installed with a magic this interface has no member for");
    if (!JS_IsObject(this_val))
        return JS_ThrowTypeError(ctx, "a ToggleEvent attribute was read on something that is not one");
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL) return JS_EXCEPTION;
    if (JS_GetOwnSlot(ctx, &slots, this_val, k) <= 0) slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a ToggleEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, TE_SLOT_NAME[magic]);
    JS_FreeValue(ctx, slots);
    if (magic == TE_SOURCE) {
        /* An unknown `source` is no node, so retargeting returns it as it is. currentTarget is null outside a
           dispatch. */
        JSValue cur = event_current_target(ctx, this_val);
        JSValue out = event_target_retarget(ctx, v, cur);

        JS_FreeValue(ctx, cur);
        JS_FreeValue(ctx, v);
        return out;
    }
    return v;
}

/* Writes the slot record on an event whose Event half is built. The strings are values, already converted.
   Returns 0, or -1 with the throw live. */
static int te_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst old_state, JSValueConst new_state,
                         JSValueConst source)
{
    JSValue slots = idl_slots_new(ctx);
    JSAtom k = JS_ValueToAtom(ctx, g_key);

    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    JS_SetPropertyStr(ctx, slots, "oldState", JS_DupValue(ctx, old_state));
    JS_SetPropertyStr(ctx, slots, "newState", JS_DupValue(ctx, new_state));
    JS_SetPropertyStr(ctx, slots, "source", JS_DupValue(ctx, source));
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

JSValue toggle_event_new(JSContext *ctx, const char *type, const char *old_state, const char *new_state,
                         JSValueConst source, bool bubbles, bool cancelable)
{
    JSValue tv, ov, nv, ev;

    DCHECK(g_ready, "a ToggleEvent was minted before toggle_event_init declared the interface");
    DCHECK(JS_IsNull(source) || element_is(source),
           "a ToggleEvent was minted with a `source` that is neither null nor an Element — the attribute is "
           "typed `Element?` and every algorithm that fires one produces exactly those two");
    tv = JS_NewString(ctx, type);
    ov = JS_NewString(ctx, old_state);
    nv = JS_NewString(ctx, new_state);
    if (JS_IsException(tv) || JS_IsException(ov) || JS_IsException(nv)) {
        JS_FreeValue(ctx, tv); JS_FreeValue(ctx, ov); JS_FreeValue(ctx, nv);
        return JS_EXCEPTION;
    }
    /* No algorithm of HTML fires one composed. */
    ev = event_new_derived(ctx, te_proto(ctx), tv, bubbles, cancelable, /*composed*/ false, /*trusted*/ true);
    JS_FreeValue(ctx, tv);
    if (!JS_IsException(ev) && te_init_slots(ctx, ev, ov, nv, source) < 0) {
        JS_FreeValue(ctx, ev);
        ev = JS_EXCEPTION;
    }
    JS_FreeValue(ctx, ov);
    JS_FreeValue(ctx, nv);
    return ev;
}

/* The constructor's dictionary, in Web IDL §3.2.17's read order: EventInit's members first, then this one's by
   name. `source` is branded and narrowed at the declaration; null and undefined are its null, and unknown
   external input crosses as itself. */
static const IdlArgType TE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember TE_INIT[] = {
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },
    { "newState", IDL_DOMSTRING,           false, NULL, 1, NULL, IDL_DEFAULT_STRING, "" },
    { "oldState", IDL_DOMSTRING,           false, NULL, 1, NULL, IDL_DEFAULT_STRING, "" },
    { "source",   IDL_INTERFACE_NULLABLE,  false, NULL, 1, NULL, IDL_DEFAULT_NULL,   NULL },
};

static JSValue js_te_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue old_state, new_state, source, ev;

    (void)magic;
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "ToggleEvent constructor requires a type");
    /* `source` is null, an Element or an unknown, so an assert that it is an Element or null would refuse a
       world the page can reach. */
    source = idl_dict_get(ctx, init, "source");
    old_state = idl_dict_get(ctx, init, "oldState");
    new_state = idl_dict_get(ctx, init, "newState");
    /* an event the page constructs is untrusted */
    ev = event_new_derived(ctx, te_proto(ctx), argv[0],
                           idl_dict_bool(ctx, init, "bubbles"),
                           idl_dict_bool(ctx, init, "cancelable"),
                           idl_dict_bool(ctx, init, "composed"), /*trusted*/ false);
    if (!JS_IsException(ev) && te_init_slots(ctx, ev, old_state, new_state, source) < 0) {
        JS_FreeValue(ctx, ev);
        ev = JS_EXCEPTION;
    }
    JS_FreeValue(ctx, old_state);
    JS_FreeValue(ctx, new_state);
    JS_FreeValue(ctx, source);
    return ev;
}

static const JSCFunctionListEntry js_te_proto[] = {
    JS_CGETSET_MAGIC_DEF("oldState", js_te_get, NULL, TE_OLD_STATE),
    JS_CGETSET_MAGIC_DEF("newState", js_te_get, NULL, TE_NEW_STATE),
    JS_CGETSET_MAGIC_DEF("source", js_te_get, NULL, TE_SOURCE),
};

void toggle_event_init(JSContext *ctx)
{
    JSClassDef d = { "ToggleEvent" };

    DCHECK(!g_ready, "toggle_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "toggleEventSlots");
    CHECK(!JS_IsException(g_key), "the ToggleEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_te_class);
    JS_NewClass(JS_GetRuntime(ctx), g_te_class, &d);
    /* The `element` row releases this file's slots, through element_free (core/agent_state.h). */
    agent_state_class("element", &g_te_class, "§6.5.1's ToggleEvent class");
    g_ctor_stepid = idl_method_id_dict(ctx, TE_CTOR_ARGS, 2, TE_INIT,
                                       (int)(sizeof(TE_INIT) / sizeof(TE_INIT[0])), js_te_ctor, 0);
    /* `Element?`: the class of every node, narrowed to elements of any namespace. This is reached from
       element_init after node_init made that class. */
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);
    /* eventInitDict is optional. */
    idl_optional_from(1);
    g_ready = 1;
    realm_declare_intrinsic(toggle_event_install_realm);
}

static void toggle_event_install_realm(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for ToggleEvent before toggle_event_init declared it");
    prev = JS_GetClassProto(ctx, g_te_class);
    DCHECK(JS_IsNull(prev), "toggle_event_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "ToggleEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "ToggleEvent");
    JS_SetPropertyFunctionList(ctx, proto, js_te_proto, (int)(sizeof(js_te_proto) / sizeof(js_te_proto[0])));
    JS_SetClassProto(ctx, g_te_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "ToggleEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the ToggleEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "ToggleEvent", ctor);
    JS_FreeValue(ctx, global);
}

void toggle_event_free(JSRuntime *rt)
{
    if (!g_ready) return;
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_ctor_stepid = -1;
    /* The class id is put back by element_free's undo, which this lets reach the file. */
    agent_state_reached("element");
}
