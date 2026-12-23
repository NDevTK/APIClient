/* DOM §2.7 "Interface EventTarget" and §2.9 "Dispatching events", with HTML §8.1.8.1 "Event handlers" and the
   synthetic click of HTML §6.5 "Activation behavior of elements".

   A target's event listener list is an own property of the target's object under a private symbol, so a
   registration is a property write that the flow's COW delta captures and a sibling arm never sees.

   A listener body is page code, which loops, awaits and forks. It is therefore requested from the dispatch step
   machine and never called from a C activation. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "core/loader/script_compile.h"
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/solve.h"
#include "solver/concolic.h"   /* the flattening forks over an unknown option */
#include "core/dom/abort.h"
#include "core/events/current_event.h"  /* DOM §2.3's `event`, which inner invoke writes */
#include "core/events/event.h"
#include "core/events/event_handler.h"
#include "core/events/event_path.h"
#include "core/events/mouse_event.h"   /* §2.9 step 6.4 tests this brand, which a PointerEvent has too */
#include "core/events/pointer_event.h" /* click() fires a synthetic pointer event (HTML §8.1.8.3 step 1) */
#include "core/events/report_exception.h"
#include "core/input/wheel_progress.h"
#include "core/frame/window_proxy.h"   /* inner invoke's `this` for a Window target is its WindowProxy */
#include "solver/result.h"   /* Web IDL §3.2.15's refusal of a forked `signal` arm (AEL_SIGNAL) */
#include "solver/reclaim.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* An event type's bytes, which §2.7 and §2.9 compare with a listener's type: the DOMString, or an unknown type's
   shape (concolic_name_cstr), so a listener added under one unknown and an event built over the same unknown
   name one type. NULL for a value that is neither, and NULL with an exception pending on failure. Free with
   JS_FreeCString.

   Named residual. Not covered: an unknown type equal to a concrete listener type, a world neither side forks.
   Next diff builds: the comparison asked over the unknown at the listener walk, one arm per listener type at the
   target. Absence shows as: `new Event(u)` never reaching a "click" listener in the world where u is "click". */
static const char *event_type_cstr(JSContext *ctx, JSValueConst type)
{
    if (!JS_IsString(type) && !concolic_is(type)) return NULL;
    return concolic_name_cstr(ctx, type);
}

static const IdlArgType IDL_1STR[1] = { IDL_DOMSTRING };
static const IdlArgType IDL_2STR[2] = { IDL_DOMSTRING, IDL_DOMSTRING };
#include "core/events/event_target.h"

/* The private symbol the listener map is stored under, so a page can neither enumerate nor collide with it. Ask
   g_ready whether it exists: a static JSValue is zero, which is not JS_UNDEFINED. */
static JSValue g_key;
/* The private symbol of HTML §6.5's click in progress flag. The flag is a property of the element's wrapper
   rather than a bit in the Lexbor node: step 4's dispatch parks while it is set, so it belongs to the flow that
   raised it and must be captured by that flow's delta. A node has one wrapper, so every reference to the
   element reaches one flag. */
static JSValue g_click_flag_key;
static int g_ready;
/* The tree questions of §2.7 and §2.9, registered by core/dom/node.c so that a host with events and no document
   does not link the DOM. With none registered a target has no parent, no shadow tree and no Window. */
static const EventTargetTree *g_tree;
/* DOM §2.9's activation behavior, registered by the element's owner (event_target_set_activation). */
static const EventActivation *g_activation;
/* The test in step 1 of HTML §6.5's click(), registered through event_target_set_click_terms. */
static bool (*g_is_disabled_form_control)(JSContext *ctx, JSValueConst el);
/* Whether an object implements WorkerGlobalScope, the second implementer of HTML §8.2 "The
   WindowOrWorkerGlobalScope mixin", registered through event_target_set_worker_global_scope_terms. Window is
   the first, and is the tree's `is_window`. */
static bool (*g_is_worker_global_scope)(JSContext *ctx, JSValueConst target);
/* The parent of a target that is not a node, registered through event_target_set_object_parent. */
static JSValue (*g_object_parent)(JSContext *ctx, JSValueConst target);
/* HTML §8.1.8.1's event handler map key, and the marker that holds a handler's place in a listener list. */
static JSValue g_handler_key;
static JSValue g_handler_marker;
/* HTML §8.1.8.1's internal raw uncompiled handler, the value a content attribute gives a handler: an
   engine-made record with the source body under this private symbol. A page cannot forge the key, so no page
   value is ever taken for a body and compiled. */
static JSValue g_uncompiled_key;
/* The attacker's text of an uncompiled handler and of the function compiled from it (handler_attacker_text): its
   concolic value, or in a candidate's world the String that holds the payload. */
static JSValue g_attacker_text_key;
/* Called when a handler IDL attribute is set (event_target_set_handler_hook). */
static void (*g_handler_set_hook)(JSContext *ctx, JSValueConst target, const char *name);
/* The questions HTML §8.1.8.1 asks of the DOM and HTML layers (event_target_set_handler_terms). */
static const EventHandlerTerms *g_handler_terms;
/* The dispatch machine a C caller enters. Its function object is made for each fire, in the firing realm: a C
   function runs in the realm that made it, and the dispatch reads its window from that realm. */
static int g_dispatch_pair_stepid = -1;
/* Step machines rather than C functions, because converting `type` runs the page's ToString. */
static int g_add_stepid = -1, g_remove_stepid = -1, g_dispatch_stepid = -1;
static int g_click_stepid = -1, g_simulated_click_stepid = -1, g_handler_act_stepid = -1;
/* The class of a plain EventTarget, whose per-context prototype slot holds the realm's EventTarget.prototype.
   Every interface that inherits EventTarget chains to it. It is per realm because a C function runs in the
   realm that made it, and an unqualified `addEventListener` registers on that realm's global. */
static JSClassID g_et_class;
/* addEventListener and removeEventListener, one step machine defined below. */
static const IdlStepDecl AEL_DECL;
/* HTML §8.1.8.1's event handler getter, defined below. */
static const IdlStepDecl EHG_DECL;
/* Declares both accessors of every event handler attribute to the args pool. */
static void handler_declare_members(JSContext *ctx);
static void event_target_install(JSContext *ctx);

/* Asserts the two hand-written columns of the handler table. */
static void eh_assert_types(void);

/* DOM §2.7's AddEventListenerOptions. `level` is a member's depth in the dictionary's inheritance, from
   EventListenerOptions at 0, because Web IDL §3.2.17 "Dictionary types" reads inherited dictionaries first and
   then each one's members in lexicographical order.

   `passive` has no default, so an absent one stays undefined and flatten more options can tell it from `false`.
   `signal` is not nullable, so `{signal: null}` throws a TypeError. An absent or unknown `signal` crosses
   unconverted, and the AEL_SIGNAL stage decides it.

   event_target_install fills in the class of `signal`: this component is declared before core/dom/abort.c,
   whose prototype chains to this one's, so AbortSignal has no class id yet. The id is the agent's, so every
   realm's install writes the same value. */
static IdlDictMember ADD_OPTS[] = {
    { "capture", IDL_BOOLEAN,            false, NULL, 0 },
    { "once",    IDL_BOOLEAN,            false, NULL, 1 },
    { "passive", IDL_BOOLEAN_NO_DEFAULT, false, NULL, 1 },
    { "signal",  IDL_INTERFACE,          false, NULL, 1 },
};
/* The index of `signal` in ADD_OPTS. */
enum { ADD_OPTS_SIGNAL = 3 };
static const IdlDictMember REMOVE_OPTS[] = { { "capture", IDL_BOOLEAN, false, NULL, 0 } };

static const JSTrampStepDef js_dispatch_def, js_dispatch_pair_def, js_click_def, js_simulated_click_def, js_handler_act_def;

void event_target_init(JSContext *ctx)
{
    JSClassDef d = { "EventTarget" };

    DCHECK(!g_ready, "event_target_init ran twice — one instance is one document");
    eh_assert_types();
    g_key = JS_NewPrivateSymbol(ctx, "eventListeners");
    CHECK(!JS_IsException(g_key), "the event-listener key allocation failed");
    g_click_flag_key = JS_NewPrivateSymbol(ctx, "clickInProgress");
    CHECK(!JS_IsException(g_click_flag_key), "HTML §6.5's click in progress flag key allocation failed");
    g_handler_key = JS_NewPrivateSymbol(ctx, "eventHandlers");
    g_handler_marker = JS_NewObject(ctx);
    g_uncompiled_key = JS_NewPrivateSymbol(ctx, "internalRawUncompiledHandler");
    g_attacker_text_key = JS_NewPrivateSymbol(ctx, "attackerText");
    CHECK(!JS_IsException(g_handler_key) && !JS_IsException(g_handler_marker) &&
          !JS_IsException(g_uncompiled_key) && !JS_IsException(g_attacker_text_key),
          "the event-handler key, marker or uncompiled-handler brand allocation failed");
    g_ready = 1;
    {
        /* Both operations declare the same three arguments, and removeEventListener's dictionary holds only
           `capture`.

           `EventListener? callback` is a callback interface (Web IDL §3.2.16 "Callback interface types"), so
           any object is accepted, `{handleEvent(e){…}}` included, and a primitive throws. The declaration
           converts it, so it is refused before the options bag's getters run. */
        static const IdlArgType ADD_ARGS[3] = { IDL_DOMSTRING, IDL_CALLBACK_INTERFACE_NULLABLE,
                                                IDL_DICT_OR_BOOL_FIRST };
        g_add_stepid    = idl_method_id_step(ctx, ADD_ARGS, 3, ADD_OPTS,
                                             (int)(sizeof(ADD_OPTS) / sizeof(ADD_OPTS[0])),
                                             &AEL_DECL, 0);
        idl_optional_from(2);
        g_remove_stepid = idl_method_id_step(ctx, ADD_ARGS, 3, REMOVE_OPTS,
                                             (int)(sizeof(REMOVE_OPTS) / sizeof(REMOVE_OPTS[0])),
                                             &AEL_DECL, 1);
        idl_optional_from(2);
    }
    handler_declare_members(ctx);
    JS_NewClassID(JS_GetRuntime(ctx), &g_et_class);
    JS_NewClass(JS_GetRuntime(ctx), g_et_class, &d);
    /* Realm intrinsics install in declaration order, so this precedes every component whose prototype chains to
       EventTarget.prototype. */
    realm_declare_intrinsic(event_target_install);
    agent_state_flag("event_target", &g_ready, "the declaration latch");
    agent_state_value("event_target", &g_key, "§2.7's listener-map key");
    agent_state_value("event_target", &g_click_flag_key, "HTML §6.5's click in progress flag key");
    agent_state_value("event_target", &g_handler_key, "HTML §8.1.8.1's handler-map key");
    agent_state_value("event_target", &g_handler_marker, "HTML §8.1.8.1's handler placeholder in a listener list");
    agent_state_value("event_target", &g_uncompiled_key, "HTML §8.1.8.1's internal raw uncompiled handler brand");
    agent_state_value("event_target", &g_attacker_text_key, "the attacker's text of an inline handler");
    agent_state_class("event_target", &g_et_class, "§2.7's interface prototype slot and brand");
    agent_state_id("event_target", &g_add_stepid, "§2.7's addEventListener machine");
    agent_state_id("event_target", &g_remove_stepid, "§2.7's removeEventListener machine");
    /* Registered per agent, so that a realm built inside a flow writes no id. */
    g_dispatch_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_dispatch_def);
    g_dispatch_pair_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_dispatch_pair_def);
    g_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_click_def);
    g_simulated_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_simulated_click_def);
    g_handler_act_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_handler_act_def);
    CHECK(g_dispatch_stepid >= 0 && g_dispatch_pair_stepid >= 0 && g_click_stepid >= 0 &&
              g_simulated_click_stepid >= 0 && g_handler_act_stepid >= 0,
          "§2.9's dispatch machines could not be registered with this runtime");
    agent_state_id("event_target", &g_dispatch_stepid, "§2.7's dispatchEvent machine");
    agent_state_id("event_target", &g_dispatch_pair_stepid, "§2.9's internal dispatch machine");
    agent_state_id("event_target", &g_click_stepid, "§2.9's synthetic-click dispatch machine");
    agent_state_id("event_target", &g_simulated_click_stepid, "§2.9's dispatch machine for a label's click");
    agent_state_id("event_target", &g_handler_act_stepid, "HTML §8.1.8.1's compile of a handler for an act");
    /* Slots other components claim. Each claimant clears its own at its release, which event_target_free asserts. */
    agent_state_ptr("event_target", &g_tree, "§2.9's tree walk, claimed by core/dom/node.c");
    agent_state_ptr("event_target", &g_activation, "§2.9's activation behavior, claimed by core/html/activation_behavior.c");
    agent_state_ptr("event_target", &g_handler_set_hook, "§9.4.2's handler-set hook, claimed by core/events/message_port.c");
    agent_state_ptr("event_target", &g_handler_terms,
                    "HTML §8.1.8.1's defined terms, claimed by core/html/html_element.c");
    agent_state_ptr("event_target", &g_is_disabled_form_control,
                    "HTML §6.5's click() step 1 predicate, claimed by core/html/html_element.c");
    agent_state_ptr("event_target", &g_object_parent,
                    "§2.7's get the parent of an Indexed Database target, claimed by core/indexeddb/idb_transaction.c");
    agent_state_ptr("event_target", &g_is_worker_global_scope,
                    "HTML §8.2's second mixin implementer, claimed by core/workers/worker_global_scope.c");
}

/* This realm's EventTarget.prototype. Owned by the caller. */
JSValue event_target_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_et_class);
    DCHECK(JS_IsObject(proto),
           "EventTarget.prototype was asked for in a realm that never ran event_target_install — a realm whose "
           "intrinsics are half-built answers §2.7 with nothing");
    return proto;
}

/* Web IDL §3.7.3 "Interface prototype object" for an interface that inherits EventTarget: a new object whose
   [[Prototype]] is already this realm's EventTarget.prototype. Owned by the caller. */
JSValue event_target_derived_proto(JSContext *ctx)
{
    JSValue etp = event_target_proto(ctx), proto = JS_NewObjectProto(ctx, etp);

    JS_FreeValue(ctx, etp);
    CHECK(!JS_IsException(proto),
          "the interface prototype object of an interface deriving from EventTarget could not be allocated");
    return proto;
}

/* DOM §2.7's EventTarget constructor. */
static JSValue js_event_target_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv)
{
    JSValue proto = JS_GetPropertyStr(ctx, new_target, "prototype"), obj;
    if (JS_IsException(proto)) return proto;
    /* Web IDL §3.7.1 "Interface object": new.target's prototype, or the one of the constructor's realm, which
       `ctx` is. */
    if (!JS_IsObject(proto)) {
        JS_FreeValue(ctx, proto);
        proto = event_target_proto(ctx);
    }
    obj = JS_NewObjectProtoClass(ctx, proto, g_et_class);
    JS_FreeValue(ctx, proto);
    (void)argc; (void)argv;
    return obj;
}

/* The three operations go on EventTarget.prototype alone, never on a global object. Web IDL §3.7.7 "Operations"
   puts an operation on the instance only when the interface that declares it is [Global]; EventTarget is not,
   though Window is. A page sees them in `window` with no own property there (WPT window-properties.https.html),
   and core/realm.c asserts it through browser/idl_exposure.h's IDL_PROTOTYPE_ONLY. */

void event_target_set_tree(const EventTargetTree *tree)
{
    /* NULL releases the slot, which the claimant does before event_target_free. */
    if (tree == NULL) {
        DCHECK(g_tree != NULL, "§2.9's tree walk was released by a component that never registered one");
        g_tree = NULL;
        return;
    }
    DCHECK(g_tree == NULL,
           "a second component registered §2.9's tree walk — there is ONE tree, and the second registration "
           "silently decides every propagation path the first was answering");
    DCHECK(tree != NULL && tree->get_parent != NULL && tree->default_passive_target != NULL &&
           tree->root != NULL && tree->shadow_root_mode != NULL && tree->is_window != NULL &&
           tree->is_slot != NULL && tree->is_assigned_slottable != NULL &&
           tree->is_shadow_including_inclusive_ancestor != NULL,
           "half a tree was registered with the events layer — §2.9's walk, §2.7's default passive value and the "
           "six shadow facts the walk composes are all tree questions, and one answered without the others is a "
           "component that silently never runs. It is ALL of them or none: a tree that answers the walk but not "
           "the shadow terms would build a path that crosses boundaries without retargeting at them");
    g_tree = tree;
}

bool event_target_is_window(JSContext *ctx, JSValueConst target)
{
    return g_tree != NULL && g_tree->is_window(ctx, target);
}

void event_target_set_worker_global_scope_terms(bool (*implements)(JSContext *ctx, JSValueConst target))
{
    if (implements == NULL) {
        DCHECK(g_is_worker_global_scope != NULL,
               "HTML §8.2 The WindowOrWorkerGlobalScope mixin's WorkerGlobalScope implementer test was "
               "released by a component that never registered one");
        g_is_worker_global_scope = NULL;
        return;
    }
    DCHECK(g_is_worker_global_scope == NULL,
           "a second component registered HTML §8.2's WorkerGlobalScope implementer test — Web IDL §3.8 "
           "Platform objects implementing interfaces makes that one question about one brand, and the second "
           "claim silently decides which globals §8.1.8.1 step 4's special error event handling is true for");
    g_is_worker_global_scope = implements;
}

bool event_target_implements_window_or_worker_global_scope(JSContext *ctx, JSValueConst target)
{
    /* The mixin is included by Window and WorkerGlobalScope alone. A host that registered no worker test has no
       WorkerGlobalScope. */
    return event_target_is_window(ctx, target) ||
           (g_is_worker_global_scope != NULL && g_is_worker_global_scope(ctx, target));
}

void event_target_set_object_parent(JSValue (*parent_of)(JSContext *ctx, JSValueConst target))
{
    DCHECK((parent_of == NULL) != (g_object_parent == NULL),
           "the get the parent of targets that are not nodes was registered twice, or released unregistered");
    g_object_parent = parent_of;
}

void event_target_set_activation(const EventActivation *ops)
{
    DCHECK(ops == NULL || (ops->has && ops->pre && ops->canceled && ops->run),
           "an activation behavior was registered with a member missing — the dispatch asks each of them");
    DCHECK(ops == NULL || g_activation == NULL,
           "a second component registered §2.9's activation behaviour — there is one pair, and the second "
           "claim silently decides what every activation target does");
    DCHECK(ops != NULL || g_activation != NULL,
           "§2.9's activation behaviour was released by a component that never registered one");
    g_activation = ops;
}

void event_target_set_click_terms(bool (*is_disabled_form_control)(JSContext *ctx, JSValueConst el))
{
    if (is_disabled_form_control == NULL) {
        DCHECK(g_is_disabled_form_control != NULL,
               "HTML §6.5's click() step 1 predicate was released by a component that never registered one");
        g_is_disabled_form_control = NULL;
        return;
    }
    DCHECK(g_is_disabled_form_control == NULL,
           "a second component registered HTML §6.5's click() step 1 predicate — that step is \"If this "
           "element is a form control that is disabled, then return\", there is ONE answer to it, and a "
           "second claim silently decides which elements in the agent can be clicked at all");
    g_is_disabled_form_control = is_disabled_form_control;
}

void event_target_set_handler_terms(const EventHandlerTerms *terms)
{
    if (terms == NULL) {
        DCHECK(g_handler_terms != NULL,
               "HTML §8.1.8.1's defined terms were released by a component that never registered them");
        g_handler_terms = NULL;
        return;
    }
    DCHECK(g_handler_terms == NULL,
           "a second component registered HTML §8.1.8.1's defined terms — there is ONE answer to `is this a "
           "body element`, and a second registration silently decides which object every `body.onload = f` in "
           "the agent lands on");
    DCHECK(terms->is_body_or_frameset != NULL && terms->node_document_is_active != NULL &&
           terms->node_document_global != NULL && terms->is_element != NULL &&
           terms->node_document != NULL && terms->form_owner != NULL && terms->scripts_refused != NULL &&
           terms->element_of != NULL,
           "half of §8.1.8.1's defined terms were registered — determine the target's steps 1, 3 and 4 are one "
           "algorithm, and a host that can say an element is a body but not whether its node document is "
           "active would delegate a handler to a Window that its own step 3 forbids reaching; get the current "
           "value's step 3.1 partition and step 3.9's scope are the other three, and a host that can name an "
           "element but not its node document would compile an inline handler with a scope chain missing the "
           "layer its own step 3.9 substep 3 adds");
    g_handler_terms = terms;
}

void event_target_free(JSRuntime *rt)
{
    DCHECK(g_ready, "§2.7's event machinery was released in an agent that never declared it");
    /* Each claimed slot points into its claimant's component, so the claimant has released it first. */
    DCHECK(g_tree == NULL,
           "§2.9's tree walk was still registered when the event machinery was released — core/dom/node.c "
           "claimed it and must give it back at node_free, which reverse-declaration order runs first");
    DCHECK(g_activation == NULL,
           "§2.9's activation behaviour was still registered when the event machinery was released — "
           "core/html/activation_behavior.c claimed it and must give it back at activation_behavior_free");
    DCHECK(g_object_parent == NULL,
           "§2.7's get the parent of an Indexed Database target was still registered when the event machinery was "
           "released — core/indexeddb/idb_transaction.c claimed it and must give it back at idb_transaction_free");
    DCHECK(g_handler_set_hook == NULL,
           "HTML §8.1.8.1's handler-set hook was still registered when the event machinery was released — "
           "core/events/message_port.c claimed it and must give it back at message_port_free");
    DCHECK(g_handler_terms == NULL,
           "HTML §8.1.8.1's defined terms were still registered when the event machinery was released — "
           "core/html/html_element.c claimed them and must give them back at "
           "html_element_free, which reverse-declaration order runs first");
    DCHECK(g_is_disabled_form_control == NULL,
           "HTML §6.5's click() step 1 predicate was still registered when the event machinery was released — "
           "core/html/html_element.c claimed it and must give it back at html_element_free, which "
           "reverse-declaration order runs first");
    DCHECK(g_is_worker_global_scope == NULL,
           "HTML §8.2 The WindowOrWorkerGlobalScope mixin's WorkerGlobalScope implementer test was still "
           "registered when the event machinery was released — core/workers/worker_global_scope.c claimed it "
           "and must give it back at worker_global_scope_free, which reverse-declaration order runs first");
    JS_FreeValueRT(rt, g_key);
    JS_FreeValueRT(rt, g_click_flag_key);
    JS_FreeValueRT(rt, g_handler_key);
    JS_FreeValueRT(rt, g_handler_marker);
    JS_FreeValueRT(rt, g_uncompiled_key);
    JS_FreeValueRT(rt, g_attacker_text_key);
    /* Last, because it nulls the slots asserted above. Each realm's prototype goes with its realm. */
    agent_state_undo("event_target");
}

/* The running realm's global object, borrowed: a realm holds its global for its whole life. */
static JSValueConst event_target_global(JSContext *ctx)
{
    JSValue g = JS_GetGlobalObject(ctx);
    JS_FreeValue(ctx, g);
    return g;
}

/* The receiver of an operation. A bare `addEventListener(...)` has an undefined `this`, for which Web IDL
   §3.7.7 "Operations" uses the realm's global object. */
static JSValueConst event_target_receiver(JSContext *ctx, JSValueConst this_val)
{
    if (JS_IsObject(this_val)) return this_val;
    return event_target_global(ctx);
}

/* The target's map from type to listener array, made on demand with `create`. Owned; not an object when there
   is none. */
static JSValue listener_map(JSContext *ctx, JSValueConst target, int create)
{
    JSAtom k;
    JSValue map;

    DCHECK(g_ready, "an event-listener map was asked for before the key existed");
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    /* Read as an own slot and never looked up: a missed lookup on the global object returns an unknown for the
       name (the solver's absent state), and listeners would be stored on that. */
    if (JS_GetOwnSlot(ctx, &map, target, k) <= 0)
        map = JS_UNDEFINED;
    if (!JS_IsObject(map) && create) {
        JS_FreeValue(ctx, map);
        map = idl_slots_new(ctx);
        if (!JS_IsException(map))
            JS_SetProperty(ctx, (JSValue)target, k, JS_DupValue(ctx, map));
    }
    JS_FreeAtom(ctx, k);
    return map;
}

