/* User Timing §2 and §3: mark(), measure(), clearMarks(), clearMeasures(), PerformanceMark, PerformanceMeasure,
   and the conversions of a mark or a name to a timestamp.

   A mark's name can be unknown input. Where a name is searched for in the performance entry buffer, the
   question is asked one entry at a time through core/idl_name_chain.c, keyed by the entry's own name and never
   by its index, since every mark() changes the indexes. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <math.h>      /* the entry types' maxBufferSize */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "core/realm.h"
#include "core/structured_clone.h"
#include "core/frame/window.h"
#include "core/timing/performance.h"
#include "core/timing/performance_entry.h"
#include "core/timing/performance_observer.h"
#include "core/timing/user_timing.h"
#include "solver/concolic.h"
#include "solver/cow.h"
#include <lexbor/core/base.h>

/* A PerformanceMark: Performance Timeline §3's record first, then `detail`. */
typedef struct {
    PerfEntry base;
    JSValue   detail;   /* owned */
} PerfMark;

/* Every value the record owns, the base's included. The runtime releases, marks and copies an entry by this
   list, so a field missing from it leaks. */
static const uint16_t MARK_VALS[] = { (uint16_t)offsetof(PerfMark, base.name),
                                      (uint16_t)offsetof(PerfMark, base.entry_type),
                                      (uint16_t)offsetof(PerfMark, base.start_time),
                                      (uint16_t)offsetof(PerfMark, detail) };
static const JSRecordField MARK_FIELDS[] = { PERF_ENTRY_CLASS_FIELD(PerfMark) };
static const PerfEntryClass MARK_CLASS;
static bool mark_valid(const void *rec) { return ((const PerfEntry *)rec)->cls == &MARK_CLASS; }
static const JSRecordLayout MARK_REC = { sizeof(PerfMark), MARK_VALS, 4, MARK_FIELDS, 1, NULL, false, NULL,
                                         mark_valid };

/* The brand. Every entry has the one class of core/timing/performance_entry.h, so its interface is told by this
   address. */
static const PerfEntryClass MARK_CLASS = { "PerformanceMark", &MARK_REC };

static JSClassID g_mark_proto_slot;   /* holds each realm's prototype; no object has this class */
static int g_ctor_stepid = -1;        /* the constructor */
static int g_id_mark = -1;            /* mark() */

bool performance_mark_is(JSValueConst v)
{
    return performance_entry_is_a(v, &MARK_CLASS);
}

/* §2.2's `detail`: the copy made when the mark was, so each read answers the same object. */
static JSValue js_mark_get_detail(JSContext *ctx, JSValueConst this_val, int magic)
{
    const PerfEntry *e;

    (void)magic;
    if (!performance_mark_is(this_val))
        return JS_ThrowTypeError(ctx, "PerformanceMark.detail was reached on something that is not a "
                                      "PerformanceMark");
    e = performance_entry_of(this_val);
    DCHECK(e != NULL, "a value that passed §2.2's brand answered no record — the brand IS a read of the record, "
                      "so the two cannot disagree unless the entry was released between them");
    return JS_DupValue(ctx, ((const PerfMark *)e)->detail);
}

/* Navigation Timing §8.1: the read-only attributes of PerformanceTiming, which may not name a mark. The
   interface is not installed here; the names are refused all the same. */
static const char *const PERFORMANCE_TIMING_ATTRS[] = {
    "navigationStart", "unloadEventStart", "unloadEventEnd", "redirectStart", "redirectEnd", "fetchStart",
    "domainLookupStart", "domainLookupEnd", "connectStart", "connectEnd", "secureConnectionStart",
    "requestStart", "responseStart", "responseEnd", "domLoading", "domInteractive",
    "domContentLoadedEventStart", "domContentLoadedEventEnd", "domComplete", "loadEventStart", "loadEventEnd",
};

/* §2.2.1 step 1. An unknown name is judged by its shape's text, which is none of these names. The arm not taken
   only throws. Returns -1 with an exception pending, or 0. */
static int mark_check_name(JSContext *ctx, JSValueConst mark_name)
{
    JSValue global;
    const char *n;
    size_t i;
    bool is_window, refuse = false;

    global = JS_GetGlobalObject(ctx);
    is_window = window_is(global);
    JS_FreeValue(ctx, global);
    if (!is_window) return 0;
    n = concolic_name_cstr(ctx, mark_name);
    if (!n) return -1;
    for (i = 0; i < sizeof PERFORMANCE_TIMING_ATTRS / sizeof PERFORMANCE_TIMING_ATTRS[0]; i++)
        if (strcmp(n, PERFORMANCE_TIMING_ATTRS[i]) == 0) { refuse = true; break; }
    JS_FreeCString(ctx, n);
    if (!refuse) return 0;
    JS_ThrowDOMException(ctx, "SyntaxError",
                         "a mark may not be named after a read only attribute of the PerformanceTiming "
                         "interface");
    return -1;
}

/* §2.2.1's constructor steps, which mark() runs too. `mark_options` is the converted dictionary, or
   JS_UNDEFINED. Returns the entry (owned) or an exception. */
