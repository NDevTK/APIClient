/* Performance Timeline §4.2.2 The PerformanceObserverEntryList interface: what an observer's callback is given.
   Its three members are §5.5 Filter buffer by name and type over the entry list, an Array in an own slot, so
   that a flow's delta and a park carry it. It has no constructor. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_OBSERVER_ENTRY_LIST_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_OBSERVER_ENTRY_LIST_H

#include "quickjs.h"

/* Declared once per agent: the class and the three members. */
void performance_observer_entry_list_init(JSContext *ctx);
/* The realm's prototype and interface object. */
void performance_observer_entry_list_install(JSContext *ctx);
/* Gives back the slot key. The owner's agent_state_undo resets the rest. */
void performance_observer_entry_list_free(JSRuntime *rt);

/* The one mint, §5.3 step 3.3.5. `entries`, an Array of entries, is borrowed and shared: the observer has
   already replaced its buffer, so the list stays as it was. Minted in the realm whose page reads it. */
JSValue performance_observer_entry_list_new(JSContext *ctx, JSValueConst entries);

/* §5.5 Filter buffer by name and type, over the Array `buffer`: a new Array, sorted by startTime. `name` and
   `type` are JS_NULL for the standard's null. */
JSValue performance_filter_buffer(JSContext *ctx, JSValueConst buffer, JSValueConst name, JSValueConst type);

#endif