/* §2.7's event listener, as a null-prototype record, so reading it runs no page code. Its identity is its type,
   callback and capture. */
static JSValue listener_record(JSContext *ctx, JSValueConst cb, bool capture, bool once, bool passive)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "event listeners: OOM recording a registration — a dropped listener is page "
                                "code that never runs");
    JS_SetPropertyStr(ctx, rec, "cb", JS_DupValue(ctx, cb));
    JS_SetPropertyStr(ctx, rec, "capture", JS_NewBool(ctx, capture));
    JS_SetPropertyStr(ctx, rec, "once", JS_NewBool(ctx, once));
    JS_SetPropertyStr(ctx, rec, "passive", JS_NewBool(ctx, passive));
    /* Dispatch walks a copy of the list, so it learns of a removal made during the walk only from this field. */
    JS_SetPropertyStr(ctx, rec, "removed", JS_FALSE);
    return rec;
}

/* DOM §2.7's remove an event listener step 2, set removed, which a dispatch that holds a copy of the list observes. */
static void listener_mark_removed(JSContext *ctx, JSValueConst rec)
{
    JS_SetPropertyStr(ctx, (JSValue)rec, "removed", JS_TRUE);
}

/* A flag of a listener record. Each was decided before the record was written, so a value that is not a boolean
   is an unknown the flattening let through. */
static bool rec_flag(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    bool b;

    DCHECK(JS_IsBool(v),
           "an event listener's flag is not a boolean — §2.7's listener record holds capture, once, passive and "
           "removed as booleans, and every one of them is written from an arm this engine has already decided");
    b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return b;
}

/* The record's callback or the handler marker. Owned. */
static JSValue rec_cb(JSContext *ctx, JSValueConst rec)
{
    return JS_GetPropertyStr(ctx, rec, "cb");
}

/* Whether the record has this callback and capture, which with the type is a listener's identity (§2.7). */
static bool rec_matches(JSContext *ctx, JSValueConst rec, JSValueConst cb, bool capture)
{
    JSValue c = rec_cb(ctx, rec);
    bool same = JS_VALUE_GET_TAG(c) == JS_VALUE_GET_TAG(cb) && JS_VALUE_GET_PTR(c) == JS_VALUE_GET_PTR(cb);
    JS_FreeValue(ctx, c);
    return same && rec_flag(ctx, rec, "capture") == capture;
}

/* The listener list for (target, type), made on demand with `create`. Owned. */
static JSValue listener_list(JSContext *ctx, JSValueConst target, const char *type, int create)
{
    JSValue map = listener_map(ctx, target, create), arr;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return JS_UNDEFINED; }
    arr = JS_GetPropertyStr(ctx, map, type);
    if (!JS_IsArray(arr) && create) {
        JS_FreeValue(ctx, arr);
        arr = JS_NewArray(ctx);
        JS_SetPropertyStr(ctx, map, type, JS_DupValue(ctx, arr));
    }
    JS_FreeValue(ctx, map);
    return arr;
}

static uint32_t arr_len(JSContext *ctx, JSValueConst arr)
{
    JSValue v = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static JSValue remove_listener_with_type(JSContext *ctx, JSValueConst this_val, JSValueConst cb, const char *type,
                                         bool capture);

/* The abort algorithm that DOM §2.7's add an event listener gives the listener's signal: remove an event listener
   with this target, type, callback and capture. An algorithm rather than an `abort` listener, because algorithms
   run before the event fires (§3.2 "Interface AbortSignal") and the page can neither see nor remove one. */
static JSValue js_listener_signal_abort(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic, JSValue *func_data)
{
    const char *type = JS_ToCString(ctx, func_data[1]);   /* a string: the registration converted it */

    (void)this_val; (void)argc; (void)argv; (void)magic;
    if (type) {
        remove_listener_with_type(ctx, func_data[0], func_data[2], type, JS_ToBool(ctx, func_data[3]));
        JS_FreeCString(ctx, type);
    }
    return JS_UNDEFINED;
}

static JSValue listener_signal_algorithm(JSContext *ctx, JSValueConst target, const char *type,
                                         JSValueConst cb, bool capture)
{
    JSValueConst data[4];
    JSValue t = JS_NewString(ctx, type), fn;

    data[0] = target; data[1] = t; data[2] = cb; data[3] = JS_NewBool(ctx, capture);
    fn = JS_NewCFunctionData(ctx, js_listener_signal_abort, 0, 0, 4, data);
    JS_FreeValue(ctx, t);
    CHECK(!JS_IsException(fn), "the abort algorithm for a signal-scoped listener could not be allocated — a "
                               "dropped one is a listener that outlives the signal that owns it");
    return fn;
}

/* DOM §2.7's default passive value, whose target half the tree answers. */
static bool default_passive_value(JSContext *ctx, const char *type, JSValueConst target)
{
    static const char *const PASSIVE_BY_DEFAULT[] = { "touchstart", "touchmove", "wheel", "mousewheel", NULL };
    int i;

    for (i = 0; PASSIVE_BY_DEFAULT[i]; i++)
        if (!strcmp(type, PASSIVE_BY_DEFAULT[i]))
            return g_tree != NULL && g_tree->default_passive_target(ctx, target);
    return false;
}

/* Element `i` of an Array this file builds (an event listener list, its filtered copies, a carrier, a retargeted
   touch target list), written by [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): each is an
   Array of the page's realm, and a [[Set]] at or past its end consults %Array.prototype%, where a page may put a
   setter. Takes `v`. */
static void et_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "events: OOM writing a list");
}

/* DOM §2.7's add an event listener, over converted arguments, so nothing here runs page code. `passive` is -1
   where the page gave none, which the default passive value fills. An existing listener with the same type,
   callback and capture wins and keeps its own flags. */
static JSValue add_listener_with_type(JSContext *ctx, JSValueConst this_val, JSValueConst cb, const char *type,
                                      bool capture, bool once, int passive, JSValueConst signal)
{
    JSValue arr;
    uint32_t len, i;

    /* Step 2: an aborted signal registers nothing. */
    if (abort_signal_is(ctx, signal) && abort_signal_aborted(ctx, signal))
        return JS_UNDEFINED;
    if (passive < 0)
        passive = default_passive_value(ctx, type, this_val);
    arr = listener_list(ctx, this_val, type, 1);
    if (!JS_IsArray(arr)) { JS_FreeValue(ctx, arr); return JS_UNDEFINED; }
    len = arr_len(ctx, arr);
    for (i = 0; i < len; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, arr, i);
        bool same = JS_IsObject(e) && rec_matches(ctx, e, cb, capture);
        JS_FreeValue(ctx, e);
        if (same) { JS_FreeValue(ctx, arr); return JS_UNDEFINED; }
    }
    et_list_put(ctx, arr, len, listener_record(ctx, cb, capture, once, passive != 0));
    if (passive == 0 && (!strcmp(type, "wheel") || !strcmp(type, "mousewheel"))) wheel_progress_block(ctx);
    JS_FreeValue(ctx, arr);
    if (abort_signal_is(ctx, signal)) {
        JSValue algo = listener_signal_algorithm(ctx, this_val, type, cb, capture);
        abort_signal_add_algorithm(ctx, signal, algo);   /* the signal takes its own reference */
        JS_FreeValue(ctx, algo);
    }
    return JS_UNDEFINED;
}

static JSValue remove_listener_with_type(JSContext *ctx, JSValueConst this_val, JSValueConst cb, const char *type,
                                         bool capture)
{
    JSValue map, arr, kept;
    uint32_t len, i, k = 0;

    map = listener_map(ctx, this_val, 0);
    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return JS_UNDEFINED; }
    arr = JS_GetPropertyStr(ctx, map, type);
    if (!JS_IsArray(arr)) { JS_FreeValue(ctx, arr); JS_FreeValue(ctx, map); return JS_UNDEFINED; }
    len = arr_len(ctx, arr);
    kept = JS_NewArray(ctx);
    for (i = 0; i < len; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, arr, i);
        bool same = JS_IsObject(e) && rec_matches(ctx, e, cb, capture);
        if (same) { listener_mark_removed(ctx, e); JS_FreeValue(ctx, e); }
        else et_list_put(ctx, kept, k++, e);
    }
    JS_SetPropertyStr(ctx, map, type, kept);
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, map);
    return JS_UNDEFINED;
}

void event_target_add_listener(JSContext *ctx, JSValueConst target, const char *type, JSValueConst cb,
                               bool capture, bool once, int passive, JSValueConst signal)
{
    JS_FreeValue(ctx, add_listener_with_type(ctx, event_target_receiver(ctx, target), cb, type,
                                             capture, once, passive, signal));
}

void event_target_remove_listener(JSContext *ctx, JSValueConst target, const char *type, JSValueConst cb)
{
    JS_FreeValue(ctx, remove_listener_with_type(ctx, event_target_receiver(ctx, target), cb, type,
                                                /*capture*/ false));
}

/* Whether the target has a listener of any type, handler attributes included since setting one registers a
   listener. The map is the engine's own object, so walking it runs no page code. */
bool event_target_has_any_listener(JSContext *ctx, JSValueConst target)
{
    JSValue map = listener_map(ctx, event_target_receiver(ctx, target), 0);
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    bool any = false;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return false; }
    if (JS_GetOwnPropertyNames(ctx, &tab, &n, map, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY) == 0) {
        for (i = 0; i < n && !any; i++) {
            JSValue arr = JS_GetProperty(ctx, map, tab[i].atom);
            if (JS_IsArray(arr) && arr_len(ctx, arr) > 0) any = true;
            JS_FreeValue(ctx, arr);
        }
        for (i = 0; i < n; i++) JS_FreeAtom(ctx, tab[i].atom);
        js_free(ctx, tab);
    }
    JS_FreeValue(ctx, map);
    return any;
}

bool event_target_has_listener_for(JSContext *ctx, JSValueConst target, const char *type, bool capture_only)
{
    JSValue map = listener_map(ctx, event_target_receiver(ctx, target), 0);
    JSValue arr;
    uint32_t k, len;
    bool any = false;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return false; }
    arr = JS_GetPropertyStr(ctx, map, type);
    len = JS_IsArray(arr) ? arr_len(ctx, arr) : 0;
    for (k = 0; k < len && !any; k++) {
        JSValue rec = JS_GetPropertyUint32(ctx, arr, k);

        any = !rec_flag(ctx, rec, "removed") && (!capture_only || rec_flag(ctx, rec, "capture"));
        JS_FreeValue(ctx, rec);
    }
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, map);
    return any;
}

/* A live listener for `type` on `target`, one that is not passive where `blocking`. */
static bool target_has_listener(JSContext *ctx, JSValueConst target, const char *type, bool blocking)
{
    JSValue map = listener_map(ctx, event_target_receiver(ctx, target), 0);
    JSValue arr = JS_IsObject(map) ? JS_GetPropertyStr(ctx, map, type) : JS_UNDEFINED;
    uint32_t k, len = JS_IsArray(arr) ? arr_len(ctx, arr) : 0;
    bool any = false;

    for (k = 0; k < len && !any; k++) {
        JSValue rec = JS_GetPropertyUint32(ctx, arr, k);

        any = !rec_flag(ctx, rec, "removed") && !(blocking && rec_flag(ctx, rec, "passive"));
        JS_FreeValue(ctx, rec);
    }
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, map);
    return any;
}

static JSValue dispatch_get_parent(JSContext *ctx, JSValueConst target, JSValueConst ev);
static bool dispatch_root_is_shadow_root(JSContext *ctx, JSValueConst t, bool want_closed);
static bool dispatch_is_closed_shadow_root(JSContext *ctx, JSValueConst t);

/* `ev`, not being dispatched, given the path a dispatch at `target` begins with (DOM §2.9 step 6.3), which a shadow
   root's get the parent reads: a walk over the targets `ev` would reach asks that algorithm outside a dispatch. The walk
   ends by emptying the path again. */
static void path_walk_begin(JSContext *ctx, JSValueConst target, JSValueConst ev)
{
    JSValue path = event_path_new(ctx);

    event_path_append(ctx, path, target, dispatch_root_is_shadow_root(ctx, target, false), target, JS_NULL, JS_NULL,
                      dispatch_is_closed_shadow_root(ctx, target), false);
    event_set_path(ctx, ev, path);
    JS_FreeValue(ctx, path);
}

static bool path_has_listener(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *type, bool blocking)
{
    JSValue at = JS_DupValue(ctx, target);
    bool has = false;

    path_walk_begin(ctx, target, ev);
    while (JS_IsObject(at) && !(has = target_has_listener(ctx, at, type, blocking))) {
        JSValue parent = dispatch_get_parent(ctx, at, ev);

        JS_FreeValue(ctx, at);
        at = parent;
    }
    JS_FreeValue(ctx, at);
    event_set_path(ctx, ev, JS_NULL);
    return has;
}

bool event_target_path_blocks(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *type)
{
    return path_has_listener(ctx, target, ev, type, true);
}

bool event_target_path_listens(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *type)
{
    return path_has_listener(ctx, target, ev, type, false);
}

static const char *legacy_event_type_named(const char *type);

bool event_target_path_listens_any(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *const *types, size_t n)
{
    JSValue at = JS_DupValue(ctx, target);
    bool has = false;
    size_t i;

    path_walk_begin(ctx, target, ev);
    while (JS_IsObject(at) && !has) {
        JSValue parent;

        if (event_target_has_any_listener(ctx, at))
            for (i = 0; i < n && !has; i++) {
                const char *legacy = legacy_event_type_named(types[i]);

                has = target_has_listener(ctx, at, types[i], false) ||
                      (legacy != NULL && target_has_listener(ctx, at, legacy, false));
            }
        parent = has ? JS_UNDEFINED : dispatch_get_parent(ctx, at, ev);
        JS_FreeValue(ctx, at);
        at = parent;
    }
    JS_FreeValue(ctx, at);
    event_set_path(ctx, ev, JS_NULL);
    return has;
}

static JSValue handler_map(JSContext *ctx, JSValueConst target, int create);

static JSValue uncompiled_body(JSContext *ctx, JSValueConst h);
static bool uncompiled_refused(JSContext *ctx, JSValueConst h);

/* The value of a listener record's callback, a new reference: for an event handler's place in the list, the handler's
   own value, which is JS_NULL or, until something asks for it, the uncompiled handler. */
static JSValue rec_listener_value(JSContext *ctx, JSValueConst target, JSAtom type, JSValueConst rec)
{
    JSValue cb = JS_GetPropertyStr(ctx, rec, "cb"), map;

    if (JS_VALUE_GET_PTR(cb) != JS_VALUE_GET_PTR(g_handler_marker)) return cb;
    JS_FreeValue(ctx, cb);
    map = handler_map(ctx, target, 0);
    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return JS_NULL; }
    cb = JS_GetProperty(ctx, map, type);
    JS_FreeValue(ctx, map);
    if (JS_IsFunction(ctx, cb) || event_target_handler_uncompiled(ctx, cb)) return cb;
    JS_FreeValue(ctx, cb);
    return JS_NULL;
}

bool event_target_handler_uncompiled(JSContext *ctx, JSValueConst cb)
{
    JSValue body = uncompiled_body(ctx, cb);
    bool yes = !JS_IsUndefined(body);

    JS_FreeValue(ctx, body);
    return yes && !uncompiled_refused(ctx, cb);
}

/* Calls `visit` with the type and callback of each listener not removed, until it returns true. Returns whether
   it did. */
bool event_target_listeners_each(JSContext *ctx, JSValueConst target,
                                 bool (*visit)(void *arg, const char *type, JSValueConst cb), void *arg)
{
    JSValue map = listener_map(ctx, event_target_receiver(ctx, target), 0);
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i, k, len;
    bool stopped = false;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return false; }
    if (JS_GetOwnPropertyNames(ctx, &tab, &n, map, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY) == 0) {
        for (i = 0; i < n && !stopped; i++) {
            JSValue arr = JS_GetProperty(ctx, map, tab[i].atom);
            const char *type = JS_AtomToCString(ctx, tab[i].atom);

            CHECK(type != NULL, "event listeners: OOM reading a listener type");
            len = JS_IsArray(arr) ? arr_len(ctx, arr) : 0;
            for (k = 0; k < len && !stopped; k++) {
                JSValue rec = JS_GetPropertyUint32(ctx, arr, k);
                JSValue cb = rec_listener_value(ctx, event_target_receiver(ctx, target), tab[i].atom, rec);
                JSValue removed = JS_GetPropertyStr(ctx, rec, "removed");

                DCHECK(JS_IsBool(removed), "a listener record's removed flag is not a boolean — listener_record "
                                           "writes one on every record");
                if (!JS_VALUE_GET_BOOL(removed)) stopped = visit(arg, type, cb);
                JS_FreeValue(ctx, removed);
                JS_FreeValue(ctx, cb);
                JS_FreeValue(ctx, rec);
            }
            JS_FreeCString(ctx, type);
            JS_FreeValue(ctx, arr);
        }
        for (i = 0; i < n; i++) JS_FreeAtom(ctx, tab[i].atom);
        js_free(ctx, tab);
    }
    JS_FreeValue(ctx, map);
    return stopped;
}

char *event_target_listener_type_of(JSContext *ctx, JSValueConst target, JSValueConst fn)
{
    JSValue map = listener_map(ctx, event_target_receiver(ctx, target), 0);
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i, k, len;
    char *type = NULL;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return NULL; }
    if (JS_GetOwnPropertyNames(ctx, &tab, &n, map, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY) == 0) {
        for (i = 0; i < n && !type; i++) {
            JSValue arr = JS_GetProperty(ctx, map, tab[i].atom);

            len = JS_IsArray(arr) ? arr_len(ctx, arr) : 0;
            for (k = 0; k < len && !type; k++) {
                JSValue rec = JS_GetPropertyUint32(ctx, arr, k);
                JSValue cb = rec_listener_value(ctx, event_target_receiver(ctx, target), tab[i].atom, rec);
                JSValue removed = JS_GetPropertyStr(ctx, rec, "removed");

                DCHECK(JS_IsBool(removed), "a listener record's removed flag is not a boolean — listener_record "
                                           "writes one on every record");
                if (JS_IsStrictEqual(ctx, cb, fn) && !JS_VALUE_GET_BOOL(removed)) {
                    const char *t = JS_AtomToCString(ctx, tab[i].atom);

                    CHECK(t != NULL, "event listeners: OOM reading a listener type");
                    type = reclaim_strdup(t);
                    CHECK(type != NULL, "event listeners: OOM copying a listener type");
                    JS_FreeCString(ctx, t);
                }
                JS_FreeValue(ctx, removed);
                JS_FreeValue(ctx, cb);
                JS_FreeValue(ctx, rec);
            }
            JS_FreeValue(ctx, arr);
        }
        for (i = 0; i < n; i++) JS_FreeAtom(ctx, tab[i].atom);
        js_free(ctx, tab);
    }
    JS_FreeValue(ctx, map);
    return type;
}

/* DOM §2.7's erase all event listeners and handlers, which HTML §8.4.1 "Opening the input stream" runs over the
   tree and the Window. Each map is replaced by an empty one and not deleted, because a property write is what a
   flow's delta captures: one flow's `document.open()` must not erase a sibling's listeners. Both maps go
   together, because a handler is in the handler map and holds its place in the listener list by a marker. */
void event_target_erase_all(JSContext *ctx, JSValueConst target)
{
    JSValue k[2];
    int i;

    DCHECK(g_ready, "event listeners were erased before the keys existed");
    DCHECK(JS_IsObject(target),
           "erase all event listeners and handlers was given something that is not an object — §2.7's "
           "algorithm is stated over an EventTarget, and the maps it clears are OWN SLOTS on one");
    k[0] = g_key;
    k[1] = g_handler_key;
    for (i = 0; i < 2; i++) {
        JSAtom a = JS_ValueToAtom(ctx, k[i]);
        JSValue empty;

        if (a == JS_ATOM_NULL) continue;
        empty = idl_slots_new(ctx);
        CHECK(!JS_IsException(empty),
              "erase all event listeners and handlers could not allocate the empty map that replaces the old "
              "one — leaving the page's listeners standing on a document §8.4.1 has already emptied");
        JS_SetProperty(ctx, (JSValue)target, a, empty);
        JS_FreeAtom(ctx, a);
    }
}

/* The members of the options bag, any of which may be unknown when the page read the bag from its own input. An
   unknown is an object, so ToBoolean would answer true for all of them; each unknown member is instead a fork
   at its own stage, with the name below as its operation.

   Outcome 0 is false for `capture` and `once`, the default DOM §2.7 declares. It must not follow the unknown's
   example, because a decision vector records arms and a flow resumed in another session computes its examples
   again. `passive` has no entry: the dictionary conversion (Web IDL §3.2.17 "Dictionary types" step 4.1.4) has
   already decided whether an unknown bag has it. */
#define AEL_OP_CAPTURE "DOM §2.7 flatten options `capture`"
#define AEL_OP_ONCE    "DOM §2.7 flatten more options `once`"
#define AEL_OP_SIGNAL  "DOM §2.7 flatten more options `signal`"

/* The stages of both operations. removeEventListener goes from AEL_CAPTURE to AEL_RUN, since its dictionary has
   only `capture`. */
#define AEL_STAGES(X)                                                                                            \
    X(AEL_ENTER,   "Web IDL §3.2.16 Callback interface types step 1 (argument 1's TypeError, which precedes "     \
                   "every read of the options because Web IDL converts arguments in order)")                     \
    X(AEL_CAPTURE, "DOM §2.7 Interface EventTarget, flatten options step 2 (`capture`)")                          \
    X(AEL_ONCE,    "DOM §2.7 Interface EventTarget, flatten more options step 4.1 (`once`)")                      \
    X(AEL_PASSIVE, "DOM §2.7 Interface EventTarget, flatten more options step 4.2 (`passive`), whose `exists` "   \
                   "test and whose two booleans are the three feasible completions of one unknown")              \
    X(AEL_SIGNAL,  "DOM §2.7 Interface EventTarget, flatten more options step 4.3 (`signal`), whose Web IDL "     \
                   "§3.2.15 Interface types conversion and whose add an event listener step 2 aborted test are "  \
                   "the feasible completions of one unknown")                                                    \
    X(AEL_RUN,     "DOM §2.7 Interface EventTarget, add an event listener steps 3-6 / remove an event listener "  \
                   "step 2 (the listener-list work, once every conversion has an answer)")
enum { IDL_STEP_STAGE_BASE(AEL_STAGES) AEL_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const AEL_STEPS[] = { AEL_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The flattened options. The flags are bytes, so a fork's clone and the cold tier copy them without owning
   anything. `passive` is -1 where the page gave none. */
typedef struct {
    uint8_t capture;
    uint8_t once;
    int8_t  passive;
    /* Owned: the page's AbortSignal, the one made for the arm on which an unknown is a live signal, or
       JS_UNDEFINED where the member is absent. */
    JSValue signal;
} AelState;

static void ael_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    AelState *s = st;

