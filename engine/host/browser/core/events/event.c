/* DOM §2.2 "Interface Event": the object, its members and the operations DOM §2.9's dispatch performs on it.
   See event.h.

   An event's associated values are the fields of one record under a private symbol. A field write is a property
   write, so the COW delta captures it and a flag set in one arm of a fork is not seen in the other. The record
   is also the brand: a page cannot forge the symbol, and a subclass's instance carries it.

   `relatedTarget` and the touch target list belong to every event, not to the interfaces that define attributes
   over them: dispatch retargets both at each path item. The interfaces this engine lacks are absent, and
   engine/idlgen.mjs lists them. */
#include <stdbool.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/events/custom_event.h"
#include "core/events/event.h"
#include "core/events/message_event.h"
#include "core/events/error_event.h"
#include "core/events/page_transition_event.h"
#include "core/events/navigate_event.h"
#include "core/events/navigation_current_entry_change_event.h"
#include "core/events/pop_state_event.h"
#include "core/events/hash_change_event.h"
#include "core/events/close_event.h"
#include "core/events/before_unload_event.h"
#include "core/events/security_policy_violation_event.h"
#include "core/frame/csp_violation.h"
#include "core/events/storage_event.h"
#include "core/events/cookie_change_event.h"
#include "core/events/ui_event.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_event.h"
#include "core/input/mouse_event_manager.h"
#include "core/events/wheel_event.h"
#include "core/events/drag_event.h"
#include "core/events/keyboard_event.h"
#include "core/events/focus_event.h"
#include "core/events/input_event.h"
#include "core/input/keyboard_event_manager.h"
#include "core/events/event_path.h"
#include "core/frame/window_proxy.h"   /* a Window target is handed to script as its WindowProxy */
#include "core/timing/hr_time.h"
#include "solver/concolic.h"   /* §2.2's timeStamp may be a duration to a moment that is unknown */

/* The private symbol the record hangs off, which no enumeration shows and no page name collides with. */
static JSValue g_key = JS_UNDEFINED;
static int     g_ready;
/* Event.prototype is per realm (Web IDL §3.7), in the context's class-proto slot: a C member runs in the realm
   that defined it, so a shared prototype would answer every document out of one realm. */
static JSClassID g_event_class;
static JSClassID g_is_trusted_slot = JS_INVALID_CLASS_ID;   /* this realm's isTrusted getter */
static int     g_ctor_stepid = -1;
/* Declared once per agent, since the member pool is sealed after init, and installed in every realm. */
static int g_cancel_bubble_setid = -1, g_return_value_setid = -1, g_init_event_id = -1;

/* The record, owned, or JS_UNDEFINED for a value that is no Event. */
static JSValue event_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "an Event's slots were asked for before event_init ran");
    if (!JS_IsObject(ev))
        return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    /* An own slot and never a lookup, which would walk the page's prototype chain and reach the solver's
       absent-state seam. */
    if (JS_GetOwnSlot(ctx, &slots, ev, k) <= 0)
        slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

static bool slot_flag(JSContext *ctx, JSValueConst slots, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, slots, name);
    bool b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return b;
}

bool event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = event_slots(ctx, v);
    bool ok = JS_IsObject(slots);
    JS_FreeValue(ctx, slots);
    return ok;
}

JSValue event_type(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev), t;
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return JS_UNDEFINED; }
    t = JS_GetPropertyStr(ctx, slots, "type");
    JS_FreeValue(ctx, slots);
    return t;
}

void event_set_type(JSContext *ctx, JSValueConst ev, JSValueConst type)
{
    JSValue slots = event_slots(ctx, ev);

    DCHECK(JS_IsObject(slots) && JS_IsString(type), "a dispatched event was given a type that is not a string");
    JS_SetPropertyStr(ctx, slots, "type", JS_DupValue(ctx, type));
    JS_FreeValue(ctx, slots);
}

bool event_type_is(JSContext *ctx, JSValueConst ev, const char *want)
{
    JSValue type = event_type(ctx, ev);
    const char *s = JS_IsString(type) ? JS_ToCString(ctx, type) : NULL;
    bool is = s != NULL && strcmp(s, want) == 0;

    DCHECK(want != NULL && *want,
           "an event's type was compared against no name — every caller is a spec step naming one literal "
           "type, so an empty want is a step that lost its string rather than a type that could match");
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, type);
    return is;
}

static bool event_read_flag(JSContext *ctx, JSValueConst ev, const char *name)
{
    JSValue slots = event_slots(ctx, ev);
    bool b = JS_IsObject(slots) && slot_flag(ctx, slots, name);
    JS_FreeValue(ctx, slots);
    return b;
}

static void event_write_flag(JSContext *ctx, JSValueConst ev, const char *name, bool on)
{
    JSValue slots = event_slots(ctx, ev);
    if (JS_IsObject(slots))
        JS_SetPropertyStr(ctx, slots, name, JS_NewBool(ctx, on));
    JS_FreeValue(ctx, slots);
}

bool event_canceled(JSContext *ctx, JSValueConst ev)       { return event_read_flag(ctx, ev, "canceled"); }
/* The flag itself, written; see event.h for why this is not §2.2's set the canceled flag. event_write_flag does
   nothing to a value that is no Event, so such a call would be a lost write. */