static JSValue mark_construct(JSContext *ctx, JSValueConst mark_name, JSValueConst mark_options)
{
    JSValue proto, obj, detail, start_time, entry_type;
    PerfMark *m;

    /* Step 1. */
    if (mark_check_name(ctx, mark_name) < 0) return JS_EXCEPTION;

    /* Step 5, before the entry exists because it can throw. */
    start_time = idl_dict_get(ctx, mark_options, "startTime");
    if (JS_IsUndefined(start_time)) {
        /* The time performance.now() would give. */
        JS_FreeValue(ctx, start_time);
        start_time = performance_now_value(ctx);
        if (JS_IsException(start_time)) return JS_EXCEPTION;
    } else {
        double d = 0;

        IDL_DCHECK_MEMBER(JS_IsNumber(start_time) || concolic_is(start_time), start_time, "startTime",
                          "DOMHighResTimeStamp, which is a `double`");
        /* An unknown time is judged by its example, and kept unknown. One without an example is taken as not
           negative, since the other arm only throws. */
        if (idl_number_of(ctx, IDL_DOUBLE, start_time, &d) && d < 0) {
            JS_FreeValue(ctx, start_time);
            return JS_ThrowTypeError(ctx, "a mark's startTime may not be negative");
        }
    }

    /* Steps 7 and 8. The spec has no arm for an absent `detail`, which has no default; browsers answer null for
       it. The copy can throw a "DataCloneError". */
    detail = idl_dict_get(ctx, mark_options, "detail");
    if (JS_IsUndefined(detail) || JS_IsNull(detail)) {
        JS_FreeValue(ctx, detail);
        detail = JS_NULL;
    } else {
        JSValue copy = structured_clone(ctx, detail);

        JS_FreeValue(ctx, detail);
        if (JS_IsException(copy)) { JS_FreeValue(ctx, start_time); return JS_EXCEPTION; }
        detail = copy;
    }

    /* Step 2, in the running realm: both ways in are objects this file installed in it. */
    proto = JS_GetClassProto(ctx, g_mark_proto_slot);
    DCHECK(!JS_IsNull(proto), "a PerformanceMark was constructed in a realm that never ran its install — the "
                              "two doors onto this operation are both members installed by that same install, "
                              "so reaching here without it means the prototype was taken from another realm");
    m = lexbor_calloc(1, sizeof *m);
    CHECK(m != NULL, "user timing: a PerformanceMark's record could not be allocated");
    /* Step 4. */
    entry_type = JS_NewString(ctx, "mark");
    if (JS_IsException(entry_type)) {
        free(m);
        JS_FreeValue(ctx, proto);
        JS_FreeValue(ctx, detail);
        JS_FreeValue(ctx, start_time);
        return JS_EXCEPTION;
    }
    m->detail = detail;
    /* Steps 3, 5 and 6. The duration of an entry whose end time is 0 is 0. */
    obj = performance_entry_new(ctx, proto, &MARK_CLASS, m, start_time, entry_type,
                                JS_DupValue(ctx, mark_name), 0);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) { JS_FreeValue(ctx, m->detail); free(m); return JS_EXCEPTION; }
    return obj;
}

/* Neither body runs the page's code: the declaration has converted the arguments and structured_clone is C.
   They are step machines because idl_step_constructor takes one. */
typedef struct { uint8_t unused; } JSMarkCtorState;
static void js_mark_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

#define UT_CTOR_STAGES(X) \
    X(UT_CTOR_BUILD = IDL_STEP_FIRST, \
      "USER TIMING §2.2.1 The PerformanceMark Constructor steps 1-8 (the name check, the object, its four §3 " \
      "fields, and the structured copy of `detail`)")
enum { UT_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UT_CTOR_STEPS[] = { UT_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

#define UT_MARK_STAGES(X) \
    X(UT_MARK_BUILD = IDL_STEP_FIRST, \
      "USER TIMING §2.1.1 mark() steps 1, 2 and 4 (run the PerformanceMark constructor, queue a " \
      "PerformanceEntry, and return the entry); step 3's performance entry buffer is user_timing.h's " \
      "named residual")
enum { UT_MARK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UT_MARK_STEPS[] = { UT_MARK_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* new PerformanceMark(markName, markOptions). */
static int js_mark_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValue obj;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UT_CTOR_BUILD,
           "the PerformanceMark constructor resumed at a stage §2.2.1 does not have — it has one, and nothing "
           "in its eight steps reaches the page's code to rest at");
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "PerformanceMark requires a name"), -1;
    obj = mark_construct(ctx, argv[0], argc > 1 ? argv[1] : JS_UNDEFINED);
    if (JS_IsException(obj)) return -1;
    *presult = obj;
    return 0;
}

/* §2.1.1 mark(). */
static int js_perf_mark_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValue obj;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UT_MARK_BUILD, "§2.1.1's mark() resumed at a stage it does not have");
    DCHECK(performance_is(hdr->this_val),
           "§2.1.1's mark() ran on a receiver that is not a Performance — the declaration states Web IDL §3.7 "
           "Interfaces' implementation check, so reaching the body means idl_implementation_check did not run");
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "mark requires a name"), -1;
    obj = mark_construct(ctx, argv[0], argc > 1 ? argv[1] : JS_UNDEFINED);   /* step 1 */
    if (JS_IsException(obj)) return -1;
    /* Steps 2 and 3: queueing the entry also adds it to the buffer (Performance Timeline §5.1). The constructor
       does neither. */
    performance_observer_queue_entry(ctx, obj);
    *presult = obj;   /* step 4 */
    return 0;
}

static const IdlStepDecl js_mark_ctor_decl = {
    js_mark_ctor_step, sizeof(JSMarkCtorState), js_mark_visit, NULL,
    "USER TIMING §2.2.1 new PerformanceMark(markName, markOptions)", UT_CTOR_STEPS
};
static const IdlStepDecl js_perf_mark_decl = {
    js_perf_mark_step, sizeof(JSMarkCtorState), js_mark_visit, NULL,
    "USER TIMING §2.1.1 Performance.mark(markName, markOptions)", UT_MARK_STEPS
};

/* A PerformanceMeasure. It is a type of its own because the brand is the class's address. */
typedef struct {
    PerfEntry base;
    JSValue   detail;   /* owned */
} PerfMeasure;

static const uint16_t MEASURE_VALS[] = { (uint16_t)offsetof(PerfMeasure, base.name),
                                         (uint16_t)offsetof(PerfMeasure, base.entry_type),
                                         (uint16_t)offsetof(PerfMeasure, base.start_time),
                                         (uint16_t)offsetof(PerfMeasure, detail) };
static const JSRecordField MEASURE_FIELDS[] = { PERF_ENTRY_CLASS_FIELD(PerfMeasure) };
static const PerfEntryClass MEASURE_CLASS;
static bool measure_valid(const void *rec) { return ((const PerfEntry *)rec)->cls == &MEASURE_CLASS; }
static const JSRecordLayout MEASURE_REC = { sizeof(PerfMeasure), MEASURE_VALS, 4, MEASURE_FIELDS, 1, NULL, false,
                                            NULL, measure_valid };

static const PerfEntryClass MEASURE_CLASS = { "PerformanceMeasure", &MEASURE_REC };

static JSClassID g_measure_proto_slot;   /* holds each realm's prototype; no object has this class */
static int g_id_measure = -1;            /* measure() */
static int g_id_clear_marks = -1;        /* clearMarks() */
static int g_id_clear_measures = -1;     /* clearMeasures() */

