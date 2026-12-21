/* HTML §10.2.1.1 "The WorkerGlobalScope common interface" and §10.2.1.2 "Dedicated workers and the
   DedicatedWorkerGlobalScope interface": the global object of a dedicated worker realm and its two interface
   prototype objects.

   Web IDL places a member by the interface that declares it. WorkerGlobalScope is not [Global], so its members
   and those of the mixins it includes go on WorkerGlobalScope.prototype (§3.7.3 "Interface prototype object").
   DedicatedWorkerGlobalScope is [Global], so its own members go on the global object (§3.8 "Platform objects
   implementing interfaces") and its prototype holds only `constructor` and the class string. Chrome 148 places
   every member the same way, and has no `onoffline` or `ononline` here, which this file installs.

   A dedicated worker is a second agent in its owner's agent cluster (HTML §8.1.2.2 "Integration with the
   JavaScript agent cluster formalism"), so it runs in the owner's instance and the two exchange only serialized
   data, through the ports core/workers/worker.c entangles. A shared or service worker agent gets a new cluster,
   and so a second instance. */
#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/events/event_target.h"
#include "core/events/message_port.h"
#include "core/workers/worker_global_scope.h"

/* The class of a worker realm's global object. It is the brand Web IDL §3.8's implements test reads, and its
   per-context class-proto slot holds the realm's DedicatedWorkerGlobalScope.prototype.
   WorkerGlobalScope.prototype is that object's [[Prototype]], so it needs no class of its own. */
static JSClassID g_dwgs_class;

bool dedicated_worker_global_scope_implements(JSValueConst v)
{
    /* No interface inherits from DedicatedWorkerGlobalScope, so its class id is the whole set. */
    return JS_IsObject(v) && g_dwgs_class != 0 && JS_GetClassID(v) == g_dwgs_class;
}

bool worker_global_scope_implements(JSValueConst v)
{
    /* DedicatedWorkerGlobalScope is the only interface built that inherits from WorkerGlobalScope. */
    return dedicated_worker_global_scope_implements(v);
}

/* This realm's WorkerGlobalScope.prototype, or JS_UNDEFINED in a realm that has none. Owned by the caller.
   core/idl_args.c calls it, through idl_set_global_ancestor_terms, to place a member the realm's [Global] interface
   does not declare; a component that owns such a member asks idl_global_member_target and never this function. */
JSValue worker_global_scope_proto(JSContext *ctx)
{
    JSValue dwgs_p, wgs_p;

    DCHECK(g_dwgs_class != 0,
           "WorkerGlobalScope.prototype was asked for before worker_global_scope_init declared the class — "
           "core/platform.c runs every row's DECLARE column before any realm is built, so a realm asking this "
           "of an undeclared class is an agent that never ran that column");
    dwgs_p = JS_GetClassProto(ctx, g_dwgs_class);
    if (!JS_IsObject(dwgs_p)) {
        DCHECK(!idl_exposed_in_realm(ctx, "DedicatedWorkerGlobalScope"),
               "a realm whose Web IDL §3.3.8 [Global] names are a worker's was asked for "
               "WorkerGlobalScope.prototype and this component has not built it yet — core/realm.h runs the "
               "per-realm intrinsics in core/platform.c's DECLARATION order, so the `worker_global_scope` row "
               "has drifted BACK past the row that is asking. Move it ahead of that row, keeping it after "
               "`event_target`, whose derived-prototype entry this component calls");
        JS_FreeValue(ctx, dwgs_p);
        return JS_UNDEFINED;
    }
    /* Web IDL §3.7.3 makes this prototype the child's [[Prototype]]; the install below builds the chain. */
    wgs_p = JS_GetPrototype(ctx, dwgs_p);
    JS_FreeValue(ctx, dwgs_p);
    CHECK(!JS_IsException(wgs_p), "reading WorkerGlobalScope.prototype off its child's [[Prototype]] threw");
    DCHECK(JS_IsObject(wgs_p),
           "DedicatedWorkerGlobalScope.prototype's [[Prototype]] is not an object — Web IDL §3.7.3 chains it "
           "to WorkerGlobalScope.prototype at construction and §3.7.3's immutable-prototype exotic behaviour "
           "is the named residual at the foot of this file, so a page has replaced a link this engine has not "
           "yet made unreplaceable");
    return wgs_p;
}