void event_set_canceled(JSContext *ctx, JSValueConst ev, bool on)
{
    DCHECK(event_is(ctx, ev),
           "a canceled flag was written on something that is not an Event — HTML §7.2.6.8 step 6 and "
           "§8.1.8.1 step 6 are the direct writers and each holds the event its own dispatch is carrying, so "
           "this is a write that silently went nowhere rather than a cancel that was declined");
    event_write_flag(ctx, ev, "canceled", on);
}
/* What §2.9 reads while it walks the path. */
bool event_bubbles(JSContext *ctx, JSValueConst ev)        { return event_read_flag(ctx, ev, "bubbles"); }
bool event_stop_propagation(JSContext *ctx, JSValueConst ev) { return event_read_flag(ctx, ev, "stopPropagation"); }
void event_set_stop_propagation(JSContext *ctx, JSValueConst ev) { event_write_flag(ctx, ev, "stopPropagation", true); }

/* §2.2's eventPhase, which the walk sets. */
void event_set_phase(JSContext *ctx, JSValueConst ev, int phase)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "eventPhase", JS_NewInt32(ctx, phase));
    JS_FreeValue(ctx, slots);
}
bool event_stop_immediate(JSContext *ctx, JSValueConst ev) { return event_read_flag(ctx, ev, "stopImmediate"); }
bool event_dispatch_flag(JSContext *ctx, JSValueConst ev)  { return event_read_flag(ctx, ev, "dispatch"); }
/* §2.2's initialized flag, set by every constructor and by initEvent and unset by §4.5's createEvent. */
bool event_initialized(JSContext *ctx, JSValueConst ev)    { return event_read_flag(ctx, ev, "initialized"); }

/* §4.5 createEvent steps 6, 8 and 9 over an event its interface has just built: the type is the empty string,
   isTrusted is false and the initialized flag is unset. Here because no other file writes the record. */
void event_uninitialize(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev);

    DCHECK(JS_IsObject(slots), "createEvent uninitialised something that is not an Event — a row's maker "
                               "must answer with an object carrying Event's slot record");
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "type", JS_NewString(ctx, ""));
    JS_SetPropertyStr(ctx, slots, "isTrusted", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "initialized", JS_FALSE);
    JS_FreeValue(ctx, slots);
}
void event_set_dispatch_flag(JSContext *ctx, JSValueConst ev, bool on)
{
    event_write_flag(ctx, ev, "dispatch", on);
}

/* §2.9's legacyOutputDidListenersThrowFlag; see event.h. event_end_dispatch does not clear it, since its reader
   runs after the dispatch. */
bool event_listeners_threw(JSContext *ctx, JSValueConst ev) { return event_read_flag(ctx, ev, "listenersThrew"); }
void event_set_listeners_threw(JSContext *ctx, JSValueConst ev, bool on)
{
    event_write_flag(ctx, ev, "listenersThrew", on);
}

/* isTrusted, which §2.7's dispatchEvent step 2 sets to false whatever the event was. */
void event_set_trusted(JSContext *ctx, JSValueConst ev, bool trusted)
{
    event_write_flag(ctx, ev, "isTrusted", trusted);
}

bool event_is_trusted(JSContext *ctx, JSValueConst ev)
{
    DCHECK(event_is(ctx, ev), "event_is_trusted was asked of a value that is not an Event");
    return event_read_flag(ctx, ev, "isTrusted");
}

/* §2.9 dispatch steps 7 to 10: eventPhase back to NONE, currentTarget null, the path empty and three flags
   unset, so the same event propagates again when a page dispatches it twice. `target` stays, and a page reads
   it afterwards. */
void event_end_dispatch(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "currentTarget", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "eventPhase", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, slots, "path", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "dispatch", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopPropagation", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopImmediate", JS_FALSE);
    JS_FreeValue(ctx, slots);
}

/* §2.2's path, the event's own state, which composedPath() reads. §2.9 sets it as it appends, and step 9
   empties it. */
void event_set_path(JSContext *ctx, JSValueConst ev, JSValueConst path)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "path", JS_DupValue(ctx, path));
    JS_FreeValue(ctx, slots);
}

/* DOM §2.2's composed flag and, below, the first item of the path: what a shadow root's get the parent (§4.8)
   asks of the event. The tree's half is core/dom/node.c's, since naming the DOM here would make every host link
   Lexbor. */
bool event_composed(JSContext *ctx, JSValueConst ev)
{
    return event_read_flag(ctx, ev, "composed");
}

JSValue event_path_first_invocation_target(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev), path, item, first;

    path = JS_GetPropertyStr(ctx, slots, "path");
    JS_FreeValue(ctx, slots);
    /* Get the parent is asked only inside a dispatch, which appends the target first (step 6.3). */
    DCHECK(JS_IsArray(path), "§2.9's first event path item was asked for outside a dispatch — the event has no "
                             "path, so §4.8's composed-flag condition has no subject to be about");
    DCHECK(event_path_length(ctx, path) > 0,
           "§2.9's event path is empty inside a dispatch — step 6.3 appends the target before the first get the "
           "parent, so §4.8's condition would be about no item at all");
    item = event_path_item(ctx, path, 0);
    first = event_path_invocation_target(ctx, item);
    JS_FreeValue(ctx, item);
    JS_FreeValue(ctx, path);
    return first;
}

/* §2.2's in passive listener flag, which "inner invoke" sets around a passive listener. While it is set
   preventDefault() does nothing. */
void event_set_in_passive(JSContext *ctx, JSValueConst ev, bool on)
{
    event_write_flag(ctx, ev, "inPassive", on);
}

/* §2.9 "invoke" step 3: the nearest shadow-adjusted target at or before this path item, so it is the host for every
   item outside a shadow tree. Apart from step 7's currentTarget (event_set_current), which moves by another rule. */
void event_set_target(JSContext *ctx, JSValueConst ev, JSValueConst target)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "target", JS_DupValue(ctx, target));
    JS_FreeValue(ctx, slots);
}

/* §2.2's target, owned. JS_NULL before any dispatch and after step 11's clearTargets. See event.h for its
   difference from event_current_target. */