bool performance_measure_is(JSValueConst v)
{
    return performance_entry_is_a(v, &MEASURE_CLASS);
}

/* §2.3's `detail`, as the mark's. */
static JSValue js_measure_get_detail(JSContext *ctx, JSValueConst this_val, int magic)
{
    const PerfEntry *e;

    (void)magic;
    if (!performance_measure_is(this_val))
        return JS_ThrowTypeError(ctx, "PerformanceMeasure.detail was reached on something that is not a "
                                      "PerformanceMeasure");
    e = performance_entry_of(this_val);
    DCHECK(e != NULL, "a value that passed §2.3's brand answered no record — the brand IS a read of the record");
    return JS_DupValue(ctx, ((const PerfMeasure *)e)->detail);
}

/* §3.2 "Convert a name to a timestamp". Returns 0 with `*out`, or -1 with an exception pending.

   Named residual. Not covered: every name but navigationStart. Steps 3 to 5 subtract two PerformanceTiming
   attributes, and nothing here records those moments, so each is taken as 0 and refused. Next diff builds:
   Navigation Timing §8.1's attributes over core/loader/document_load_timing.h. Absence shows as:
   `performance.measure('t', 'responseEnd')` throwing InvalidAccessError after the response has ended. */
static int ut_name_to_timestamp(JSContext *ctx, const char *name, double *out)
{
    JSValue global;
    bool is_window;

    global = JS_GetGlobalObject(ctx);
    is_window = window_is(global);
    JS_FreeValue(ctx, global);
    if (!is_window) {                                                     /* step 1 */
        JS_ThrowTypeError(ctx, "a PerformanceTiming attribute name may not be used as a mark outside a Window");
        return -1;
    }
    if (strcmp(name, "navigationStart") == 0) { *out = 0; return 0; }     /* step 2 */
    /* Step 5. */
    JS_ThrowDOMException(ctx, "InvalidAccessError",
                         "this user agent has not computed the PerformanceTiming milestone this mark names, so "
                         "§3.2 step 5's endTime is 0");
    return -1;
}

/* The question "is this unknown name X", which measure(), clearMarks() and clearMeasures() share, so that a
   world gives one answer to all three. A parked flow's answers are filed under this text: it names no section,
   which could be renumbered, and it must not change. */
#define UT_NAME_PREDICATE "performance entry buffer (name ="
#define UT_MEASURE_ALGORITHM "USER TIMING §2.1.3 measure()"

typedef struct {
    JSStepHdr hdr;                    /* first, since the driver writes through it */
    IdlNameChainSuppliedKey key;      /* the composed key of the current question; the page's names have no
                                         bound, so it grows */
    JSValue  buffer;                  /* the "mark" buffer being searched (owned) */
    JSValue  operand;                 /* the mark being converted (owned) */
    JSValue  end_ts;                  /* the end time (owned) */
    JSValue  start_ts;                /* the start time, or the first operand of a pair (owned) */
    uint32_t cursor;                  /* entries still to be asked about; the newest is asked first, at cursor - 1 */
    uint8_t  started;                 /* the values above are set; a zeroed JSValue is the integer 0 */
    uint8_t  phase;                   /* 0 end time, 1 its duration, 2 start time, 3 its end, 4 done */
    uint8_t  walking;                 /* the search for the current operand has begun */
} JSMeasureState;

static void js_measure_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSMeasureState *s = st;

    if (s->started) {
        v->val(ctx, &s->buffer);
        v->val(ctx, &s->operand);
        v->val(ctx, &s->end_ts);
        v->val(ctx, &s->start_ts);
    }
    idl_name_chain_supplied_visit(ctx, &s->key, v);
}

static void measure_state_start(JSContext *ctx, JSMeasureState *s)
{
    (void)ctx;
    if (s->started) return;
    s->buffer = JS_UNDEFINED;
    s->operand = JS_UNDEFINED;
    s->end_ts = JS_UNDEFINED;
    s->start_ts = JS_UNDEFINED;
    s->started = 1;
}

/* Entry `i` of the buffer, borrowed from `*pheld`, which the caller frees. */
static const PerfEntry *ut_buffer_entry(JSContext *ctx, JSValueConst buffer, uint32_t i, JSValue *pheld)
{
    JSValue held = JS_GetPropertyUint32(ctx, (JSValue)buffer, i);
    const PerfEntry *e = performance_entry_of(held);

    DCHECK(e != NULL,
           "§2's performance entry buffer holds something that is not a PerformanceEntry — §5.1 step 8.2 is its "
           "only writer and it appends the entry a producer had just minted");
    *pheld = held;
    return e;
}

/* §3.1 "Convert a mark to a timestamp" for s->operand. Returns 0 with `*out` (owned), -1 with an exception
   pending, or a step code to return as it is. `*out` is a value and not a double, because a mark's startTime
   can be unknown.

   Named residual. Not covered: an entry whose own name is unknown. It is passed over, even by a search for the
   very same unknown, because a question is keyed by the entry's name and two unknowns can have one shape. Next
   diff builds: a key from the entry name's identity (concolic_ident_c), and a match without a question where
   the two identities are one. Absence shows as: `performance.mark(x); performance.measure('m', x)` throwing a
   SyntaxError for an x from a reply. */