/* worker_global_scope_implements in the shape core/events/event_target.h registers predicates in. The events
   layer may not include this directory, so the brand reaches it as data. */
static bool wgs_event_implements(JSContext *ctx, JSValueConst target)
{
    (void)ctx;
    return worker_global_scope_implements(target);
}

/* HTML §10.2.1.1: "The self attribute must return the WorkerGlobalScope object itself." A plain readonly attribute
   of WorkerGlobalScope, unlike Window's `self`, which is [Replaceable] and an own property of the global. */
static JSValue js_wgs_self(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue js;

    (void)magic;
    /* Web IDL §3.7.6 "Attributes", create an attribute getter step 1.1.2.1: an absent receiver is the realm's
       global object, which is how a bare `self` reaches this getter. */
    if (JS_IsNull(this_val) || JS_IsUndefined(this_val))
        js = JS_GetGlobalObject(ctx);
    else
        js = JS_DupValue(ctx, this_val);
    /* Step 1.1.2.2's security check does nothing here: HTML §7.2.1 returns at once for an object that is
       neither a Window nor a Location. The receiver is the page's, so Web IDL §3.7.6 step 1.1.2.3 refuses a
       wrong one with a TypeError. */
    if (!worker_global_scope_implements(js)) {
        JS_FreeValue(ctx, js);
        return JS_ThrowTypeError(ctx, "'self' called on an object that does not implement interface "
                                      "WorkerGlobalScope");
    }
    return js;
}

/* Asserts that `member` is an own property of exactly the one object Web IDL puts it on. A wrong install target
   is otherwise silent, because a read finds the member through the prototype chain either way. No page code has
   run in this realm, and JS_GetOwnPropertyNoUserCode runs none. */
#if APICLIENT_DEV
typedef enum { WGS_ON_GLOBAL, WGS_ON_DWGS_PROTO, WGS_ON_WGS_PROTO } WgsPlacement;

static void wgs_assert_placed(JSContext *ctx, const char *member, WgsPlacement where,
                              JSValueConst g, JSValueConst dwgs_p, JSValueConst wgs_p)
{
    static const char *const WHAT[3] = {
        "the realm's global object, which is Web IDL §3.8's arm for a member DedicatedWorkerGlobalScope "
        "declares, because that interface IS [Global]",
        "DedicatedWorkerGlobalScope.prototype, which §3.7.3 leaves carrying nothing but `constructor`",
        "WorkerGlobalScope.prototype, which is §3.7.3's arm for a member WorkerGlobalScope declares, because "
        "that interface is NOT [Global]"
    };
    JSValueConst obj[3];
    JSAtom a = JS_NewAtom(ctx, member);
    int own[3], i;

    obj[0] = g; obj[1] = dwgs_p; obj[2] = wgs_p;
    DCHECK(a != JS_ATOM_NULL, "a §3.7.3 placement witness could not be interned");
    for (i = 0; i < 3; i++) {
        own[i] = JS_GetOwnPropertyNoUserCode(ctx, NULL, obj[i], a);
        DCHECK(own[i] >= 0,
               "a §3.7.3 placement probe threw — [[GetOwnProperty]] over the three objects this file just "
               "built runs none of the page's code, and no page code has run in this realm at all");
    }
    JS_FreeAtom(ctx, a);
    DCHECKF(own[(int)where] == 1,
            "`%s` is not an own property of %s — that is where Web IDL puts it, so either the install below "
            "was handed the wrong target or it did not run",
            member, WHAT[(int)where]);
    for (i = 0; i < 3; i++)
        DCHECKF(i == (int)where || own[i] != 1,
                "`%s` is an own property of %s AND is owed to %s — a member placed on two of the three objects "
                "answers from whichever the prototype chain reaches first, so the wrong one is invisible to "
                "every read a page makes by writing the member's name",
                member, WHAT[i], WHAT[(int)where]);
}
#define WGS_ASSERT_PLACED(c, m, w, g, d, p) wgs_assert_placed((c), (m), (w), (g), (d), (p))

/* Asserts the placement of every event handler attribute whose row in core/events/event_target.c carries
   `mask`, the set event_target_install_handlers installs for that mask. */