JSValue event_target(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev), v;

    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return JS_NULL; }
    v = JS_GetPropertyStr(ctx, slots, "target");
    JS_FreeValue(ctx, slots);
    return v;
}

/* DOM §2.2's set the canceled flag; see event.h. In a passive listener it does nothing, by any spelling that
   performs it. */
void event_set_the_canceled_flag(JSContext *ctx, JSValueConst ev)
{
    /* Declining is the algorithm working, and a non-Event would look the same downstream, so it is asserted.
       Both callers brand their receiver first. */
    DCHECK(event_is(ctx, ev),
           "§2.2's set-the-canceled-flag was performed on something that is not an Event — its two callers are "
           "preventDefault() and the returnValue setter, and Web IDL §3.7.6 makes both throw on a foreign "
           "receiver before reaching here, so this would be a cancel lost where the gate reports declining one");
    if (event_read_flag(ctx, ev, "cancelable") && !event_read_flag(ctx, ev, "inPassive"))
        event_write_flag(ctx, ev, "canceled", true);
}

/* §2.2's currentTarget, owned. JS_NULL between dispatches. */
JSValue event_current_target(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev), v;

    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return JS_NULL; }
    v = JS_GetPropertyStr(ctx, slots, "currentTarget");
    JS_FreeValue(ctx, slots);
    return v;
}

void event_set_current(JSContext *ctx, JSValueConst ev, JSValueConst current)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "currentTarget", JS_DupValue(ctx, current));
    JS_FreeValue(ctx, slots);   /* the phase is the walk's to set */
}

/* §2.2's relatedTarget and touch target list. The getters answer the field itself, owned, and not a copy. */
static JSValue event_slot_get(JSContext *ctx, JSValueConst ev, const char *name)
{
    JSValue slots = event_slots(ctx, ev), v;

    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return JS_NULL; }
    v = JS_GetPropertyStr(ctx, slots, name);
    JS_FreeValue(ctx, slots);
    return v;
}

static void event_slot_set(JSContext *ctx, JSValueConst ev, const char *name, JSValueConst v)
{
    JSValue slots = event_slots(ctx, ev);

    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, name, JS_DupValue(ctx, v));
    JS_FreeValue(ctx, slots);
}

JSValue event_related_target(JSContext *ctx, JSValueConst ev)
{
    JSValue v = event_slot_get(ctx, ev, "relatedTarget");

    DCHECK(JS_IsObject(v) || JS_IsNull(v),
           "§2.2's relatedTarget is a POTENTIAL event target — an EventTarget or null — and §4.8's retargeting "
           "is about to be run against it. Anything else means an interface that defines a relatedTarget "
           "attribute wrote its own value into the slot instead of an EventTarget");
    return v;
}

void event_set_related_target(JSContext *ctx, JSValueConst ev, JSValueConst related)
{
    DCHECK(JS_IsObject(related) || JS_IsNull(related),
           "§2.2's relatedTarget was set to something that is not a potential event target");
    event_slot_set(ctx, ev, "relatedTarget", related);
}

JSValue event_touch_target_list(JSContext *ctx, JSValueConst ev)
{
    JSValue v = event_slot_get(ctx, ev, "touchTargets");

    DCHECK(JS_IsArray(v) || JS_IsNull(v),
           "§2.2's touch target list is a LIST of potential event targets — an Array, or null for the empty "
           "list, which is what every event that is not a TouchEvent carries");
    return v;
}

void event_set_touch_target_list(JSContext *ctx, JSValueConst ev, JSValueConst list)
{
    DCHECK(JS_IsArray(list) || JS_IsNull(list),
           "§2.2's touch target list was set to something that is neither a list nor the empty list");
    event_slot_set(ctx, ev, "touchTargets", list);
}

/* §2.9 step 11: all three are dropped, since the outermost target was inside a shadow tree and any of them
   would give the page a node from a tree it was not given. */
void event_clear_targets(JSContext *ctx, JSValueConst ev)
{
    JSValue slots = event_slots(ctx, ev);

    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return; }
    JS_SetPropertyStr(ctx, slots, "target", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "relatedTarget", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "touchTargets", JS_NULL);
    JS_FreeValue(ctx, slots);
}

/* Makes an event over `proto` with §2.2's initial values. `trusted` tells an event the engine fires from one
   the page constructs. */
