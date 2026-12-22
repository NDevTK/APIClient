/* DOM §2.2 "Interface Event": the object every listener receives and dispatchEvent takes. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_EVENT_H
#include <stdbool.h>

#include "quickjs.h"

void event_init(JSContext *ctx);
/* Event.prototype, the interface object and its property on the global, for one realm. A realm intrinsic: every
   prototype derived from Event chains to that realm's. */
void event_install_realm(JSContext *ctx);
/* core/platform.c's release column, once per agent. It releases the subclasses event_init declares too. */
void event_free(JSRuntime *rt);
/* This realm's Event.prototype, owned, for a derived interface to chain from. */
JSValue event_proto(JSContext *ctx);
/* A new Event the engine fires, isTrusted true. Owned. */
JSValue event_new(JSContext *ctx, const char *type, bool bubbles, bool cancelable);
/* The same with isTrusted false, for an event the page caused. click() does not use it: HTML §8.1.8.3 fires a
   PointerEvent, which pointer_event_new_synthetic makes. */
JSValue event_new_untrusted(JSContext *ctx, const char *type, bool bubbles, bool cancelable);
/* The same over the type a constructor's `DOMString type` converted — a string or unknown external input, stored
   as itself as Event's own constructor stores it. */
JSValue event_new_untrusted_of(JSContext *ctx, JSValueConst type, bool bubbles, bool cancelable);

/* The base half of a subclass's constructor: §2.2's initial values over the derived interface's prototype, onto
   which the derived component hangs its own record. `type` is a value, already converted by the IDL
   declaration, since converting it again would run the page's toString twice. */

/* `proto` is consumed: every caller has it from an `<Interface>_proto(ctx)`, which answers owned. Returns owned. */
JSValue event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type,
                          bool bubbles, bool cancelable, bool composed, bool trusted);

/* §2.2's initialize an event over one that exists: what initEvent performs, and a derived interface's legacy
   initializer before its own steps. False where the dispatch flag is set, and the caller then does nothing
   either. */
bool event_reinit(JSContext *ctx, JSValueConst ev, JSValueConst type, bool bubbles, bool cancelable);

/* The associated values §2.2's algorithms read. False or empty for what is no Event, which is dispatchEvent's
   brand check. */
bool    event_is(JSContext *ctx, JSValueConst v);
JSValue event_type(JSContext *ctx, JSValueConst ev);            /* a new owned string, or JS_UNDEFINED */
/* Whether the event's type is `want`, compared exactly. It says nothing about the event's interface, since a
   page names the type; each caller asks `<interface>_is` beside it (DOM §2.9 step 6.4, HTML §8.1.8.1). */
bool    event_type_is(JSContext *ctx, JSValueConst ev, const char *want);
bool    event_canceled(JSContext *ctx, JSValueConst ev);        /* the canceled flag */
/* Writes the canceled flag, with none of the conditions of §2.2's set the canceled flag. Two algorithms of HTML
   set the flag itself: §7.2.6.8's abort the ongoing navigation, for a `navigate` event still dispatching, and
   §8.1.8.1's event handler processing, in each arm of "process return value". So an event that is not
   cancelable, or one in a passive listener, is canceled there. */
void    event_set_canceled(JSContext *ctx, JSValueConst ev, bool on);
/* DOM §2.2's set the canceled flag: nothing where the event is not cancelable or a passive listener is running.
   Performed by preventDefault() and the returnValue setter only. */
void    event_set_the_canceled_flag(JSContext *ctx, JSValueConst ev);
/* §2.2's currentTarget, which §2.9's "invoke" sets at every path item. Owned; JS_NULL outside a dispatch. */
JSValue event_current_target(JSContext *ctx, JSValueConst ev);
/* §2.2's target, which "invoke" step 3 sets at every path item to the nearest shadow-adjusted target at or
   before it. Owned; JS_NULL before any dispatch and after step 11's clearTargets.

   A member that wants a node asks this and never event_current_target: CSSOM View §10 states offsetX over the
   target node, and one dispatch has many current targets. */
