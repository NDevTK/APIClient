/* HTML §9.1 The MessageEvent interface:

     [Exposed=(Window,Worker,AudioWorklet)]
     interface MessageEvent : Event {
       constructor(DOMString type, optional MessageEventInit eventInitDict = {});
       readonly attribute any data;
       readonly attribute USVString origin;
       readonly attribute DOMString lastEventId;
       readonly attribute MessageEventSource? source;       // WindowProxy, MessagePort or ServiceWorker
       readonly attribute FrozenArray<MessagePort> ports;
       undefined initMessageEvent(DOMString type, optional boolean bubbles = false,
         optional boolean cancelable = false, optional any data = null, optional USVString origin = "",
         optional DOMString lastEventId = "", optional MessageEventSource? source = null,
         optional sequence<MessagePort> ports = []);
     }; */

/* The attributes are a slot record under a private Symbol, which is the brand and which the heap delta holds.

   Named residual. Not covered: `userActivation`, which Chrome 159 has on the event and in the dictionary, null
   unless the sender asked for it. Next diff builds: that slot, and postMessage's includeUserActivation. Absence
   shows as: `e.userActivation` answering undefined. */

/* Named residual. Not covered: `source` and `ports` converted by their types. Both are declared `any` and
   converted in the bodies, so `ports` is read by its length and not by its iterator: a Set of ports gives none,
   an array-like object gives its ports where Chrome 159 throws, null is taken, and a getter or a Proxy of the
   page runs inside a C loop whose bound the page chooses. Next diff builds: IDL_SEQUENCE_INTERFACE for `ports`
   and IDL_INTERFACE_NULLABLE with a predicate for `source`, in the dictionary and in initMessageEvent. Absence
   shows as: `new MessageEvent("m", {ports: new Set([port])}).ports.length` answering 0. */
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/events/event.h"
#include "core/events/message_event.h"
#include "core/events/message_port.h"
#include "core/frame/window_proxy.h"
#include "solver/concolic.h"

static JSValue g_key = JS_UNDEFINED;   /* the private Symbol of the slot record */
/* Carries each realm's prototype; no object has this class. */
static JSClassID g_me_class;
static int     g_ready;
static int g_init_me_id = -1;
static int     g_ctor_stepid = -1;

/* The slot record, read as an own slot: a lookup would walk the prototype chain. Owned; undefined for anything
   else. */
static JSValue me_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a MessageEvent's slots were asked for before message_event_init ran");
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

bool message_event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = me_slots(ctx, v);
    bool ok = JS_IsObject(slots);
    JS_FreeValue(ctx, slots);
    return ok;
}

/* ---- the two members converted here ---------------------------------------------------------------------- */

/* MessageEventSource?. Returns 1, or 0 with a TypeError live. No ServiceWorker object exists here to match the
   union's third arm. */
static int message_source_ok(JSContext *ctx, JSValueConst v)
{
    if (JS_IsNull(v) || JS_IsUndefined(v))
        return 1;
    if (message_port_is(v) || window_proxy_is_window(ctx, v))
        return 1;
    JS_ThrowTypeError(ctx, "a MessageEvent's `source` must be a WindowProxy, a MessagePort or a ServiceWorker");
    return 0;
}

/* The FrozenArray of `ports` (Web IDL §3.2.27), from the Array of message_event_ports_of or from what the page
   passed. Owned, or JS_EXCEPTION. */