static JSValue event_make_proto(JSContext *ctx, JSValueConst proto, JSValueConst type, bool bubbles,
                                bool cancelable, bool composed, bool trusted)
{
    JSValue ev, slots, getter;
    JSAtom k;
    int attached;

    DCHECK(g_ready, "an Event was minted before event_init ran");
    ev = JS_NewObjectProto(ctx, proto);
    if (JS_IsException(ev))
        return ev;
    /* [LegacyUnforgeable] isTrusted (Web IDL §3.4.10): an own accessor, not configurable, whose getter every event
       of the realm shares (Chrome 159 keeps one per event interface). */
    k = JS_NewAtom(ctx, "isTrusted");
    getter = realm_value_get(ctx, g_is_trusted_slot);
    CHECK(k != JS_ATOM_NULL && JS_DefineProperty(ctx, ev, k, JS_UNDEFINED, getter, JS_UNDEFINED,
                                                 JS_PROP_GETSET | JS_PROP_ENUMERABLE | JS_PROP_HAS_GET |
                                                     JS_PROP_HAS_SET | JS_PROP_HAS_CONFIGURABLE |
                                                     JS_PROP_HAS_ENUMERABLE) >= 0,
          "an event's isTrusted could not be defined on it");
    JS_FreeValue(ctx, getter);
    JS_FreeAtom(ctx, k);
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    CHECK(!JS_IsException(slots) && k != JS_ATOM_NULL, "the Event slot record allocation failed");
    JS_SetPropertyStr(ctx, slots, "type", JS_DupValue(ctx, type));
    JS_SetPropertyStr(ctx, slots, "target", JS_NULL);
    /* Present on every event, since §2.9 step 4 reads them on each. */
    JS_SetPropertyStr(ctx, slots, "relatedTarget", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "touchTargets", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "currentTarget", JS_NULL);
    JS_SetPropertyStr(ctx, slots, "eventPhase", JS_NewInt32(ctx, 0));   /* NONE until it is dispatched */
    JS_SetPropertyStr(ctx, slots, "bubbles", JS_NewBool(ctx, bubbles));
    JS_SetPropertyStr(ctx, slots, "cancelable", JS_NewBool(ctx, cancelable));
    JS_SetPropertyStr(ctx, slots, "composed", JS_NewBool(ctx, composed));
    JS_SetPropertyStr(ctx, slots, "isTrusted", JS_NewBool(ctx, trusted));
    /* §2.2's timeStamp. §2.5's inner event creation steps give it the relative high resolution coarse time of
       the moment they are passed, and §4.5's createEvent the current high resolution time
       (core/timing/hr_time.h). Both are the current one here, since an event is minted in the task that signals
       it. `ctx` is the realm that fires it, so a child document's events use its own time origin. */

    /* Named residual. Not covered: an event signaled later than its occurrence, as an input event is whose flow
       was parked. Next diff builds: the occurrence's moment as a parameter of this function. Absence shows as:
       `event.timeStamp` of a click later than the click, by as long as the page kept the thread. */
    {
        JSValue ts = hr_time_current(ctx);

        /* A Number, or a derivation of one where the clock stands at a moment that is unknown
           (core/timing/event_loop.h). */
        DCHECK(JS_IsNumber(ts) || concolic_is(ts),
               "an Event's timeStamp is neither a DOMHighResTimeStamp nor a derivation of one — "
               "current high resolution time answers the duration from this environment's time origin to the "
               "unsafe shared current time, and both ends of that come off the event loop's clock");
        JS_SetPropertyStr(ctx, slots, "timeStamp", ts);
    }
    JS_SetPropertyStr(ctx, slots, "canceled", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopPropagation", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopImmediate", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "dispatch", JS_FALSE);
    /* the empty path, until a dispatch builds one */
    JS_SetPropertyStr(ctx, slots, "path", JS_NULL);
    /* unset until "inner invoke" sets it around a passive listener */
    JS_SetPropertyStr(ctx, slots, "inPassive", JS_FALSE);
    /* Set for every event but createEvent's, whose dispatch before initEvent is an "InvalidStateError". */
    JS_SetPropertyStr(ctx, slots, "initialized", JS_TRUE);
    attached = idl_slots_attach(ctx, ev, k, slots);
    CHECK(attached >= 0, "the Event slot record could not be defined on its event");
    JS_FreeAtom(ctx, k);
    return ev;
}

static JSValue event_make(JSContext *ctx, JSValueConst type, bool bubbles, bool cancelable,
                          bool composed, bool trusted)
{
    JSValue proto = event_proto(ctx);
    JSValue ev = event_make_proto(ctx, proto, type, bubbles, cancelable, composed, trusted);
    JS_FreeValue(ctx, proto);
    return ev;
}

JSValue event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type,
                          bool bubbles, bool cancelable, bool composed, bool trusted)
{
    JSValue ev;

    DCHECK(JS_IsObject(proto), "a derived event was minted with no prototype — the base steps put the object "
                               "on the DERIVED interface's prototype, which is what makes it an instance of it");
    ev = event_make_proto(ctx, proto, type, bubbles, cancelable, composed, trusted);
    JS_FreeValue(ctx, proto);   /* consumed; see event.h */
    return ev;
}

JSValue event_new(JSContext *ctx, const char *type, bool bubbles, bool cancelable)
{
    JSValue t = JS_NewString(ctx, type);
    JSValue ev = event_make(ctx, t, bubbles, cancelable, false, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    return ev;
}

/* The same event with isTrusted false. */
JSValue event_new_untrusted(JSContext *ctx, const char *type, bool bubbles, bool cancelable)
{
    JSValue t = JS_NewString(ctx, type);
    JSValue ev = event_new_untrusted_of(ctx, t, bubbles, cancelable);
    JS_FreeValue(ctx, t);
    return ev;
}

JSValue event_new_untrusted_of(JSContext *ctx, JSValueConst type, bool bubbles, bool cancelable)
{
    DCHECK(JS_IsString(type) || concolic_is(type),
           "an event was constructed over a type that is neither a string nor unknown external input — a "
           "constructor's `DOMString type` conversion produces one of the two");
    return event_make(ctx, type, bubbles, cancelable, false, /*trusted*/ false);
}

/* §2.2's read-only attributes, over the record. `magic` indexes SLOT_NAME. */
enum { EVENT_SLOT_IS_TRUSTED = 7 };
static const char *const SLOT_NAME[] = {
    "type", "target", "currentTarget", "eventPhase", "bubbles", "cancelable", "composed",
    [EVENT_SLOT_IS_TRUSTED] = "isTrusted", "timeStamp",
};

static JSValue js_event_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = event_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(SLOT_NAME) / sizeof(SLOT_NAME[0])),
           "an Event attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "an Event attribute was read on something that is not an Event");
    }
    v = JS_GetPropertyStr(ctx, slots, SLOT_NAME[magic]);
    JS_FreeValue(ctx, slots);
    if (magic == 1 || magic == 2) {   /* target and currentTarget, which script gets as a WindowProxy where they
                                         are a Window */
        JSValue sv = JS_DupValue(ctx, window_proxy_script_value(ctx, v));
        JS_FreeValue(ctx, v);
        return sv;
    }
    return v;
}