static void wgs_assert_handlers_placed(JSContext *ctx, int mask, WgsPlacement where,
                                       JSValueConst g, JSValueConst dwgs_p, JSValueConst wgs_p)
{
    int n = event_target_handler_attribute_count(), i;

    /* event_target_install_handlers has already refused a mask that no row carries, so this walk is never empty. */
    for (i = 0; i < n; i++) {
        if (!(event_target_handler_attribute_mask(i) & mask))
            continue;
        wgs_assert_placed(ctx, event_target_handler_attribute_at(i), where, g, dwgs_p, wgs_p);
    }
}
#define WGS_ASSERT_HANDLERS_PLACED(c, m, w, g, d, p) wgs_assert_handlers_placed((c), (m), (w), (g), (d), (p))
#else
#define WGS_ASSERT_PLACED(c, m, w, g, d, p) ((void)0)
#define WGS_ASSERT_HANDLERS_PLACED(c, m, w, g, d, p) ((void)0)
#endif

/* The inside port of this realm's global (HTML §10.2.1.2), which run a worker sets once, and postMessage's pool
   entry. */
static JSClassID g_inside_port_slot = JS_INVALID_CLASS_ID;
static int g_id_post = -1;

/* HTML §10.2.1.2's postMessage(message, transfer) and postMessage(message, options): the message port post
   message steps on the inside port. An absent receiver is the realm's global (Web IDL §3.7.7 "Operations"). */
static JSValue js_dwgs_post(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue port, r;

    (void)magic;
    if (!JS_IsUndefined(this_val) && !JS_IsNull(this_val) && !worker_global_scope_implements(this_val))
        return JS_ThrowTypeError(ctx, "Illegal invocation");
    port = realm_value_get(ctx, g_inside_port_slot);
    r = message_port_post_message(ctx, port, argc, argv);
    JS_FreeValue(ctx, port);
    return r;
}

void worker_global_scope_set_inside_port(JSContext *ctx, JSValueConst port)
{
    DCHECK(message_port_is(port), "a worker global scope's inside port is not a MessagePort");
    realm_value_set(ctx, g_inside_port_slot, JS_DupValue(ctx, port));
}

