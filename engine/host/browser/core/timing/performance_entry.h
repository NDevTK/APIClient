/* PERFORMANCE TIMELINE §3 The PerformanceEntry interface: the base of every entry a timing standard mints
 * (User Timing's mark and measure, Navigation Timing's navigation, Resource Timing's resource, ...).
 *
 * It is apart from core/timing/performance.c because HR-TIME §7's Performance object answers questions about
 * the environment (the clock and the time origin) and an entry answers one about a single past event; the two
 * meet only where a partial interface on the first mints the second.
 *
 * Built: the interface, its class, its per-realm prototype and interface object; §3's five attributes
 * (`name`, `entryType`, `startTime`, `duration`, `navigationId`) and Web IDL §3.7.7.1.1's default `toJSON`
 * over them; §3's "initialize a PerformanceEntry", the one door every derived interface mints through; and
 * §2's per-Window current navigation id, which a new entry's navigation id is initialized from.
 * §2's performance entry buffer map and §5.1 are core/timing/performance_observer.c's. §2.1's three readers of
 * that map are absent, and core/timing/performance.h states the order they land in.
 * §5.2 "Increment the current navigation id" has no caller in this build: the navigation-like transition it
 * serves is a Document restored from the back/forward cache, which core/frame/session_history.c's §7.4.6.2
 * step 9 asserts unreachable, so a Window's current navigation id keeps its initial value for its life.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_ENTRY_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_ENTRY_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "solver/cow.h"

/* ---- THE DERIVED INTERFACE'S HALF OF ONE ENTRY ------------------------------------------------------------
 *
 * §3 is a BASE INTERFACE and every entry a page ever sees is an instance of something derived from it, so this
 * component owns §3's four fields and knows nothing about the fields the deriving standard adds — User Timing
 * §2.2's `detail`, Resource Timing's dozen. The deriving component states those in a struct whose FIRST member
 * is the PerfEntry below, and states THIS record beside it: its IDL identifier, the COW layout of the WHOLE
 * derived struct, and how to release and to mark the fields §3 does not know about.
 *
 * IT IS ALSO THE BRAND, AND THAT IS WHY `name` IS COMPARED BY POINTER. Every entry in the platform wears ONE
 * class id — the base's — because the opaque is one allocation and a JSValue carries one class; a derived
 * class id is a per-realm PROTOTYPE SLOT and nothing else (the same split core/file/file_system_handle.c
 * makes). So `JS_GetClassID` cannot tell a mark from a measure, and Web IDL §3.7.6 Attributes' brand for
 * `PerformanceMark.prototype.detail` has to be asked of something the page cannot forge: this pointer, which
 * is a static in the component that owns the interface and can only have been written by its own mint. */
typedef struct PerfEntryClass {
    const char      *name;   /* the most-derived interface's IDL identifier — the brand, compared by POINTER */
    /* The DERIVED struct's layout: its size, EVERY owned JSValue in it (§3's three among them) and the borrowed
       `cls` (PERF_ENTRY_CLASS_FIELD). The runtime releases, marks and a flow graph writes an entry by it, as the
       concrete layout of §3's record family. */
    const JSRecordLayout *rec;
} PerfEntryClass;

/* The `cls` field every derived layout states, named by its interface's identifier (performance_entry_declare). */
extern const JSRecordBorrow performance_entry_class_borrow;
#define PERF_ENTRY_CLASS_FIELD(type) \
    { (uint16_t)offsetof(type, base.cls), JS_REC_BORROWED, 0, NULL, NULL, &performance_entry_class_borrow }

/* PERFORMANCE TIMELINE §3's OWN FIELDS — "initialize a PerformanceEntry entry given a DOMHighResTimeStamp
   startTime, a DOMString entryType, a DOMString name, and an optional DOMHighResTimeStamp endTime (default 0)",
   plus PERFORMANCE TIMELINE §3's "A PerformanceEntry has a DOMHighResTimeStamp end time, initially 0" that
   operation's last step writes.
   `name` AND `start_time` ARE JSValues AND NOT A C STRING AND A DOUBLE, and that is the solver half of this
   component rather than a convenience. Both can be UNKNOWN EXTERNAL INPUT — `performance.mark(location.hash)`
   is the ordinary spelling of a name a page did not compute — and PERFORMANCE TIMELINE §3 says each attribute
   "must return the value it is initialized to", so holding the value ITSELF is both the literal reading and
   what keeps a page's `sink(entry.name)` carrying the taint it arrived with. A C string would launder it. */
typedef struct PerfEntry {
    const PerfEntryClass *cls;
    JSValue name;         /* §3's name — a DOMString, or the unknown that denotes one */
    JSValue entry_type;   /* §3's entryType — a DOMString from the entry type registry */
    JSValue start_time;   /* §3's startTime — a DOMHighResTimeStamp, or the unknown that denotes one */
    double  end_time;     /* §3's end time, initially 0 — the operand `duration`'s getter steps branch on */
    /* PERFORMANCE TIMELINE §3's navigation id: "its relevant global object's current navigation id if its relevant global object is
       a Window object, or 0 otherwise", read when the entry is created. Below 2^53 (§2's initial range and
       §5.2's reset bound), so a Number carries it exactly. */
    uint64_t navigation_id;
} PerfEntry;

/* Declares a derived interface's class as one an entry can be minted with, which names it and its layout to a
   flow graph: the deriving component calls it at its init, before it mints (asserted there). Idempotent. */
void performance_entry_declare(const PerfEntryClass *cls);

/* Declared ONCE PER AGENT — the class, the per-realm prototype and interface object it declares, and the
   per-realm slot holding a Window's current navigation id. */
void performance_entry_init(JSContext *ctx);
void performance_entry_free(void);

/* §3's "initialize a PerformanceEntry", as the ONE mint. The caller has already allocated its DERIVED struct
   (whose first member is a PerfEntry) and filled the fields §3 does not own; this performs §3's five steps
   over the base, initializes §3's navigation id from `ctx`'s global, wraps it in an object of THIS realm
   wearing `proto`, and takes ownership of the three values.
   `proto` is the DERIVED interface's prototype and is BORROWED. */
JSValue performance_entry_new(JSContext *ctx, JSValueConst proto, const PerfEntryClass *cls, void *derived,
                              JSValue start_time, JSValue entry_type, JSValue name, double end_time);

/* The base of an entry, or NULL for anything that is not one. Every derived component's accessor reaches its own
   fields through this rather than through JS_GetOpaque. An entry is written once, at its mint, so the record
   answers const and nothing captures it. */
const PerfEntry *performance_entry_of(JSValueConst v);
/* Web IDL §3.7 Interfaces' implementation-check, for §3 itself and for one derived interface. `cls` is the
   deriving component's own static — see PerfEntryClass. */
bool performance_entry_is(JSValueConst v);
bool performance_entry_is_a(JSValueConst v, const PerfEntryClass *cls);

/* §3's interface prototype object FOR THIS REALM — what a derived interface's prototype chains to. */
JSValue performance_entry_proto(JSContext *ctx);

#endif