/* Web IDL §3.7.6's receiver check, for the accessors below: none has [LegacyLenientThis], so a foreign receiver
   is a TypeError. It lets the canceled flag's writers assert that they hold an Event. */
static bool event_brand(JSContext *ctx, JSValueConst v)
{
    if (event_is(ctx, v))
        return true;
    JS_ThrowTypeError(ctx, "an Event attribute was reached with a receiver that does not implement Event");
    return false;
}

/* §2.2's defaultPrevented is the canceled flag, and srcElement is target. */
static JSValue js_event_derived(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (magic == 0) {
        if (!event_brand(ctx, this_val)) return JS_EXCEPTION;
        return JS_NewBool(ctx, event_canceled(ctx, this_val));
    }
    DCHECK(magic == 1, "an Event derived attribute was declared with a magic this file does not name");
    return js_event_get(ctx, this_val, 1);   /* srcElement */
}

/* §2.2's cancelBubble, whose setter only sets: assigning false does nothing. */
static JSValue js_event_get_cancel_bubble(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!event_brand(ctx, this_val)) return JS_EXCEPTION;
    return JS_NewBool(ctx, event_read_flag(ctx, this_val, "stopPropagation"));
}

static JSValue js_event_set_cancel_bubble(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!event_brand(ctx, this_val)) return JS_EXCEPTION;
    if (JS_ToBool(ctx, val))
        event_write_flag(ctx, this_val, "stopPropagation", true);
    return JS_UNDEFINED;
}

/* §2.2's returnValue: "not canceled" when read, and assigning false cancels. */
static JSValue js_event_get_return_value(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!event_brand(ctx, this_val)) return JS_EXCEPTION;
    return JS_NewBool(ctx, !event_canceled(ctx, this_val));
}

static JSValue js_event_set_return_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!event_brand(ctx, this_val)) return JS_EXCEPTION;
    /* The named algorithm, and not its condition again: a passive listener cannot cancel by this spelling either. */
    if (!JS_ToBool(ctx, val))
        event_set_the_canceled_flag(ctx, this_val);
    return JS_UNDEFINED;
}

/* §2.2's flag methods. `magic`: 0 preventDefault, 1 stopPropagation, 2 stopImmediatePropagation. */
static JSValue js_event_flag(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv;
    if (!event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "an Event method was called on something that is not an Event");
    if (magic == 0) {
        event_set_the_canceled_flag(ctx, this_val);
        return JS_UNDEFINED;
    }
    event_write_flag(ctx, this_val, "stopPropagation", true);
    if (magic == 2)
        event_write_flag(ctx, this_val, "stopImmediate", true);
    return JS_UNDEFINED;
}

/* An invocation target as composedPath hands it to script (window_proxy_script_value). Takes `t`; owned. */
static JSValue path_script_value(JSContext *ctx, JSValue t)
{
    JSValue sv = JS_DupValue(ctx, window_proxy_script_value(ctx, t));

    JS_FreeValue(ctx, t);
    return sv;
}

/* §2.2's composedPath. A listener sees the parts of the path its own tree may see. The first walk goes backward
   from the end to the current target and counts how deep in closed trees it sits. The two others go outward
   from it and keep an item no deeper than that. `max_hidden` only decreases, so a closed tree the walk has left
   stays hidden.

   The outward walks are mirror images with the two flags swapped: one way out of a tree crosses its root first,
   and the other its slot. They are written out for that reason. */