static int ut_mark_to_timestamp(JSContext *ctx, JSStepHdr *hdr, JSMeasureState *s, JSValue *out)
{
    if (!s->walking) {
        /* Step 3. An unknown takes the string's arm. */
        if (JS_IsNumber(s->operand) && !concolic_is(s->operand)) {
            double d = 0;

            CHECK(JS_ToFloat64(ctx, &d, s->operand) == 0, "§3.1 could not read a number it had just tested");
            if (d < 0) {
                JS_ThrowTypeError(ctx, "a mark given as a timestamp may not be negative");
                return -1;
            }
            *out = JS_DupValue(ctx, s->operand);
            return 0;
        }
        /* Step 1. An unknown is judged by its shape's text, which is none of these names. */
        {
            const char *n = concolic_name_cstr(ctx, s->operand);
            size_t i;
            bool timing_name = false;

            if (!n) return -1;
            for (i = 0; i < sizeof PERFORMANCE_TIMING_ATTRS / sizeof PERFORMANCE_TIMING_ATTRS[0]; i++)
                if (strcmp(n, PERFORMANCE_TIMING_ATTRS[i]) == 0) { timing_name = true; break; }
            if (timing_name) {
                double d = 0;
                int rc = ut_name_to_timestamp(ctx, n, &d);

                JS_FreeCString(ctx, n);
                if (rc < 0) return -1;
                *out = JS_NewFloat64(ctx, d);
                return 0;
            }
            JS_FreeCString(ctx, n);
        }
        /* Step 2. The buffer cannot change during the search, since a fork runs none of the page's code. */
        JS_FreeValue(ctx, s->buffer);
        s->buffer = performance_observer_buffer(ctx, "mark");
        s->cursor = 0;
        {
            JSValue lenv = JS_GetPropertyStr(ctx, s->buffer, "length");
            uint32_t n = 0;

            CHECK(JS_ToUint32(ctx, &n, lenv) == 0, "§2's performance entry buffer answered no length");
            JS_FreeValue(ctx, lenv);
            s->cursor = n;
        }
        s->walking = 1;
    }

    for (;;) {
        JSValue held, ex;
        const PerfEntry *e;
        const char *member;
        size_t member_len;
        int real, rc;
        bool yes = false, searched_unknown = concolic_is(s->operand) != 0;

        /* No entry is left. */
        if (s->cursor == 0) {
            JS_ThrowDOMException(ctx, "SyntaxError",
                                 "§3.1 found no PerformanceMark in the performance entry buffer with this name");
            return -1;
        }
        e = ut_buffer_entry(ctx, s->buffer, s->cursor - 1, &held);
        /* An entry this search cannot name. */
        if (concolic_is(e->name)) {
            JS_FreeValue(ctx, held);
            s->cursor--;
            continue;
        }
        if (!searched_unknown) {
            /* Two known names: nothing to fork. */
            bool same = JS_IsStrictEqual(ctx, s->operand, e->name);

            if (same) { *out = JS_DupValue(ctx, e->start_time); JS_FreeValue(ctx, held); return 0; }
            JS_FreeValue(ctx, held);
            s->cursor--;
            continue;
        }
        /* `real` is the outcome for the operand's example, by running the comparison. */
        member = JS_ToCStringLen(ctx, &member_len, e->name);
        if (!member) { JS_FreeValue(ctx, held); return -1; }
        ex = concolic_example(ctx, s->operand);
        real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : (JS_IsStrictEqual(ctx, ex, e->name) ? 1 : 0);
        JS_FreeValue(ctx, ex);
        rc = idl_name_chain_ask_supplied(ctx, hdr, &s->key, s->operand, UT_NAME_PREDICATE, member, member_len, real,
                                         UT_MEASURE_ALGORITHM, &yes);
        JS_FreeCString(ctx, member);
        if (rc) { JS_FreeValue(ctx, held); return rc; }
        if (yes) {
            *out = JS_DupValue(ctx, e->start_time);
            JS_FreeValue(ctx, held);
            return 0;
        }
        JS_FreeValue(ctx, held);
        s->cursor--;
    }
}

/* Whether the union's dictionary arm was taken. The declaration forked an unknown over the two arms, and the
   string arm keeps the unknown itself. */
static bool ut_is_options(JSValueConst v)
{
    return JS_IsObject(v) && !concolic_is(v);
}

/* A resolved timestamp as a double, or false.

   Named residual. Not covered: a time that is unknown. The record's end time is a double, so a measure to such
   a mark ends in the DFAIL at the caller, and a measure from one is made and fails performance_entry.c's assert
   when `duration` is read. Next diff builds: PerfEntry's end time as a value, in every derived record's list of
   owned values, and a `duration` getter that is a step machine (idl_install_accessor_step), since its test for
   0 must fork. Absence shows as: a measure between marks whose `startTime` came from a reply. */
static bool ut_timestamp_double(JSContext *ctx, JSValueConst v, double *out)
{
    if (!JS_IsNumber(v) || concolic_is(v)) return false;
    CHECK(JS_ToFloat64(ctx, out, v) == 0, "§3.1 answered a number that could not be read back");
    return true;
}

#define UT_MEASURE_STAGES(X) \
    X(UT_MEASURE_RESOLVE = IDL_STEP_FIRST, \
      "USER TIMING §2.1.3 measure() steps 1-12 (the three refusals, §3.1's end-time and start-time " \
      "conversions, and the PerformanceMeasure this returns) — the stage is re-entered once per link of " \
      "§3.1's elimination chain, which is the only thing in it that parks")
enum { UT_MEASURE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UT_MEASURE_STEPS[] = { UT_MEASURE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_perf_measure_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSMeasureState *s = st;
    JSValueConst name_arg = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst sou = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValueConst end_mark = argc > 2 ? argv[2] : JS_UNDEFINED;
    bool opts = ut_is_options(sou);
    JSValue m_start, m_end, m_duration, m_detail;
    bool has_start, has_end, has_duration, has_detail, end_given;
    int rc;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UT_MEASURE_RESOLVE, "§2.1.3's measure() resumed at a stage it does not have");
    DCHECK(performance_is(hdr->this_val),
           "§2.1.3's measure() ran on a receiver that is not a Performance — the declaration states Web IDL "
           "§3.7 Interfaces' implementation check, so reaching the body means idl_implementation_check did not "
           "run");
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "measure requires a name"), -1;
    measure_state_start(ctx, s);

    /* Read again on each entry; they are the converted dictionary's own values, so this runs none of the page's
       code. */
    m_detail   = opts ? idl_dict_get(ctx, sou, "detail")   : JS_UNDEFINED;
    m_duration = opts ? idl_dict_get(ctx, sou, "duration") : JS_UNDEFINED;
    m_end      = opts ? idl_dict_get(ctx, sou, "end")      : JS_UNDEFINED;
    m_start    = opts ? idl_dict_get(ctx, sou, "start")    : JS_UNDEFINED;
    has_detail = !JS_IsUndefined(m_detail);
    has_duration = !JS_IsUndefined(m_duration);
    has_end = !JS_IsUndefined(m_end);
    has_start = !JS_IsUndefined(m_start);
    end_given = !JS_IsUndefined(end_mark);

#define UT_MEASURE_FREE_MEMBERS() do { \
        JS_FreeValue(ctx, m_detail); JS_FreeValue(ctx, m_duration); \
        JS_FreeValue(ctx, m_end); JS_FreeValue(ctx, m_start); \
    } while (0)