    v->val(ctx, &s->signal);
}

/* Decides `capture` or `once`. Two arms are complete for these because each defaults to false, so an absent member
   and a false one are the same registration. `v` is borrowed and the driver reads it after this returns, so it
   must be held by the converted dictionary, as here, and never by `argv`, which is freed when the body returns. */
static int ael_flag_run(JSContext *ctx, JSStepHdr *hdr, JSValueConst v, const char *op, uint8_t *out)
{
    int arm = 0, rc;

    if (!concolic_is(v)) {
        *out = JS_ToBool(ctx, v) ? 1 : 0;
        return 0;
    }
    rc = step_fork_run(ctx, hdr, v, op, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
    if (rc) return rc;
    DCHECK(arm == 0 || arm == 1,
           "§2.7's flattening of `capture` or `once` came back on an arm that is neither of the two a boolean "
           "has. Two is all these two members have BECAUSE THEY DECLARE `= false`, so §3.2.17 step 4.1.5 makes "
           "their absent world their false world — a member with no default owes a third arm and asks for it "
           "at its own stage, never here");
    *out = (uint8_t)arm;
    return 0;
}

static int ael_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    AelState *s = st;
    const int magic = idl_step_magic(hdr);
    JSValueConst opts = argc > 2 ? argv[2] : JS_UNDEFINED;
    JSValue v, r;
    const char *type;
    int rc;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;

    if (hdr->stage == AEL_ENTER) {
        /* Set before anything can throw, since a throw tears the state down through ael_visit. */
        s->signal = JS_UNDEFINED;
        s->capture = 0;
        s->once = 0;
        s->passive = -1;
        /* Web IDL §3.7.7 "Operations"' implementation check, for a Proxy, which implements no interface and
           cannot hold the listener map.

           Named residual. Not covered: any other object that implements no EventTarget is not refused and gets
           a listener map. Next diff builds: an EventTarget brand declared with idl_this_iface, which deletes
           this test. Absence shows as: `EventTarget.prototype.addEventListener.call({}, "x", f)` returning
           undefined where a browser throws a TypeError. */
        if (JS_IsProxy(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "'%s' called on an object that does not implement interface EventTarget",
                              magic == 0 ? "addEventListener" : "removeEventListener");
            return -1;
        }
        DCHECK(argc == 3, "add/removeEventListener reached its body without all three declared positions — the "
                          "first two are required (§3.6 Overload resolution algorithm step 5, \"If S is empty, "
                          "then throw a TypeError\") and the third is a dictionary the conversion places "
                          "whether or not the page passed one");
        DCHECK(JS_IsNull(argv[1]) || JS_IsObject(argv[1]),
               "§2.7's `EventListener? callback` reached the body as neither the IDL null nor an object — Web "
               "IDL §3.2.16 Callback interface types step 1 is what refuses a primitive, at the declaration, "
               "before §3.6's left-to-right conversion reaches the options bag");
        STEP_GOTO(hdr->stage, AEL_CAPTURE, NULL);
    }

    if (hdr->stage == AEL_CAPTURE) {
        /* The declaration has made a dictionary of a bare boolean too. */
        v = idl_dict_get(ctx, opts, "capture");
        rc = ael_flag_run(ctx, hdr, v, AEL_OP_CAPTURE, &s->capture);
        JS_FreeValue(ctx, v);
        if (rc) return rc;
        STEP_GOTO(hdr->stage, magic == 0 ? AEL_ONCE : AEL_RUN, NULL);
    }

    if (hdr->stage == AEL_ONCE) {
        v = idl_dict_get(ctx, opts, "once");
        rc = ael_flag_run(ctx, hdr, v, AEL_OP_ONCE, &s->once);
        JS_FreeValue(ctx, v);
        if (rc) return rc;
        STEP_GOTO(hdr->stage, AEL_PASSIVE, NULL);
    }

    if (hdr->stage == AEL_PASSIVE) {
        /* Absent differs from false: add an event listener step 4 fills an absent one from the default passive
           value. The dictionary conversion has decided presence and converted the value, even for an unknown
           options bag. */
        v = idl_dict_get(ctx, opts, "passive");
        if (JS_IsUndefined(v)) {
            s->passive = -1;
            JS_FreeValue(ctx, v);
        } else {
            DCHECK(JS_IsBool(v),
                   "§2.7's `passive` reached its stage as neither absent nor a converted boolean. Web IDL "
                   "§3.2.17's member loop decides step 4.1.4's PRESENCE at the outcome seam and then converts "
                   "a present member by §3.2.3 at the branch seam, so IDL_BOOLEAN_NO_DEFAULT yields exactly "
                   "those two shapes. UNKNOWN EXTERNAL INPUT here means the loop crosses this member again "
                   "and the presence question is unanswered — the three-armed ask this stage used to make is "
                   "NOT the fix, because it decided in a second key space what the conversion now decides in "
                   "one; anything else is a value that crossed the declaration without being converted at all");
            s->passive = JS_ToBool(ctx, v) ? 1 : 0;
            JS_FreeValue(ctx, v);
        }
        STEP_GOTO(hdr->stage, AEL_SIGNAL, NULL);
    }

    if (hdr->stage == AEL_SIGNAL) {
        /* The declaration refuses everything but an AbortSignal, `null` included, so what arrives is absent,
           unknown or a signal. */
        DCHECK(JS_IsUndefined(s->signal),
               "§2.7's `signal` stage was entered holding a signal it had already decided — this stage assigns "
               "the field and the assignment would drop the earlier one without releasing it, so a second entry "
               "with one in place is a stage that leaks whatever the first entry converted");
        v = idl_dict_get(ctx, opts, "signal");
        if (JS_IsUndefined(v)) {
            JS_FreeValue(ctx, v);
        } else if (concolic_is(v)) {
            /* Three worlds for an unknown: a live signal, an aborted one, and a value that is no AbortSignal. */
            int arm = 0;

            rc = step_fork_run(ctx, hdr, v, AEL_OP_SIGNAL, 3, JS_OUTCOME_REAL_UNSTATED, &arm);
            JS_FreeValue(ctx, v);
            if (rc) return rc;
            if (arm == 2) {
                /* The forced arm on which the unknown is not an AbortSignal. The throw belongs to this arm and
                   is no error of the page's, and result_explored_throw records it as such for whoever reads the
                   report. */
                JS_ThrowTypeError(ctx, "options.signal does not implement AbortSignal (on the forced arm where "
                                       "this flow's unknown `options.signal` is not one — two sibling arms take "
                                       "it as a live signal and as an already-aborted one)");
                result_explored_throw(ctx);
                return -1;
            }
            if (arm == 1)
                return JS_STEP_DONE;   /* add an event listener step 2 */
            DCHECK(arm == 0, "§2.7's `signal` question came back on a fourth arm — three completions were "
                             "declared and a fourth is one this member has no algorithm for");
            /* On this arm the unknown is a live signal, so a real one stands for it: an abort algorithm needs
               its slot record. */
            s->signal = abort_signal_new(ctx);
            CHECK(!JS_IsException(s->signal),
                  "the AbortSignal standing for an unknown `options.signal` could not be allocated — a dropped "
                  "one is a listener registered outside the lifetime the page gave it");
        } else {
            DCHECK(abort_signal_is(ctx, v),
                   "§2.7's declared `AbortSignal signal` reached this stage as something that is not an "
                   "AbortSignal — §3.2.15 Interface types' brand is the member's own type and refuses "
                   "everything else BEFORE this point, except unknown external input, which core/idl_args.h "
                   "crosses as itself and the arm above forks. A fourth shape here means the brand ran against "
                   "no class: ADD_OPTS' member carries it and event_target_install is what writes it, so it is "
                   "that write, or core/platform.c's row order under it, that has come apart");
            s->signal = v;
        }
        STEP_GOTO(hdr->stage, AEL_RUN, NULL);
    }

    DCHECK(hdr->stage == AEL_RUN, "add/removeEventListener resumed into a stage §2.7 does not have");
    /* After every conversion, so `addEventListener("x", null, {signal: null})` throws for the signal. The
       declaration has made null of an undefined callback. */
    if (JS_IsNull(argv[1]))
        return JS_STEP_DONE;
    type = event_type_cstr(ctx, argv[0]);
    DCHECK(type != NULL || JS_HasException(ctx),
           "add/removeEventListener's type reached its body as neither a string nor unknown external input — "
           "the declaration's DOMString conversion produces one of the two");
    if (!type) return -1;
    r = (magic == 0) ? add_listener_with_type(ctx, event_target_receiver(ctx, hdr->this_val), argv[1], type,
                                              s->capture != 0, s->once != 0, s->passive, s->signal)
                     : remove_listener_with_type(ctx, event_target_receiver(ctx, hdr->this_val), argv[1], type,
                                                 s->capture != 0);
    JS_FreeCString(ctx, type);
    DCHECK(JS_IsUndefined(r),
           "§2.7's listener-list work answered with a value — both members return `undefined` and neither of "
           "these two functions has a path that produces anything else, so a value here is a completion this "
           "machine would have dropped on the floor");
    JS_FreeValue(ctx, r);
    return JS_STEP_DONE;
}

static const IdlStepDecl AEL_DECL = { ael_step, sizeof(AelState), ael_visit, NULL,
                                      "DOM §2.7 Interface EventTarget, addEventListener() and "
                                      "removeEventListener()", AEL_STEPS };

/* HTML §8.1.8.1 "Event handlers".

   An event handler is one listener whose callback can change. Setting a handler for the first time registers a
   listener, and later assignments replace what that listener calls, so it keeps its place in the listener list. The
   list therefore holds g_handler_marker, and dispatch resolves it through the target's handler map. Setting null
   removes the marker (deactivate an event handler). The map is an own property under a private symbol, so handlers
   are per flow.

   EVENT_HANDLERS is the whole set: the attribute's name, its event type, and the interfaces and mixins that declare
   it (event_target.h's EH_ bits). A name belongs to one row however many interfaces declare it. A row is added with
   the algorithm that fires its event, because pages test for the attribute and then wait for the event. */
#define EVENT_HANDLERS(X)                                                                                        \
    /* GlobalEventHandlers, HTML §8.1.8.2.1 "IDL definitions". */                                                \
    X("onabort", "abort", EH_GLOBAL | EH_SIGNAL | EH_XHR | EH_IDB_TRANSACTION | EH_FILE_READER | EH_IDB_DATABASE) \
    X("onauxclick", "auxclick", EH_GLOBAL)                                                                       \
    X("onbeforeinput", "beforeinput", EH_GLOBAL)                                                                 \
    X("onbeforematch", "beforematch", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                                       \
    X("onbeforetoggle", "beforetoggle", EH_GLOBAL)                                                               \
    /* EH_WINDOW_REFLECTING marks the six names of HTML §8.1.8.2's Window-reflecting body element event          \
       handler set. It installs nothing; the target of a handler set on a body or frameset is decided by         \
       it (§8.1.8.1). */                                                                                         \
    X("onblur", "blur", EH_GLOBAL | EH_WINDOW_REFLECTING)                                                        \
    X("oncancel", "cancel", EH_GLOBAL | EH_CLOSE_WATCHER | EH_ANIMATION)                                         \
    X("oncanplay", "canplay", EH_GLOBAL)                                                                         \
    X("oncanplaythrough", "canplaythrough", EH_GLOBAL)                                                           \
    X("onchange", "change", EH_GLOBAL | EH_MEDIA_QUERY_LIST | EH_PERMISSION_STATUS)                              \
    X("onclick", "click", EH_GLOBAL)                                                                             \
    X("onclose", "close", EH_GLOBAL | EH_CLOSE_WATCHER | EH_WEB_SOCKET | EH_IDB_DATABASE)                        \
    X("oncommand", "command", EH_GLOBAL)                                                                         \
    X("oncontextlost", "contextlost", EH_GLOBAL)                                                                 \
    X("oncontextmenu", "contextmenu", EH_GLOBAL)                                                                 \
    X("oncontextrestored", "contextrestored", EH_GLOBAL)                                                         \
    X("oncopy", "copy", EH_GLOBAL)                                                                               \
    X("oncuechange", "cuechange", EH_GLOBAL)                                                                     \
    X("oncut", "cut", EH_GLOBAL)                                                                                 \
    X("ondblclick", "dblclick", EH_GLOBAL)                                                                       \
    X("ondrag", "drag", EH_GLOBAL)                                                                               \
    X("ondragend", "dragend", EH_GLOBAL)                                                                         \
    X("ondragenter", "dragenter", EH_GLOBAL)                                                                     \
    X("ondragleave", "dragleave", EH_GLOBAL)                                                                     \
    X("ondragover", "dragover", EH_GLOBAL)                                                                       \
    X("ondragstart", "dragstart", EH_GLOBAL)                                                                     \
    X("ondrop", "drop", EH_GLOBAL)                                                                               \
    X("ondurationchange", "durationchange", EH_GLOBAL)                                                           \
    X("onemptied", "emptied", EH_GLOBAL)                                                                         \
    X("onended", "ended", EH_GLOBAL)                                                                             \
    X("onerror", "error", EH_GLOBAL | EH_WINDOW_REFLECTING | EH_XHR | EH_IDB_REQUEST | EH_IDB_DATABASE |         \
                          EH_IDB_TRANSACTION | EH_FILE_READER | EH_WORKER_GLOBAL_SCOPE | EH_ABSTRACT_WORKER |    \
                          EH_WEB_SOCKET | EH_EVENT_SOURCE)                                                       \
    X("onfocus", "focus", EH_GLOBAL | EH_WINDOW_REFLECTING)                                                      \
    X("onformdata", "formdata", EH_GLOBAL)                                                                       \
    X("oninput", "input", EH_GLOBAL)                                                                             \
    X("oninvalid", "invalid", EH_GLOBAL)                                                                         \
    X("onkeydown", "keydown", EH_GLOBAL)                                                                         \
    X("onkeypress", "keypress", EH_GLOBAL)                                                                       \
    X("onkeyup", "keyup", EH_GLOBAL)                                                                             \
    X("onload", "load", EH_GLOBAL | EH_WINDOW_REFLECTING | EH_XHR | EH_FILE_READER)                              \
    X("onloadeddata", "loadeddata", EH_GLOBAL)                                                                   \
    X("onloadedmetadata", "loadedmetadata", EH_GLOBAL)                                                           \
    X("onloadstart", "loadstart", EH_GLOBAL | EH_XHR | EH_FILE_READER)                                                            \
    X("onmousedown", "mousedown", EH_GLOBAL)                                                                     \
    X("onmouseenter", "mouseenter", EH_GLOBAL)                                                                   \
    X("onmouseleave", "mouseleave", EH_GLOBAL)                                                                   \
    X("onmousemove", "mousemove", EH_GLOBAL)                                                                     \
    X("onmouseout", "mouseout", EH_GLOBAL)                                                                       \
    X("onmouseover", "mouseover", EH_GLOBAL)                                                                     \
    X("onmouseup", "mouseup", EH_GLOBAL)                                                                         \
    X("onpaste", "paste", EH_GLOBAL)                                                                             \
    X("onpause", "pause", EH_GLOBAL)                                                                             \
    X("onplay", "play", EH_GLOBAL)                                                                               \
    X("onplaying", "playing", EH_GLOBAL)                                                                         \
    X("onprogress", "progress", EH_GLOBAL | EH_XHR | EH_FILE_READER)                                                              \
    X("onratechange", "ratechange", EH_GLOBAL)                                                                   \
    X("onreset", "reset", EH_GLOBAL)                                                                             \
    X("onresourcetimingbufferfull", "resourcetimingbufferfull", EH_PERFORMANCE)                                  \
    X("onresize", "resize", EH_GLOBAL | EH_WINDOW_REFLECTING | EH_VISUAL_VIEWPORT)                               \
    X("onscroll", "scroll", EH_GLOBAL | EH_WINDOW_REFLECTING | EH_VISUAL_VIEWPORT)                               \
    X("onscrollend", "scrollend", EH_GLOBAL | EH_VISUAL_VIEWPORT)                                                \
    X("onsecuritypolicyviolation", "securitypolicyviolation", EH_GLOBAL)                                         \
    X("onseeked", "seeked", EH_GLOBAL)                                                                           \
    X("onseeking", "seeking", EH_GLOBAL)                                                                         \
    X("onselect", "select", EH_GLOBAL)                                                                           \
    X("onslotchange", "slotchange", EH_GLOBAL | EH_SHADOW_ROOT)                                                  \
    X("onstalled", "stalled", EH_GLOBAL)                                                                         \
    X("onsubmit", "submit", EH_GLOBAL)                                                                           \
    X("onsuspend", "suspend", EH_GLOBAL)                                                                         \
    X("ontimeupdate", "timeupdate", EH_GLOBAL)                                                                   \
    X("ontoggle", "toggle", EH_GLOBAL)                                                                           \
    X("onvolumechange", "volumechange", EH_GLOBAL)                                                               \
    X("onwaiting", "waiting", EH_GLOBAL)                                                                         \
    /* The four rows whose event type is not the name after `on` (HTML §8.1.8.2). DOM §2.9's invoke step         \
       11 fires these legacy types. */                                                                           \
    X("onwebkitanimationend", "webkitAnimationEnd", EH_GLOBAL)                                                   \
    X("onwebkitanimationiteration", "webkitAnimationIteration", EH_GLOBAL)                                       \
    X("onwebkitanimationstart", "webkitAnimationStart", EH_GLOBAL)                                               \
    X("onwebkittransitionend", "webkitTransitionEnd", EH_GLOBAL)                                                 \
    X("onwheel", "wheel", EH_GLOBAL)                                                                             \
    /* Pointer Events Level 3 §6 "Extensions to the GlobalEventHandlers mixin". These and the other              \
       specifications' rows below are content attributes too, as HTML §8.1.8.1 makes every handler on an         \
       HTML element, so Trusted Types and the Sanitizer's remove-unsafe see them.                                \
                                                                                                                 \
       Named residual. Not covered: `onpointerrawupdate`, which is [SecureContext]. Next diff builds: a          \
       per-realm exposure condition in event_target_install_handlers, answered by secure_context_is              \
       (core/frame/secure_context.h), and its reading in engine/idl_installed.mjs, which resolves only the       \
       mask. Absence shows as: `"onpointerrawupdate" in el` is false on a secure page. */                        \
    X("onpointerover", "pointerover", EH_GLOBAL)                                                                 \
    X("onpointerenter", "pointerenter", EH_GLOBAL)                                                               \
    X("onpointerdown", "pointerdown", EH_GLOBAL)                                                                 \
    X("onpointermove", "pointermove", EH_GLOBAL)                                                                 \
    X("onpointerup", "pointerup", EH_GLOBAL)                                                                     \
    X("onpointercancel", "pointercancel", EH_GLOBAL)                                                             \
    X("onpointerout", "pointerout", EH_GLOBAL)                                                                   \
    X("onpointerleave", "pointerleave", EH_GLOBAL)                                                               \
    X("ongotpointercapture", "gotpointercapture", EH_GLOBAL)                                                     \
    X("onlostpointercapture", "lostpointercapture", EH_GLOBAL)                                                   \
    /* CSS Animations Level 1 §5.3 and CSS Transitions Level 1 §6.3, both "Event handlers on elements,           \
       Document objects, and Window objects"; the Selection API's extensions to GlobalEventHandlers; WebXR       \
       DOM Overlays §2.1 "onbeforexrselect"; and Fenced Frame §3.10.1 "onfencedtreeclick event handler".         \
                                                                                                                 \
       Named residual. Not covered: CSS Scroll Snap Level 2's two handlers, whose names differ between           \
       that draft's IDL (`onsnapchanged`, `onsnapchanging`) and its table (`onscrollsnapchange`,                 \
       `onscrollsnapchanging`). Next diff builds: the two rows as Chromium ships them, with the events.          \
       Absence shows as: `"onscrollsnapchange" in el` is false. */                                               \
    X("onanimationstart", "animationstart", EH_GLOBAL)                                                           \
    X("onanimationiteration", "animationiteration", EH_GLOBAL)                                                   \
    X("onanimationend", "animationend", EH_GLOBAL)                                                               \
    X("onanimationcancel", "animationcancel", EH_GLOBAL)                                                         \
    X("ontransitionrun", "transitionrun", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                                   \
    X("ontransitionstart", "transitionstart", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                               \
    X("ontransitionend", "transitionend", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                                   \
    X("ontransitioncancel", "transitioncancel", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                             \
    X("onselectstart", "selectstart", EH_GLOBAL)                                                                 \
    X("onselectionchange", "selectionchange", EH_GLOBAL)                                                         \
    X("onbeforexrselect", "beforexrselect", EH_GLOBAL | EH_NO_CONTENT_ATTRIBUTE)                                 \
    X("onfencedtreeclick", "fencedtreeclick", EH_GLOBAL)                                                         \
    /* WindowEventHandlers (HTML §8.1.8.2.1), included by Window, HTMLBodyElement and HTMLFrameSetElement.       \
       On a body or a frameset the handler's target is the Window (§8.1.8.1). */                                 \
    X("onafterprint", "afterprint", EH_WINDOW)                                                                   \
    X("onbeforeprint", "beforeprint", EH_WINDOW)                                                                 \
    X("onbeforeunload", "beforeunload", EH_WINDOW)                                                               \
    X("onhashchange", "hashchange", EH_WINDOW)                                                                   \
    X("onlanguagechange", "languagechange", EH_WINDOW | EH_WORKER_GLOBAL_SCOPE)                                  \
    X("onmessage", "message", EH_WINDOW | EH_PORT | EH_WEB_SOCKET | EH_EVENT_SOURCE)                             \
    X("onmessageerror", "messageerror", EH_WINDOW | EH_PORT)                                                     \
    X("onoffline", "offline", EH_WINDOW | EH_WORKER_GLOBAL_SCOPE)                                                \
    X("ononline", "online", EH_WINDOW | EH_WORKER_GLOBAL_SCOPE)                                                  \
    X("onpagehide", "pagehide", EH_WINDOW)                                                                       \
    X("onpagereveal", "pagereveal", EH_WINDOW)                                                                   \
    X("onpageshow", "pageshow", EH_WINDOW)                                                                       \
    X("onpageswap", "pageswap", EH_WINDOW)                                                                       \
    X("onpopstate", "popstate", EH_WINDOW)                                                                       \
    X("onrejectionhandled", "rejectionhandled", EH_WINDOW | EH_WORKER_GLOBAL_SCOPE)                              \
    X("onstorage", "storage", EH_WINDOW)                                                                         \
    X("onunhandledrejection", "unhandledrejection", EH_WINDOW | EH_WORKER_GLOBAL_SCOPE)                          \
    X("onunload", "unload", EH_WINDOW)                                                                           \
    /* Document's own: HTML §3.1.1 "The Document object" and §6.2 "Page visibility". */                          \
    X("onreadystatechange", "readystatechange", EH_DOCUMENT | EH_XHR_READYSTATE)                                 \
    X("onvisibilitychange", "visibilitychange", EH_DOCUMENT)                                                     \
    /* Named residual. Not covered: Fullscreen's `onfullscreenchange` and `onfullscreenerror`, which             \
       Element and Document declare as IDL attributes only, so they need a bit that                              \
       event_target_handler_attribute_on_element does not count. Next diff builds: Fullscreen §2's run the       \
       fullscreen steps, at update the rendering step 12, and requestFullscreen and exitFullscreen, which        \
       queue them; these two rows land with the events. Absence shows as: `"onfullscreenchange" in               \
       document` is false. */                                                                                    \
    /* XMLHttpRequest Standard §3.3's handlers that no other interface shares. */                                \
    X("onloadend", "loadend", EH_XHR | EH_FILE_READER)                                                                            \
    X("ontimeout", "timeout", EH_XHR)                                                                            \
    /* HTML §7.2.6.2 "The Navigation interface" and §7.2.6.5 "The NavigationHistoryEntry interface".             \
       core/frame/ navigate_event_fire.c and core/frame/navigation_abort.c fire the first interface's            \
       events. */                                                                                                \
    X("oncurrententrychange", "currententrychange", EH_NAVIGATION)                                               \
    X("onnavigate", "navigate", EH_NAVIGATION)                                                                   \
    X("onnavigateerror", "navigateerror", EH_NAVIGATION)                                                         \
    X("onnavigatesuccess", "navigatesuccess", EH_NAVIGATION)                                                     \
    X("ondispose", "dispose", EH_NAVIGATION_HISTORY_ENTRY)                                                       \
    /* Indexed Database §4.1 "The IDBRequest interface" and §4.10 "The IDBTransaction interface". */             \
    X("onsuccess", "success", EH_IDB_REQUEST)                                                                    \
    X("oncomplete", "complete", EH_IDB_TRANSACTION)                                                              \
    /* Indexed Database §4.1's IDBOpenDBRequest and §4.4 "The IDBDatabase interface".                            \
                                                                                                                 \
       Named residual. Not covered: §5.2's forced close, which fires `close` at a connection. Next diff builds:  \
       it for a victim who clears the site's data. Absence shows as: an `onclose` handler no world runs. */      \
    X("onblocked", "blocked", EH_IDB_OPEN_REQUEST)                                                               \
    X("onupgradeneeded", "upgradeneeded", EH_IDB_OPEN_REQUEST)                                                   \
    X("onversionchange", "versionchange", EH_IDB_DATABASE)                                                   \
    /* Web Animations §6.4 "The Animation interface". */                                                             \
    X("onremove", "remove", EH_ANIMATION)                                                                        \
    X("onfinish", "finish", EH_ANIMATION)                                                                        \
    /* WebSockets §3.1 "Interface definition" and HTML §9.2.2 "The EventSource interface". */                    \
    X("onopen", "open", EH_WEB_SOCKET | EH_EVENT_SOURCE)

/* String literals and not `#n`, so that engine/idl_installed.mjs can read the names. */
static const char *const EH_NAME[] = {
#define X(n, t, m) n,
    EVENT_HANDLERS(X)
#undef X
};
#define EH_COUNT ((int)(sizeof(EH_NAME) / sizeof(EH_NAME[0])))

/* Written out, because four rows' types are not the name after `on`. */
static const char *const EH_TYPE[] = {
#define X(n, t, m) t,
    EVENT_HANDLERS(X)
#undef X
};

static const int EH_MASK[] = {
#define X(n, t, m) (m),
    EVENT_HANDLERS(X)
#undef X
};

/* Each attribute's accessors in the args pool, indexed as EH_NAME. The initializer is -1 because 0 is a real
   step id. */
static int g_handler_get_id[] = {
#define X(n, t, m) -1,
    EVENT_HANDLERS(X)
#undef X
};
static int g_handler_set_id[] = {
#define X(n, t, m) -1,
    EVENT_HANDLERS(X)
#undef X
};

/* Checks the hand-written columns of EVENT_HANDLERS. */
static void eh_assert_types(void)
{
    int i, j, reflecting = 0, window = 0, worker_global = 0;

    for (i = 0; i < EH_COUNT; i++) {
        const char *n = EH_NAME[i], *t = EH_TYPE[i];
        DCHECK(n[0] == 'o' && n[1] == 'n' && n[2] != 0,
               "an event handler IDL attribute was declared with a name that is not `on` plus an event type");
        /* A shared name would define one property twice, and a shared type would give two attributes one
           handler slot. */
        for (j = 0; j < i; j++) {
            DCHECK(strcmp(EH_NAME[j], n) != 0,
                   "two rows of the event handler list declare the SAME attribute name — the name is the "
                   "property key this file defines an accessor pair under, so the later row's install "
                   "replaces the earlier one and one of the two interfaces answers the other's member; a name "
                   "belonging to several mixins is ONE row carrying several mask bits");
            DCHECK(strcmp(EH_TYPE[j], t) != 0,
                   "two rows of the event handler list name the SAME event type — HTML §8.1.8.1's event "
                   "handler map is keyed by TYPE and so is the marker listener this file registers, so the "
                   "two attributes would share one handler slot: setting either would be readable through "
                   "both and would fire on the other's dispatch");
        }
        DCHECK(strcmp(&n[2], t) == 0 || strncmp(n, "onwebkit", 8) == 0,
               "an event handler's event type is not its name past the `on`, and §8.1.8.2's table names only "
               "the four legacy webkit aliases as exceptions");
        DCHECK(!(EH_MASK[i] & EH_WINDOW_REFLECTING) || (EH_MASK[i] & EH_GLOBAL),
               "a name was marked as belonging to §8.1.8.2's Window-reflecting body element event handler set "
               "without being a GlobalEventHandlers member — §8.1.8.2.1's IDL declares every one of that "
               "table's six rows in that mixin, so the two bits cannot come apart");
        DCHECK(!(EH_MASK[i] & EH_WINDOW_REFLECTING) || !(EH_MASK[i] & EH_WINDOW),
               "a name was marked as both a WindowEventHandlers member and a member of §8.1.8.2's "
               "Window-reflecting body element event handler set — those are two different tables of that "
               "section and no name appears in both");
        if (EH_MASK[i] & EH_WINDOW_REFLECTING) reflecting++;
        if (EH_MASK[i] & EH_WINDOW) window++;
        if (EH_MASK[i] & EH_WORKER_GLOBAL_SCOPE) worker_global++;
    }
    /* The two sets HTML §8.1.8.1's determine the target of an event handler step 2 tests a name against. A name
       too few or too many puts a body's handler on the wrong target. */
    DCHECK(reflecting == 6,
           "§8.1.8.2's Window-reflecting body element event handler set is the first column of that section's "
           "SECOND table and that table has six rows — this list marks a different number, so §8.1.8.1's "
           "determine the target of an event handler step 2 is testing against a set the standard does not "
           "define");
    DCHECK(window == 18,
           "§8.1.8.2.1's `interface mixin WindowEventHandlers` declares eighteen attribute members and this "
           "list marks a different number — the mixin is what §8.1.8.1's determine the target of an event "
           "handler step 2 names, and it is also the set a body and a frameset element expose");
    /* Counted here and not at its install, which runs only in an agent that builds a worker realm. */
    DCHECK(worker_global == 6,
           "HTML §10.2.1.1 The WorkerGlobalScope common interface's event handler table declares SIX event "
           "handler IDL attributes — `onerror`, `onlanguagechange`, `onoffline`, `ononline`, "
           "`onrejectionhandled`, `onunhandledrejection` — and a different number of this list's rows carries "
           "EH_WORKER_GLOBAL_SCOPE. One too few and that member is silently absent from "
           "WorkerGlobalScope.prototype; one too many and a name §10.2.1.1 does not declare is installed on a "
           "prototype whose IDL has no such member, which no read a page makes by name can tell from the "
           "member being there legitimately");
}

/* The index of the attribute that handles `type`, or -1. The processing algorithm (HTML §8.1.8.1) chooses the
   callback's Web IDL type by attribute name. Prepending `on` would misname the four legacy webkit types. */
static int eh_index_of_type(const char *type)
{
    int i;

    for (i = 0; i < EH_COUNT; i++)
        if (strcmp(EH_TYPE[i], type) == 0)
            return i;
    return -1;
}

/* HTML §8.1.8.1's event handler map of a target, from event type to handler, made on demand with `create`. Owned. */
static JSValue handler_map(JSContext *ctx, JSValueConst target, int create)
{
    JSAtom k;
    JSValue map;

    DCHECK(g_ready, "an event-handler map was asked for before the key existed");
    k = JS_ValueToAtom(ctx, g_handler_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &map, target, k) <= 0)   /* an own slot, as in listener_map */
        map = JS_UNDEFINED;
    if (!JS_IsObject(map) && create) {
        JS_FreeValue(ctx, map);
        map = idl_slots_new(ctx);
        if (!JS_IsException(map))
            JS_SetProperty(ctx, (JSValue)target, k, JS_DupValue(ctx, map));
    }
    JS_FreeAtom(ctx, k);
    return map;
}

/* The attacker's text (g_attacker_text_key) of `h`, an uncompiled handler or a compiled one; owned, JS_UNDEFINED for
   none. */
static JSValue handler_attacker_text(JSContext *ctx, JSValueConst h)
{
    JSValue v;
    JSAtom k;

    if (!JS_IsObject(h)) return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_attacker_text_key);
    CHECK(k != JS_ATOM_NULL, "an inline handler: OOM reading its attacker's text");
    if (JS_GetOwnSlot(ctx, &v, h, k) <= 0) v = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return v;
}

/* Records `text` (consumed) as `h`'s; JS_UNDEFINED records nothing. */
static void handler_set_attacker_text(JSContext *ctx, JSValueConst h, JSValue text)
{
    JSAtom k;

    if (JS_IsUndefined(text)) return;
    k = JS_ValueToAtom(ctx, g_attacker_text_key);
    CHECK(k != JS_ATOM_NULL && JS_DefinePropertyValue(ctx, h, k, text, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE) >= 0,
          "an inline handler: OOM recording its attacker's text");
    JS_FreeAtom(ctx, k);
}

/* What the attacker writes of a handler attribute's value: `unknown` where a declared source is its root, or the bytes
   where they hold the running candidate's payload. Owned; JS_UNDEFINED for the page's own text. */
static JSValue attribute_attacker_text(JSContext *ctx, const char *body, size_t body_n, JSValueConst unknown)
{
    const char *payload = solve_candidate_payload(), *root = concolic_is(unknown) ? concolic_root_c(unknown) : NULL;
    JSValue v;

    if (root && concolic_root_declared_sources(root) > 0) return JS_DupValue(ctx, unknown);
    if (!payload || !memmem(body, body_n, payload, strlen(payload))) return JS_UNDEFINED;
    v = JS_NewStringLen(ctx, body, body_n);
    CHECK(!JS_IsException(v), "an inline handler: OOM reading its attacker's text");
    return v;
}

/* A new internal raw uncompiled handler (HTML §8.1.8.1) holding `body`. Owned, or JS_EXCEPTION.

   It carries no location, which only the report of step 3.7.3 would read. The attribute change steps would supply
   it: the script position that set the attribute, which is the document's own address only when the parser did. */
static JSValue uncompiled_new(JSContext *ctx, const char *body, size_t body_n)
{
    JSValue rec, b;
    JSAtom k;

    DCHECK(g_ready, "an internal raw uncompiled handler was minted before its brand existed");
    DCHECK(body != NULL, "an internal raw uncompiled handler was minted with no uncompiled script body — "
                         "§8.1.8.1's tuple has one, and a removed attribute is step 4's DEACTIVATE rather "
                         "than a handler whose body is nothing");
    rec = idl_slots_new(ctx);
    if (JS_IsException(rec))
        return rec;
    b = JS_NewStringLen(ctx, body, body_n);
    if (JS_IsException(b)) { JS_FreeValue(ctx, rec); return JS_EXCEPTION; }
    k = JS_ValueToAtom(ctx, g_uncompiled_key);
    if (k == JS_ATOM_NULL) { JS_FreeValue(ctx, rec); JS_FreeValue(ctx, b); return JS_EXCEPTION; }
    JS_SetProperty(ctx, rec, k, b);
    JS_FreeAtom(ctx, k);
    return rec;
}

/* The source body of an internal raw uncompiled handler, or JS_UNDEFINED for any other value. Owned. */
static JSValue uncompiled_body(JSContext *ctx, JSValueConst h)
{
    JSValue b;
    JSAtom k;

    if (!JS_IsObject(h))
        return JS_UNDEFINED;
    DCHECK(g_ready, "an event handler's value was tested for §8.1.8.1's uncompiled brand before it existed");
    k = JS_ValueToAtom(ctx, g_uncompiled_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &b, h, k) <= 0)
        b = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    DCHECK(JS_IsUndefined(b) || JS_IsString(b),
           "§8.1.8.1's internal raw uncompiled handler brand held something that is not the uncompiled script "
           "body — the brand and the body are ONE slot precisely so a record carrying the first without the "
           "second cannot exist, so this is a second writer of a key only uncompiled_new may write");
    return b;
}

/* Whether a compile for an act (event_target_handler_compile_flow) found that `h`, an uncompiled handler, has no
   function to give. The handler stays uncompiled, so the event that reaches it reports its SyntaxError. */
static bool uncompiled_refused(JSContext *ctx, JSValueConst h)
{
    JSValue v = JS_GetPropertyStr(ctx, h, "refused");
    bool refused = !JS_IsUndefined(v);

    JS_FreeValue(ctx, v);
    return refused;
}

/* The object environments that get the current value of the event handler step 3.9 puts around a handler (HTML
   §8.1.8.1): the node document for an element's handler, the form owner where there is one, and the element. A
   Window's handler has none. The bit number is the object's index in the carrier that handler_source's `with`
   heads read. */
#define EH_SCOPE_DOCUMENT (1u << 0)
#define EH_SCOPE_FORM     (1u << 1)
#define EH_SCOPE_ELEMENT  (1u << 2)

/* The head of the handler function, with step 3.9's parameter list. */
static const char EH_PRE1[] = "(function (event) {\n";
static const char EH_PRE5[] = "(function (event, source, lineno, colno, error) {\n";

/* The program whose value is the handler function of HTML §8.1.8.1 step 3.9. Its length goes to `plen`, since a
   body may hold U+0000. Owned by the caller, who releases it with free().

   - The line feeds are the standard's. The one after the body ends a trailing `//` comment before the closing
     brace.
   - The function expression is anonymous, because a named one would bind its own name inside the innermost scope,
     and `onclick = null` in the body would assign to that binding. `String(el.onclick)` therefore lacks the name.
   - `layers` is a set of EH_SCOPE_ bits, each spelled as a `with` head, which is a NewObjectEnvironment (ECMA-262
     §14.11.2 "Runtime Semantics: Evaluation" step 4). The outermost comes first, and an absent one drops its head
     without renumbering the others.
   - A head reads its object from `this`, which no `with` environment can shadow; a variable would be looked up in
     the page's objects.
   - A program with heads cannot carry the parser's end-of-input pin, so a body such as `}); alert(1); ({` could
     close the wrapper. Step 3.7's probe refuses such a body, and handler_compile_run asserts that it ran. */
static char *handler_source(JSContext *ctx, JSValueConst body, bool five, unsigned layers, size_t *plen)
{
    static const char POST[] = "\n})";
    static const char *const HEAD[3] = { "with (this[0]) ", "with (this[1]) ", "with (this[2]) " };
    const char *pre = five ? EH_PRE5 : EH_PRE1;
    size_t npre = (five ? sizeof EH_PRE5 : sizeof EH_PRE1) - 1;
    size_t nbody = 0, nhead = 0, at = 0;
    const char *b = JS_ToCStringLen(ctx, &nbody, body);
    /* the semicolon after a program with heads */
    size_t ntail = (sizeof POST - 1) + (layers != 0 ? 1u : 0u);
    char *out;
    int k;

    CHECK(b != NULL, "the uncompiled script body could not be read as bytes — it is a String uncompiled_new "
                     "minted, so this is an allocation failure");
    DCHECK((layers & ~7u) == 0,
           "§8.1.8.1 step 3.9's scope was asked for a layer that is not one of substeps 3, 4 and 5 — the "
           "argument is a set over exactly those three and the carrier this source reads has three slots");
    for (k = 0; k < 3; k++)
        if (layers & (1u << k))
            nhead += strlen(HEAD[k]);
    out = lexbor_malloc(nhead + npre + nbody + ntail + 1);
    CHECK(out != NULL, "§8.1.8.1 step 3.9's source text could not be allocated");
    for (k = 0; k < 3; k++)
        if (layers & (1u << k)) {
            memcpy(out + at, HEAD[k], strlen(HEAD[k]));
            at += strlen(HEAD[k]);
        }
    DCHECK(at == nhead, "§8.1.8.1 step 3.9's scope heads were measured and written at different lengths");
    memcpy(out + at, pre, npre);
    memcpy(out + at + npre, b, nbody);
    memcpy(out + at + npre + nbody, POST, sizeof POST - 1);
    at += npre + nbody + sizeof POST - 1;
    if (layers != 0)
        out[at++] = ';';
    out[at] = '\0';
    JS_FreeCString(ctx, b);
    *plen = at;
    return out;
}

/* A compile of HTML §8.1.8.1 step 3, held by the calling machine. `stage` is 0 when none is in flight,
   EHC_PROBE while step 3.7's parse rests, EHC_PARSE while step 3.9's program is parsed, and EHC_EVAL while it
   is evaluated. `for_act` is a compile no event asked for, whose refusal changes nothing a page can see. `carrier` holds the scope objects between the parse and the evaluation. `accepted` is the
   handler step 3.7 last found parsable. `syntax_error` is step 3.7.2's, which the caller takes and reports. */
enum { EHC_EVAL = 1, EHC_PARSE = 2, EHC_PROBE = 3 };
typedef struct {
    uint8_t       stage;
    uint8_t       layers;
    bool          for_act;
    JSValue       carrier;
    JSValue       accepted;
    JSValue       syntax_error;
    JSValue       attacker;       /* handler_attacker_text of the handler compiled, until the function has it */
    ScriptCompile sc;
} EhCompile;

static void eh_compile_init(EhCompile *c)
{
    c->stage = 0;
    c->layers = 0;
    c->for_act = false;
    c->carrier = JS_UNDEFINED;
    c->accepted = JS_UNDEFINED;
    c->syntax_error = JS_UNDEFINED;
    c->attacker = JS_UNDEFINED;
    script_compile_init(&c->sc);
}

static void eh_compile_visit(JSContext *ctx, EhCompile *c, JSStepVisit *v)
{
    v->val(ctx, &c->carrier);
    v->val(ctx, &c->accepted);
    v->val(ctx, &c->syntax_error);
    v->val(ctx, &c->attacker);
    script_compile_visit(ctx, &c->sc, v);
}

/* The part of HTML §8.1.8.1's get the current value of the event handler that runs no page code. It returns 0
   with an owned value in `*pout`, or JS_STEP_YIELD while step 3.7's parse rests on `c`, to be called again.

   The value is JS_NULL, the object the page assigned, or the uncompiled handler itself where steps 3.8 to 3.12
   are still to do. A caller tests for the last with handler_compile_owed and finishes it with
   handler_compile_run; it is not a callback and must never reach the page. An assigned object need not be
   callable (Web IDL §3.2.19 "Callback function types"): it is returned as assigned, and invoking it throws. */
static int handler_current_run(JSContext *ctx, EhCompile *c, JSValueConst target, const char *type,
                               JSValue *pout)
{
    JSValue map = handler_map(ctx, target, 0), h, body;

    *pout = JS_UNDEFINED;
    /* Steps 1 and 2. No rest changes what they read, so a resume repeats them. */
    DCHECK(c->stage == 0 || c->stage == EHC_PROBE, "§8.1.8.1's current value was asked with a compile in flight");
    if (!JS_IsObject(map)) {
        DCHECK(c->stage == 0, "§8.1.8.1 step 3.7's probe resumed over a target whose map has gone");
        JS_FreeValue(ctx, map);
        *pout = JS_NULL;
        return 0;
    }
    h = JS_GetPropertyStr(ctx, map, type);
    body = uncompiled_body(ctx, h);
    /* Steps 3.1 and 3.2: no browsing context, or a sandbox without scripts. The standard keeps the handler; Chrome
       159.0.8154.112 makes it null, so an element whose handler was asked for in a template's contents has none once
       it is inserted. Asked before the probe starts and not when it resumes. */
    if (!JS_IsUndefined(body) && c->stage == 0 && g_handler_terms->scripts_refused(ctx, target)) {
        if (c->for_act) JS_SetPropertyStr(ctx, h, "refused", JS_TRUE);
        else JS_SetPropertyStr(ctx, map, type, JS_NULL);
        JS_FreeValue(ctx, body);
        JS_FreeValue(ctx, h);
        JS_FreeValue(ctx, map);
        *pout = JS_NULL;
        return 0;
    }
    if (!JS_IsUndefined(body)) {
        int i = eh_index_of_type(type);
        /* Step 3.9's parameter list, needed here because a function's early errors depend on its parameters and
           body together. */
        bool five = (i >= 0 && strcmp(EH_NAME[i], "onerror") == 0 && event_target_is_window(ctx, target));
        bool parsable;
        JSValue probe = JS_UNDEFINED;
        int r;

        /* Step 3.7, asked with the parameters and without the scope layers, which are not grammar.
           JS_EVAL_FLAG_FUNCTION_CTOR pins the parse to the end of input as one parenthesised function
           expression, so no body can close the wrapper. Nothing is run. */
        if (c->stage == 0) {
            size_t n = 0;
            char *src = handler_source(ctx, body, five, 0, &n);

            script_compile_begin(ctx, &c->sc, src, n, EVENT_HANDLER_SCRIPT_NAME);
            free(src);
            c->stage = EHC_PROBE;
        }
        r = script_compile_run(ctx, &c->sc, JS_EVAL_FLAG_FUNCTION_CTOR, &probe);
        if (r) {
            JS_FreeValue(ctx, body);
            JS_FreeValue(ctx, h);
            JS_FreeValue(ctx, map);
            return r;
        }
        c->stage = 0;
        parsable = !JS_IsException(probe);
        if (!parsable) {
            JSValue unknown = handler_attacker_text(ctx, h);

            /* The attacker writes the text, so whether it parses is not its display's to say: the handler stands with
               an empty body, and what its text can be is asked where it runs (handler_announce). */
            if (concolic_is(unknown)) {
                JSAtom k = JS_ValueToAtom(ctx, g_uncompiled_key);

                CHECK(k != JS_ATOM_NULL && JS_SetProperty(ctx, h, k, JS_NewString(ctx, "")) >= 0,
                      "an inline handler: OOM standing an unknown body empty");
                JS_FreeAtom(ctx, k);
                JS_FreeValue(ctx, JS_GetException(ctx));
                parsable = true;
                probe = JS_UNDEFINED;
            }
            JS_FreeValue(ctx, unknown);
        }
        if (parsable) {
            JS_FreeValue(ctx, probe);
            JS_FreeValue(ctx, c->accepted);
            c->accepted = JS_DupValue(ctx, h);
        } else if (c->for_act) {
            JS_FreeValue(ctx, JS_GetException(ctx));
            JS_SetPropertyStr(ctx, h, "refused", JS_TRUE);
        } else {
            /* Steps 3.7.2 and 3.7.3: the caller reports it, since a report parks.

               Named residual. Not covered: step 3.7.3's location of the attribute in the markup; the report states
               the wrapper's (EVENT_HANDLER_SCRIPT_NAME, the line in the body). Next diff builds: the location on
               the uncompiled handler, from the parser's position of the attribute. Absence shows as: the `error`
               event of `<img src=x onerror="}">` whose `filename` is not the document's URL. */
            DCHECK(JS_IsUndefined(c->syntax_error), "an event handler's SyntaxError was left unreported");
            c->syntax_error = JS_GetException(ctx);
        }
        JS_FreeValue(ctx, body);
        if (!parsable) {
            /* Step 3.7.1 sets the value to null and leaves the listener, so this is not handler_deactivate. */
            if (!c->for_act) JS_SetPropertyStr(ctx, map, type, JS_NULL);
            JS_FreeValue(ctx, map);
            JS_FreeValue(ctx, h);
            *pout = JS_NULL;
            return 0;
        }
        JS_FreeValue(ctx, map);
        /* The compile is a call, so a caller that can park performs it. */
        (void)i;
        *pout = h;
        return 0;
    }
    JS_FreeValue(ctx, map);
    *pout = JS_IsObject(h) ? h : (JS_FreeValue(ctx, h), JS_NULL);
    return 0;
}

/* Whether steps 3.8 to 3.12 are still to do on a value that handler_current_run returned. */
static bool handler_compile_owed(JSContext *ctx, JSValueConst h)
{
    JSValue body = uncompiled_body(ctx, h);
    bool owed = !JS_IsUndefined(body);

    JS_FreeValue(ctx, body);
    return owed;
}

/* HTML §8.1.8.1's get the current value of the event handler steps 3.8 to 3.12: compiles the handler for `type`
   and writes the function back to the map, so each is compiled once. A sub-algorithm of the machine that calls
   it, whose `c`, `cphase` and `cb` it uses. It parks because the function is the value of a program, and
   evaluating one is a call.

   Returns a positive step code while parked, 0 with the function in `*pout` (owned), or -1 with an exception
   pending.

   The scope is the global environment for a Window's handler, which is what `<body onload>` is. An element's
   handler adds the document, the form owner where there is one, and the element. The layers are observable:
   `write(...)` in `<body onclick>` is the document's.

   Step 3.11 sets the function's [[ScriptOrModule]] to null, which EVENT_HANDLER_SCRIPT_NAME stands for. */
static int handler_compile_run(JSContext *ctx, EhCompile *c, uint8_t *cphase, JSValue *cb, int cb_cap,
                               JSValueConst target, const char *type, JSValue in, JSValue *pout,
                               JSValue **out_cb, int *out_argc)
{
    JSValue fn = JS_UNDEFINED, prog = JS_UNDEFINED, recv;
    int r;

    if (c->stage == 0) {
        JSValue map = handler_map(ctx, target, 0), h, body;
        JSValue carrier = JS_UNDEFINED;
        unsigned layers = 0;
        size_t n = 0;
        char *src;
        int i = eh_index_of_type(type);
        bool five, is_win;

        DCHECK(JS_IsObject(map),
               "§8.1.8.1 step 3's compile was entered for a target with no event handler map — the record it "
               "is about was read out of that map one step earlier, so the map cannot have gone");
        h = JS_GetPropertyStr(ctx, map, type);
        body = uncompiled_body(ctx, h);
        DCHECK(!JS_IsUndefined(body),
               "§8.1.8.1 step 3's compile was entered for a handler whose value is not an internal raw "
               "uncompiled handler — handler_current_run answers the RECORD exactly when steps 3.8-3.12 are owed, "
               "so this is a caller that decided the compile was owed some other way");

        /* Step 3.1: the target is an element or a Window. */
        is_win = event_target_is_window(ctx, target);
        /* As in handler_current_run. An `<img onerror>` handler takes one argument. */
        five = (i >= 0 && strcmp(EH_NAME[i], "onerror") == 0 && is_win);
        if (!is_win) {
            JSValue doc, form;

            /* A Document is neither, and cannot hold an uncompiled handler: only the attribute change steps
               make one, for an element, and determining the target moves it to a Window at most. */
            DCHECK(g_handler_terms != NULL,
                   "§8.1.8.1 step 3.1's partition was asked of a target on a host that registered none of "
                   "this section's defined terms — an element's inline handler cannot be compiled without "
                   "step 3.9's scope, and the scope is built out of terms only the HTML layer can answer");
            DCHECK(g_handler_terms->is_element(ctx, target),
                   "§8.1.8.1's get the current value of the event handler reached step 3 on a target that is "
                   "neither an element nor a Window — step 3.1 has no third arm, and an internal raw "
                   "uncompiled handler can only have been minted by the attribute change steps on an element "
                   "or moved to a Window by determine the target of an event handler");

            carrier = JS_NewObjectProto(ctx, JS_NULL);
            CHECK(JS_IsObject(carrier),
                  "§8.1.8.1 step 3.9's scope carrier could not be allocated");

            /* Step 3.9's scope, outermost first: step 3.1's document, */
            doc = g_handler_terms->node_document(ctx, target);
            DCHECK(JS_IsObject(doc),
                   "§8.1.8.1 step 3.1's `document` is not an object for a target its own is_element answered "
                   "yes for — every element has a node document, and a scope layer over a non-object is a "
                   "TypeError at the `with` head rather than the environment the step names");
            et_list_put(ctx, carrier, 0, doc);
            layers |= EH_SCOPE_DOCUMENT;

            /* the form owner of step 3.5, which may be null, */
            form = g_handler_terms->form_owner(ctx, target);
            if (JS_IsNull(form)) {
                JS_FreeValue(ctx, form);
            } else {
                DCHECK(JS_IsObject(form),
                       "§8.1.8.1 step 3.5's form owner is neither null nor an object — the term answers a form "
                       "element's wrapper or JS_NULL, and substep 4 layers whatever it answered");
                et_list_put(ctx, carrier, 1, form);
                layers |= EH_SCOPE_FORM;
            }

            /* and the element, so that `value = 'x'` in a button's handler writes the button's attribute. */
            et_list_put(ctx, carrier, 2, JS_DupValue(ctx, target));
            layers |= EH_SCOPE_ELEMENT;
        }

        DCHECKF(JS_IsObject(c->accepted) && JS_VALUE_GET_PTR(c->accepted) == JS_VALUE_GET_PTR(h),
                "§8.1.8.1 step 3.9 is compiling record %p, and step 3.7's probe last accepted %p",
                JS_VALUE_GET_PTR(h), JS_IsObject(c->accepted) ? JS_VALUE_GET_PTR(c->accepted) : NULL);
        JS_FreeValue(ctx, c->accepted);
        c->accepted = JS_UNDEFINED;

        /* Steps 3.8 and 3.10 enter the realm of the target's settings object, which `ctx` is taken to be.

           Named residual. Not covered: a target of another realm. Next diff builds: the compile in the target's
           realm (EventTargetTree's node_document_realm). Absence shows as: a handler that another realm's
           dispatchEvent runs first reads that realm's globals. */
        src = handler_source(ctx, body, five, layers, &n);
        JS_FreeValue(ctx, body);
        DCHECK(JS_IsUndefined(c->attacker), "a handler's compile left its attacker's text to the next one");
        c->attacker = handler_attacker_text(ctx, h);
        /* Step 3.9's OrdinaryFunctionCreate, performed as a global program whose completion value is the function.
           A global program compiles no string on the page's behalf (ECMA-262 §19.2.1.2
           "HostEnsureCanCompileStrings"), so an inline handler is not reported as a code-execution sink.
           script_compile_run returns the program's closure without running it, so evaluating it can be a request. */
        script_compile_begin(ctx, &c->sc, src, n, EVENT_HANDLER_SCRIPT_NAME);
        free(src);
        JS_FreeValue(ctx, h);
        JS_FreeValue(ctx, map);
        c->carrier = carrier;
        c->layers = (uint8_t)layers;
        c->stage = EHC_PARSE;
    }
    if (c->stage == EHC_PARSE) {
        /* Only a program without heads can take JS_EVAL_FLAG_FUNCTION_CTOR, whose parser accepts nothing before
           `(function`. */
        r = script_compile_run(ctx, &c->sc, c->layers == 0 ? JS_EVAL_FLAG_FUNCTION_CTOR : 0, &prog);
        if (r) {
            JS_FreeValue(ctx, in);
            return r;
        }
        if (JS_IsException(prog)) {
            JS_FreeValue(ctx, JS_GetException(ctx));
            JS_FreeValue(ctx, c->carrier);
            c->carrier = JS_UNDEFINED;
            c->stage = 0;
            DFAIL("§8.1.8.1 step 3.9's compile of an event handler body FAILED on a body step 3.7 had already "
                  "answered was parsable — the body and its parameter list are the text 3.7's pinned probe "
                  "accepted, and everything else in this source is fixed text this file wrote over a carrier "
                  "it built, so the two parses cannot disagree about one body");
            JS_FreeValue(ctx, in);   /* no request was issued to consume it */
            JS_FreeValue(ctx, c->attacker);
            c->attacker = JS_UNDEFINED;
            JS_ThrowInternalError(ctx, "HTML §8.1.8.1 step 3.9's compile failed on a body step 3.7 accepted");
            return -1;
        }
        c->stage = EHC_EVAL;
        /* The program's `this` is the carrier where there are heads, which read their objects from it. The
           handler's own `this` is the one the dispatch passes. */
        recv = (c->layers == 0) ? JS_GetGlobalThisValue(ctx) : JS_DupValue(ctx, c->carrier);
        r = step_call_run(ctx, cphase, cb, cb_cap, prog, recv, 0, NULL, in, &fn, out_cb, out_argc);
        JS_FreeValue(ctx, recv);
        JS_FreeValue(ctx, c->carrier);   /* the request holds its own reference, through `recv` */
        c->carrier = JS_UNDEFINED;
        JS_FreeValue(ctx, prog);
    } else {
        DCHECK(c->stage == EHC_EVAL, "§8.1.8.1 step 3's compile resumed in a stage it never parks in");
        r = step_call_run(ctx, cphase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 0, NULL, in, &fn,
                          out_cb, out_argc);
    }
    if (r > 0)
        return r;
    if (r < 0) {
        c->stage = 0;
        JS_FreeValue(ctx, c->attacker);
        c->attacker = JS_UNDEFINED;
        return -1;
    }
    c->stage = 0;
    DCHECK(JS_IsFunction(ctx, fn),
           "§8.1.8.1 step 3.9's program evaluated to something that is not a function — the program is one "
           "parenthesised FunctionExpression, under any scope heads step 3.9 asked for, and a program's "
           "completion value is its last ExpressionStatement's whether or not that statement is inside a "
           "`with` body, so anything else means a second source element got in");
    handler_set_attacker_text(ctx, fn, c->attacker);
    c->attacker = JS_UNDEFINED;
    /* Step 3.12. The callback context, step 3.6's settings object, is not stored, because nothing reads it. */
    {
        JSValue map = handler_map(ctx, target, 0);

        DCHECK(JS_IsObject(map), "§8.1.8.1 step 3.12 has no handler map to write the compiled function to");
        JS_SetPropertyStr(ctx, map, type, JS_DupValue(ctx, fn));
        JS_FreeValue(ctx, map);
    }
    *pout = fn;
    return 0;
}

/* The compile of an uncompiled handler for the act walk (event_target.h): its arguments are the target and the type. */
#define EHA_STAGES(X)                                                                                          \
    X(EHA_GET, "HTML §8.1.8.1 get the current value of the event handler step 3 (the compile alone, for an act "  \
               "that will reach the handler)")
enum { EHA_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EHA_STEPS[] = { EHA_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;       /* first */
    uint8_t   started;   /* the fields below hold JS_UNDEFINED, which zeroed bytes are not */
    uint8_t   cphase;
    EhCompile ehc;
    JSValue   cb[2];
} EhActCompile;

static void eha_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    EhActCompile *s = st;
    int i;

    if (!s->started) return;
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
    eh_compile_visit(ctx, &s->ehc, v);
}

static int eha_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    EhActCompile *s = st;
    JSValueConst target = step_arg(&s->hdr, 0);
    const char *type = JS_ToCString(ctx, step_arg(&s->hdr, 1));
    JSValue h = JS_UNDEFINED;
    int r = 0, k;

    CHECK(type != NULL, "an inline handler's compile: OOM reading its event type");
    if (!s->started) {
        s->started = 1;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        eh_compile_init(&s->ehc);
        s->ehc.for_act = true;
    }
    if (s->ehc.stage == 0 || s->ehc.stage == EHC_PROBE) {
        bool owed;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        r = handler_current_run(ctx, &s->ehc, target, type, &h);
        owed = r == 0 && handler_compile_owed(ctx, h);
        JS_FreeValue(ctx, h);
        if (!owed) goto out;
        h = JS_UNDEFINED;
    }
    r = handler_compile_run(ctx, &s->ehc, &s->cphase, STEP_CB(s->cb), target, type, cb_result, &h, out_cb, out_argc);
    if (r == 0) JS_FreeValue(ctx, h);   /* step 3.12 wrote it to the map */
out:
    JS_FreeCString(ctx, type);
    return r > 0 ? r : r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const JSTrampStepDef js_handler_act_def = {
    sizeof(EhActCompile), eha_step, NULL, 0,
    .visit = eha_visit,
    .algorithm = "HTML §8.1.8.1 get the current value of the event handler, for an act",
    .steps = EHA_STEPS
};

JSValue *event_target_handler_compile_flow(JSContext *ctx, JSValueConst target, const char *type)
{
    JSValue fn = JS_NewCFunction2(ctx, NULL, "compileHandler", 2, JS_CFUNC_step, g_handler_act_stepid);
    JSValue t = JS_NewString(ctx, type), *base;
    JSValueConst argv[2] = { event_target_receiver(ctx, target), t };

    CHECK(!JS_IsException(fn) && !JS_IsException(t), "an inline handler's compile: OOM building its call");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 2, argv, false);
    CHECK(base != NULL, "an inline handler's compile: OOM allocating its frame");
    JS_FreeValue(ctx, t);
    JS_FreeValue(ctx, fn);
    return base;
}

uint64_t event_target_handler_attacker_name(JSContext *ctx, JSValueConst fn)
{
    JSValue text = handler_attacker_text(ctx, fn);
    bool is = !JS_IsUndefined(text);

    JS_FreeValue(ctx, text);
    return is ? UINT64_C(0x61747461636b6572) : 0;   /* no body's locator is this text's bytes but by collision */
}

/* An inline handler about to run is a program compiled from its attribute's text, so an attacker's text there is a
   JS-context sink: announced here, where the event that runs it is on the path, and not at the attribute's write or at
   the compile, which need none.
   Named residual. Not covered: page code calling `el.onclick()` itself, which passes no dispatch. Next diff builds: the
   announcement in the function's own call (a program call hook). Absence shows as: no search over an attribute the
   attacker writes whose handler only the page calls. */
static void handler_announce(JSContext *ctx, JSValueConst fn, JSValueConst target, int index)
{
    JSValue text = handler_attacker_text(ctx, fn);

    if (!JS_IsUndefined(text))
        solve_eval_sink_of(ctx, text, solve_write_site_of(ctx, g_handler_terms->element_of(ctx, target), EH_NAME[index]));
    JS_FreeValue(ctx, text);
}

char *event_target_handler_text(JSContext *ctx, JSValueConst fn)
{
    size_t n = 0, at;
    const char *src = JS_FunctionSource(ctx, fn, EVENT_HANDLER_SCRIPT_NAME, &n);
    char *out;

    /* A function the handler's own body made has that script name too, and rarely the wrapper's text. */
    if (src == NULL) return NULL;
    at = sizeof EH_PRE1 - 2;   /* the wrapper's parenthesis is outside the function */
    if (n < at || memcmp(src, EH_PRE1 + 1, at)) at = sizeof EH_PRE5 - 2;
    if (n < at + 2 || (at == sizeof EH_PRE5 - 2 && memcmp(src, EH_PRE5 + 1, at)) || memcmp(src + n - 2, "\n}", 2))
        return NULL;
    n = strnlen(src + at, n - at - 2);   /* to the first U+0000 */
    out = lexbor_malloc(n + 1);
    CHECK(out != NULL, "an inline handler's text: OOM");
    memcpy(out, src + at, n);
    out[n] = '\0';
    return out;
}

/* HTML §8.1.8.1's activate an event handler. The listener's callback is the marker, so DOM §2.7's own rule
   against a duplicate (type, callback, capture) makes the second and later calls do nothing. */
static void handler_activate(JSContext *ctx, JSValueConst target, const char *type)
{
    add_listener_with_type(ctx, target, g_handler_marker, type, /*capture*/ false, /*once*/ false,
                           /*passive*/ -1, /*signal*/ JS_UNDEFINED);
}

/* HTML §8.1.8.1's deactivate an event handler: clears the value and removes the listener. `map` is borrowed. */
static void handler_deactivate(JSContext *ctx, JSValueConst target, JSValueConst map, const char *type)
{
    JS_SetPropertyStr(ctx, (JSValue)map, type, JS_NULL);
    remove_listener_with_type(ctx, target, g_handler_marker, type, /*capture*/ false);
}

/* HTML §8.1.8.1's determine the target of an event handler, for the attribute at index `magic`. Some handlers
   set on a body or frameset act on the Window: `load` fires there, and never at the body. Owned; JS_NULL where
   step 3 answers null, and a caller must not fall back to the element. A host that registered no terms has no
   body elements. */
static JSValue handler_determine_target(JSContext *ctx, JSValueConst target, int magic)
{
    JSValueConst global;

    DCHECK(magic >= 0 && magic < EH_COUNT, "an event handler was declared with a magic the list does not name");

    /* Step 1. */
    if (g_handler_terms == NULL || !g_handler_terms->is_body_or_frameset(ctx, target))
        return JS_DupValue(ctx, target);

    /* Step 2. A body's `onclick` is in neither set and stays on the body. */
    if (!(EH_MASK[magic] & (EH_WINDOW | EH_WINDOW_REFLECTING)))
        return JS_DupValue(ctx, target);

    /* Step 3. The body of a DOMParser document or an XMLHttpRequest's responseXML has no Window to act on. */
    if (!g_handler_terms->node_document_is_active(ctx, target))
        return JS_NULL;

    /* Step 4. */
    global = g_handler_terms->node_document_global(ctx, target);
    DCHECK(JS_IsObject(global),
           "§8.1.8.1's determine the target of an event handler reached step 4 with no relevant global object "
           "— step 3 has already established that the node document is an ACTIVE document, and an active "
           "document is the active document OF A NAVIGABLE, which has a Window");
    DCHECK(event_target_is_window(ctx, global),
           "§8.1.8.1's determine the target of an event handler answered with something that is not a Window "
           "— step 4's answer is a Document's relevant global object, and a handler registered anywhere else "
           "would be waiting on a dispatch that never visits it");
    return JS_DupValue(ctx, global);
}

/* HTML §8.1.8.1's getter of an event handler IDL attribute. A step machine, because getting the current value
   may compile a handler, which parks. The attribute's index is the magic of its args-pool entry, so one
   declaration serves them all. */
#define EHG_STAGES(X)                                                                                          \
    X(EHG_GET, "HTML §8.1.8.1 the getter of an event handler IDL attribute steps 1-3 (determine the target, "   \
               "then get the current value, whose steps 3.8-3.12 evaluate the program that produces the "       \
               "handler and therefore park)")
enum { IDL_STEP_STAGE_BASE(EHG_STAGES) EHG_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EHG_STEPS[] = { EHG_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    /* Set once the fields below hold JS_UNDEFINED, since a zeroed JSValue is the integer 0. `ehc.stage` cannot
       tell this, because it is 0 again when a compile completes. */
    uint8_t   started;
    EhCompile ehc;
    uint8_t   cphase;   /* the evaluation's call phase */
    /* Step 1's target, owned across a park. Determining it again could answer differently: a body removed
       meanwhile has no active document. */
    JSValue   target;
    JSValue   result;   /* owned until ehg_done takes it */
    JSValue   cb[2];    /* [this, func] */
    uint8_t   reporting;   /* set while step 3.7.3's report of `ehc.syntax_error` is outstanding */
    ReportExceptionWork rep;
} EhGetState;

static void ehg_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    EhGetState *s = st;
    int i;

    v->val(ctx, &s->target);
    v->val(ctx, &s->result);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
    eh_compile_visit(ctx, &s->ehc, v);
    report_exception_work_visit(ctx, &s->rep, v);
}

/* Moves the result, which had to survive a park, to the caller. */
static void ehg_done(EhGetState *s, JSValue *presult)
{
    *presult = s->result;
    s->result = JS_UNDEFINED;
}

static int ehg_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    EhGetState *s = st;
    int magic = idl_step_magic(hdr);
    JSValue h;
    int r;

    (void)argv;
    DCHECK(argc == 0, "§8.1.8.1's event handler getter was called with an argument — Web IDL §3.7.6 Attributes "
                      "mints an attribute getter with length 0 and declares no argument position for one");
    DCHECK(magic >= 0 && magic < EH_COUNT,
           "an event handler getter machine was declared over a magic the attribute list does not name");
    DCHECK(hdr->stage == EHG_GET, "§8.1.8.1's event handler getter resumed into a stage it does not have");

    if (!s->started) {
        int k;

        s->started = 1;
        s->target = s->result = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        eh_compile_init(&s->ehc);
        report_exception_work_start(&s->rep);
    }

    /* A resume continues the compile, the probe or the report that parked. Steps 1 and 2 run once. */
    if (s->reporting)
        goto report;
    if (s->ehc.stage == EHC_PARSE || s->ehc.stage == EHC_EVAL)
        goto compile;
    if (s->ehc.stage == EHC_PROBE) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        goto current;
    }