static JSValue js_event_composed_path(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    JSValue arr, path, slots, current;
    uint32_t n, out = 0;
    int32_t index, current_index = 0;
    int hidden, current_hidden, max_hidden;

    (void)argc; (void)argv;
    if (!event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "composedPath called on something that is not an Event");
    arr = JS_NewArray(ctx);          /* step 1 */
    slots = event_slots(ctx, this_val);
    path = JS_GetPropertyStr(ctx, slots, "path");   /* step 2 */
    current = JS_GetPropertyStr(ctx, slots, "currentTarget");
    JS_FreeValue(ctx, slots);
    /* Step 3: the empty list outside a dispatch, where `path` is JS_NULL. */
    n = JS_IsArray(path) ? event_path_length(ctx, path) : 0;
    if (n == 0) {
        JS_FreeValue(ctx, path);
        JS_FreeValue(ctx, current);
        return arr;
    }
    /* Steps 4 to 6. A path that is not empty means a dispatch is in flight, and "invoke" sets currentTarget at
       every item. */
    DCHECK(JS_IsObject(current), "§2.2 composedPath step 5: the event has a path but no currentTarget — the "
                                 "walk is standing on an item whose invocation target it never published");
    /* Steps 7 to 10: the current target's index and its closed-tree depth. */
    current_hidden = 0;
    for (index = (int32_t)n - 1; index >= 0; index--) {
        JSValue item = event_path_item(ctx, path, (uint32_t)index);
        JSValue invocation = event_path_invocation_target(ctx, item);
        bool is_current = JS_VALUE_GET_PTR(invocation) == JS_VALUE_GET_PTR(current);

        if (event_path_root_of_closed_tree(ctx, item)) current_hidden++;
        if (is_current) current_index = index;
        else if (event_path_slot_in_closed_tree(ctx, item)) current_hidden--;
        JS_FreeValue(ctx, invocation);
        JS_FreeValue(ctx, item);
        if (is_current) break;
    }
    /* Steps 11 to 13, toward path[0], prepending. The kept items are collected in walk order and read back in
       reverse. */
    hidden = max_hidden = current_hidden;
    {
        uint32_t kept = 0, k;
        JSValue before = JS_NewArray(ctx);

        CHECK(!JS_IsException(before), "§2.2 composedPath's inner half could not be allocated");
        for (index = current_index - 1; index >= 0; index--) {
            JSValue item = event_path_item(ctx, path, (uint32_t)index);

            if (event_path_root_of_closed_tree(ctx, item)) hidden++;
            if (hidden <= max_hidden)
                JS_DefinePropertyValueUint32(ctx, before, kept++,
                                     path_script_value(ctx, event_path_invocation_target(ctx, item)), JS_PROP_C_W_E);
            if (event_path_slot_in_closed_tree(ctx, item)) {
                hidden--;
                if (hidden < max_hidden) max_hidden = hidden;
            }
            JS_FreeValue(ctx, item);
        }
        for (k = kept; k-- > 0; )
            JS_DefinePropertyValueUint32(ctx, arr, out++, JS_GetPropertyUint32(ctx, before, k), JS_PROP_C_W_E);
        JS_FreeValue(ctx, before);
    }
    /* Step 6's current target, at its place in the answer. */
    JS_DefinePropertyValueUint32(ctx, arr, out++, JS_DupValue(ctx, window_proxy_script_value(ctx, current)),
                                 JS_PROP_C_W_E);
    /* Steps 14 to 16, toward the root, appending, with the two flags swapped. */
    hidden = max_hidden = current_hidden;
    for (index = current_index + 1; index < (int32_t)n; index++) {
        JSValue item = event_path_item(ctx, path, (uint32_t)index);

        if (event_path_slot_in_closed_tree(ctx, item)) hidden++;
        if (hidden <= max_hidden)
            JS_DefinePropertyValueUint32(ctx, arr, out++,
                                         path_script_value(ctx, event_path_invocation_target(ctx, item)),
                                         JS_PROP_C_W_E);
        if (event_path_root_of_closed_tree(ctx, item)) {
            hidden--;
            if (hidden < max_hidden) max_hidden = hidden;
        }
        JS_FreeValue(ctx, item);
    }
    JS_FreeValue(ctx, current);
    JS_FreeValue(ctx, path);
    return arr;   /* step 17 */
}

/* §2.2's initialize an event over one that exists, behind initEvent's step 1. A derived interface's legacy
   initializer (initMessageEvent) runs this and then its own steps. False where the dispatch flag is set, and
   the caller stops too.

   Named residual. Not covered: its step 3, which sets isTrusted to false. Next diff builds: that write, beside
   the flags below. Absence shows as: `event.initEvent("x")` on a click a person made, after its dispatch,
   leaving `event.isTrusted` true. */
bool event_reinit(JSContext *ctx, JSValueConst ev, JSValueConst type, bool bubbles, bool cancelable)
{
    JSValue slots = event_slots(ctx, ev);
    if (!JS_IsObject(slots)) { JS_FreeValue(ctx, slots); return false; }
    /* initEvent step 1 */
    if (slot_flag(ctx, slots, "dispatch")) { JS_FreeValue(ctx, slots); return false; }
    JS_SetPropertyStr(ctx, slots, "type",
                      JS_IsUndefined(type) ? JS_NewString(ctx, "undefined") : JS_DupValue(ctx, type));
    JS_SetPropertyStr(ctx, slots, "bubbles", JS_NewBool(ctx, bubbles));
    JS_SetPropertyStr(ctx, slots, "cancelable", JS_NewBool(ctx, cancelable));
    /* its steps 2 and 4: the flags and the target */
    JS_SetPropertyStr(ctx, slots, "canceled", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopPropagation", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "stopImmediate", JS_FALSE);
    JS_SetPropertyStr(ctx, slots, "target", JS_NULL);
    /* Its step 1. An event createEvent built becomes dispatchable here. */
    JS_SetPropertyStr(ctx, slots, "initialized", JS_TRUE);
    JS_FreeValue(ctx, slots);
    return true;
}

static JSValue js_event_init_event(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    if (!event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "initEvent called on something that is not an Event");
    event_reinit(ctx, this_val, argc > 0 ? argv[0] : JS_UNDEFINED,
                 argc > 1 && JS_ToBool(ctx, argv[1]), argc > 2 && JS_ToBool(ctx, argv[2]));
    return JS_UNDEFINED;
}

/* §2.5's constructor steps. Both arguments are the page's code, which the IDL machine runs before this body. */
static const IdlArgType EVENT_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember EVENT_INIT[] = {   /* EventInit, in lexicographic order */
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },
};

static JSValue js_event_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;

    (void)magic;
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "Event constructor requires a type");
    /* isTrusted is false for an event the page constructs. */
    return event_make(ctx, argv[0],
                      idl_dict_bool(ctx, init, "bubbles"),
                      idl_dict_bool(ctx, init, "cancelable"),
                      idl_dict_bool(ctx, init, "composed"),
                      /*trusted*/ false);
}

/* Event.prototype's attributes that are not settable and its operations that take nothing, in Chrome 159's order;
   isTrusted is each event's own (event_make_proto). */