static void worker_global_scope_install_realm(JSContext *ctx)
{
    JSValue wgs_p, dwgs_p, g, prev;

    /* Every realm runs this intrinsic; only one the interface is exposed in has anything to build (Web IDL
       §3.8, define the global property references step 1). */
    if (!idl_exposed_in_realm(ctx, "DedicatedWorkerGlobalScope")) return;

    DCHECK(g_dwgs_class != 0,
           "a realm asked for DedicatedWorkerGlobalScope.prototype before worker_global_scope_init declared "
           "the class");
    prev = JS_GetClassProto(ctx, g_dwgs_class);
    DCHECK(JS_IsNull(prev),
           "worker_global_scope_install_realm ran twice in one realm — Web IDL §3.7 gives a realm ONE "
           "DedicatedWorkerGlobalScope.prototype, and a second would leave the global object chained to an "
           "object the realm has thrown away");
    JS_FreeValue(ctx, prev);

    /* Built parent first, so each prototype is made with its [[Prototype]] already in place and
       idl_interface_tag can check the chain: global, DedicatedWorkerGlobalScope.prototype,
       WorkerGlobalScope.prototype, EventTarget.prototype. */
    wgs_p = event_target_derived_proto(ctx);
    idl_interface_tag(ctx, wgs_p, "WorkerGlobalScope");
    idl_install_accessor(ctx, wgs_p, "self", js_wgs_self, 0, -1);
    /* HTML §10.2.1.1's own six event handler IDL attributes. `onerror` here is what HTML §8.1.8.1 "Event
       handlers"' special error event handling reads for an ErrorEvent whose currentTarget is a worker global. */
    event_target_install_handlers(ctx, wgs_p, EH_WORKER_GLOBAL_SCOPE);

    dwgs_p = JS_NewObjectProto(ctx, wgs_p);
    CHECK(!JS_IsException(dwgs_p), "DedicatedWorkerGlobalScope.prototype could not be allocated");
    idl_interface_tag(ctx, dwgs_p, "DedicatedWorkerGlobalScope");
    /* No member goes on this one: DedicatedWorkerGlobalScope is [Global]. */

    g = JS_GetGlobalObject(ctx);
    /* The context creates the global object before any host class exists, so its class is set here. */
    CHECK(JS_SetGlobalClass(ctx, g_dwgs_class) == 0,
          "the global object would not take the DedicatedWorkerGlobalScope class — Web IDL §3.8's "
          "[[PrimaryInterface]] is what every brand check in this realm reads, so a global without it "
          "implements nothing and §10.2.1.1's members would throw at their own realm's global object");
    JS_SetPrototype(ctx, g, dwgs_p);
    /* ECMAScript's own @@toStringTag, "global", would shadow the interface's class string on the prototype. */
    JS_DeleteProperty(ctx, g, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG), 0);

    WGS_ASSERT_PLACED(ctx, "self", WGS_ON_WGS_PROTO, g, dwgs_p, wgs_p);
    WGS_ASSERT_HANDLERS_PLACED(ctx, EH_WORKER_GLOBAL_SCOPE, WGS_ON_WGS_PROTO, g, dwgs_p, wgs_p);

    /* DedicatedWorkerGlobalScope's own members, on the global, ahead of the interface objects as §3.8 orders them.
       EH_PORT names HTML §9.4.3 "The MessageEventTarget mixin"'s two handlers, `onmessage` and `onmessageerror`;
       BroadcastChannel declares the same two without the mixin, so the bit is not named after it. */
    event_target_install_handlers(ctx, g, EH_PORT);
    WGS_ASSERT_HANDLERS_PLACED(ctx, EH_PORT, WGS_ON_GLOBAL, g, dwgs_p, wgs_p);
    idl_install_method(ctx, g, "postMessage", g_id_post);

    /* Web IDL §3.8, define the global property references step 3.1. Neither interface declares a constructor,
       so both interface objects throw when constructed. */
    idl_define_global_property_reference(ctx, g, "WorkerGlobalScope",
                                         idl_interface_object(ctx, "WorkerGlobalScope", wgs_p));
    idl_define_global_property_reference(ctx, g, "DedicatedWorkerGlobalScope",
                                         idl_interface_object(ctx, "DedicatedWorkerGlobalScope", dwgs_p));
    JS_FreeValue(ctx, g);
    JS_SetClassProto(ctx, g_dwgs_class, dwgs_p);   /* the realm owns it from here */
    JS_FreeValue(ctx, wgs_p);
}

void worker_global_scope_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    /* No finalizer or gc_mark: JS_SetGlobalClass refuses a class that owns opaque data. */
    JSClassDef d = { "DedicatedWorkerGlobalScope", NULL, NULL, NULL, NULL };

    JS_NewClassID(rt, &g_dwgs_class);
    CHECK(JS_NewClass(rt, g_dwgs_class, &d) == 0,
          "the DedicatedWorkerGlobalScope class could not be registered");
    agent_state_class("worker_global_scope", &g_dwgs_class,
                      "HTML §10.2.1.2's DedicatedWorkerGlobalScope — the class the worker realm's global "
                      "object carries and the per-realm slot its prototype lives in");
    /* The event handler processing algorithm (HTML §8.1.8.1) asks whether currentTarget implements
       WindowOrWorkerGlobalScope; this registers the worker half. Per agent, because the class id is. */
    event_target_set_worker_global_scope_terms(wgs_event_implements);
    /* Where core/idl_args.c puts a member the realm's own [Global] interface does not declare. Per agent: the
       function reads the realm it is given. */
    idl_set_global_ancestor_terms(worker_global_scope_proto, worker_global_scope_implements,
                                  "WorkerGlobalScope");
    {
        /* The two overloads, as MessagePort declares them (HTML §9.4.4): the message, then a sequence or a
           dictionary. */
        static const IdlArgType POST_ARGS[2] = { IDL_ANY, IDL_SEQUENCE_OBJECT_OR_DICT };
        static const IdlDictMember POST_OPTS[] = { { "transfer", IDL_SEQUENCE_OBJECT, false, NULL, 0 } };

        g_id_post = idl_method_id_dict(ctx, POST_ARGS, 2, POST_OPTS, 1, js_dwgs_post, 0);
        idl_optional_from(1);
    }
    g_inside_port_slot = realm_value_declare(ctx, "HTML §10.2.1.2's inside port of a DedicatedWorkerGlobalScope");
    agent_state_id("worker_global_scope", &g_id_post, "§10.2.1.2's postMessage pool entry");
    agent_state_realm_slot("worker_global_scope", &g_inside_port_slot, "§10.2.1.2's inside port");
    realm_declare_intrinsic(worker_global_scope_install_realm);
}