    /* Step 1. */
    s->target = handler_determine_target(ctx, hdr->this_val, magic);
    /* Step 2. */
    if (JS_IsNull(s->target)) {
        s->result = JS_NULL;
        ehg_done(s, presult);
        return JS_STEP_DONE;
    }
    /* Step 3. */
current:
    r = handler_current_run(ctx, &s->ehc, s->target, EH_TYPE[magic], &h);
    if (r)
        return r;
    if (!JS_IsUndefined(s->ehc.syntax_error)) {
        /* Step 3.7.3, then step 3.7.4's null. */
        JS_FreeValue(ctx, h);
        s->reporting = 1;
report:
        r = report_exception_run(ctx, &s->rep, s->ehc.syntax_error, cb_result, out_cb, out_argc);
        if (r > 0)
            return r;
        s->reporting = 0;
        s->result = JS_NULL;
        ehg_done(s, presult);
        return JS_STEP_DONE;
    }
    if (!handler_compile_owed(ctx, h)) {
        s->result = h;
        ehg_done(s, presult);
        return JS_STEP_DONE;
    }
    /* The record must not leave this function. Step 3.12 replaces it in the map. */
    JS_FreeValue(ctx, h);
compile:
    r = handler_compile_run(ctx, &s->ehc, &s->cphase, STEP_CB(s->cb), s->target, EH_TYPE[magic],
                            cb_result, &s->result, out_cb, out_argc);
    if (r > 0)
        return r;
    if (r < 0) {
        /* The getter throws, where a dispatch would report the exception and go on to the next listener. */
        return JS_STEP_ABRUPT;
    }
    DCHECK(JS_IsFunction(ctx, s->result),
           "§8.1.8.1 step 3's compile answered the getter with something that is not a function — step 3.12 "
           "writes a Web IDL EventHandler callback function object, and this getter hands its caller exactly "
           "what the next dispatch would invoke");
    ehg_done(s, presult);
    return JS_STEP_DONE;
}