#define UT_MEASURE_THROW(msg) do { \
        UT_MEASURE_FREE_MEMBERS(); \
        JS_ThrowTypeError(ctx, msg); \
        return -1; \
    } while (0)

    /* Step 1. */
    if (opts && (has_start || has_end || has_duration || has_detail)) {
        if (end_given)
            UT_MEASURE_THROW("measure() may not be given an endMark beside a PerformanceMeasureOptions");
        if (!has_start && !has_end)
            UT_MEASURE_THROW("a PerformanceMeasureOptions with no start and no end member cannot be measured");
        if (has_start && has_duration && has_end)
            UT_MEASURE_THROW("a PerformanceMeasureOptions may not carry start, duration and end together");
    }

    /* Steps 2 and 3. Each may convert two marks and each conversion can park, so the phase is on the state and
       a resumed entry goes on where it was. */
    for (;;) {
        JSValueConst op = JS_UNDEFINED;
        JSValue resolved;
        double a = 0, b = 0;

        if (s->phase == 4) break;                                          /* steps 4 to 12 */
        switch (s->phase) {
        case 0:                                                            /* step 2, the end time */
            if (end_given)                       { op = end_mark; break; }
            if (opts && has_end)                 { op = m_end; break; }
            /* start plus duration: the start first */
            if (opts && has_start && has_duration) { op = m_start; break; }
            /* The time performance.now() would give. */
            JS_FreeValue(ctx, s->end_ts);
            s->end_ts = performance_now_value(ctx);
            if (JS_IsException(s->end_ts)) { UT_MEASURE_FREE_MEMBERS(); return -1; }
            s->phase = 2;
            continue;
        case 1: op = m_duration; break;                                    /* then the duration */
        case 2:                                                            /* step 3, the start time */
            if (opts && has_start)                 { op = m_start; break; }
            /* end minus duration: the duration first */
            if (opts && has_duration && has_end)   { op = m_duration; break; }
            /* The string arm, which an unknown takes too. */
            if (!opts && !JS_IsUndefined(sou))     { op = sou; break; }
            JS_FreeValue(ctx, s->start_ts);
            s->start_ts = JS_NewFloat64(ctx, 0);
            s->phase = 4;
            continue;
        case 3: op = m_end; break;                                         /* then the end */
        default:
            DFAIL("§2.1.3's measure() reached a phase its own machine does not declare");
            UT_MEASURE_FREE_MEMBERS();
            return JS_ThrowTypeError(ctx, "measure() reached an internal phase it does not declare"), -1;
        }
        if (!s->walking) {
            JS_FreeValue(ctx, s->operand);
            s->operand = JS_DupValue(ctx, op);
        }
        rc = ut_mark_to_timestamp(ctx, hdr, s, &resolved);
        if (rc) { UT_MEASURE_FREE_MEMBERS(); return rc; }
        /* The search belongs to one conversion. */
        s->walking = 0;
        JS_FreeValue(ctx, s->buffer);
        s->buffer = JS_UNDEFINED;
        switch (s->phase) {
        case 0:
            if (end_given || (opts && has_end)) {
                JS_FreeValue(ctx, s->end_ts);
                s->end_ts = resolved;
                s->phase = 2;
            } else {
                /* The start, held here until its duration is known; step 3 then replaces it. */
                JS_FreeValue(ctx, s->start_ts);
                s->start_ts = resolved;
                s->phase = 1;
            }
            break;
        case 1:
            /* end = start + duration */
            if (!ut_timestamp_double(ctx, s->start_ts, &a) || !ut_timestamp_double(ctx, resolved, &b)) {
                JS_FreeValue(ctx, resolved);
                UT_MEASURE_FREE_MEMBERS();
                DFAIL("§2.1.3 step 2 resolved a start or a duration that is not a real timestamp — see "
                      "ut_timestamp_double's residual: PERFORMANCE TIMELINE §3's record holds `end time` as a "
                      "C double, so the entry this would mint cannot carry the value");
                return JS_ThrowTypeError(ctx, "this engine cannot measure between marks whose timestamps are "
                                              "not real numbers"), -1;
            }
            JS_FreeValue(ctx, resolved);
            JS_FreeValue(ctx, s->end_ts);
            s->end_ts = JS_NewFloat64(ctx, a + b);
            s->phase = 2;
            break;
        case 2:
            JS_FreeValue(ctx, s->start_ts);
            s->start_ts = resolved;
            s->phase = (opts && !has_start && has_duration && has_end) ? 3 : 4;
            break;
        case 3:
            /* start = end - duration; start_ts holds the duration */
            if (!ut_timestamp_double(ctx, s->start_ts, &a) || !ut_timestamp_double(ctx, resolved, &b)) {
                JS_FreeValue(ctx, resolved);
                UT_MEASURE_FREE_MEMBERS();
                DFAIL("§2.1.3 step 3 resolved a duration or an end that is not a real timestamp — see "
                      "ut_timestamp_double's residual");
                return JS_ThrowTypeError(ctx, "this engine cannot measure between marks whose timestamps are "
                                              "not real numbers"), -1;
            }
            JS_FreeValue(ctx, resolved);
            JS_FreeValue(ctx, s->start_ts);
            s->start_ts = JS_NewFloat64(ctx, b - a);
            s->phase = 4;
            break;
        default:
            DFAIL("§2.1.3's measure() completed a conversion in a phase that asks for none");
            JS_FreeValue(ctx, resolved);
            UT_MEASURE_FREE_MEMBERS();
            return JS_ThrowTypeError(ctx, "measure() completed a conversion it did not ask for"), -1;
        }
    }

    /* Steps 4 to 12. Performance Timeline §3's getter answers 0 for the duration of an entry whose end time is
       0, so a measure to `navigationStart` reads 0 although its start is later. */
    {
        JSValue proto, obj, detail, entry_type;
        PerfMeasure *m;
        double end_d = 0;

        if (!ut_timestamp_double(ctx, s->end_ts, &end_d)) {
            UT_MEASURE_FREE_MEMBERS();
            DFAIL("§2.1.3 step 8 has an end time that is not a real timestamp — see ut_timestamp_double's "
                  "residual");
            return JS_ThrowTypeError(ctx, "this engine cannot measure to a mark whose timestamp is not a real "
                                          "number"), -1;
        }
        /* Step 9. The copy can throw a "DataCloneError". */
        if (!has_detail || JS_IsNull(m_detail)) {
            detail = JS_NULL;
        } else {
            detail = structured_clone(ctx, m_detail);
            if (JS_IsException(detail)) { UT_MEASURE_FREE_MEMBERS(); return -1; }
        }
        UT_MEASURE_FREE_MEMBERS();

        /* Step 4, in the running realm. */
        proto = JS_GetClassProto(ctx, g_measure_proto_slot);
        DCHECK(!JS_IsNull(proto),
               "a PerformanceMeasure was minted in a realm that never ran its install — the only door onto "
               "this operation is a member that same install declared");
        m = lexbor_calloc(1, sizeof *m);
        CHECK(m != NULL, "user timing: a PerformanceMeasure's record could not be allocated");
        /* Step 6. */
        entry_type = JS_NewString(ctx, "measure");
        if (JS_IsException(entry_type)) {
            free(m);
            JS_FreeValue(ctx, proto);
            JS_FreeValue(ctx, detail);
            return -1;
        }
        m->detail = detail;
        /* Steps 5, 7 and 8. */
        obj = performance_entry_new(ctx, proto, &MEASURE_CLASS, m, JS_DupValue(ctx, s->start_ts), entry_type,
                                    JS_DupValue(ctx, name_arg), end_d);
        JS_FreeValue(ctx, proto);
        if (JS_IsException(obj)) { JS_FreeValue(ctx, m->detail); free(m); return -1; }
        /* Steps 10 and 11: queueing the entry also adds it to the buffer. */
        performance_observer_queue_entry(ctx, obj);
        *presult = obj;                                                    /* step 12 */
        return 0;
    }
