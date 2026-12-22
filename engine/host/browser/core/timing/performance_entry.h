/* Performance Timeline §3 The PerformanceEntry interface: the base of every entry a timing standard mints (User
   Timing's mark and measure, and those of standards not yet built).

   Here are the interface, §3's "initialize a PerformanceEntry", through which every derived interface mints,
   and §2's current navigation id of a Window. §2's performance entry buffer map and §5.1 are
   core/timing/performance_observer.c's.

   §5.2 Increment the current navigation id has no caller: it serves a Document restored from the back/forward
   cache, which core/frame/session_history.c asserts unreachable. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_ENTRY_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_ENTRY_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "solver/cow.h"

/* A derived interface's half of an entry. The deriving component states a struct whose first member is a
   PerfEntry, and this record of it, a static of its own. An entry's `cls` is also its brand: every entry has
   the base's one class id, so the pointer is what tells a mark from a measure. */
struct PerfEntry;
typedef struct PerfEntryClass {
    const char      *name;   /* the derived interface's identifier */
    /* The derived struct's whole layout: its size, every owned JSValue, §3's three included, and the borrowed `cls`
       (PERF_ENTRY_CLASS_FIELD). The runtime releases and marks an entry by it, and a flow graph is written by it. */
    const JSRecordLayout *rec;
    /* The end time of an entry whose standard reads it when asked (a navigation's load event end), owned: a
       Number, or an unknown. NULL where `end_time` is the entry's. */
    JSValue (*end)(JSContext *ctx, const struct PerfEntry *e);
    /* The interface it derives from where that is not PerformanceEntry, whose struct its own begins with. */
    const struct PerfEntryClass *base;
} PerfEntryClass;

/* The `cls` field, which a flow graph names by the interface's identifier. */
extern const JSRecordBorrow performance_entry_class_borrow;
#define PERF_ENTRY_CLASS_FIELD(type) \
    { (uint16_t)offsetof(type, base.cls), JS_REC_BORROWED, 0, NULL, NULL, &performance_entry_class_borrow }

/* §3's fields. `name` and `start_time` are JSValues because either may be an unknown, which a page must read
   back as one. */
typedef struct PerfEntry {
    const PerfEntryClass *cls;
    JSValue name;         /* a String, or an unknown */
    JSValue entry_type;   /* a String of the entry type registry */
    JSValue start_time;   /* a Number, or an unknown */
    double  end_time;     /* 0 while there is none, and `duration` is then 0 */
    /* Below 2^53 (§2's initial range and §5.2's bound), so a Number holds it. */
    uint64_t navigation_id;
} PerfEntry;

/* Declares a derived interface's class, by which a flow graph names it and its layout. Called at the deriving
   component's init, before it mints. Idempotent. */
void performance_entry_declare(const PerfEntryClass *cls);

/* Declared once per agent: the class, the realm intrinsic, and the slot of a Window's current navigation id. */
void performance_entry_init(JSContext *ctx);
void performance_entry_free(void);

/* §3's "initialize a PerformanceEntry", the only mint. `derived` is the caller's allocated struct with its own
   fields filled; this fills the base and gives it to an object of this realm with the prototype `proto`
   (borrowed). Takes the three values. */
JSValue performance_entry_new(JSContext *ctx, JSValueConst proto, const PerfEntryClass *cls, void *derived,
                              JSValue start_time, JSValue entry_type, JSValue name, double end_time);

/* The base of an entry, or NULL for another value. Written once, at its mint, so it is const and never captured. */
const PerfEntry *performance_entry_of(JSValueConst v);
/* Whether `v` is an entry, and whether it is one of the interface `cls` or of one derived from it. */
bool performance_entry_is(JSValueConst v);
bool performance_entry_is_a(JSValueConst v, const PerfEntryClass *cls);

/* §3's toJSON() result over `v`, an entry: a new object with the five attributes. An interface whose own toJSON()
   runs the default steps (Resource Timing §3.4) adds its attributes to it. */
JSValue performance_entry_json(JSContext *ctx, JSValueConst v);

/* This realm's PerformanceEntry.prototype. Owned by the caller. */
JSValue performance_entry_proto(JSContext *ctx);

#endif