static const JSCFunctionListEntry js_event_attrs[] = {
    JS_CGETSET_MAGIC_DEF("type", js_event_get, NULL, 0),
    JS_CGETSET_MAGIC_DEF("target", js_event_get, NULL, 1),
    JS_CGETSET_MAGIC_DEF("currentTarget", js_event_get, NULL, 2),
    JS_CGETSET_MAGIC_DEF("eventPhase", js_event_get, NULL, 3),
    JS_CGETSET_MAGIC_DEF("bubbles", js_event_get, NULL, 4),
    JS_CGETSET_MAGIC_DEF("cancelable", js_event_get, NULL, 5),
    JS_CGETSET_MAGIC_DEF("defaultPrevented", js_event_derived, NULL, 0),
    JS_CGETSET_MAGIC_DEF("composed", js_event_get, NULL, 6),
    JS_CGETSET_MAGIC_DEF("timeStamp", js_event_get, NULL, 8),
    JS_CGETSET_MAGIC_DEF("srcElement", js_event_derived, NULL, 1),
};
static const JSCFunctionListEntry js_event_ops[] = {
    JS_CFUNC_MAGIC_DEF("preventDefault", 0, js_event_flag, 0),
    JS_CFUNC_MAGIC_DEF("stopImmediatePropagation", 0, js_event_flag, 2),
    JS_CFUNC_MAGIC_DEF("stopPropagation", 0, js_event_flag, 1),
};
static const JSCFunctionListEntry js_event_composed[] = {
    JS_CFUNC_DEF("composedPath", 0, js_event_composed_path),
};