static const IdlStepDecl EHG_DECL = {
    ehg_step, sizeof(EhGetState), ehg_visit, NULL,
    "HTML §8.1.8.1 the getter of an event handler IDL attribute", EHG_STEPS
};

/* A hook run after a handler is set, for the one attribute with a side effect: setting `onmessage` on a
   MessagePort starts the port (HTML §9.4.4 "Message ports"). The hook tests the object's brand itself. */
void event_target_set_handler_hook(void (*after_set)(JSContext *ctx, JSValueConst target, const char *name))
{
    DCHECK(after_set == NULL || g_handler_set_hook == NULL,
           "a second component claimed HTML §8.1.8.1's handler-set hook — there is ONE, and the second claim "
           "silently replaces the first");
    g_handler_set_hook = after_set;
}

/* HTML §8.1.8.1's setter of an event handler IDL attribute. The map, the listener and the hook all take the
   determined target and never `this_val`, or a body's `load` handler would be half on the body and half on the
   Window. Nothing here runs page code, so it is a plain setter body. */
static JSValue js_handler_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const char *type;
    JSValue map, target;

    DCHECK(magic >= 0 && magic < EH_COUNT, "an event handler was declared with a magic the list does not name");
    type = EH_TYPE[magic];

    /* Steps 1 and 2. */
    target = handler_determine_target(ctx, this_val, magic);
    if (JS_IsNull(target))
        return JS_UNDEFINED;

    map = handler_map(ctx, target, 1);
    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); JS_FreeValue(ctx, target); return JS_UNDEFINED; }
    /* `EventHandler` is [LegacyTreatNonObjectAsNull] (Web IDL §3.2.20 "Nullable types"), so any object is
       stored, callable or not, and a string or a number deactivates the handler. */
    if (JS_IsObject(val)) {
        JS_SetPropertyStr(ctx, map, type, JS_DupValue(ctx, val));
        handler_activate(ctx, target, type);
    } else {
        handler_deactivate(ctx, target, map, type);
    }
    /* Last, because starting a port delivers its queued messages. */
    if (g_handler_set_hook)
        g_handler_set_hook(ctx, target, EH_NAME[magic]);
    JS_FreeValue(ctx, map);
    JS_FreeValue(ctx, target);
    return JS_UNDEFINED;
}

int event_target_handler_attribute_count(void) { return EH_COUNT; }

const char *event_target_handler_attribute_at(int i)
{
    DCHECK(i >= 0 && i < EH_COUNT, "an event handler content attribute was asked for by an out-of-range index");
    return EH_NAME[i];
}

int event_target_handler_attribute_mask(int i)
{
    DCHECK(i >= 0 && i < EH_COUNT,
           "an event handler attribute's mixin mask was asked for by an out-of-range index");
    return EH_MASK[i];
}

int event_target_handler_attribute_index(const char *name, size_t name_len)
{
    int i;

    DCHECK(name != NULL || name_len == 0,
           "the event handler content attribute test was asked about a name that is a null pointer with a "
           "length — the two are one operand and a length over nothing is a read of whatever follows");
    /* ASCII case-insensitive, since setAttributeNS does not lowercase a name. */
    for (i = 0; i < EH_COUNT; i++) {
        const char *n = EH_NAME[i];
        size_t k = 0;
        while (k < name_len && n[k]) {
            char a = name[k];
            if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
            if (a != n[k]) break;
            k++;
        }
        if (k == name_len && !n[k]) return i;
    }
    return -1;
}