static JSValue ports_from_sequence(JSContext *ctx, JSValueConst v)
{
    JSValue arr;
    int64_t n = 0;
    uint32_t i;

    if (JS_IsUndefined(v) || JS_IsNull(v)) {
        n = 0;
    } else {
        JSValue len;
        if (!JS_IsObject(v))
            return JS_ThrowTypeError(ctx, "a MessageEvent's `ports` must be a sequence");
        len = JS_GetPropertyStr(ctx, v, "length");
        if (JS_IsException(len))
            return len;
        if (JS_ToInt64(ctx, &n, len) < 0) { JS_FreeValue(ctx, len); return JS_EXCEPTION; }
        JS_FreeValue(ctx, len);
    }
    arr = JS_NewArray(ctx);
    if (JS_IsException(arr))
        return arr;
    /* Each element is a MessagePort, or the conversion throws. */
    for (i = 0; i < (uint32_t)n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, v, i);
        if (JS_IsException(e)) { JS_FreeValue(ctx, arr); return JS_EXCEPTION; }
        if (!message_port_is(e)) {
            JS_FreeValue(ctx, e);
            JS_FreeValue(ctx, arr);
            return JS_ThrowTypeError(ctx, "a MessageEvent's `ports` must contain MessagePorts");
        }
        JS_DefinePropertyValueUint32(ctx, arr, i, e, JS_PROP_C_W_E);
    }
    if (idl_freeze_array(ctx, arr) < 0) { JS_FreeValue(ctx, arr); return JS_EXCEPTION; }
    return arr;
}

/* See message_event.h. The array is the engine's own, so nothing of the page's runs here. It can also hold the
   unknown values a message carried, which the reader numbers after the transferred ones
   (core/structured_clone.c), so the class test leaves out more than an ArrayBuffer. */
JSValue message_event_ports_of(JSContext *ctx, JSValueConst transferred)
{
    JSValue out = JS_NewArray(ctx), len;
    uint32_t n = 0, i, k = 0;

    if (JS_IsException(out)) return out;
    if (JS_IsUndefined(transferred) || JS_IsNull(transferred))
        return out;
    len = JS_GetPropertyStr(ctx, transferred, "length");
    DCHECK(!JS_IsException(len), "reading the length of the engine's own [[TransferredValues]] threw");
    if (JS_ToUint32(ctx, &n, len) < 0) { JS_FreeValue(ctx, len); JS_FreeValue(ctx, out); return JS_EXCEPTION; }
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, transferred, i);
        DCHECK(!JS_IsException(e), "reading an element of the engine's own [[TransferredValues]] threw");
        if (message_port_is(e)) JS_DefinePropertyValueUint32(ctx, out, k++, e, JS_PROP_C_W_E);
        else JS_FreeValue(ctx, e);
    }
    return out;
}

/* ---- the slots -------------------------------------------------------------------------------------------- */

/* Writes the slots of an event whose Event half is built. `ports` is the frozen array and is consumed; the rest
   is borrowed. Returns 0, or -1 with the throw live. */
static int me_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst data, JSValueConst origin,
                         JSValueConst last_id, JSValueConst source, JSValue ports)
{
    JSValue slots = idl_slots_new(ctx);
    JSAtom k = JS_ValueToAtom(ctx, g_key);

    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        JS_FreeValue(ctx, ports);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    /* `ports` first, so the record has taken it whichever write fails. */
    if (idl_slots_put(ctx, slots, "ports", ports) < 0 ||
        idl_slots_put(ctx, slots, "data", JS_DupValue(ctx, data)) < 0 ||
        idl_slots_put(ctx, slots, "origin", JS_DupValue(ctx, origin)) < 0 ||
        idl_slots_put(ctx, slots, "lastEventId", JS_DupValue(ctx, last_id)) < 0 ||
        idl_slots_put(ctx, slots, "source", JS_IsUndefined(source) ? JS_NULL : JS_DupValue(ctx, source)) < 0) {
        JS_FreeValue(ctx, slots);
        JS_FreeAtom(ctx, k);
        return -1;
    }
    if (idl_slots_attach(ctx, ev, k, slots) < 0) {
        JS_FreeAtom(ctx, k);
        return -1;
    }
    JS_FreeAtom(ctx, k);
    return 0;
}

