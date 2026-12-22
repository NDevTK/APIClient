/* Resource Timing §3.4 The PerformanceResourceTiming Interface, §3.5 Extensions to the Performance Interface and §4
   Creating a resource timing entry.

   Named residual. Not covered: the moments inside a fetch. A reply reaches the program at one moment, so the
   request starts at the fetch's start and the response starts where it ends, as over a connection already open
   (Fetch §2.9 clamp and coarsen connection timing info). Next diff builds: the host's transfer record stamped on
   the reply (its connection, first byte and last byte, as work the asking flow's clock takes). Absence shows as: a
   slow reply whose `responseStart` equals its `responseEnd`.

   Named residual. Not covered: the end of a streamed body, whose entry is made with its head; and a frame's own
   load, which makes none. Next diff builds: the report at the body's close piece and at the container's load. Absence shows as: an `iframe`
   missing from `getEntriesByType("resource")`, where Chrome 159 lists it. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_RESOURCE_TIMING_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_RESOURCE_TIMING_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/timing/performance_entry.h"

/* The interface's attributes that are stored, in the order toJSON() writes them. The `Final` and `Router` names
   are service worker values, which are empty or 0 where no service worker answers. */
typedef enum {
    RT_INITIATOR_TYPE, RT_DELIVERY_TYPE, RT_NEXT_HOP_PROTOCOL, RT_RENDER_BLOCKING_STATUS, RT_CONTENT_TYPE,
    RT_CONTENT_ENCODING, RT_WORKER_START, RT_WORKER_ROUTER_EVALUATION_START, RT_WORKER_CACHE_LOOKUP_START,
    RT_WORKER_MATCHED_ROUTER_SOURCE, RT_WORKER_FINAL_ROUTER_SOURCE, RT_WORKER_MATCHED_SOURCE_TYPE,
    RT_WORKER_FINAL_SOURCE_TYPE, RT_REDIRECT_START, RT_REDIRECT_END, RT_FETCH_START, RT_DOMAIN_LOOKUP_START,
    RT_DOMAIN_LOOKUP_END, RT_CONNECT_START, RT_SECURE_CONNECTION_START, RT_CONNECT_END, RT_REQUEST_START,
    RT_RESPONSE_START, RT_FIRST_INTERIM_RESPONSE_START, RT_FINAL_RESPONSE_HEADERS_START, RT_RESPONSE_END,
    RT_TRANSFER_SIZE, RT_ENCODED_BODY_SIZE, RT_DECODED_BODY_SIZE, RT_RESPONSE_STATUS, RT_SERVER_TIMING, RT_N
} ResourceTimingField;

/* An entry's record: Performance Timeline §3's first, then the attributes, each a value a page reads back. */
typedef struct {
    PerfEntry base;
    JSValue   v[RT_N];
} PerfResource;

/* Declared once per agent, after core/timing/performance_observer.h. */
void resource_timing_init(JSContext *ctx);
void resource_timing_free(void);

/* What a report states of a fetch. The moments are of the monotonic clock (core/timing/event_loop.h). */
typedef struct {
    JSValueConst url;              /* the request's URL: a String, or an unknown */
    const char  *initiator_type;   /* Fetch §2.2.5's initiator type */
    JSValueConst start, end;       /* the fetch timing info's start time and end time */
    JSValueConst reply;            /* the host's reply record, or JS_NULL for a network error */
    bool         render_blocking;
} ResourceTimingReport;

/* §4 mark resource timing, for the global of `realm`. */
void resource_timing_mark(JSContext *realm, const ResourceTimingReport *rep);

/* §4 setup the resource timing entry's fields that follow Performance Timeline §3's, into `v`, each written. */
void resource_timing_setup(JSContext *realm, JSValue v[RT_N], const ResourceTimingReport *rep);

/* The attributes' getter, `magic` a ResourceTimingField, for an entry of this interface or of one derived from it
   (Navigation Timing's), and the object toJSON() answers for either. */
JSValue resource_timing_get(JSContext *ctx, JSValueConst this_val, int magic);
JSValue resource_timing_json(JSContext *ctx, JSValueConst this_val);
/* This realm's PerformanceResourceTiming.prototype. Owned by the caller. */
JSValue resource_timing_proto(JSContext *ctx);
/* Whether `v` is an entry of this interface or of a derived one, whose PerfEntryClass names this one as its base. */
bool resource_timing_is(JSValueConst v);
extern const PerfEntryClass resource_timing_class;

#endif