const char *event_target_handler_attribute_name(int index)
{
    DCHECK(index >= 0 && index < EH_COUNT, "an event handler content attribute's name was asked for no row");
    return EH_NAME[index];
}

/* Whether some element has `name` as an event handler content attribute. Not every row of EVENT_HANDLERS is one:
   `onreadystatechange` and `onloadend`, among others, are IDL attributes of interfaces that are not elements. */
bool event_target_is_handler_attribute(const char *name)
{
    int index;

    DCHECK(name != NULL, "the event handler content attribute test was asked about no name");
    index = event_target_handler_attribute_index(name, strlen(name));
    return index >= 0 && event_target_handler_attribute_on_element(index, true);
}

bool event_target_handler_attribute_on_element(int index, bool body_or_frameset)
{
    DCHECK(index >= 0 && index < EH_COUNT,
           "§8.1.8.2's content-attribute membership was asked of a row the handler list does not have");
    /* HTML §8.1.8.2: every HTML element supports the GlobalEventHandlers names, and a body or frameset the
       WindowEventHandlers names too. With `body_or_frameset` true this is the set of names that are content
       attributes of some element. */
    if (EH_MASK[index] & EH_NO_CONTENT_ATTRIBUTE) return false;
    return (EH_MASK[index] & EH_GLOBAL) != 0 || (body_or_frameset && (EH_MASK[index] & EH_WINDOW) != 0);
}

JSValue event_target_determine_handler_target(JSContext *ctx, JSValueConst exposed, int index)
{
    DCHECK(index >= 0 && index < EH_COUNT,
           "§8.1.8.1's determine the target of an event handler was asked for a row the handler list does not "
           "have");
    return handler_determine_target(ctx, exposed, index);
}

void event_target_deactivate_handler(JSContext *ctx, JSValueConst target, int index)
{
    JSValue map;

    DCHECK(index >= 0 && index < EH_COUNT,
           "§8.1.8.1's deactivate an event handler was asked for a row the handler list does not have");
    /* Without a map no handler was ever set, and making one would put a record on every element. */
    map = handler_map(ctx, target, 0);
    if (JS_IsObject(map))
        handler_deactivate(ctx, target, map, EH_TYPE[index]);
    JS_FreeValue(ctx, map);
}

void event_target_set_uncompiled_handler(JSContext *ctx, JSValueConst target, int index,
                                         const char *body, size_t body_n, JSValueConst unknown)
{
    JSValue map, rec;

    DCHECK(index >= 0 && index < EH_COUNT,
           "an internal raw uncompiled handler was set for a row the handler list does not have");
    DCHECK(body != NULL,
           "§8.1.8.1's attribute change steps reached step 5 with a null value — step 4 is what a REMOVED "
           "attribute takes and it deactivates, so a null arriving here is a caller that ran step 5 for a "
           "removal and would store a handler whose body does not exist");
    map = handler_map(ctx, target, 1);
    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return; }
    rec = uncompiled_new(ctx, body, body_n);
    if (JS_IsException(rec)) { JS_FreeValue(ctx, map); return; }
    handler_set_attacker_text(ctx, rec, attribute_attacker_text(ctx, body, body_n, unknown));
    /* Step 5.5, which replaces whatever the entry held, a callback included. */
    JS_SetPropertyStr(ctx, map, EH_TYPE[index], rec);
    /* Step 5.6. */
    handler_activate(ctx, target, EH_TYPE[index]);
    JS_FreeValue(ctx, map);
}

/* Declares both accessors of each attribute. The getter is a step machine because it may compile the handler.
   The setter's value is declared IDL_ANY, and js_handler_set applies `EventHandler`'s conversion, which is only
   a test for an object. */
static void handler_declare_members(JSContext *ctx)
{
    int i;

    for (i = 0; i < EH_COUNT; i++) {
        g_handler_get_id[i] = idl_getter_id_step(ctx, &EHG_DECL, i);
        g_handler_set_id[i] = idl_setter_id(ctx, IDL_ANY, /*null_to_empty*/ false, js_handler_set, i);
        /* Each slot is registered, because event_target_free resets only what is. */
        agent_state_id("event_target", &g_handler_get_id[i],
                       "HTML §8.1.8.1's event handler IDL attribute getter machine, one per attribute");
        agent_state_id("event_target", &g_handler_set_id[i],
                       "HTML §8.1.8.1's event handler IDL attribute setter, one per attribute");
    }
}

/* Asserts that every bit of an install's mask is carried by some row. A bit that no row carries would install
   nothing and report nothing. The message prints the stray bits in decimal, as event_target.h's enum spells them. */
#if APICLIENT_DEV
static void eh_assert_mask_named(int mask)
{
    int carried = 0, i;

    for (i = 0; i < EH_COUNT; i++)
        carried |= EH_MASK[i];
    DCHECK(mask != 0,
           "event handlers were installed with a mask naming no mixin at all — a mask IS the set an "
           "interface's IDL declares, and an interface that declares no event handler does not reach this "
           "entry, so a zero is a caller that computed a set and got nothing rather than one that wanted "
           "nothing");
    DCHECKF((mask & ~carried) == 0,
            "event handlers were installed with mask %d, whose bits %d are carried by no row of this file's "
            "handler list — every member those bits name is silently NOT installed, and this call returns "
            "exactly as a successful one does. Grep event_target.h's bit enum for that decimal literal: "
            "either the bit was added to the enum and the rows it is meant to select were never given it, or "
            "the caller names a bit whose rows have gone",
            mask, mask & ~carried);
}
#define EH_ASSERT_MASK_NAMED(m) eh_assert_mask_named(m)
#else
#define EH_ASSERT_MASK_NAMED(m) ((void)0)
#endif

void event_target_install_handlers_at(JSContext *ctx, JSValueConst target, int mask,
                                      const char *at_file, int at_line)
{
    int i;

    DCHECK(JS_IsObject(target), "event handlers were installed on something that is not an object");
    EH_ASSERT_MASK_NAMED(mask);
    for (i = 0; i < EH_COUNT; i++) {
        if (!(EH_MASK[i] & mask))
            continue;
        DCHECK(g_handler_get_id[i] >= 0 && g_handler_set_id[i] >= 0,
               "an event handler attribute was installed before event_target_init declared its accessors");
        /* The caller's file and line, so that an assert names the interface and not this loop. */
        idl_install_accessor_step_at(ctx, target, EH_NAME[i], g_handler_get_id[i], g_handler_set_id[i],
                                     at_file, at_line);
    }
}

/* A copy of the target's listener records for `type`, which DOM §2.9's invoke walks, so a listener added during
   the walk does not run. Owned. The walk itself resolves handler markers and filters by phase. */
static JSValue listener_snapshot(JSContext *ctx, JSValueConst target, const char *type)
{
    JSValue arr = listener_list(ctx, target, type, 0), copy = JS_NewArray(ctx);
    uint32_t len, i, k = 0;

    if (!JS_IsArray(arr)) { JS_FreeValue(ctx, arr); return copy; }
    len = arr_len(ctx, arr);
    for (i = 0; i < len; i++)
        et_list_put(ctx, copy, k++, JS_GetPropertyUint32(ctx, arr, i));
    JS_FreeValue(ctx, arr);
    return copy;
}

/* Whether the record holds an event handler's place in the list. */
static bool rec_is_handler(JSContext *ctx, JSValueConst rec)
{
    JSValue cb = rec_cb(ctx, rec);
    bool is = JS_VALUE_GET_PTR(cb) == JS_VALUE_GET_PTR(g_handler_marker);

    JS_FreeValue(ctx, cb);
    return is;
}

/* Whether the target's event handler for `type` has a value other than null, compiled or not. */
static bool handler_is_set(JSContext *ctx, JSValueConst target, JSValueConst type)
{
    JSValue map = handler_map(ctx, target, 0), h = JS_UNDEFINED;
    const char *t = event_type_cstr(ctx, type);
    bool set;

    if (JS_IsObject(map) && t) h = JS_GetPropertyStr(ctx, map, t);
    set = JS_IsObject(h);
    JS_FreeValue(ctx, h);
    if (t) JS_FreeCString(ctx, t);
    JS_FreeValue(ctx, map);
    return set;
}

/* DOM §2.9 invoke step 11's table: the legacy event type of `type`, or NULL. `mousewheel` is not in the table:
   Chrome 159.0.8154.112 fires it at a target of a trusted `wheel` that has no `wheel` listener, as the step does for
   its four. */
static const char *legacy_event_type_named(const char *type)
{
    static const struct { const char *type, *legacy; } LEGACY[] = {
        { "animationend", "webkitAnimationEnd" },
        { "animationiteration", "webkitAnimationIteration" },
        { "animationstart", "webkitAnimationStart" },
        { "transitionend", "webkitTransitionEnd" },
        { "wheel", "mousewheel" },
    };
    size_t i;

    for (i = 0; i < sizeof LEGACY / sizeof LEGACY[0]; i++)
        if (!strcmp(type, LEGACY[i].type)) return LEGACY[i].legacy;
    return NULL;
}

static const char *legacy_event_type(JSContext *ctx, JSValueConst type)
{
    const char *t = event_type_cstr(ctx, type), *legacy = t != NULL ? legacy_event_type_named(t) : NULL;

    if (t) JS_FreeCString(ctx, t);
    return legacy;
}

/* DOM §2.9's inner invoke removes a `once` listener before calling it: from the live list, not from the copy
   that the walk is reading. */
static void listener_remove_record(JSContext *ctx, JSValueConst target, const char *type, JSValueConst rec)
{
    JSValue map = listener_map(ctx, target, 0), arr, kept;
    uint32_t len, i, k = 0;

    if (!JS_IsObject(map)) { JS_FreeValue(ctx, map); return; }
    arr = JS_GetPropertyStr(ctx, map, type);
    if (!JS_IsArray(arr)) { JS_FreeValue(ctx, arr); JS_FreeValue(ctx, map); return; }
    len = arr_len(ctx, arr);
    kept = JS_NewArray(ctx);
    for (i = 0; i < len; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, arr, i);
        if (JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(rec)) { listener_mark_removed(ctx, e); JS_FreeValue(ctx, e); }
        else et_list_put(ctx, kept, k++, e);
    }
    JS_SetPropertyStr(ctx, map, type, kept);
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, map);
}

/* HTML §6.5's click in progress flag. An absent slot is an unset flag. Read as an own slot, as in listener_map. */
static bool click_in_progress(JSContext *ctx, JSValueConst el)
{
    JSAtom k;
    JSValue v;
    bool set;

    DCHECK(g_ready, "HTML §6.5's click in progress flag was read before event_target_init minted its key");
    k = JS_ValueToAtom(ctx, g_click_flag_key);
    CHECK(k != JS_ATOM_NULL, "HTML §6.5's click in progress flag key could not be interned");
    if (JS_GetOwnSlot(ctx, &v, el, k) <= 0)
        v = JS_FALSE;
    JS_FreeAtom(ctx, k);
    set = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    return set;
}

/* Sets or unsets the flag with a property definition, which the flow's delta captures. Writable, because it is
   written again at every click. */