#undef UT_MEASURE_THROW
#undef UT_MEASURE_FREE_MEMBERS
    /* Not reached. It throws, so that an edit cannot make it return -1 with no exception pending. */
    DFAIL("§2.1.3's measure() fell out of its own steps 4-12");
    return JS_ThrowTypeError(ctx, "measure() fell out of its own steps"), -1;
}

static const IdlStepDecl js_perf_measure_decl = {
    js_perf_measure_step, sizeof(JSMeasureState), js_measure_visit, NULL,
    "USER TIMING §2.1.3 Performance.measure(measureName, startOrMeasureOptions, endMark)", UT_MEASURE_STEPS
};

/* §2.1.2 clearMarks() and §2.1.4 clearMeasures(), one algorithm over an entry type.

   The removal comes after the search. A fork parks inside the search, and a sibling that resumed there would
   find the buffer shorter than its cursor. Once a question answers yes the name is known, so the other entries
   are compared with it and no further question is asked.

   Named residual. Not covered: an entry whose own name is unknown, which only a call without an argument
   removes. Next diff builds: the key that ut_mark_to_timestamp's residual names. Absence shows as: a mark that
   is still found after a clear by the same unknown name. */

#define UT_CLEAR_MARKS_ALGORITHM "USER TIMING §2.1.2 clearMarks()"
#define UT_CLEAR_MEASURES_ALGORITHM "USER TIMING §2.1.4 clearMeasures()"

typedef struct {
    JSStepHdr hdr;                    /* first, since the driver writes through it */
    IdlNameChainSuppliedKey key;
    JSValue  buffer;                  /* the entry type's buffer (owned) */
    JSValue  pinned;                  /* the name a question settled, or JS_UNDEFINED (owned) */
    uint32_t cursor;                  /* entries still to be asked about */
    uint8_t  started;                 /* the values above are set; a zeroed JSValue is the integer 0 */
    uint8_t  walking;                 /* the search has begun */
    uint8_t  settled;                 /* the search is over; `pinned` is the name, or nothing matched */
} JSClearState;

static void js_clear_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSClearState *s = st;

    if (s->started) {
        v->val(ctx, &s->buffer);
        v->val(ctx, &s->pinned);
    }
    idl_name_chain_supplied_visit(ctx, &s->key, v);
}

/* Remove the entries named `keep`, or all of them when it is JS_UNDEFINED. The array is rewritten in place,
   since the entry tuple and its readers hold this one. */
static void ut_clear_remove(JSContext *ctx, JSValueConst buffer, const PerfEntryClass *cls, JSValueConst keep)
{
    uint32_t n = 0, i, k = 0;
    JSValue lenv = JS_GetPropertyStr(ctx, (JSValue)buffer, "length");

    CHECK(JS_ToUint32(ctx, &n, lenv) == 0, "§2's performance entry buffer answered no length");
    JS_FreeValue(ctx, lenv);
    for (i = 0; i < n; i++) {
        JSValue held = JS_GetPropertyUint32(ctx, (JSValue)buffer, i);
        const PerfEntry *e = performance_entry_of(held);
        bool remove;

        DCHECK(e != NULL, "§2's performance entry buffer holds something that is not a PerformanceEntry");
        /* A tuple holds the entries of one type (Performance Timeline §5.1 step 6). */
        DCHECK(e->cls == cls,
               "a performance entry tuple holds an entry of another interface — §5.1 step 6 keys the tuple by "
               "the entry's own entryType, so the two populations cannot differ unless a producer minted an "
               "entry whose entryType is not its interface's");
        remove = JS_IsUndefined(keep) ? true : JS_IsStrictEqual(ctx, e->name, keep);
        if (!remove) {
            if (k != i) JS_DefinePropertyValueUint32(ctx, (JSValue)buffer, k, JS_DupValue(ctx, held), JS_PROP_C_W_E);
            k++;
        }
        JS_FreeValue(ctx, held);
    }
    /* Dropping the tail releases the removed entries. */
    JS_SetPropertyStr(ctx, (JSValue)buffer, "length", JS_NewUint32(ctx, k));
}