/* §2.2's phase constants, on the prototype and the interface object (Web IDL §3.7.5). */
static const JSCFunctionListEntry js_event_consts[] = {
    JS_PROP_INT32_DEF("NONE", 0, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("CAPTURING_PHASE", 1, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("AT_TARGET", 2, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("BUBBLING_PHASE", 3, IDL_CONSTANT_PROP_FLAGS),
};

/* The Event subclasses are declared with the interface they extend, so no host has a list of its own. After
   this interface, since each one's prototype chains to Event.prototype. */
static void event_declare_subclasses(JSContext *ctx);
static void event_free_subclasses(JSRuntime *rt);

void event_init(JSContext *ctx)
{
    JSClassDef d = { "Event" };
    /* §2.2's `initEvent(DOMString type, optional boolean bubbles = false, optional boolean cancelable =
       false)`. The flags are IDL_BOOLEAN, so an unknown one forks. The two defaults are not declared: a missing
       one is `undefined`, which the body reads as false. */
    static const IdlArgType INIT_ARGS[3] = { IDL_DOMSTRING, IDL_BOOLEAN, IDL_BOOLEAN };

    DCHECK(!g_ready, "event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "eventSlots");
    CHECK(!JS_IsException(g_key), "the Event slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_event_class);
    JS_NewClass(JS_GetRuntime(ctx), g_event_class, &d);
    g_is_trusted_slot = realm_value_declare(ctx, "DOM §2.2 this realm's isTrusted getter");
    /* The two attributes with setters.

       Named residual. Not covered: their type, `boolean`, over an unknown. IDL_ANY crosses it, and the setters'
       ToBoolean answers true for the Object it is represented by. Next diff builds: IDL_BOOLEAN here, as
       initEvent has. Absence shows as: `event.returnValue = cfg.allow` never canceling, in any world. */
    g_cancel_bubble_setid = idl_setter_id(ctx, IDL_ANY, false, js_event_set_cancel_bubble, 0);
    g_return_value_setid  = idl_setter_id(ctx, IDL_ANY, false, js_event_set_return_value, 0);
    g_init_event_id = idl_method_id(ctx, INIT_ARGS, 3, js_event_init_event, 0);
    idl_optional_from(1);
    g_ctor_stepid = idl_method_id_dict(ctx, EVENT_CTOR_ARGS, 2, EVENT_INIT,
                                      (int)(sizeof(EVENT_INIT) / sizeof(EVENT_INIT[0])),
                                      js_event_ctor, 0);
    idl_optional_from(1);
    g_ready = 1;
    /* What this component holds for the agent (core/agent_state.h). The subclasses declare their slots under
       the same name, since event_free releases them too. */
    agent_state_flag("event", &g_ready, "DOM §2.2 Interface Event's declaration latch");
    agent_state_class("event", &g_event_class,
                      "DOM §2.2 Interface Event's class, held for its per-realm prototype slot");
    agent_state_realm_slot("event", &g_is_trusted_slot, "the per-realm slot DOM §2.2's isTrusted getter is in");
    agent_state_value("event", &g_key, "the private Symbol DOM §2.2 Interface Event's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "DOM §2.2 Interface Event's `constructor(DOMString type, optional EventInit eventInitDict "
                   "= {})`");
    agent_state_id("event", &g_cancel_bubble_setid, "DOM §2.2 Interface Event's legacy `cancelBubble` setter");
    agent_state_id("event", &g_return_value_setid, "DOM §2.2 Interface Event's legacy `returnValue` setter");
    agent_state_id("event", &g_init_event_id,
                   "DOM §2.2 Interface Event's `initEvent(type, optional bubbles, optional cancelable)`");
    realm_declare_intrinsic(event_install_realm);
    event_declare_subclasses(ctx);
}

/* Event.prototype, the interface object and its property on the global, for one realm. A realm intrinsic and
   not a document's install, since Event is exposed in every realm. */
void event_install_realm(JSContext *ctx)
{
    JSValue proto, prev;

    DCHECK(g_ready, "a realm asked for Event.prototype before event_init declared the interface");
    prev = JS_GetClassProto(ctx, g_event_class);
    DCHECK(JS_IsNull(prev),
           "event_install_realm ran twice in one realm — §3.7 gives a realm ONE Event.prototype, and a second "
           "would leave every event already chained to the first answering out of a discarded one");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "Event.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Event");
    idl_install_members(ctx, proto, js_event_attrs);
    {
        /* Web IDL §3.7.1's [[Unforgeables]]: isTrusted, built with the realm, so its events share the getter. */
        JSValue unforgeables = JS_NewObjectProtoClass(ctx, proto, JS_CLASS_OBJECT);
        JSPropertyDescriptor d;
        JSAtom k = JS_NewAtom(ctx, "isTrusted");
        int got;

        CHECK(!JS_IsException(unforgeables) && k != JS_ATOM_NULL, "Event's [[Unforgeables]] could not be allocated");
        idl_install_accessor_unforgeable(ctx, unforgeables, "isTrusted", js_event_get, EVENT_SLOT_IS_TRUSTED, -1);
        got = JS_GetOwnSlotDesc(ctx, &d, unforgeables, k);
        CHECK(got == 1, "Event's [[Unforgeables]] holds no isTrusted");
        realm_value_set(ctx, g_is_trusted_slot, JS_DupValue(ctx, d.getter));
        JS_FreeValue(ctx, d.getter);
        JS_FreeValue(ctx, d.setter);
        JS_FreeValue(ctx, d.value);
        JS_FreeAtom(ctx, k);
        JS_FreeValue(ctx, unforgeables);
    }
    idl_install_accessor(ctx, proto, "returnValue", js_event_get_return_value, 0, g_return_value_setid);
    idl_install_accessor(ctx, proto, "cancelBubble", js_event_get_cancel_bubble, 0, g_cancel_bubble_setid);
    idl_install_members(ctx, proto, js_event_consts);
    idl_install_members(ctx, proto, js_event_composed);
    idl_install_method(ctx, proto, "initEvent", g_init_event_id);
    idl_install_members(ctx, proto, js_event_ops);

    /* Built before the prototype goes to the class, since JS_SetClassProto consumes it. Exposure is
       idl_define_global_property_reference's to answer. */
    {
        JSValue ctor = idl_step_constructor(ctx, "Event", g_ctor_stepid);
        JSValue global;

        CHECK(!JS_IsException(ctor), "the Event interface object could not be allocated");
        JS_SetConstructor(ctx, ctor, proto);
        idl_install_members(ctx, ctor, js_event_consts);
        global = JS_GetGlobalObject(ctx);
        idl_define_global_property_reference(ctx, global, "Event", ctor);
        JS_FreeValue(ctx, global);
    }
    JS_SetClassProto(ctx, g_event_class, proto);   /* the realm owns it from here */
}

JSValue event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_event_class);
    DCHECK(!JS_IsNull(proto),
           "Event.prototype was asked for in a realm that never ran event_install_realm — a realm whose "
           "intrinsics were not all installed answers a derived interface's chain out of another document");
    return proto;   /* owned */
}

static void event_declare_subclasses(JSContext *ctx)
{
    /* In the order of the prototype chains, since each declares a realm intrinsic and realm.h runs those in
       declaration order. */
    custom_event_init(ctx);
    message_event_init(ctx);
    error_event_init(ctx);
    page_transition_event_init(ctx);
    pop_state_event_init(ctx);
    hash_change_event_init(ctx);
    close_event_init(ctx);   /* WebSockets §6 "The CloseEvent interface" */
    /* Its `from` member brands against core/frame/navigation_history_entry.c's class, which core/platform.c
       declares before this component. */
    navigation_current_entry_change_event_init(ctx);
    /* Its `signal` brands against core/dom/abort.c's class, which is declared after this component, so it reads
       its class ids at the realm install. */
    navigate_event_init(ctx);
    before_unload_event_init(ctx);
    /* Its `storageArea` brands against core/storage/storage.c's class, which is declared before this component. */
    storage_event_init(ctx);
    security_policy_violation_event_init(ctx);
    csp_violation_init(ctx);   /* CSP §5.5's task, which mints that event */
    cookie_change_event_init(ctx);
    ui_event_init(ctx);
    mouse_event_init(ctx);
    pointer_event_init(ctx);
    wheel_event_init(ctx);
    drag_event_init(ctx);
    keyboard_event_init(ctx);
    focus_event_init(ctx);
    input_event_init(ctx);   /* `InputEvent : UIEvent` */
    /* These two mint the events of a person's input, so they follow the interfaces. */
    mouse_event_manager_init(ctx);
    keyboard_event_manager_init(ctx);
}

/* The reverse of the declaration order, which is the order of the prototype chains. */
static void event_free_subclasses(JSRuntime *rt)
{
    keyboard_event_manager_free();
    mouse_event_manager_free();
    input_event_free(rt);
    focus_event_free(rt);
    keyboard_event_free(rt);
    drag_event_free(rt);
    wheel_event_free(rt);
    pointer_event_free(rt);
    mouse_event_free(rt);
    ui_event_free(rt);
    cookie_change_event_free(rt);
    csp_violation_free(rt);
    security_policy_violation_event_free(rt);
    storage_event_free(rt);
    before_unload_event_free(rt);
    navigate_event_free(rt);
    navigation_current_entry_change_event_free(rt);
    close_event_free(rt);
    hash_change_event_free(rt);
    pop_state_event_free(rt);
    page_transition_event_free(rt);
    error_event_free(rt);
    message_event_free(rt);
    custom_event_free(rt);
}

/* core/platform.h's release column: it takes the runtime, since what it gives back is the agent's. */
void event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "DOM §2.2 Interface Event was released in an agent that never declared it — core/platform.c "
                    "runs its declare pass unconditionally, so there is no arm that reaches here undeclared");
    event_free_subclasses(rt);
    JS_FreeValueRT(rt, g_key);   /* the prototypes are the realms', released with their contexts */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    /* A class id is given back too, since it names a class in a runtime that is gone. No object wears this
       class (event_make_proto uses JS_NewObjectProto), so no finalizer needs it. */
    g_event_class = 0;
    g_is_trusted_slot = JS_INVALID_CLASS_ID;
    g_ctor_stepid = -1;
    g_cancel_bubble_setid = g_return_value_setid = g_init_event_id = -1;
}