JSValue message_event_new(JSContext *ctx, const char *type, JSValueConst data, JSValueConst origin,
                          JSValueConst last_event_id, JSValueConst source, JSValueConst ports_in)
{
    JSValue t, ev, ports;

    DCHECK(g_ready, "a MessageEvent was minted before message_event_init ran");
    /* A cross-origin sender's origin is unknown, since the attacker chooses who posts (HTML §9.3.2.2). */
    DCHECK(JS_IsString(origin) || concolic_is(origin),
           "a MessageEvent was minted with an `origin` that is neither a serialization nor unknown external "
           "input — §9.1 declares it a USVString, and a page distinguishes an absent origin from every value "
           "it could have had");
    /* An event stream's `id` field is the server's bytes, so this can be unknown too (HTML §9.2.6). */
    DCHECK(JS_IsString(last_event_id) || concolic_is(last_event_id),
           "a MessageEvent was minted with a `lastEventId` that is neither a string nor unknown external "
           "input — §9.1 declares it a DOMString whose initial value is the empty string, and a caller with "
           "no last event ID states that empty string rather than leaving the slot unwritten");
    t = JS_NewString(ctx, type);
    if (JS_IsException(t)) return t;
    /* A message event neither bubbles nor is cancelable, and the user agent's is trusted. */
    ev = event_new_derived(ctx, message_event_proto(ctx), t, false, false, false, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    if (JS_IsException(ev)) return ev;
    ports = ports_from_sequence(ctx, ports_in);
    if (JS_IsException(ports)) { JS_FreeValue(ctx, ev); return JS_EXCEPTION; }
    if (me_init_slots(ctx, ev, data, origin, last_event_id, source, ports) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

/* ---- the attributes ---------------------------------------------------------------------------------------- */

enum { ME_DATA = 0, ME_ORIGIN, ME_LAST_ID, ME_SOURCE, ME_PORTS, ME_N };
static const char *const ME_NAMES[ME_N] = { "data", "origin", "lastEventId", "source", "ports" };

static JSValue js_me_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = me_slots(ctx, this_val), v;

    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "not a MessageEvent");
    }
    DCHECK(magic >= 0 && magic < ME_N, "a MessageEvent attribute was declared with a magic this component "
                                       "does not answer");
    v = JS_GetPropertyStr(ctx, slots, ME_NAMES[magic]);
    JS_FreeValue(ctx, slots);
    if (magic == ME_SOURCE) {   /* script gets a Window as its WindowProxy */
        JSValue sv = JS_DupValue(ctx, window_proxy_script_value(ctx, v));
        JS_FreeValue(ctx, v);
        return sv;
    }
    return v;
}

/* Named residual. Not covered: `undefined` passed for data, origin or lastEventId, which stays in the slot where
   the IDL's default belongs. Next diff builds: idl_arg_default for those three (Web IDL §3.6 step 15.4.1).
   Absence shows as: `e.origin` answering undefined after `e.initMessageEvent("m", false, false, 1, undefined)`. */
static JSValue js_me_init(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue slots, ports;

    (void)magic;
    if (!message_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "not a MessageEvent");
    if (argc > 6 && !message_source_ok(ctx, argv[6]))
        return JS_EXCEPTION;
    ports = ports_from_sequence(ctx, argc > 7 ? argv[7] : JS_UNDEFINED);
    if (JS_IsException(ports))
        return JS_EXCEPTION;
    if (!event_reinit(ctx, this_val, argc > 0 ? argv[0] : JS_UNDEFINED,
                      argc > 1 && JS_ToBool(ctx, argv[1]), argc > 2 && JS_ToBool(ctx, argv[2]))) {
        JS_FreeValue(ctx, ports);
        return JS_UNDEFINED;   /* an event being dispatched is left alone */
    }
    slots = me_slots(ctx, this_val);
    if (idl_slots_put(ctx, slots, "ports", ports) < 0 ||
        idl_slots_put(ctx, slots, "data", argc > 3 ? JS_DupValue(ctx, argv[3]) : JS_NULL) < 0 ||
        idl_slots_put(ctx, slots, "origin", argc > 4 ? JS_DupValue(ctx, argv[4]) : JS_NewString(ctx, "")) < 0 ||
        idl_slots_put(ctx, slots, "lastEventId", argc > 5 ? JS_DupValue(ctx, argv[5]) : JS_NewString(ctx, "")) < 0 ||
        idl_slots_put(ctx, slots, "source",
                      argc > 6 && !JS_IsUndefined(argv[6]) ? JS_DupValue(ctx, argv[6]) : JS_NULL) < 0) {
        JS_FreeValue(ctx, slots);
        return JS_EXCEPTION;
    }
    JS_FreeValue(ctx, slots);
    return JS_UNDEFINED;
}