/* The body of both. `algorithm` names the caller in the chain's asserts. */
static int ut_clear_step(JSContext *ctx, JSStepHdr *hdr, JSClearState *s, int argc, JSValueConst *argv,
                         const char *entry_type, const PerfEntryClass *cls, const char *algorithm)
{
    JSValueConst name = argc > 0 ? argv[0] : JS_UNDEFINED;

    if (!s->started) {
        s->buffer = JS_UNDEFINED;
        s->pinned = JS_UNDEFINED;
        s->started = 1;
    }
    /* Step 1. An explicit undefined counts as omitted. */
    if (JS_IsUndefined(name)) {
        JSValue buf = performance_observer_buffer(ctx, entry_type);

        ut_clear_remove(ctx, buf, cls, JS_UNDEFINED);
        JS_FreeValue(ctx, buf);
        return 0;
    }
    /* Step 2 for a known name. */
    if (!concolic_is(name)) {
        JSValue buf = performance_observer_buffer(ctx, entry_type);

        ut_clear_remove(ctx, buf, cls, name);
        JS_FreeValue(ctx, buf);
        return 0;
    }
    /* Step 2 for an unknown name: search, then remove. */
    if (!s->walking && !s->settled) {
        JSValue lenv;
        uint32_t n = 0;

        JS_FreeValue(ctx, s->buffer);
        s->buffer = performance_observer_buffer(ctx, entry_type);
        lenv = JS_GetPropertyStr(ctx, s->buffer, "length");
        CHECK(JS_ToUint32(ctx, &n, lenv) == 0, "§2's performance entry buffer answered no length");
        JS_FreeValue(ctx, lenv);
        s->cursor = n;
        s->walking = 1;
    }
    while (!s->settled) {
        JSValue held, ex;
        const PerfEntry *e;
        const char *member;
        size_t member_len;
        int real, rc;
        bool yes = false;

        /* No entry has this name, so nothing is removed. */
        if (s->cursor == 0) { s->settled = 1; break; }
        held = JS_GetPropertyUint32(ctx, s->buffer, s->cursor - 1);
        e = performance_entry_of(held);
        DCHECK(e != NULL, "§2's performance entry buffer holds something that is not a PerformanceEntry");
        if (concolic_is(e->name)) {   /* an entry this search cannot name */
            JS_FreeValue(ctx, held);
            s->cursor--;
            continue;
        }
        member = JS_ToCStringLen(ctx, &member_len, e->name);
        if (!member) { JS_FreeValue(ctx, held); return -1; }
        ex = concolic_example(ctx, name);
        real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : (JS_IsStrictEqual(ctx, ex, e->name) ? 1 : 0);
        JS_FreeValue(ctx, ex);
        rc = idl_name_chain_ask_supplied(ctx, hdr, &s->key, name, UT_NAME_PREDICATE, member, member_len, real,
                                         algorithm, &yes);
        JS_FreeCString(ctx, member);
        if (rc) { JS_FreeValue(ctx, held); return rc; }
        if (yes) {
            JS_FreeValue(ctx, s->pinned);
            s->pinned = JS_DupValue(ctx, e->name);
            s->settled = 1;
        }
        JS_FreeValue(ctx, held);
        if (!s->settled) s->cursor--;
    }
    /* Nothing parks from here on. */
    if (!JS_IsUndefined(s->pinned))
        ut_clear_remove(ctx, s->buffer, cls, s->pinned);
    JS_FreeValue(ctx, s->buffer);
    s->buffer = JS_UNDEFINED;
    s->walking = 0;
    return 0;
}

#define UT_CLEAR_MARKS_STAGES(X) \
    X(UT_CLEAR_MARKS_RUN = IDL_STEP_FIRST, \
      "USER TIMING §2.1.2 clearMarks() steps 1-3 — re-entered once per link of the elimination chain an " \
      "unknown markName asks, which is the only thing in it that parks")
enum { UT_CLEAR_MARKS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UT_CLEAR_MARKS_STEPS[] = { UT_CLEAR_MARKS_STAGES(JS_STEP_STAGE_LABEL) NULL };

#define UT_CLEAR_MEASURES_STAGES(X) \
    X(UT_CLEAR_MEASURES_RUN = IDL_STEP_FIRST, \
      "USER TIMING §2.1.4 clearMeasures() steps 1-3 — re-entered once per link of the elimination chain an " \
      "unknown measureName asks, which is the only thing in it that parks")
enum { UT_CLEAR_MEASURES_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UT_CLEAR_MEASURES_STEPS[] = { UT_CLEAR_MEASURES_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_clear_marks_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                               JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    (void)presult; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UT_CLEAR_MARKS_RUN, "§2.1.2's clearMarks() resumed at a stage it does not have");
    DCHECK(performance_is(hdr->this_val),
           "§2.1.2's clearMarks() ran on a receiver that is not a Performance — the declaration states Web IDL "
           "§3.7 Interfaces' implementation check");
    return ut_clear_step(ctx, hdr, st, argc, argv, "mark", &MARK_CLASS, UT_CLEAR_MARKS_ALGORITHM);
}

static int js_clear_measures_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                  JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    (void)presult; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UT_CLEAR_MEASURES_RUN, "§2.1.4's clearMeasures() resumed at a stage it does not have");
    DCHECK(performance_is(hdr->this_val),
           "§2.1.4's clearMeasures() ran on a receiver that is not a Performance — the declaration states Web "
           "IDL §3.7 Interfaces' implementation check");
    return ut_clear_step(ctx, hdr, st, argc, argv, "measure", &MEASURE_CLASS, UT_CLEAR_MEASURES_ALGORITHM);
}

static const IdlStepDecl js_clear_marks_decl = {
    js_clear_marks_step, sizeof(JSClearState), js_clear_visit, NULL,
    "USER TIMING §2.1.2 Performance.clearMarks(markName)", UT_CLEAR_MARKS_STEPS
};
static const IdlStepDecl js_clear_measures_decl = {
    js_clear_measures_step, sizeof(JSClearState), js_clear_visit, NULL,
    "USER TIMING §2.1.4 Performance.clearMeasures(measureName)", UT_CLEAR_MEASURES_STEPS
};