static void click_in_progress_set(JSContext *ctx, JSValueConst el, bool on)
{
    JSAtom k;
    int ok;

    DCHECK(g_ready, "HTML §6.5's click in progress flag was written before event_target_init minted its key");
    k = JS_ValueToAtom(ctx, g_click_flag_key);
    CHECK(k != JS_ATOM_NULL, "HTML §6.5's click in progress flag key could not be interned");
    ok = JS_DefinePropertyValue(ctx, (JSValue)el, k, JS_NewBool(ctx, on),
                                JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    JS_FreeAtom(ctx, k);
    DCHECK(ok > 0,
           "HTML §6.5's click in progress flag would not stick to the element. The only way a define of a "
           "configurable own slot is refused is a target that is NOT EXTENSIBLE, which a page reaches with "
           "Object.preventExtensions/seal/freeze on an element — so what is missing is internal slots that "
           "survive it, which this engine models as own properties throughout (the listener map and "
           "§4.10.21.1's custom validity message have the same shape). Build that, or a sealed element's "
           "step 3 never sets the guard step 2 reads, and a click handler calling click() recurses without "
           "end");
}

/* DOM §2.9 "Dispatching events", as a step machine. dispatchEvent returns whether a listener canceled the
   event, so each listener has to finish before the walk goes on: it is a call request that the machine parks
   on, and the listener runs as ordinary preemptible page code.

   DISPATCH_ARG is dispatchEvent, CLICK_SYNTH is HTML §6.5's click() and DISPATCH_PAIR is an event the engine
   fires. CLICK_SIMULATED fires the engine's click under click()'s steps 1 to 3 and 5, as Chromium's
   Element::DispatchSimulatedClick does. */
enum { DISPATCH_ARG = 0, CLICK_SYNTH = 1, DISPATCH_PAIR = 2, CLICK_SIMULATED = 3 };

/* It rests between the ancestors of the path walk, inside a listener, and inside the activation behavior. */
#define DISPATCH_STAGES(X) \
    X(DISPATCH_INIT, "HTML §6.5 Activation behavior of elements' click() steps 1-3 for a synthetic click (the " \
                     "disabled-form-control return, the click in progress flag's test and set), Web IDL " \
                     "§3.2.15 Interface types' conversion of the `Event event` argument, DOM §2.7 " \
                     "Interface EventTarget's dispatchEvent(event) method steps 1-2 (its two-condition " \
                     "InvalidStateError, and isTrusted), then DOM §2.9 dispatch steps 1-6.8 (the dispatch " \
                     "flag, the target override, the relatedTarget retargeted against the target and the " \
                     "step 6 condition it decides, the target's own path item, whether the target is the " \
                     "activation target, whether it is an assigned slottable, and the first get the parent)") \
    X(DISPATCH_PATH, "DOM §2.9 dispatch steps 6.9-6.11 (walk get the parent, appending an event path ITEM per " \
                     "ancestor — retargeting the target, the relatedTarget and the touch targets at each " \
                     "shadow boundary and recording the closed-tree flags — one parent per yield, because the " \
                     "tree is the page's size)") \
    X(DISPATCH_CAPTURE, "DOM §2.9 dispatch step 6.13 (invoke each path item in REVERSE order with phase " \
                        "\"capturing\" — parked on the listener being called)") \
    X(DISPATCH_BUBBLE, "DOM §2.9 dispatch step 6.14 (invoke each path item in order with phase \"bubbling\" — " \
                       "parked on the listener being called)") \
    X(DISPATCH_ACTIVATION, "DOM §2.9 dispatch step 12.1 (the activation target's activation behaviour, run " \
                           "after the whole walk and only when nothing cancelled)")
enum { DISPATCH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DISPATCH_STEPS[] = { DISPATCH_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct JSDispatchState {
    JSStepHdr hdr;       /* first: the driver writes through it */
    uint8_t   cphase;    /* the listener call's phase */
    uint32_t  i, n;      /* the listener being called, and how many there are */
    uint32_t  ti, tn;    /* the position in the current pass, and the path's length */
    /* §2.9 step 6.4's isActivationEvent */
    uint8_t   is_activation;
    /* The element whose click in progress flag this machine set and has still to unset (HTML §6.5's click()
       step 5), or undefined. */
    JSValue   click_el;
    /* The activation behavior's resume point and the host request it waits on. A call it parks on uses `cb` and
       `cphase`, which the walk no longer needs by step 12.1. */
    uint8_t   aphase;
    uint8_t   uaphase;   /* the behavior's user activation question (user_activation.h) */
    uint32_t  areq;
    /* The listener's `passive`, kept to lower the event's in passive listener flag after the call. */
    uint8_t   in_passive;
    /* §2.9 invoke's invocationTargetInShadowTree, for every listener of the path item. */
    uint8_t   in_shadow_tree;
    /* §2.9 inner invoke's currentEvent: the Window's current event, restored after the listener. Owned. */
    JSValue   cur_event_saved;
    /* Set while the `handleEvent` lookup on a callback interface object is outstanding; the lookup runs page code. */
    uint8_t   lphase;
    /* Set while the report of a listener's exception is outstanding. It fires an `error` event, which runs page
       code. */
    uint8_t   reporting;
    /* For a handler marker, the event handler processing algorithm (HTML §8.1.8.1): the attribute's index, or
       -1 for an ordinary listener, and the algorithm's record, whose stage is non-zero while the handler's body
       or the conversion of its return value is outstanding. */
    int16_t   eh_index;
    EventHandlerWork eh;
    /* The compile of a markup handler, outstanding before the handler can be invoked. */
    EhCompile ehc;
    /* §2.9 step 6.7's slot-in-closed-tree and step 6.10's clearTargets. */
    uint8_t   slot_in_closed_tree;
    uint8_t   clear_targets;
    ReportExceptionWork rep;
    JSValue   exc;       /* the listener's exception, during its report (owned) */
    JSValue   lcb;       /* the callback, during its operation lookup (owned) */
    JSValue   type;      /* the event's type (owned) */
    JSValue   path;      /* the event path, a list of items (owned) */
    JSValue   cur;       /* the target whose listeners run, and the frontier while step 6.9 builds the path (owned) */
    /* §2.9's `target`, which step 6.9.8.1 moves to the parent when the walk leaves a shadow tree; `cur` is
       where the walk is. Owned. */
    JSValue   tgt;
    /* §2.9 step 6.6's slottable: the node whose assigned slot is the next parent, or null. Owned. */
    JSValue   slottable;
    /* §2.9's activation target: the first path entry, from the target outward, with an activation behavior. Owned. */
    JSValue   act;
    JSValue   act_pre;   /* what the target's legacy-pre-activation behavior left for step 12 (owned) */
    /* §2.9's inner invoke: the current path item's, its `found`, and invoke step 11's originalEventType while the
       item's second inner invoke runs under the legacy type (owned), or undefined. */
    uint8_t   invoking;
    uint8_t   found;
    JSValue   original_type;
    JSValue   arr;       /* the copy of `cur`'s listener list (owned) */
    JSValue   ev;        /* the event (owned) */
    JSValue   result;    /* !canceled (owned) */
    /* The call request: [this, callee, arguments]. Seven, because `window.onerror` takes five arguments. */
    JSValue   cb[7];
} JSDispatchState;

/* Every value the state owns, its sub-records' included. What it leaves out are cursors and flags, as the
   definitions' plain_rest declares. */
static void js_dispatch_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSDispatchState *s = st;
    int k;
    v->val(ctx, &s->path);
    v->val(ctx, &s->type);
    v->val(ctx, &s->lcb);
    v->val(ctx, &s->exc);
    report_exception_work_visit(ctx, &s->rep, v);
    event_handler_work_visit(ctx, &s->eh, v);
    eh_compile_visit(ctx, &s->ehc, v);
    v->val(ctx, &s->cur);
    v->val(ctx, &s->tgt);
    v->val(ctx, &s->slottable);
    v->val(ctx, &s->act);
    v->val(ctx, &s->act_pre);
    v->val(ctx, &s->original_type);
    v->val(ctx, &s->arr);
    v->val(ctx, &s->ev);
    v->val(ctx, &s->result);
    v->val(ctx, &s->click_el);
    v->val(ctx, &s->cur_event_saved);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

/* HTML §6.5's click() step 5, which unsets the click in progress flag on either completion of the dispatch. The
   release of a parked flow runs neither: its flag is in its own delta and goes with it. */
static void js_dispatch_onerror(JSContext *ctx, void *st)
{
    JSDispatchState *s = st;

    if (JS_IsObject(s->click_el))
        click_in_progress_set(ctx, s->click_el, false);
}

static JSValue js_dispatch_fini(JSContext *ctx, void *st, bool take_result)
{
    JSDispatchState *s = st;
    JSValue r = take_result ? s->result : JS_UNDEFINED;

    if (take_result) s->result = JS_UNDEFINED;
    if (take_result) js_dispatch_onerror(ctx, st);
    return r;
}

/* DOM §2.9's get the parent. Owned. Null for a target that is in no tree, and for every target of a host
   without one. */
static JSValue dispatch_get_parent(JSContext *ctx, JSValueConst target, JSValueConst ev)
{
    JSValue parent;

    if (!g_tree)
        return JS_NULL;
    parent = g_tree->get_parent(ctx, target, ev);
    if (JS_IsNull(parent) && g_object_parent) parent = g_object_parent(ctx, target);
    DCHECK(JS_IsNull(parent) || JS_IsObject(parent),
           "§2.9's get the parent answered with something that is not an EventTarget and is not null — the "
           "walk appends whatever it is handed to the event path and then invokes listeners on it");
    return parent;
}

/* The tree questions below, each answered for a host without a tree too: nothing there is a Window, a slot or a
   shadow root. */
static bool dispatch_is_window(JSContext *ctx, JSValueConst t)
{
    return g_tree != NULL && g_tree->is_window(ctx, t);
}

/* Whether this realm's global is a Window, which has a current event (§2.9 inner invoke steps 2.10 and 2.15). */
static bool dispatch_global_is_window(JSContext *ctx)
{
    JSValue g = JS_GetGlobalObject(ctx);
    bool w = dispatch_is_window(ctx, g);

    JS_FreeValue(ctx, g);
    return w;
}

/* DOM §2.9's inner invoke step 2.15, for a listener that returned and for one that threw. It may run twice for
   one listener, so it does not consume the saved value. */
static void dispatch_restore_current_event(JSContext *ctx, JSDispatchState *s)
{
    if (dispatch_global_is_window(ctx))
        current_event_set(ctx, s->cur_event_saved);
}

/* DOM §2.9's inner invoke steps 2.6 to 2.8: whether the target's or the listener's global is a Window whose
   document is not fully active. A listener has a global only if it is an ordinary function, whose [[Realm]] is
   read (Web IDL §3.1 "JavaScript environment"); `callback` is JS_UNDEFINED for a handler.

   Named residual. Not covered: a target that is not a node (a Window, an XMLHttpRequest, a MessagePort), which
   is taken to be of the dispatching realm. Next diff builds: a platform object's relevant realm, read from the
   object. Absence shows as: a listener on such a target of a detached document runs when another realm's
   dispatchEvent is called on it. */
static bool dispatch_listener_global_inactive(JSContext *ctx, JSValueConst current_target, JSValueConst callback)
{
    JSContext *target_realm, *listener_realm = NULL;

    if (g_tree == NULL) return false;
    target_realm = g_tree->node_document_realm(current_target);
    if (target_realm == NULL) target_realm = ctx;
    if (JS_IsFunction(ctx, callback) && !JS_IsProxy(callback) &&
        JS_GetClassID(callback) != JS_CLASS_BOUND_FUNCTION && JS_GetClassID(callback) != JS_CLASS_WRAPPED_FUNCTION) {
        listener_realm = JS_GetFunctionRealm(ctx, callback);
        DCHECK(listener_realm != NULL,
               "a non-exotic function's [[Realm]] read threw — GetFunctionRealm throws only at a revoked proxy");
    }
    return g_tree->global_not_fully_active(target_realm) ||
           (listener_realm != NULL && g_tree->global_not_fully_active(listener_realm));
}

static bool dispatch_is_slot(JSContext *ctx, JSValueConst t)
{
    return g_tree != NULL && g_tree->is_slot(ctx, t);
}

/* Whether a bubbling event of `type` stops at path entry `item`: a `submit` or `reset`, and a form. */
static bool dispatch_stops_at_form(JSContext *ctx, JSValueConst type, JSValueConst item)
{
    const char *t = event_type_cstr(ctx, type);
    bool form = false;
    JSValue at;

    if (t && g_tree && (!strcmp(t, "submit") || !strcmp(t, "reset"))) {
        at = event_path_invocation_target(ctx, item);
        form = g_tree->is_form(ctx, at);
        JS_FreeValue(ctx, at);
    }
    if (t) JS_FreeCString(ctx, t);
    return form;
}

static bool dispatch_is_assigned_slottable(JSContext *ctx, JSValueConst t)
{
    return g_tree != NULL && g_tree->is_assigned_slottable(ctx, t);
}

/* Whether `t` is a closed shadow root. */
static bool dispatch_is_closed_shadow_root(JSContext *ctx, JSValueConst t)
{
    return g_tree != NULL && g_tree->shadow_root_mode(ctx, t) == EVENT_TREE_SHADOW_CLOSED;
}

/* Whether the root of `t` is a shadow root, and with `want_closed` a closed one. */
static bool dispatch_root_is_shadow_root(JSContext *ctx, JSValueConst t, bool want_closed)
{
    JSValue root;
    int mode;

    if (!g_tree)
        return false;
    root = g_tree->root(ctx, t);
    mode = g_tree->shadow_root_mode(ctx, root);
    JS_FreeValue(ctx, root);
    return want_closed ? mode == EVENT_TREE_SHADOW_CLOSED : mode != EVENT_TREE_NOT_SHADOW_ROOT;
}

/* Whether both are the same object. Two nulls are not the same target. */
static bool same_target(JSValueConst a, JSValueConst b)
{
    return JS_IsObject(a) && JS_IsObject(b) && JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(b);
}

/* DOM §4.8 "Interface ShadowRoot"'s retargeting algorithm. See event_target.h. It loops because shadow trees nest. */
JSValue event_target_retarget(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue cur, broot;
    bool b_is_node;

    DCHECK(JS_IsObject(a) || JS_IsNull(a),
           "§4.8's retargeting was given an A that is not a potential event target — the answer is handed to a "
           "listener as `event.relatedTarget`, and undefined is neither an EventTarget nor null");
    DCHECK(JS_IsObject(b) || JS_IsNull(b),
           "§4.8's retargeting was given a B that is not a potential event target — B is who A is about to be "
           "made visible to, and step 1's third disjunct asks whether B is a node");
    cur = JS_DupValue(ctx, a);
    if (!g_tree)
        return cur;
    /* A node is the only thing with a root. */
    broot = g_tree->root(ctx, b);
    b_is_node = !JS_IsNull(broot);
    JS_FreeValue(ctx, broot);
    for (;;) {
        JSValue root, host;

        root = g_tree->root(ctx, cur);
        /* A is not a node. */
        if (JS_IsNull(root)) {
            JS_FreeValue(ctx, root);
            return cur;
        }
        /* A is in no shadow tree. */
        if (g_tree->shadow_root_mode(ctx, root) == EVENT_TREE_NOT_SHADOW_ROOT) {
            JS_FreeValue(ctx, root);
            return cur;
        }
        /* B is inside A's shadow tree, or in one below it. */
        if (b_is_node && g_tree->is_shadow_including_inclusive_ancestor(ctx, root, b)) {
            JS_FreeValue(ctx, root);
            return cur;
        }
        /* Step 2: A becomes its root's host. */
        DCHECK(g_tree->shadow_host != NULL,
               "§4.8's retargeting has to climb from a shadow root to its HOST and the DOM registered no "
               "`shadow_host` in its EventTargetTree — BUILD IT: dom/node.c's NODE_EVENT_TREE must answer §4.8's "
               "host the way it already answers `root` and `shadow_root_mode`, by wrapping "
               "shadow_root_host(node_of(target)) and answering JS_NULL for anything that is not a shadow root. "
               "Until it does, an event whose relatedTarget or touch target is inside a shadow tree has no "
               "object to be retargeted TO, and this is the step that would have to invent one");
        host = g_tree->shadow_host(ctx, root);
        JS_FreeValue(ctx, root);
        DCHECK(JS_IsObject(host),
               "§4.8's retargeting climbed to a shadow root's host and the tree answered with none — §4.8's "
               "attach a shadow root gives every shadow root a host, so a null here is a shadow root whose host "
               "the tree lost, and the object it was hiding would be reported as null");
        JS_FreeValue(ctx, cur);
        cur = host;
    }
}

/* Whether `v` implements EventTarget (Web IDL §3.2.15 "Interface types"): this realm's EventTarget.prototype is
   on its prototype chain. */
bool event_target_is_value(JSContext *ctx, JSValueConst v)
{
    JSValue p, target;
    bool ok = false;

    /* A Proxy implements no interface, and reading its prototype would run a page trap. */
    if (!JS_IsObject(v) || JS_IsProxy(v))
        return false;
    target = event_target_proto(ctx);
    p = JS_GetPrototype(ctx, v);
    while (JS_IsObject(p) && !JS_IsProxy(p)) {
        JSValue next;
        if (JS_VALUE_GET_PTR(p) == JS_VALUE_GET_PTR(target)) { ok = true; break; }
        next = JS_GetPrototype(ctx, p);
        JS_FreeValue(ctx, p);
        p = next;
    }
    JS_FreeValue(ctx, p);
    JS_FreeValue(ctx, target);
    return ok;
}

/* The `EventTarget?` member of a converted dictionary, owned: null where the page gave no dictionary or no
   member. The declaration has already checked the interface. */
JSValue event_target_nullable_of_dict(JSContext *ctx, JSValueConst init, const char *member)
{
    JSValue v;

    DCHECK(member != NULL && *member,
           "an `EventTarget?` member was read off a converted dictionary with no member name — the name is "
           "what identifies the declaration a wrong shape would have to be fixed at");
    v = idl_dict_get(ctx, init, member);
    if (JS_IsUndefined(v)) {
        JS_FreeValue(ctx, v);
        return JS_NULL;
    }
    /* An unknown crosses the declaration unconverted. */
    IDL_DCHECK_MEMBER(JS_IsNull(v) || event_target_is_value(ctx, v), v, member,
                      "`EventTarget?` with a `= null` default — UI Events §3.3.1.2 FocusEventInit and Pointer "
                      "Events 4 §11.1 MouseEvent interface each write `EventTarget? relatedTarget = null` — "
                      "branded per member by IdlDictMember::iface_is over IDL_INTERFACE_NULLABLE");
    return v;
}

/* DOM §2.9 steps 6.1, 6.2, 6.9.4 and 6.9.5: the event's touch targets, each retargeted against `against`, in a
   new list. An empty list is JS_NULL. Owned. */
static JSValue dispatch_retarget_touch_targets(JSContext *ctx, JSValueConst ev, JSValueConst against)
{
    JSValue list = event_touch_target_list(ctx, ev), out;
    uint32_t i, n;

    if (!JS_IsArray(list)) {
        JS_FreeValue(ctx, list);
        return JS_NULL;
    }
    n = arr_len(ctx, list);
    out = JS_NewArray(ctx);
    CHECK(!JS_IsException(out), "§2.9's retargeted touch target list could not be allocated");
    for (i = 0; i < n; i++) {
        JSValue t = JS_GetPropertyUint32(ctx, list, i);

        et_list_put(ctx, out, i, event_target_retarget(ctx, t, against));
        JS_FreeValue(ctx, t);
    }
    JS_FreeValue(ctx, list);
    return out;
}

/* §2.9 step 6.9.6: whether the target's root is a shadow-including inclusive ancestor of `parent`. True for a parent
   that is not a node: DOM's steps would make it the event's target, and Chrome 159.0.8154.112 keeps an Indexed
   Database request as the target of an `error` event at its transaction and connection. */
static bool dispatch_target_root_contains(JSContext *ctx, JSValueConst target, JSValueConst parent)
{
    JSValue root;
    bool contains;

    if (!g_tree)
        return false;
    root = g_tree->root(ctx, parent);
    if (JS_IsNull(root))
        return true;
    JS_FreeValue(ctx, root);
    root = g_tree->root(ctx, target);
    contains = g_tree->is_shadow_including_inclusive_ancestor(ctx, root, parent);
    JS_FreeValue(ctx, root);
    return contains;
}

/* The event of HTML §6.5's click() step 4, made by §8.1.8.3 "Event firing"'s fire a synthetic pointer event
   steps 1 to 8. `view` is the Window of the target's node document, or null. */
static JSValue dispatch_synthetic_click(JSContext *ctx, JSValueConst target)
{
    /* borrowed from its realm */
    JSValueConst view = g_handler_terms == NULL ? JS_NULL
                                                : g_handler_terms->node_document_global(ctx, target);

    return pointer_event_new_synthetic(ctx, "click", view, true);
}

static int js_dispatch_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSDispatchState *s = st;
    /* Set here because the re-entry gotos jump past their assignments. */
    JSValue fn = JS_UNDEFINED, ignored = JS_UNDEFINED, activation_in = JS_UNDEFINED;
    /* False only when a handler's compile failed. */
    int invoked = 1;
    int r;

    if (s->hdr.stage == DISPATCH_INIT) {
        JSValueConst target;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->path = s->type = s->lcb = s->exc = s->cur = s->act = s->arr = s->ev = s->result = JS_UNDEFINED;
        s->tgt = s->slottable = s->click_el = JS_UNDEFINED;
        s->cur_event_saved = s->act_pre = s->original_type = JS_UNDEFINED;
        {
            int k;
            STEP_CB_FOREACH(s->cb, k)
                s->cb[k] = JS_UNDEFINED;
        }
        report_exception_work_start(&s->rep);
        event_handler_work_start(&s->eh);
        eh_compile_init(&s->ehc);
        s->eh_index = -1;
        /* dispatchEvent and click() have the target as their receiver. An event the engine fires has both as
           arguments. */
        target = (s->hdr.arg == DISPATCH_PAIR || s->hdr.arg == CLICK_SIMULATED)
                     ? step_arg(&s->hdr, 0) : event_target_receiver(ctx, s->hdr.this_val);
        /* HTML §6.5's click() steps 1 to 3. Every exit returns undefined to the page, or the result would tell
           it whether an element is disabled. */
        if (s->hdr.arg == CLICK_SYNTH || s->hdr.arg == CLICK_SIMULATED) {
            /* Step 1. A host that registered no test has no form controls. */
            if (g_is_disabled_form_control != NULL && g_is_disabled_form_control(ctx, target))
                return JS_STEP_DONE;
            /* Step 2, which is what ends a handler that clicks its own element. */
            if (click_in_progress(ctx, target))
                return JS_STEP_DONE;
            /* Step 3, with step 5's debt recorded in `click_el`. */
            click_in_progress_set(ctx, target, true);
            s->click_el = JS_DupValue(ctx, target);
        }
        s->ev = (s->hdr.arg == CLICK_SYNTH)
                    ? dispatch_synthetic_click(ctx, target)
                    : JS_DupValue(ctx, step_arg(&s->hdr, s->hdr.arg == DISPATCH_ARG ? 0 : 1));
        /* Only making the click can throw; the other two take an argument. */
        if (JS_IsException(s->ev))
            return JS_STEP_ABRUPT;
        /* The argument's conversion to Event (Web IDL §3.2.15 "Interface types"). */
        if (!event_is(ctx, s->ev)) {
            JS_ThrowTypeError(ctx, "dispatchEvent requires an Event");
            return JS_STEP_ABRUPT;
        }
        /* DOM §2.7's dispatchEvent(event) step 1, with one message for each of its two conditions. */
        if (event_dispatch_flag(ctx, s->ev)) {
            JS_ThrowDOMException(ctx, "InvalidStateError", "the event is already being dispatched");
            return JS_STEP_ABRUPT;
        }
        if (!event_initialized(ctx, s->ev)) {
            JS_ThrowDOMException(ctx, "InvalidStateError",
                                 "the event was created by createEvent and never initialised");
            return JS_STEP_ABRUPT;
        }
        /* §2.9 step 1. */
        event_set_dispatch_flag(ctx, s->ev, true);
        /* §2.7's dispatchEvent(event) step 2, which HTML's click() asks for too. An event the engine fires
           stays trusted. */
        if (s->hdr.arg == DISPATCH_ARG || s->hdr.arg == CLICK_SYNTH)
            event_set_trusted(ctx, s->ev, false);
        s->type = event_type(ctx, s->ev);
        s->clear_targets = 0;         /* step 5 */
        {
            /* Step 4. */
            JSValue er = event_related_target(ctx, s->ev);
            JSValue related = event_target_retarget(ctx, er, target);
            /* Step 6. A `mouseover` whose relatedTarget retargets to the target itself does not fire there, since
               for that element the pointer never left; an event dispatched at its own relatedTarget does. */
            bool suppressed = same_target(target, related) && !same_target(target, er);
            JSValue touch = suppressed ? JS_NULL : dispatch_retarget_touch_targets(ctx, s->ev, target);

            JS_FreeValue(ctx, er);
            if (suppressed) {
                /* Both passes find an empty path and fall through to step 7. */
                s->tn = s->ti = s->n = s->i = 0;
                STEP_GOTO(s->hdr.stage, DISPATCH_CAPTURE, &s->aphase, &s->cphase, &s->hdr.get_phase, NULL);
            } else {
                /* Step 6.3. The path belongs to the event, since composedPath reads it. Step 2's targetOverride
                   is the target unless the fire gives another: HTML gives the document for `pagehide`,
                   `pageshow`, `unload` and `beforeunload`. */
                JSValueConst given = step_arg(&s->hdr, 2);
                JSValueConst override = JS_IsUndefined(given) ? target : given;

                s->path = event_path_new(ctx);
                event_path_append(ctx, s->path, target,
                                  dispatch_root_is_shadow_root(ctx, target, /*want_closed*/ false),
                                  override, related, touch,
                                  dispatch_is_closed_shadow_root(ctx, target), /*slotInClosedTree*/ false);
                s->tn = event_path_length(ctx, s->path);
                event_set_path(ctx, s->ev, s->path);
                /* Step 6.4. A plain `new Event("click")` is no activation event. PointerEvent, DragEvent and
                   WheelEvent pass mouse_event_is. */
                s->is_activation = mouse_event_is(ctx, s->ev) && event_type_is(ctx, s->ev, "click");
                /* Step 6.5. */
                if (s->is_activation && g_activation && g_activation->has(ctx, target))
                    s->act = JS_DupValue(ctx, target);
                /* Step 6.6. */
                if (dispatch_is_assigned_slottable(ctx, target))
                    s->slottable = JS_DupValue(ctx, target);
                s->slot_in_closed_tree = 0;   /* step 6.7 */
                /* Step 6.8 starts the walk: `cur` is the walk's frontier and `tgt` its target */
                s->cur = JS_DupValue(ctx, target);
                s->tgt = JS_DupValue(ctx, target);
                STEP_GOTO(s->hdr.stage, DISPATCH_PATH, &s->aphase, &s->cphase, &s->hdr.get_phase, NULL);
            }
            JS_FreeValue(ctx, related);
            JS_FreeValue(ctx, touch);
        }
    }

    if (s->hdr.stage == DISPATCH_PATH) {
        /* Step 6.9, one parent for each yield, because the tree is as large as the page makes it. */
        JSValue parent;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        parent = dispatch_get_parent(ctx, s->cur, s->ev);
        JS_FreeValue(ctx, s->cur);
        s->cur = parent;
        if (JS_IsObject(parent)) {
            /* Step 6.9.1: the parent is the slot the previous entry is assigned to. */
            if (JS_IsObject(s->slottable)) {
                DCHECK(dispatch_is_slot(ctx, parent),
                       "§2.9 step 6.9.1: the previous path entry is an ASSIGNED slottable, so §4.4's get the "
                       "parent must have answered with its assigned slot — a parent that is not a slot means "
                       "the two algorithms disagree about what `assigned` means");
                JS_FreeValue(ctx, s->slottable);
                s->slottable = JS_UNDEFINED;
                if (dispatch_root_is_shadow_root(ctx, parent, /*want_closed*/ true))
                    s->slot_in_closed_tree = 1;
            }
            /* Step 6.9.2. */
            if (dispatch_is_assigned_slottable(ctx, parent))
                s->slottable = JS_DupValue(ctx, parent);
            /* Steps 6.9.3 to 6.9.5, whose results differ from one ancestor to the next. */
            {
                JSValue er = event_related_target(ctx, s->ev);
                JSValue related = event_target_retarget(ctx, er, parent);
                JSValue touch = dispatch_retarget_touch_targets(ctx, s->ev, parent);
                bool ended = false;

                JS_FreeValue(ctx, er);
                if (dispatch_is_window(ctx, parent) || dispatch_target_root_contains(ctx, s->tgt, parent)) {
                    /* Step 6.9.6: still in the target's tree, so the entry gets no target of its own. An
                       ancestor becomes the activation target only for an event that bubbles. */
                    if (s->is_activation && !JS_IsObject(s->act) && event_bubbles(ctx, s->ev) &&
                        g_activation && g_activation->has(ctx, parent))
                        s->act = JS_DupValue(ctx, parent);
                    event_path_append(ctx, s->path, parent,
                                      dispatch_root_is_shadow_root(ctx, parent, /*want_closed*/ false),
                                      JS_NULL, related, touch,
                                      dispatch_is_closed_shadow_root(ctx, parent), s->slot_in_closed_tree);
                } else if (same_target(parent, related)) {
                    /* Step 6.9.7 ends the walk without appending the relatedTarget. */
                    ended = true;
                } else {
                    /* Step 6.9.8: `parent` is a shadow host, which this entry and the ones outside it report as
                       the target. It can become the activation target even for an event that does not bubble. */
                    JS_FreeValue(ctx, s->tgt);
                    s->tgt = JS_DupValue(ctx, parent);
                    if (s->is_activation && !JS_IsObject(s->act) && g_activation &&
                        g_activation->has(ctx, parent))
                        s->act = JS_DupValue(ctx, parent);
                    event_path_append(ctx, s->path, parent,
                                      dispatch_root_is_shadow_root(ctx, parent, /*want_closed*/ false),
                                      parent, related, touch,
                                      dispatch_is_closed_shadow_root(ctx, parent), s->slot_in_closed_tree);
                }
                JS_FreeValue(ctx, related);
                JS_FreeValue(ctx, touch);
                if (!ended) {
                    s->tn = event_path_length(ctx, s->path);
                    /* step 6.9.10; the resume performs 6.9.9 */
                    s->slot_in_closed_tree = 0;
                    return JS_STEP_YIELD;
                }
            }
        }
        JS_FreeValue(ctx, s->cur);
        s->cur = JS_UNDEFINED;
        JS_FreeValue(ctx, s->slottable);
        s->slottable = JS_UNDEFINED;
        /* Steps 6.10 and 6.11. Where the outermost target, its relatedTarget or a touch target is in a shadow
           tree, step 11 clears all three, so the page cannot read a hidden node from the event afterwards. */
        {
            uint32_t k = s->tn;

            while (k-- > 0) {
                JSValue item = event_path_item(ctx, s->path, k);
                JSValue sat = event_path_shadow_adjusted_target(ctx, item);
                bool found = JS_IsObject(sat);

                if (found) {
                    JSValue related = event_path_related_target(ctx, item);
                    JSValue touch = event_path_touch_targets(ctx, item);

                    s->clear_targets = dispatch_root_is_shadow_root(ctx, sat, /*want_closed*/ false) ||
                                       dispatch_root_is_shadow_root(ctx, related, /*want_closed*/ false);
                    if (!s->clear_targets && JS_IsArray(touch)) {
                        uint32_t j, m = arr_len(ctx, touch);

                        for (j = 0; j < m && !s->clear_targets; j++) {
                            JSValue t = JS_GetPropertyUint32(ctx, touch, j);

                            s->clear_targets = dispatch_root_is_shadow_root(ctx, t, /*want_closed*/ false);
                            JS_FreeValue(ctx, t);
                        }
                    }
                    JS_FreeValue(ctx, related);
                    JS_FreeValue(ctx, touch);
                }
                JS_FreeValue(ctx, sat);
                JS_FreeValue(ctx, item);
                if (found)
                    break;
            }
        }
        /* Step 6.12. */
        if (JS_IsObject(s->act)) s->act_pre = g_activation->pre(ctx, s->act);
        s->ti = 0;
        s->n = s->i = 0;
        STEP_GOTO(s->hdr.stage, DISPATCH_CAPTURE, &s->aphase, &s->cphase, &s->hdr.get_phase, NULL);
    }

    if (s->hdr.stage == DISPATCH_ACTIVATION) {
        /* The behavior consumes what the resume carries. */
        activation_in = cb_result;
        goto activation;
    }
    /* Nothing in flight wants the resume's value. The handler algorithm parks on more than its call, so its
       stage is asked too. */
    if (s->cphase == 0 && s->lphase == 0 && s->reporting == 0 && s->eh.stage == 0
        && (s->ehc.stage == 0 || s->ehc.stage == EHC_PROBE))
        { JS_FreeValue(ctx, cb_result); cb_result = JS_UNDEFINED; }
    /* Steps 6.13 and 6.14 pass over the whole path twice. The target is in both passes, so a capturing listener
       on it runs before a bubbling one that was registered first. */
    for (;;) {
        while (s->i < s->n) {
            JSValue rec;

            /* §2.9 inner invoke's stopImmediatePropagation test, which only a listener that has returned can
               have set. */
            if (s->hdr.ckpt_phase && s->eh.stage == 0)
                goto clean_up;       /* resumed at the checkpoint after the last listener */
            if (s->reporting)
                goto report_throw;   /* resumed inside the report of the last listener's exception */
            /* Asked before `cphase`, which the compile borrows. */
            if (s->ehc.stage == EHC_PARSE || s->ehc.stage == EHC_EVAL)
                goto compile_handler;
            if (s->cphase == 0 && s->lphase == 0 && s->eh.stage == 0 && s->ehc.stage == 0
                && event_stop_immediate(ctx, s->ev))
                break;
            if (s->cphase != 0 || s->eh.stage != 0) {
                /* Resumed inside the call. The record is not read again, because a `once` listener is already
                   marked removed. */
                fn = JS_UNDEFINED;
                goto resume_listener;
            }
            if (s->lphase != 0)
                goto resolve_operation;   /* resumed inside the `handleEvent` read */
            rec = JS_GetPropertyUint32(ctx, s->arr, s->i);
            if (!JS_IsObject(rec)) {
                JS_FreeValue(ctx, rec);
                s->i++;
                continue;
            }
            /* §2.9 inner invoke skips a listener removed since the list was copied. */
            if (rec_flag(ctx, rec, "removed")) {
                JS_FreeValue(ctx, rec);
                s->i++;
                continue;
            }
            /* Inner invoke step 2.2. A handler whose value is null is no listener, so a marker counts once its
               handler resolves, or here when this phase does not run it. */
            if (!rec_is_handler(ctx, rec) || (s->hdr.stage == DISPATCH_CAPTURE && handler_is_set(ctx, s->cur, s->type)))
                s->found = 1;
            /* Inner invoke steps 2.3 and 2.4, at the target too. */
            if (rec_flag(ctx, rec, "capture") != (s->hdr.stage == DISPATCH_CAPTURE)) {
                JS_FreeValue(ctx, rec);
                s->i++;
                continue;
            }
            fn = rec_cb(ctx, rec);
            /* A handler is resolved now, so it keeps its place in the list while its value changes. */
            s->eh_index = -1;
            if (JS_VALUE_GET_PTR(fn) == JS_VALUE_GET_PTR(g_handler_marker)) {
                const char *t = event_type_cstr(ctx, s->type);
                JS_FreeValue(ctx, fn);
                /* HTML §8.1.8.1's event handler processing algorithm steps 2 and 3. A null handler is not a
                   listener. */
                fn = JS_UNDEFINED;
                if (t) {
                    /* Step 3.7's parse may rest. The re-entry reads the same record and comes back here. */
                    int pr = handler_current_run(ctx, &s->ehc, s->cur, t, &fn);

                    if (pr) {
                        JS_FreeCString(ctx, t);
                        JS_FreeValue(ctx, rec);
                        return pr;
                    }
                    if (!JS_IsUndefined(s->ehc.syntax_error)) {
                        /* Its handler is null, so nothing was called and there is only the report. */
                        JS_FreeCString(ctx, t);
                        JS_FreeValue(ctx, rec);
                        JS_FreeValue(ctx, fn);
                        s->exc = s->ehc.syntax_error;
                        s->ehc.syntax_error = JS_UNDEFINED;
                        s->reporting = 1;
                        goto report_throw;
                    }
                }
                s->eh_index = t ? (int16_t)eh_index_of_type(t) : -1;
                if (t) JS_FreeCString(ctx, t);
                /* An object that is not callable goes on, so that invoking it reports a TypeError. */
                if (!JS_IsObject(fn)) {
                    JS_FreeValue(ctx, fn);
                    JS_FreeValue(ctx, rec);
                    s->i++;
                    continue;
                }
                s->found = 1;
                DCHECK(s->eh_index >= 0,
                       "an event handler slot resolved for an event type HTML §8.1.8.2's tables do not name — "
                       "the marker and the attribute list are placed by one mechanism and have disagreed");
            }
            /* Inner invoke step 2.5, before the call, so a listener that dispatches again does not run twice. */
            if (rec_flag(ctx, rec, "once")) {
                const char *t = event_type_cstr(ctx, s->type);
                if (t) { listener_remove_record(ctx, s->cur, t, rec); JS_FreeCString(ctx, t); }
            }
            /* Inner invoke step 2.8. */
            if (dispatch_listener_global_inactive(ctx, s->cur, s->eh_index >= 0 ? JS_UNDEFINED : fn)) {
                JS_FreeValue(ctx, fn);
                JS_FreeValue(ctx, rec);
                s->i++;
                continue;
            }
            /* Inner invoke steps 2.9 and 2.10, which DOM §2.3's `window.event` reads. A listener inside a
               shadow tree does not set it: in Chrome 148.0.7778.167 it reads undefined there and the event at
               the host.

               Named residual. Not covered: a listener function of another realm, whose own Window step 2.7
               names; `ctx` is the dispatching realm. Next diff builds: that realm (JS_GetFunctionRealm), chosen
               once per listener and kept on the state for step 2.15. For a markup handler the choice comes
               before its compile, when there is no function yet, and moving this step past the compile is
               observable. Absence shows as: a listener made in one same-origin document and run for another's
               element finds its own `window.event` undefined. */
            if (dispatch_global_is_window(ctx)) {
                JS_FreeValue(ctx, s->cur_event_saved);
                s->cur_event_saved = current_event_get(ctx);
                if (!s->in_shadow_tree)
                    current_event_set(ctx, s->ev);
            }
            /* Inner invoke step 2.11. */
            s->in_passive = rec_flag(ctx, rec, "passive");
            if (s->in_passive)
                event_set_in_passive(ctx, s->ev, true);
            JS_FreeValue(ctx, rec);
            JS_FreeValue(ctx, s->lcb);
            s->lcb = fn;   /* held across the operation lookup */
            /* A handler is a callback function and not a callback interface, so it has no `handleEvent` to look up. */
compile_handler:
            DCHECK(s->ehc.stage == 0 || s->eh_index >= 0,
                   "§8.1.8.1 step 3's compile is in flight for a slot the walk does not call an event handler "
                   "— `ehc` is raised only inside the arm `eh_index` selects, so the two have come apart and "
                   "the resume would fall through to the callback-interface lookup with the compile still up");
            if (s->eh_index >= 0) {
                /* HTML §8.1.8.1's get the current value of the event handler steps 3.8 to 3.12. */
                if (s->ehc.stage != 0 || handler_compile_owed(ctx, s->lcb)) {
                    JSValue compiled = JS_UNDEFINED;
                    const char *t = event_type_cstr(ctx, s->type);

                    DCHECK(t != NULL,
                           "§8.1.8.1 step 3's compile was reached for a dispatch whose event type is not a "
                           "string — the walk resolved this slot BY that type one step earlier");
                    r = handler_compile_run(ctx, &s->ehc, &s->cphase, STEP_CB(s->cb), s->cur,
                                            t ? t : "", cb_result, &compiled, out_cb, out_argc);
                    if (t) JS_FreeCString(ctx, t);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) {
                        /* Reported, as a listener's exception is. */
                        DCHECK(s->ehc.stage == 0, "an abrupt §8.1.8.1 step 3 compile left its record in flight");
                        invoked = 0;
                        goto listener_threw;
                    }
                    JS_FreeValue(ctx, s->lcb);
                    s->lcb = compiled;
                }
                handler_announce(ctx, s->lcb, s->cur, s->eh_index);
                fn = JS_DupValue(ctx, s->lcb);
                goto resume_listener;
            }
resolve_operation:
            /* Web IDL §3.11 "Callback interfaces" step 10: a callable callback is the operation. Any other
               object has `handleEvent` read from it at each invocation, and is the call's `this`. The read runs
               page code, so it is a request. */
            fn = JS_DupValue(ctx, s->lcb);
            if (!JS_IsFunction(ctx, fn)) {
                JSAtom op;
                JSValue m = JS_UNDEFINED;

                JS_FreeValue(ctx, fn);
                op = JS_NewAtom(ctx, "handleEvent");
                r = step_getprop_run(ctx, &s->hdr, s->lcb, op, cb_result, &m, out_cb, out_argc);
                JS_FreeAtom(ctx, op);
                cb_result = JS_UNDEFINED;
                if (r > 0) { s->lphase = 1; return r; }
                s->lphase = 0;
                if (r < 0) {
                    /* Inner invoke step 2.13: reported, and the next listener runs. */
                    goto listener_threw;
                }
                if (!JS_IsFunction(ctx, m)) {
                    /* Web IDL §3.11 step 10.4. */
                    JS_ThrowTypeError(ctx, "the event listener's `handleEvent` is not callable");
                    JS_FreeValue(ctx, m);
                    goto listener_threw;
                }
                fn = m;
                /* Step 10.5. */
                r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, s->lcb, 1, (JSValueConst *)&s->ev,
                                  cb_result, &ignored, out_cb, out_argc);
                JS_FreeValue(ctx, fn);
                cb_result = JS_UNDEFINED;
                if (r > 0) return r;
                goto listener_returned;
            }
resume_listener:
            /* HTML §8.1.8.1's processing algorithm steps 4 to 6, which choose the arguments and read the return
               value. DOM §2.9 ignores the value an ordinary listener returns. */
            if (s->eh_index >= 0) {
                r = event_handler_run(ctx, &s->eh, &s->hdr, &s->cphase, STEP_CB(s->cb), fn, s->ev,
                                      EH_NAME[s->eh_index], cb_result, out_cb, out_argc);
                JS_FreeValue(ctx, fn);
                cb_result = JS_UNDEFINED;
                if (r > 0) return r;
                if (r < 0) {
                    /* Step 5 rethrows, and inner invoke reports it. */
                    goto listener_threw;
                }
                goto listener_returned;
            }
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, window_proxy_script_value(ctx, s->cur), 1,
                              (JSValueConst *)&s->ev, cb_result, &ignored, out_cb, out_argc);
            JS_FreeValue(ctx, fn);   /* the request holds its own reference */
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
listener_returned:
            /* Inner invoke step 2.13: an exception is reported and the walk goes on, which is why this machine
               declares catches_abrupt. */
            if (JS_IsException(ignored)) {
                ignored = JS_UNDEFINED;
listener_threw:
                /* Also reached from the operation lookup and the compile. The legacyOutputDidListenersThrowFlag
                   outlives the dispatch, and Indexed Database reads it to decide whether to abort the
                   transaction. */
                event_set_listeners_threw(ctx, s->ev, true);
                s->exc = JS_GetException(ctx);
                s->reporting = 1;
            }
            JS_FreeValue(ctx, ignored);
            ignored = JS_UNDEFINED;
clean_up:
            /* Web IDL §3.11's call ends in HTML §8.1.4.4 "Calling scripts"' clean up after running script,
               whose microtask checkpoint comes before DOM §2.9's inner invoke steps 2.14 and 2.15 and before the
               report. A handler that returned normally has had its checkpoint in event_handler_run, before its return
               value was processed. */
            if (invoked && (s->eh_index < 0 || s->reporting)) {
                r = step_checkpoint_run(ctx, &s->hdr);
                if (r > 0) return r;   /* parked at the checkpoint; the resume comes back here */
            }
            if (s->in_passive) {
                event_set_in_passive(ctx, s->ev, false);
                s->in_passive = 0;
            }
            dispatch_restore_current_event(ctx, s);
            JS_FreeValue(ctx, s->lcb);
            s->lcb = JS_UNDEFINED;
report_throw:
            if (s->reporting) {
                r = report_exception_run(ctx, &s->rep, s->exc, cb_result, out_cb, out_argc);
                cb_result = JS_UNDEFINED;
                if (r > 0) return r;
                s->reporting = 0;
                JS_FreeValue(ctx, s->exc);
                s->exc = JS_UNDEFINED;
            }
            s->i++;
        }
        /* §2.9's invoke step 11: a trusted event that found no listener at this item gets a second inner invoke
           under its legacy type, and its own type back afterwards. */
        if (s->invoking) {
            const char *legacy = NULL;

            s->invoking = 0;
            if (!JS_IsUndefined(s->original_type)) {
                event_set_type(ctx, s->ev, s->original_type);
                JS_FreeValue(ctx, s->type);
                s->type = s->original_type;
                s->original_type = JS_UNDEFINED;
            } else if (!s->found && event_is_trusted(ctx, s->ev)) {
                legacy = legacy_event_type(ctx, s->type);
            }
            if (legacy != NULL) {
                s->original_type = s->type;
                s->type = JS_NewString(ctx, legacy);
                CHECK(!JS_IsException(s->type), "a legacy event type could not be allocated");
                event_set_type(ctx, s->ev, s->type);
                JS_FreeValue(ctx, s->arr);
                s->arr = listener_snapshot(ctx, s->cur, legacy);
                s->n = arr_len(ctx, s->arr);
                s->i = 0;
                s->invoking = 1;
                continue;
            }
        }
        /* The next path entry, then the next pass. `ti` is advanced once an entry's listeners are set up. */
        for (;;) {
            uint32_t idx;
            const char *type;
            bool at_target;
            JSValue item, sat;

            if (s->ti >= s->tn) {
                if (s->hdr.stage == DISPATCH_BUBBLE) goto walked;
                STEP_GOTO(s->hdr.stage, DISPATCH_BUBBLE, &s->aphase, &s->cphase, &s->hdr.get_phase, NULL);
                s->ti = 0;
                continue;
            }
            /* capture walks the path from the root, bubble from the target */
            idx = (s->hdr.stage == DISPATCH_CAPTURE) ? (s->tn - 1 - s->ti) : s->ti;
            item = event_path_item(ctx, s->path, idx);
            sat = event_path_shadow_adjusted_target(ctx, item);
            /* An entry is a target if it has a shadow-adjusted target, so a shadow host is one too. */
            at_target = JS_IsObject(sat);
            /* Step 6.14.2.1: an event that does not bubble still bubbles at its targets. */
            if (!at_target && s->hdr.stage == DISPATCH_BUBBLE && !event_bubbles(ctx, s->ev)) {
                JS_FreeValue(ctx, sat);
                JS_FreeValue(ctx, item);
                s->ti++;
                continue;
            }
            /* Steps 6.13.1, 6.13.2, 6.14.1 and 6.14.2.2. */
            event_set_phase(ctx, s->ev, at_target ? 2 : (s->hdr.stage == DISPATCH_CAPTURE ? 1 : 3));
            /* §2.9's invoke steps 1 to 3: the nearest target at or before this entry. */
            {
                uint32_t k = idx;

                while (!JS_IsObject(sat) && k > 0) {
                    JSValue back;

                    JS_FreeValue(ctx, sat);
                    back = event_path_item(ctx, s->path, --k);
                    sat = event_path_shadow_adjusted_target(ctx, back);
                    JS_FreeValue(ctx, back);
                }
                DCHECK(JS_IsObject(sat),
                       "§2.9 invoke step 2 ran off the front of the event path — item 0 is appended at step 6.3 "
                       "with the target as its shadow-adjusted target, so the backward walk always stops");
            }
            event_set_target(ctx, s->ev, sat);
            JS_FreeValue(ctx, sat);
            /* Invoke steps 4 and 5, as retargeted for this entry. */
            {
                JSValue related = event_path_related_target(ctx, item);
                JSValue touch = event_path_touch_targets(ctx, item);

                event_set_related_target(ctx, s->ev, related);
                event_set_touch_target_list(ctx, s->ev, touch);
                JS_FreeValue(ctx, related);
                JS_FreeValue(ctx, touch);
            }
            /* DOM §2.9 lets a form's `submit` and `reset` bubble through a form that holds it. Chrome 159.0.8154.112
               stops them there, before the outer form's listeners. */
            if (s->hdr.stage == DISPATCH_BUBBLE && !at_target && dispatch_stops_at_form(ctx, s->type, item))
                event_set_stop_propagation(ctx, s->ev);
            /* Invoke step 6. A stopped event is still walked, because the steps above go on adjusting its target. */
            if (event_stop_propagation(ctx, s->ev)) {
                JS_FreeValue(ctx, item);
                s->ti++;
                continue;
            }
            JS_FreeValue(ctx, s->cur);
            JS_FreeValue(ctx, s->arr);
            s->cur = event_path_invocation_target(ctx, item);   /* invoke step 7 */
            /* Invoke step 9. */
            s->in_shadow_tree = event_path_invocation_target_in_shadow_tree(ctx, item);
            JS_FreeValue(ctx, item);
            event_set_current(ctx, s->ev, s->cur);
            type = event_type_cstr(ctx, s->type);
            s->arr = type ? listener_snapshot(ctx, s->cur, type) : JS_NewArray(ctx);
            if (type) JS_FreeCString(ctx, type);
            s->n = arr_len(ctx, s->arr);
            s->i = 0;
            s->invoking = 1;
            s->found = 0;
            s->ti++;
            break;
        }
    }