/* ---- the constructor -------------------------------------------------------------------------------------- */

/* In Web IDL §3.2.17's read order: EventInit's members, then this dictionary's own, sorted, at level 1. */
static const IdlArgType ME_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember ME_INIT[] = {
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },
    { "data", IDL_ANY, false, NULL, 1 }, { "lastEventId", IDL_DOMSTRING, false, NULL, 1 },
    { "origin", IDL_USVSTRING, false, NULL, 1 },
    { "ports", IDL_ANY, false, NULL, 1 }, { "source", IDL_ANY, false, NULL, 1 },
};

static JSValue js_me_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue ev, ports, data, origin, last_id, source;

    (void)magic;
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "MessageEvent constructor requires a type");

    /* Without a dictionary every member is absent. With one, the declaration has converted it, so these reads
       run no page code. */
    if (JS_IsObject(init)) {
        data    = JS_GetPropertyStr(ctx, init, "data");
        origin  = JS_GetPropertyStr(ctx, init, "origin");
        last_id = JS_GetPropertyStr(ctx, init, "lastEventId");
        source  = JS_GetPropertyStr(ctx, init, "source");
        ports   = JS_GetPropertyStr(ctx, init, "ports");
    } else {
        data = origin = last_id = source = ports = JS_UNDEFINED;
    }
    if (!message_source_ok(ctx, source)) {
        ev = JS_EXCEPTION;
    } else {
        JSValue frozen = ports_from_sequence(ctx, ports);
        if (JS_IsException(frozen)) {
            ev = JS_EXCEPTION;
        } else {
            /* An event the page constructs is untrusted. */
            ev = event_new_derived(ctx, message_event_proto(ctx), argv[0],
                                   idl_dict_bool(ctx, init, "bubbles"),
                                   idl_dict_bool(ctx, init, "cancelable"),
                                   idl_dict_bool(ctx, init, "composed"), /*trusted*/ false);
            if (JS_IsException(ev)) {
                JS_FreeValue(ctx, frozen);
            } else {
                JSValue d = JS_IsUndefined(data) ? JS_NULL : data;          /* the IDL's `= null` */
                JSValue o = JS_IsUndefined(origin) ? JS_NewString(ctx, "") : JS_DupValue(ctx, origin);
                JSValue l = JS_IsUndefined(last_id) ? JS_NewString(ctx, "") : JS_DupValue(ctx, last_id);
                if (me_init_slots(ctx, ev, d, o, l, source, frozen) < 0) {
                    JS_FreeValue(ctx, ev);
                    ev = JS_EXCEPTION;
                }
                JS_FreeValue(ctx, o);
                JS_FreeValue(ctx, l);
            }
        }
    }
    JS_FreeValue(ctx, data);
    JS_FreeValue(ctx, origin);
    JS_FreeValue(ctx, last_id);
    JS_FreeValue(ctx, source);
    JS_FreeValue(ctx, ports);
    return ev;
}

/* ---- install ---------------------------------------------------------------------------------------------- */