static void user_timing_install(JSContext *ctx)
{
    JSValue base, proto, prev, ctor, perf_proto, global, mproto;

    prev = JS_GetClassProto(ctx, g_mark_proto_slot);
    DCHECK(JS_IsNull(prev), "user_timing_install ran twice in one realm — everything already holding the first "
                            "PerformanceMark.prototype would answer out of a discarded object");
    JS_FreeValue(ctx, prev);

    base = performance_entry_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "PerformanceMark.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceMark");
    idl_install_accessor_no_user_code(ctx, proto, "detail", js_mark_get_detail, 0, -1);
    JS_SetClassProto(ctx, g_mark_proto_slot, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "PerformanceMark", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the PerformanceMark interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceMark", ctor);
    JS_FreeValue(ctx, global);

    /* Not constructible: §2.3's IDL has no constructor. */
    base = performance_entry_proto(ctx);
    mproto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(mproto), "PerformanceMeasure.prototype could not be allocated");
    idl_interface_tag(ctx, mproto, "PerformanceMeasure");
    idl_install_accessor_no_user_code(ctx, mproto, "detail", js_measure_get_detail, 0, -1);
    JS_SetClassProto(ctx, g_measure_proto_slot, JS_DupValue(ctx, mproto));
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceMeasure",
                                         idl_interface_object(ctx, "PerformanceMeasure", mproto));
    JS_FreeValue(ctx, global);
    JS_FreeValue(ctx, mproto);

    /* The members on Performance. core/platform.c's row order installs its prototype first. */
    perf_proto = performance_proto(ctx);
    idl_install_method(ctx, perf_proto, "mark", g_id_mark);
    idl_install_method(ctx, perf_proto, "measure", g_id_measure);
    idl_install_method(ctx, perf_proto, "clearMarks", g_id_clear_marks);
    idl_install_method(ctx, perf_proto, "clearMeasures", g_id_clear_measures);
    JS_FreeValue(ctx, perf_proto);
}

void user_timing_init(JSContext *ctx)
{
    JSClassDef d = { "PerformanceMark" };
    JSClassDef dm = { "PerformanceMeasure" };
    /* PerformanceMarkOptions. Neither member has a default, so that step 5 can tell an absent `startTime`. */
    static const IdlDictMember MARK_OPTIONS[] = {
        { "detail",    IDL_ANY,    false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "startTime", IDL_DOUBLE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    };
    static const IdlArgType MARK_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };

    DCHECK(g_mark_proto_slot == 0, "user_timing_init ran twice — §2.2's prototype slot and the two machines "
                                   "are declared once per AGENT");
    performance_entry_declare(&MARK_CLASS);
    performance_entry_declare(&MEASURE_CLASS);
    JS_NewClassID(JS_GetRuntime(ctx), &g_mark_proto_slot);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_mark_proto_slot, &d) == 0,
          "PerformanceMark: the per-realm prototype slot could not be declared");
    /* No object has this class, so it needs no finalizer: a mark has Performance Timeline §3's class. */

    /* PerformanceMeasureOptions, in lexicographical order, which is the order Web IDL §3.2.17 reads the members
       in and a page can observe.

       Named residual. Not covered: the type of `start` and `end`, (DOMString or DOMHighResTimeStamp).
       core/idl_args.h has no row for it, so they cross unconverted: §3.1's test agrees with the union for a
       string or a number, but an object's `toString` runs from C and its string is not searched for, and an
       unknown takes the string arm alone. Next diff builds: a row that forks its arm. Absence shows as: one
       world for `{start: x}` with an x from a reply. */
    static const IdlDictMember MEASURE_OPTIONS[] = {
        { "detail",   IDL_ANY,    false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "duration", IDL_DOUBLE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "end",      IDL_ANY,    false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "start",    IDL_ANY,    false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    };
    static const IdlArgType MEASURE_ARGS[3] = { IDL_DOMSTRING, IDL_STRING_OR_DICT, IDL_DOMSTRING };

    g_ctor_stepid = idl_method_id_step(ctx, MARK_ARGS, 2, MARK_OPTIONS, 2, &js_mark_ctor_decl, 0);
    idl_optional_from(1);
    g_id_mark = idl_method_id_step(ctx, MARK_ARGS, 2, MARK_OPTIONS, 2, &js_perf_mark_decl, 0);
    idl_optional_from(1);
    /* `new` has no receiver to check, so only the members state one. */
    idl_this_iface(performance_is, "Performance");

    g_id_measure = idl_method_id_step(ctx, MEASURE_ARGS, 3, MEASURE_OPTIONS,
                                      (int)(sizeof MEASURE_OPTIONS / sizeof MEASURE_OPTIONS[0]),
                                      &js_perf_measure_decl, 0);
    idl_optional_from(1);
    idl_this_iface(performance_is, "Performance");

    {
        static const IdlArgType CLEAR_ARGS[1] = { IDL_DOMSTRING };

        g_id_clear_marks = idl_method_id_step(ctx, CLEAR_ARGS, 1, NULL, 0, &js_clear_marks_decl, 0);
        idl_optional_from(0);
        idl_this_iface(performance_is, "Performance");
        g_id_clear_measures = idl_method_id_step(ctx, CLEAR_ARGS, 1, NULL, 0, &js_clear_measures_decl, 0);
        idl_optional_from(0);
        idl_this_iface(performance_is, "Performance");
    }

    JS_NewClassID(JS_GetRuntime(ctx), &g_measure_proto_slot);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_measure_proto_slot, &dm) == 0,
          "PerformanceMeasure: the per-realm prototype slot could not be declared");

    agent_state_class("user_timing", &g_mark_proto_slot,
                      "USER TIMING §2.2's PerformanceMark per-realm prototype slot, and this component's "
                      "declaration latch");
    agent_state_id("user_timing", &g_ctor_stepid, "§2.2.1's constructor machine");
    /* The Timing Entry Types Registry's rows for the two types: available from the timeline, with no maximum
       buffer size. The literals are static, and the observer keeps the pointers. */
    performance_observer_declare_entry_type("mark", INFINITY);
    performance_observer_declare_entry_type("measure", INFINITY);
    agent_state_id("user_timing", &g_id_mark, "§2.1.1's mark() machine");
    agent_state_id("user_timing", &g_id_measure, "§2.1.3's measure() machine");
    agent_state_id("user_timing", &g_id_clear_marks, "§2.1.2's clearMarks() machine");
    agent_state_id("user_timing", &g_id_clear_measures, "§2.1.4's clearMeasures() machine");
    agent_state_class("user_timing", &g_measure_proto_slot, "§2.3's PerformanceMeasure prototype slot");
    realm_declare_intrinsic(user_timing_install);
}

void user_timing_free(void)
{
    /* Nothing to free: the prototypes belong to the realms and the records to their objects. The undo resets
       every slot this file declared, the prototype slot that user_timing_init asserts on included. */
    agent_state_undo("user_timing");
}