JSValue event_target(JSContext *ctx, JSValueConst ev);
bool    event_stop_immediate(JSContext *ctx, JSValueConst ev);  /* the stop-immediate-propagation flag */
bool    event_bubbles(JSContext *ctx, JSValueConst ev);         /* does it travel up the propagation path */
bool    event_stop_propagation(JSContext *ctx, JSValueConst ev);
void    event_set_stop_propagation(JSContext *ctx, JSValueConst ev);
/* §2.2's initialized flag, false only between createEvent and initEvent. dispatchEvent throws an
   "InvalidStateError" for it. */
bool    event_initialized(JSContext *ctx, JSValueConst ev);
/* §4.5 createEvent steps 6, 8 and 9 over an event its interface has just built: empty type, untrusted,
   uninitialized. */
void    event_uninitialize(JSContext *ctx, JSValueConst ev);
void    event_set_phase(JSContext *ctx, JSValueConst ev, int phase);   /* AT_TARGET, then BUBBLING_PHASE */
/* §2.2's relatedTarget and touch target list, which every event has, whatever its interface: §2.9 retargets
   both at every path item. The getters answer owned, and JS_NULL for no relatedTarget and for the empty list. */
JSValue event_related_target(JSContext *ctx, JSValueConst ev);
void    event_set_related_target(JSContext *ctx, JSValueConst ev, JSValueConst related);
JSValue event_touch_target_list(JSContext *ctx, JSValueConst ev);
void    event_set_touch_target_list(JSContext *ctx, JSValueConst ev, JSValueConst list);
/* §2.9 step 11's clearTargets: target, relatedTarget and the touch target list together. */
void    event_clear_targets(JSContext *ctx, JSValueConst ev);
/* §2.9 "invoke" steps 3 and 7, each at every path item. The target is the nearest shadow-adjusted one at or
   before the item, so a listener outside a closed tree reads the host; caching it across the walk would give
   the page the inner node. */
void    event_set_target(JSContext *ctx, JSValueConst ev, JSValueConst target);
void    event_set_current(JSContext *ctx, JSValueConst ev, JSValueConst current);
/* isTrusted; §2.7's dispatchEvent step 2 sets it to false. */
void    event_set_trusted(JSContext *ctx, JSValueConst ev, bool trusted);
/* §2.9's invoke step 11, which gives the event a legacy type for one inner invoke and its own type back. `type` is
   a String, borrowed. */
void    event_set_type(JSContext *ctx, JSValueConst ev, JSValueConst type);
/* §2.2's isTrusted, read. */
bool    event_is_trusted(JSContext *ctx, JSValueConst ev);
/* §2.9 steps 7 to 10 together: eventPhase NONE, currentTarget null, the path empty, and the dispatch and the
   two stop flags unset. */
void    event_end_dispatch(JSContext *ctx, JSValueConst ev);
/* §2.2's path, which composedPath() reads. `path` is borrowed. */
void    event_set_path(JSContext *ctx, JSValueConst ev, JSValueConst path);
/* §2.2's in passive listener flag, set by "inner invoke" around a passive listener. */
void    event_set_in_passive(JSContext *ctx, JSValueConst ev, bool on);
/* §2.2's composed flag, and the invocation target of the path's first item (owned): what DOM §4.8's get the
   parent of a shadow root asks of the event. The tree's half is asked where nodes are known. */
bool    event_composed(JSContext *ctx, JSValueConst ev);
JSValue event_path_first_invocation_target(JSContext *ctx, JSValueConst ev);
/* §2.9's dispatch flag, set while the event is in flight. */
bool    event_dispatch_flag(JSContext *ctx, JSValueConst ev);
void    event_set_dispatch_flag(JSContext *ctx, JSValueConst ev, bool on);

/* §2.9's legacyOutputDidListenersThrowFlag, set by "inner invoke" when a listener throws. The standard passes
   it as an output of dispatch; it is on the event because the dispatch here is a request with one result, the
   return value. event_end_dispatch leaves it, since the caller reads it after the dispatch.

   Indexed Database §5.9 and §5.10 read it, to abort the transaction whose event a listener threw in. */
bool    event_listeners_threw(JSContext *ctx, JSValueConst ev);
void    event_set_listeners_threw(JSContext *ctx, JSValueConst ev, bool on);

#endif