static const JSCFunctionListEntry js_me_proto[] = {
    JS_CGETSET_MAGIC_DEF("data", js_me_get, NULL, ME_DATA),
    JS_CGETSET_MAGIC_DEF("origin", js_me_get, NULL, ME_ORIGIN),
    JS_CGETSET_MAGIC_DEF("lastEventId", js_me_get, NULL, ME_LAST_ID),
    JS_CGETSET_MAGIC_DEF("source", js_me_get, NULL, ME_SOURCE),
    JS_CGETSET_MAGIC_DEF("ports", js_me_get, NULL, ME_PORTS),
};

void message_event_init(JSContext *ctx)
{
    JSClassDef d = { "MessageEvent" };
    static const IdlArgType INIT_ARGS[8] = {
        IDL_DOMSTRING, IDL_BOOLEAN, IDL_BOOLEAN, IDL_ANY,
        IDL_USVSTRING, IDL_DOMSTRING, IDL_ANY, IDL_ANY,
    };

    DCHECK(!g_ready, "message_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "messageEventSlots");
    CHECK(!JS_IsException(g_key), "the MessageEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_me_class);
    JS_NewClass(JS_GetRuntime(ctx), g_me_class, &d);
    g_init_me_id = idl_method_id(ctx, INIT_ARGS, 8, js_me_init, 0);
    idl_optional_from(1);
    g_ctor_stepid = idl_method_id_dict(ctx, ME_CTOR_ARGS, 2, ME_INIT,
                                       (int)(sizeof(ME_INIT) / sizeof(ME_INIT[0])), js_me_ctor, 0);
    idl_optional_from(1);   /* eventInitDict is optional */
    g_ready = 1;
    /* Released by core/platform.c's `event` row, through event_free. */
    agent_state_flag("event", &g_ready,
                     "HTML §9.1 The MessageEvent interface's declaration latch");
    agent_state_class("event", &g_me_class,
                      "HTML §9.1 The MessageEvent interface's class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key,
                      "the private Symbol HTML §9.1 The MessageEvent interface's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "HTML §9.1 The MessageEvent interface's `constructor(DOMString type, optional MessageEventInit "
                   "eventInitDict = {})`");
    agent_state_id("event", &g_init_me_id,
                   "HTML §9.1 The MessageEvent interface's legacy `initMessageEvent(type, bubbles, cancelable, "
                   "data, origin, lastEventId, source, ports)`");
    realm_declare_intrinsic(message_event_install_realm);
}

/* The interface is exposed in workers too, so the prototype and the interface object are a realm's and are
   built with it, not with a Document. */
void message_event_install_realm(JSContext *ctx)
{
    JSValue proto, prev, base, global, ctor;

    DCHECK(g_ready, "a realm asked for MessageEvent.prototype before message_event_init declared it");
    DCHECK(g_ctor_stepid >= 0,
           "a realm asked for the MessageEvent interface object before message_event_init declared its "
           "constructor");
    prev = JS_GetClassProto(ctx, g_me_class);
    DCHECK(JS_IsNull(prev), "message_event_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "MessageEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "MessageEvent");
    JS_SetPropertyFunctionList(ctx, proto, js_me_proto,
                               (int)(sizeof(js_me_proto) / sizeof(js_me_proto[0])));
    idl_install_method(ctx, proto, "initMessageEvent", g_init_me_id);

    ctor = idl_step_constructor(ctx, "MessageEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the MessageEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    /* Asks this realm's exposure set itself (Web IDL §3.3.7). */
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "MessageEvent", ctor);
    JS_FreeValue(ctx, global);

    JS_SetClassProto(ctx, g_me_class, proto);   /* consumed */
}

JSValue message_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_me_class);
    DCHECK(!JS_IsNull(proto),
           "MessageEvent.prototype was asked for in a realm that never ran message_event_install_realm");
    return proto;   /* owned */
}

void message_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "HTML §9.1 The MessageEvent interface was released in an agent that never declared it — "
                    "event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_me_class = 0;
    g_ctor_stepid = g_init_me_id = -1;
}
