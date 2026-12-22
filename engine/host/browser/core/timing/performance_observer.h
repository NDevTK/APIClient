/* Performance Timeline §4 The PerformanceObserver interface, with §5.1 Queue a PerformanceEntry, §5.3 Queue the
   PerformanceObserver task and §2's performance entry buffer map, one of each per realm.
   core/timing/performance_observer_entry_list.h has §4.2.2 and §5.5.

   §2.1's readers of the map are core/timing/performance_timeline.c's. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_OBSERVER_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_OBSERVER_H

#include "quickjs.h"

/* Declared once per agent, with §4.2.2's component. */
void performance_observer_init(JSContext *ctx);
/* The realm's state, prototypes and interface objects for §4 and §4.2.2. A realm intrinsic. */
void performance_observer_install_realm(JSContext *ctx);
void performance_observer_free(JSRuntime *rt);

/* §4.5's supported entry types are what the components that mint entries declare here, each from its init, so
   that the list a page branches on names no type this build cannot mint. `name` is the registry's key, a string
   literal, declared once. */
/* `max_buffer_size` is the type's maxBufferSize in the Timing Entry Types Registry, a double since many are
   `Infinite`. */
void performance_observer_declare_entry_type(const char *name, double max_buffer_size);
/* Whether a component declared `name`. */
bool performance_observer_entry_type_declared(const char *name);

/* This realm's performance entry buffer of one declared type, which User Timing §3.1 Convert a mark to a
   timestamp reads. Owned by the caller. */
JSValue performance_observer_buffer(JSContext *ctx, const char *entry_type);

/* §5.1 Queue a PerformanceEntry, called by every mint. `entry` is borrowed. `ctx` is the realm of its relevant
   global object. */
void performance_observer_queue_entry(JSContext *ctx, JSValueConst entry);
/* §5.1 without steps 6 to 8, for a type whose standard keeps the buffer itself (Resource Timing §3.5). */
void performance_observer_notify_entry(JSContext *ctx, JSValueConst entry);
/* Those steps alone: the entry joins its type's buffer, and no observer hears of it (Navigation Timing §5). */
void performance_observer_add_entry(JSContext *ctx, JSValueConst entry);

/* §5.4 Filter buffer map by name and type, over `realm`'s map: a new Array of `ctx`. `name` and `type` are
   JS_NULL for the standard's null. */
JSValue performance_observer_entries(JSContext *ctx, JSContext *realm, JSValueConst name, JSValueConst type);

#endif