walked:
    JS_FreeValue(ctx, cb_result);
    /* Steps 7 to 10. */
    event_end_dispatch(ctx, s->ev);
    /* Step 11. */
    if (s->clear_targets)
        event_clear_targets(ctx, s->ev);

activation:
    /* Step 12, after the event's fields are reset, so a behavior reads `currentTarget` as null. */
    if (JS_IsObject(s->act) && (s->hdr.stage == DISPATCH_ACTIVATION || !event_canceled(ctx, s->ev))) {
        int ar;
        DCHECK(g_activation != NULL, "an activation target was picked with nothing to perform");
        /* The behavior may wait on the host, and resumes here. */
        STEP_GOTO(s->hdr.stage, DISPATCH_ACTIVATION, &s->aphase, &s->uaphase, &s->cphase, &s->hdr.get_phase,
                  NULL);
        ar = g_activation->run(ctx, &s->hdr, s->act, s->ev, s->act_pre, &s->aphase, &s->uaphase, &s->cphase,
                               STEP_CB(s->cb), activation_in, &s->areq, out_cb, out_argc);
        if (ar != JS_STEP_DONE) return ar;
    } else {
        JS_FreeValue(ctx, activation_in);
        if (JS_IsObject(s->act)) g_activation->canceled(ctx, s->act, s->act_pre);   /* step 12.2 */
    }
    /* The last step returns whether the event was not canceled. HTML's `undefined click()` returns nothing. */
    s->result = (s->hdr.arg == CLICK_SYNTH) ? JS_UNDEFINED
                                            : JS_NewBool(ctx, !event_canceled(ctx, s->ev));
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_dispatch_def = {
    sizeof(JSDispatchState), js_dispatch_step, js_dispatch_fini, DISPATCH_ARG, .catches_abrupt = 1, .visit = js_dispatch_visit,
    .onerror = js_dispatch_onerror,
    .algorithm = "DOM §2.9 dispatch", .steps = DISPATCH_STEPS, .plain_rest = 1
};
/* HTML §6.5's click(), whose steps 1 to 3 are at the machine's entry and step 5 in js_dispatch_onerror. */
static const JSTrampStepDef js_click_def = {
    sizeof(JSDispatchState), js_dispatch_step, js_dispatch_fini, CLICK_SYNTH, .catches_abrupt = 1, .visit = js_dispatch_visit,
    .onerror = js_dispatch_onerror,
    .algorithm = "DOM §2.9 dispatch", .steps = DISPATCH_STEPS, .plain_rest = 1
};

/* The click of HTML §4.10.4's label on its labeled control. Page code never reaches this function. */
static const JSTrampStepDef js_simulated_click_def = {
    sizeof(JSDispatchState), js_dispatch_step, js_dispatch_fini, CLICK_SIMULATED, .catches_abrupt = 1, .visit = js_dispatch_visit,
    .onerror = js_dispatch_onerror,
    .algorithm = "DOM §2.9 dispatch", .steps = DISPATCH_STEPS, .plain_rest = 1, .host_steps = 1
};

void event_target_install_click(JSContext *ctx, JSValueConst target)
{
    DCHECK(JS_IsObject(target), "click was installed on something that is not an object");
    DCHECK(g_click_stepid >= 0, "click was installed before event_target_init registered its machine");
    idl_install_step_method(ctx, target, "click", 0, g_click_stepid);
}

/* An internal dispatcher of `stepid`, made in the firing realm because the machine reads the window from its
   function's realm. Owned by the caller. */
static JSValue dispatcher_new(JSContext *ctx, int stepid)
{
    JSValue fn;

    DCHECK(stepid >= 0,
           "the engine fired an event before event_target_init declared the dispatcher — there is one dispatch, "
           "and this is the only way a C caller reaches it");
    fn = JS_NewCFunction2(ctx, NULL, "dispatch", 2, JS_CFUNC_step, stepid);
    CHECK(!JS_IsException(fn), "the internal event dispatcher could not be allocated");
    return fn;
}

/* The function through which the engine fires an event. Owned by the caller. */
JSValue event_target_dispatcher_new(JSContext *ctx)
{
    return dispatcher_new(ctx, g_dispatch_pair_stepid);
}

/* Calls the internal dispatcher of `stepid` on `target` and `ev`; event_target_fire_run states the contract. */
static int dispatcher_run(JSContext *ctx, int stepid, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst target,
                          JSValueConst ev, JSValueConst target_override, JSValue in,
                          bool *pnot_canceled, JSValue **out_cb, int *out_argc)
{
    JSValueConst argv[3];
    JSValue out = JS_UNDEFINED;
    int r;

    DCHECK(cb_cap >= EVENT_FIRE_CB_SLOTS,
           "a fire request was handed a buffer narrower than §2.9's three-argument dispatch — declare it "
           "EventFireCb rather than counting the slots");

    if (*phase == 0) {
        JSValue fn = dispatcher_new(ctx, stepid);
        DCHECK(JS_IsObject(ev), "a synchronous fire was handed no event — §2.9 dispatches one that exists");
        argv[0] = target;
        argv[1] = ev;
        argv[2] = target_override;   /* step 2's targetOverride */
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 3, argv, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        DCHECK(r == JS_STEP_CALL, "the dispatch request answered without parking");
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 3, NULL, in, &out, out_cb, out_argc);
    DCHECK(r == 0, "a synchronous fire resumed into something other than its answer");
    if (pnot_canceled) *pnot_canceled = JS_ToBool(ctx, out);
    JS_FreeValue(ctx, out);
    return 0;
}

/* Queues a task on `src` that dispatches `ev` at `target`, for an algorithm that queues a task to fire an event
   (HTML §13.2.7 "The end"'s `load`, for one). A microtask would run ahead of the tasks already queued. An algorithm
   that fires as one of its own steps calls event_target_fire_run instead. The event stays trusted. Takes `ev`. */
void event_target_fire(JSContext *ctx, JSValueConst target, JSValue ev, JSValueConst target_override,
                       TaskSource src)
{
    JSValueConst argv[3];
    JSValue fn;

    /* Asserted here because the caller is gone when the task runs. */
    DCHECK(JS_IsObject(target), "an engine fire was queued at something that is not an event target");
    if (JS_IsException(ev)) { JS_FreeValue(ctx, ev); return; }
    argv[0] = target;
    argv[1] = ev;
    /* §2.9 step 2's targetOverride: the value itself, where HTML passes a legacy target override flag that
       means the target's document. */
    argv[2] = target_override;
    fn = event_target_dispatcher_new(ctx);
    JS_EnqueueCallTask(ctx, fn, 3, argv, src);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, ev);
}

/* Fires `ev` at `target` as a step of the calling machine, for an algorithm whose caller sees the result:
   `abort` is dispatched inside abort(). `phase` and `cb` belong to the caller. Returns 0 when done, with
   `*pnot_canceled` set if it is asked for, or the step code the caller must return. */
int event_target_fire_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst target,
                          JSValueConst ev, JSValueConst target_override, JSValue in,
                          bool *pnot_canceled, JSValue **out_cb, int *out_argc)
{
    return dispatcher_run(ctx, g_dispatch_pair_stepid, phase, cb, cb_cap, target, ev, target_override, in,
                          pnot_canceled, out_cb, out_argc);
}

int event_target_simulated_click_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst target,
                                     JSValueConst ev, JSValue in, JSValue **out_cb, int *out_argc)
{
    return dispatcher_run(ctx, g_simulated_click_stepid, phase, cb, cb_cap, target, ev, JS_UNDEFINED, in, NULL,
                          out_cb, out_argc);
}

/* Page code never reaches this function, so its frame is no execution context (host_steps). */
static const JSTrampStepDef js_dispatch_pair_def = {
    sizeof(JSDispatchState), js_dispatch_step, js_dispatch_fini, DISPATCH_PAIR, .catches_abrupt = 1, .visit = js_dispatch_visit,
    .onerror = js_dispatch_onerror,
    .algorithm = "DOM §2.9 dispatch", .steps = DISPATCH_STEPS, .plain_rest = 1, .host_steps = 1
};

/* Builds this realm's EventTarget.prototype and interface object, before any interface that inherits EventTarget. */
static void event_target_install(JSContext *ctx)
{
    JSValue proto, prev;

    DCHECK(g_ready, "a realm asked for EventTarget.prototype before event_target_init declared the interface");
    prev = JS_GetClassProto(ctx, g_et_class);
    DCHECK(JS_IsNull(prev),
           "event_target_install ran twice in one realm — §3.7 gives a realm ONE EventTarget.prototype, and a "
           "second would leave the objects already chained to the first answering out of a discarded one");
    JS_FreeValue(ctx, prev);
    DCHECK(g_dispatch_stepid >= 0, "a realm installed EventTarget before event_target_init registered dispatch");
    /* `signal`'s class, which was not registered yet when ADD_OPTS was declared. */
    DCHECK(!strcmp(ADD_OPTS[ADD_OPTS_SIGNAL].name, "signal") &&
           ADD_OPTS[ADD_OPTS_SIGNAL].type == IDL_INTERFACE,
           "AddEventListenerOptions' member list moved under the index that carries its interface class — the "
           "list is in Web IDL §3.2.17 Dictionary types' read order, so inserting a member renumbers it and the "
           "brand would then be attached to a member whose type never asks for one. Asked BEFORE the write, "
           "because after it the wrong member is already branded");
    /* Written by the agent's first realm, before any flow. A later realm may be made inside a flow, which must
       not write agent state, so it asserts the value. */
    DCHECK(ADD_OPTS[ADD_OPTS_SIGNAL].iface == 0 || ADD_OPTS[ADD_OPTS_SIGNAL].iface == abort_signal_class(),
           "a second realm resolved AddEventListenerOptions' `signal` to a different class");
    if (ADD_OPTS[ADD_OPTS_SIGNAL].iface == 0) ADD_OPTS[ADD_OPTS_SIGNAL].iface = abort_signal_class();

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "EventTarget.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "EventTarget");
    idl_install_method(ctx, proto, "addEventListener", g_add_stepid);
    idl_install_method(ctx, proto, "removeEventListener", g_remove_stepid);
    idl_install_step_method(ctx, proto, "dispatchEvent", 1, g_dispatch_stepid);

    /* Web IDL §3.8 "Platform objects implementing interfaces"' define the global property references, in every
       realm. */
    {
        JSValue global = JS_GetGlobalObject(ctx);
        JSValue ctor = JS_NewCFunction2(ctx, js_event_target_ctor, "EventTarget", 0, JS_CFUNC_constructor, 0);

        CHECK(!JS_IsException(ctor), "the EventTarget interface object could not be allocated");
        JS_SetConstructor(ctx, ctor, proto);
        idl_define_global_property_reference(ctx, global, "EventTarget", ctor);
        JS_FreeValue(ctx, global);
    }
    JS_SetClassProto(ctx, g_et_class, proto);   /* the realm owns it from here */
}