void worker_global_scope_free(JSRuntime *rt)
{
    (void)rt;
    /* Before event_target's release, which asserts these terms were given back. core/platform.c declares this
       component after `event_target` and releases in reverse. */
    event_target_set_worker_global_scope_terms(NULL);
    idl_set_global_ancestor_terms(NULL, NULL, NULL);
    agent_state_undo("worker_global_scope");
}

/* Named residual: WorkerGlobalScope's `location`. Not covered: the attribute and its WorkerLocation. Next diff
   builds: HTML §10.3.3 "The WorkerLocation interface" over the worker global scope's url, which run a worker
   must first set. Absence shows as: `"location" in self` is false in a worker. */

/* Named residual: WorkerGlobalScope's `navigator`. Not covered: the attribute and its WorkerNavigator. Next
   diff builds: HTML §10.3.2 "The WorkerNavigator interface". Absence shows as: `navigator.userAgent` throws in
   a worker. */

/* Named residual: WorkerGlobalScope's `importScripts`. Not covered: the operation. Next diff builds: HTML
   §10.3.1 "Importing scripts and libraries" as a step machine, since it fetches and runs a script per URL.
   Absence shows as: `typeof importScripts` is "undefined" in a classic worker. */

/* Named residual: DedicatedWorkerGlobalScope's `name`. Not covered: the attribute, which is [Replaceable] on
   the global. Next diff builds: idl_attribute_this's brand for a realm whose [Global] interface is not Window,
   stated by that interface, since core/idl_args.c may not include this directory; then run a worker (HTML
   §10.2.4 "Processing model") stores options["name"], which core/workers/worker.c converts and drops. Absence
   shows as: `self.name` is undefined in a worker given a name, and a plain C attribute installed on this global
   aborts in idl_attribute_this. */

/* Named residual: DedicatedWorkerGlobalScope's `close`. Not covered: the operation. Next diff builds: close a
   worker, which discards the worker event loop's queued tasks and sets the closing flag of HTML §10.2.2 "The
   event loop" on the agent's event loop record. Absence shows as: `typeof self.close` is "undefined". */

/* Named residual: DedicatedWorkerGlobalScope's `onrtctransform`, from WebRTC Encoded Transform §6.4 "Events".
   Not covered: the attribute. Next diff builds: RTCRtpScriptTransform and RTCRtpScriptTransformer first, because
   the former's constructor is the only producer of the event and a page that detects the handler would otherwise
   wait for an event nothing fires. Absence shows as: `"onrtctransform" in self` is false in a worker. */

/* Named residual: the mixin members (HTML §8.2 "The WindowOrWorkerGlobalScope mixin" and §8.12 "Animation
   frames"). Not covered: the timers, `queueMicrotask`, `reportError`, `origin`, `isSecureContext`,
   `crossOriginIsolated`, `requestAnimationFrame` and `cancelAnimationFrame`, whose components install them per
   Document, which a worker realm never has. Next diff builds: in each of those components, a realm intrinsic
   (realm_declare_intrinsic) that installs on idl_global_member_target's object in place of the per-Document
   install, as core/structured_clone.c does. `origin` also needs the worker's settings object, and
   `isSecureContext` a getter that does not resolve a navigable. Absence shows as: `typeof setTimeout` is
   "undefined" in a worker. */

/* Named residual: immutable prototypes (Web IDL §3.7.3). Not covered: the prototype object of a [Global]
   interface, and each one it inherits from, is an immutable prototype exotic object. Next diff builds: an
   immutable-prototype mint, which core/frame/window.c needs too. Absence shows as:
   `Object.setPrototypeOf(WorkerGlobalScope.prototype, null)` succeeds. */
