/* Performance Timeline §4 The PerformanceObserver interface, §5.1 Queue a PerformanceEntry, §5.3 Queue the
   PerformanceObserver task and §5.6 Determine if a performance entry buffer is full. See
   performance_observer.h.

   The lists here (an observer's state, the registered observers, the entry buffers) are JS arrays: a flow's
   writes to them are property writes, which its delta captures and a park carries. */

/* Named residual. Not covered: "this's relevant global object" where the receiver is of another realm. The
   members use the realm of the function. Next diff builds: the observer's realm, held in its state. Absence
   shows as: an iframe's `observe` called on its parent's observer listens to the iframe's timeline, and in
   Chrome 159 to the parent's. */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/events/report_exception.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/timing/performance_entry.h"
#include "core/timing/performance_observer.h"
#include "core/timing/performance_observer_entry_list.h"

/* §4's four concepts of an observer, in an own slot of it. */
enum { PO_S_CALLBACK = 0, PO_S_BUFFER, PO_S_TYPE, PO_S_DROPPED, PO_S_COUNT };

/* §4's observer type, "undefined", "single" or "multiple". A page never sees it. */
typedef enum { PO_TYPE_UNDEFINED = 0, PO_TYPE_SINGLE, PO_TYPE_MULTIPLE } PoObserverType;

/* §4's registered performance observer, a member of §2's list. */
enum { PO_R_OBSERVER = 0, PO_R_OPTIONS, PO_R_COUNT };

/* §2's performance entry tuple. */
enum { PO_T_BUFFER = 0, PO_T_MAX, PO_T_DROPPED, PO_T_COUNT };

static JSClassID g_class;
static JSValue   g_state_key = JS_UNDEFINED;
static JSAtom    g_atom_state = JS_ATOM_NULL;
/* §5.3's performance observer task queued flag, a property of the realm's list of registered observers, since
   it too is written per flow. */
static JSAtom    g_atom_queued = JS_ATOM_NULL;
static JSClassID g_reg_slot = JS_INVALID_CLASS_ID;      /* this realm's §2 list of registered performance observer objects */
static JSClassID g_notify_slot = JS_INVALID_CLASS_ID;   /* this realm's §5.3 task callee */
static JSClassID g_types_slot = JS_INVALID_CLASS_ID;    /* this realm's §4.5 frozen array of supported entry types */
static JSClassID g_buf_slot = JS_INVALID_CLASS_ID;      /* this realm's §2 performance entry buffer map, keyed by entry type */
static int       g_notify_stepid = -1;
static int       g_id_ctor = -1, g_id_observe = -1, g_id_take = -1, g_id_disconnect = -1;
static int       g_ready;

/* §4.5's types, as the components that mint them declared them. */
#define PO_MAX_ENTRY_TYPES 32
static const char *g_entry_types[PO_MAX_ENTRY_TYPES];
/* Each type's maxBufferSize, `Infinite` for some, so a double. Valid below g_n_entry_types, whose reset at the
   agent's release covers both arrays. */
static double      g_entry_type_max[PO_MAX_ENTRY_TYPES];
static int         g_n_entry_types;

void performance_observer_declare_entry_type(const char *name, double max_buffer_size)
{
    int i;

    DCHECK(name != NULL && *name != '\0',
           "an entry type was declared with no name — §4.5's array holds the registry's own key for a type, "
           "and a producer that cannot name its type has nothing to declare");
    for (i = 0; i < g_n_entry_types; i++)
        DCHECK(strcmp(g_entry_types[i], name) != 0,
               "one entry type was declared by two producers — §4.5's array answers WHICH TYPES THIS BUILD CAN "
               "MINT, so two declarations are two answers to one question and §5.1 step 4.1 would then have two "
               "producers it cannot tell apart");
    DCHECK(max_buffer_size > 0,
           "an entry type was declared with a maxBufferSize of zero or less — the TIMING ENTRY TYPES REGISTRY "
           "writes a positive count or `Infinite` for every row, and §5.6's test is `num current entries is "
           "less than maxBufferSize`, so a non-positive one answers FULL for the first entry ever minted and "
           "the type's buffer could never hold anything");
    CHECK(g_n_entry_types < PO_MAX_ENTRY_TYPES,
          "more entry types were declared than §4.5's array can hold");
    g_entry_type_max[g_n_entry_types] = max_buffer_size;
    g_entry_types[g_n_entry_types++] = name;
}

bool performance_observer_entry_type_declared(const char *name)
{
    for (int i = 0; i < g_n_entry_types; i++)
        if (strcmp(g_entry_types[i], name) == 0) return true;
    return false;
}

static uint32_t po_len(JSContext *ctx, JSValueConst arr)
{
    JSValue v = JS_GetPropertyStr(ctx, (JSValue)arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static void po_push(JSContext *ctx, JSValueConst arr, JSValue v)
{
    JS_DefinePropertyValueUint32(ctx, (JSValue)arr, po_len(ctx, arr), v, JS_PROP_C_W_E);
}

/* A new Array of the same members. */
static JSValue po_clone(JSContext *ctx, JSValueConst arr)
{
    JSValue out = JS_NewArray(ctx);
    uint32_t n = po_len(ctx, arr), i;

    CHECK(!JS_IsException(out), "a Performance Timeline list copy could not be allocated");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, (JSValue)arr, i), JS_PROP_C_W_E);
    return out;
}

/* §2's list of registered performance observer objects of this realm. Owned. */
static JSValue po_reg_list(JSContext *ctx)
{
    JSValue list = realm_value_get(ctx, g_reg_slot);

    DCHECK(JS_IsArray(list),
           "a realm was asked for §2's list of registered performance observer objects before "
           "performance_observer_install_realm built one — it is built EAGERLY with the realm precisely so "
           "that no flow's own `observe` is what creates it");
    return list;
}

/* §2's performance entry buffer map of this realm, an object keyed by entry type. Owned. */
static JSValue po_buffer_map(JSContext *ctx)
{
    JSValue m = realm_value_get(ctx, g_buf_slot);

    DCHECK(JS_IsObject(m),
           "a realm was asked for §2's performance entry buffer map before performance_observer_install_realm "
           "built one — it is built EAGERLY with the realm precisely so that no flow's own mint is what "
           "creates it, which would put the baseline map in that one flow's COW delta");
    return m;
}

/* §2's relevant performance entry tuple. Owned. `entry_type` is a mint's own literal and never an unknown. */
static JSValue po_tuple(JSContext *ctx, JSValueConst entry_type)
{
    JSValue map, t;
    const char *k;

    DCHECK(JS_IsString(entry_type),
           "§5.1 step 6 was asked for the tuple of an entryType that is not a string — PERFORMANCE TIMELINE "
           "§3 says an entry's entryType is a DOMString from the entry type registry and every producer here "
           "mints it as a literal, so a non-string means a mint passed a page's value into that field");
    k = JS_ToCString(ctx, entry_type);
    CHECK(k != NULL, "§5.1 step 6 could not read an entryType it had just asserted is a string");
    map = po_buffer_map(ctx);
    t = JS_GetPropertyStr(ctx, map, k);
    DCHECK(JS_IsArray(t),
           "§5.1 step 6 found no performance entry tuple for an entry type this build minted — the map is "
           "built at install from the SAME declared table §4.5's array is, and po_should_add_entry already "
           "asserts the type was declared, so a missing tuple means the map and that table disagree");
    JS_FreeValue(ctx, map);
    JS_FreeCString(ctx, k);
    return t;
}

/* §5.6. It counts the entry as dropped when the buffer is full. */
static bool po_buffer_full(JSContext *ctx, JSValueConst tuple)
{
    JSValue buf = JS_GetPropertyUint32(ctx, (JSValue)tuple, PO_T_BUFFER);
    JSValue maxv = JS_GetPropertyUint32(ctx, (JSValue)tuple, PO_T_MAX);
    JSValue dropped;
    double max = 0, n;
    int64_t d = 0;

    DCHECK(JS_IsArray(buf), "a §2 performance entry tuple carries no performance entry buffer");
    n = (double)po_len(ctx, buf);
    JS_FreeValue(ctx, buf);
    CHECK(JS_ToFloat64(ctx, &max, maxv) == 0, "a §2 tuple's maxBufferSize could not be read back as a number");
    JS_FreeValue(ctx, maxv);
    if (n < max) return false;
    dropped = JS_GetPropertyUint32(ctx, (JSValue)tuple, PO_T_DROPPED);
    CHECK(JS_ToInt64(ctx, &d, dropped) == 0, "a §2 tuple's dropped entries count could not be read back");
    JS_FreeValue(ctx, dropped);
    JS_DefinePropertyValueUint32(ctx, (JSValue)tuple, PO_T_DROPPED, JS_NewInt64(ctx, d + 1), JS_PROP_C_W_E);
    return true;
}

/* §5.3 step 3.3.7's sum over one registered observer's options. observe() keeps only declared types, so each
   has a tuple. */
static int64_t po_dropped_total(JSContext *ctx, JSValueConst rec)
{
    JSValue opts = JS_GetPropertyUint32(ctx, (JSValue)rec, PO_R_OPTIONS);
    uint32_t n = po_len(ctx, opts), i;
    int64_t total = 0;

    for (i = 0; i < n; i++) {
        JSValue item = JS_GetPropertyUint32(ctx, opts, i);
        JSValue one = idl_dict_get(ctx, item, "type");
        JSValue many = idl_dict_get(ctx, item, "entryTypes");
        uint32_t m, k;

        /* §4.2 step 3 refuses the two together, so an item has one of them. */
        if (JS_IsString(one)) {
            JSValue t = po_tuple(ctx, one), d = JS_GetPropertyUint32(ctx, t, PO_T_DROPPED);
            int64_t v = 0;

            CHECK(JS_ToInt64(ctx, &v, d) == 0, "a §2 tuple's dropped entries count could not be read back");
            total += v;
            JS_FreeValue(ctx, d);
            JS_FreeValue(ctx, t);
        }
        m = JS_IsArray(many) ? po_len(ctx, many) : 0;
        for (k = 0; k < m; k++) {
            JSValue et = JS_GetPropertyUint32(ctx, many, k);
            JSValue t, d;
            int64_t v = 0;

            if (!JS_IsString(et)) { JS_FreeValue(ctx, et); continue; }
            t = po_tuple(ctx, et);
            d = JS_GetPropertyUint32(ctx, t, PO_T_DROPPED);
            CHECK(JS_ToInt64(ctx, &v, d) == 0, "a §2 tuple's dropped entries count could not be read back");
            total += v;
            JS_FreeValue(ctx, d);
            JS_FreeValue(ctx, t);
            JS_FreeValue(ctx, et);
        }
        JS_FreeValue(ctx, many);
        JS_FreeValue(ctx, one);
        JS_FreeValue(ctx, item);
    }
    JS_FreeValue(ctx, opts);
    return total;
}

JSValue performance_observer_buffer(JSContext *ctx, const char *entry_type)
{
    JSValue map = po_buffer_map(ctx), buf, t;

    DCHECK(entry_type != NULL && *entry_type != '\0',
           "§2's performance entry buffer was asked for by a caller that named no entry type");
    t = JS_GetPropertyStr(ctx, map, entry_type);
    JS_FreeValue(ctx, map);
    DCHECK(JS_IsArray(t),
           "§2's performance entry buffer was asked for an entry type this build does not declare — the map "
           "holds a tuple per DECLARED type, so a caller reaching here has named a type no producer minted "
           "and would read an absence as an empty timeline");
    buf = JS_GetPropertyUint32(ctx, t, PO_T_BUFFER);
    JS_FreeValue(ctx, t);
    return buf;
}

/* The observer's state (owned), or the TypeError of a receiver that is not one. */
static JSValue po_state(JSContext *ctx, JSValueConst v)
{
    JSValue s;

    if (JS_GetClassID(v) != g_class)
        return JS_ThrowTypeError(ctx, "Illegal invocation");
    if (JS_GetOwnSlot(ctx, &s, v, g_atom_state) <= 0)
        s = JS_UNDEFINED;
    DCHECK(JS_IsArray(s),
           "a PerformanceObserver carries no state — §4's constructor writes every one of its four concepts "
           "before the object exists, so one without them was built somewhere that is not this file");
    return s;
}

/* The index of the record in this realm's list whose observer is `obs`, or -1. */
static int po_registration_of(JSContext *ctx, JSValueConst list, JSValueConst obs)
{
    uint32_t n = po_len(ctx, list), i;

    for (i = 0; i < n; i++) {
        JSValue rec = JS_GetPropertyUint32(ctx, (JSValue)list, i);
        JSValue o = JS_GetPropertyUint32(ctx, rec, PO_R_OBSERVER);
        bool same = JS_VALUE_GET_PTR(o) == JS_VALUE_GET_PTR(obs);

        JS_FreeValue(ctx, o);
        JS_FreeValue(ctx, rec);
        if (same) return (int)i;
    }
    return -1;
}

/* Whether §4.5's array holds `name`, a string that the declaration converted. */

/* Named residual. Not covered: a `type` that is an unknown, which strict equality finds in no list. Next diff
   builds: observe() as a step machine that forks over it. Absence shows as: `observe({ type:
   location.hash.slice(1) })` that registers nothing on any path. */
static bool po_type_supported(JSContext *ctx, JSValueConst name)
{
    JSValue types = realm_value_get(ctx, g_types_slot);
    uint32_t n, i;
    bool found = false;

    DCHECK(JS_IsArray(types), "a realm was asked for §4.5's frozen array before its install built one");
    n = po_len(ctx, types);
    for (i = 0; i < n && !found; i++) {
        JSValue t = JS_GetPropertyUint32(ctx, types, i);

        found = JS_IsStrictEqual(ctx, t, name);
        JS_FreeValue(ctx, t);
    }
    JS_FreeValue(ctx, types);
    return found;
}

/* The registry's "should add entry" row of a type. Every type this build declares has the row "Return true". A
   type with another row (`event`, over durationThreshold) adds its own here, and takes the options. */
static bool po_should_add_entry(JSContext *ctx, JSValueConst entry_type)
{
    DCHECK(po_type_supported(ctx, entry_type),
           "§5.1 step 4.1.1 asked `should add entry` of an entry type no producer in this build declared — the "
           "algorithm is a ROW OF THE TIMING ENTRY TYPES REGISTRY per type, and this function answers the one "
           "row the declared types have (`mark`: \"Return true\"). A new producer states its own row here");
    return true;
}

#define PO_NOTIFY_STAGES(X)                                                                                   \
    X(PO_NOTIFY_CALLBACK, "PERFORMANCE TIMELINE §5.3 step 3.3.9 (invoking po's observer callback with "        \
                          "« observerEntryList, po, callbackOptions » and po as the callback this value), "    \
                          "one observer per rest")                                                             \
    X(PO_NOTIFY_REPORT,   "PERFORMANCE TIMELINE §5.3 step 3.3.9's \"report\" callback-this-value behaviour — " \
                          "Web IDL §3.12's report-an-exception, which is HTML §8.1.4.6")
enum { PO_NOTIFY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PO_NOTIFY_STEPS[] = { PO_NOTIFY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;        /* first, as the driver requires */
    JSValue   notify;     /* step 3.2's copy of the list */
    uint32_t  i;
    JSValue   cur;        /* the observer whose callback is in flight (owned) */
    JSValue   entry_list; /* step 3.3.5's list */
    JSValue   cbopts;     /* step 3.3.8's options */
    uint8_t   phase;      /* step_call_run's own */
    /* Whether the owned fields are set. A new state is zeroed, and a zeroed JSValue is the number 0. */
    uint8_t   started;
    uint8_t   checkpointing;   /* a callback returned, and the checkpoint after it is due */
    uint8_t   reporting;
    JSValue   exc;
    ReportExceptionWork rep;
    JSValue   cb[5];      /* [this, callback, entryList, observer, callbackOptions] */
} PoNotifyTask;

static void js_po_notify_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PoNotifyTask *s = st;
    int k;

    v->val(ctx, &s->notify);
    v->val(ctx, &s->cur);
    v->val(ctx, &s->entry_list);
    v->val(ctx, &s->cbopts);
    v->val(ctx, &s->exc);
    report_exception_work_visit(ctx, &s->rep, v);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static JSValue js_po_notify_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx;
    (void)st;
    (void)take_result;
    return JS_UNDEFINED;
}

static int js_po_notify_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PoNotifyTask *s = st;
    int r, k;

    DCHECK(s->hdr.stage == PO_NOTIFY_CALLBACK || s->hdr.stage == PO_NOTIFY_REPORT,
           "§5.3's task resumed into a stage that section does not have");
    if (!s->started) {
        JSValue list;

        /* Every owned field is set before anything can fail, because the teardown frees them all. */
        s->notify = s->cur = s->entry_list = s->cbopts = s->exc = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        report_exception_work_start(&s->rep);
        s->reporting = s->checkpointing = 0;
        s->started = 1;
        s->i = 0;
        list = po_reg_list(ctx);
        /* Step 3.1, before the walk, so an entry that a callback queues asks for a new task. */
        JS_SetProperty(ctx, list, g_atom_queued, JS_FALSE);
        s->notify = po_clone(ctx, list);                                  /* step 3.2 */
        JS_FreeValue(ctx, list);
    }
    for (;;) {
        JSValue ignored = JS_UNDEFINED, cbfn, ostate;

        /* Web IDL §3.12's clean up after running script performs a microtask checkpoint before the exception is
           reported. */
        if (s->checkpointing) {
            r = step_checkpoint_run(ctx, &s->hdr);
            if (r) return r;
            s->checkpointing = 0;
        }
        if (s->reporting) {
            r = report_exception_run(ctx, &s->rep, s->exc, cb_result, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            s->reporting = 0;
            STEP_GOTO(s->hdr.stage, PO_NOTIFY_CALLBACK, &s->phase, NULL);
            JS_FreeValue(ctx, s->exc);
            s->exc = JS_UNDEFINED;
        }
        if (JS_IsUndefined(s->cur)) {
            JSValue rec, po, buffer, entries;
            uint32_t nbuf;

            if (s->i >= po_len(ctx, s->notify)) {
                JS_FreeValue(ctx, s->notify);
                s->notify = JS_UNDEFINED;
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_DONE;
            }
            rec = JS_GetPropertyUint32(ctx, s->notify, s->i++);           /* step 3.3 */
            po = JS_GetPropertyUint32(ctx, rec, PO_R_OBSERVER);           /* step 3.3.1 */
            ostate = po_state(ctx, po);
            DCHECK(!JS_IsException(ostate),
                   "§4's registered-observer list held a record whose observer is not a PerformanceObserver — "
                   "§4.2 steps 6.5 and 7.4 are the only writers of that list and both set it to `this`");
            buffer = JS_GetPropertyUint32(ctx, ostate, PO_S_BUFFER);
            nbuf = po_len(ctx, buffer);
            entries = po_clone(ctx, buffer);                              /* step 3.3.2 */
            JS_FreeValue(ctx, buffer);
            if (nbuf == 0) {                                              /* step 3.3.3 */
                JS_FreeValue(ctx, entries);
                JS_FreeValue(ctx, ostate);
                JS_FreeValue(ctx, po);
                JS_FreeValue(ctx, rec);
                continue;
            }
            /* Step 3.3.4. A new Array, since `entries` is what the callback reads. */
            JS_DefinePropertyValueUint32(ctx, ostate, PO_S_BUFFER, JS_NewArray(ctx), JS_PROP_C_W_E);
            s->entry_list = performance_observer_entry_list_new(ctx, entries);   /* step 3.3.5 */
            JS_FreeValue(ctx, entries);
            /* Steps 3.3.6 to 3.3.8. An observer requires dropped entries from each observe() to its next
               delivery. The count is 0 while every declared type's maxBufferSize is `Infinite`. */
            {
                JSValue req = JS_GetPropertyUint32(ctx, ostate, PO_S_DROPPED);
                bool requires_dropped = JS_ToBool(ctx, req) != 0;                /* step 3.3.7's test */

                JS_FreeValue(ctx, req);
                s->cbopts = JS_NewObject(ctx);                                   /* step 3.3.8 */
                CHECK(!JS_IsException(s->cbopts),
                      "§4.1's PerformanceObserverCallbackOptions could not be allocated");
                if (requires_dropped) {                                          /* steps 3.3.7.1 and 3.3.7.2 */
                    JS_SetPropertyStr(ctx, s->cbopts, "droppedEntriesCount",
                                      JS_NewInt64(ctx, po_dropped_total(ctx, rec)));
                    JS_DefinePropertyValueUint32(ctx, ostate, PO_S_DROPPED, JS_FALSE,
                                                 JS_PROP_C_W_E);   /* step 3.3.7.3 */
                }
                /* Otherwise the member is absent, not undefined, which `in` would find. */
            }
            JS_FreeValue(ctx, ostate);
            JS_FreeValue(ctx, rec);
            s->cur = po;
        }
        /* Step 3.3.9: the callback, with `this` the observer. */
        {
            JSValueConst args[3];

            ostate = po_state(ctx, s->cur);
            DCHECK(!JS_IsException(ostate), "§5.3's walk lost its observer's state mid-callback");
            cbfn = JS_GetPropertyUint32(ctx, ostate, PO_S_CALLBACK);
            JS_FreeValue(ctx, ostate);
            args[0] = s->entry_list;
            args[1] = s->cur;
            args[2] = s->cbopts;
            r = step_call_run(ctx, &s->phase, s->cb, 5, cbfn, s->cur, 3, args, cb_result, &ignored,
                              out_cb, out_argc);
            JS_FreeValue(ctx, cbfn);
            cb_result = JS_UNDEFINED;
            if (r > 0) return JS_STEP_CALL;
        }
        /* The "report" behaviour: the exception is reported and the walk goes on. */
        if (JS_IsException(ignored)) {
            ignored = JS_UNDEFINED;
            s->exc = JS_GetException(ctx);
            s->reporting = 1;
            STEP_GOTO(s->hdr.stage, PO_NOTIFY_REPORT, &s->phase, NULL);
        }
        JS_FreeValue(ctx, ignored);
        JS_FreeValue(ctx, s->cur);
        JS_FreeValue(ctx, s->entry_list);
        JS_FreeValue(ctx, s->cbopts);
        s->cur = s->entry_list = s->cbopts = JS_UNDEFINED;
        s->checkpointing = 1;
    }
}

static const JSTrampStepDef js_po_notify_def = {
    sizeof(PoNotifyTask), js_po_notify_step, js_po_notify_fini, 0,
    /* A callback's exception comes back to this machine, which reports it. */
    .catches_abrupt = 1, .visit = js_po_notify_visit,
    .algorithm = "PERFORMANCE TIMELINE §5.3 queue the PerformanceObserver task",
    .steps = PO_NOTIFY_STEPS,
    .host_steps = 1   /* only ever a queued task's callee */
};

/* §5.3, for the realm `ctx`. */
static void po_queue_task(JSContext *ctx)
{
    JSValue list = po_reg_list(ctx), flag, fn;
    bool queued;

    flag = JS_GetProperty(ctx, list, g_atom_queued);
    queued = JS_ToBool(ctx, flag);
    JS_FreeValue(ctx, flag);
    if (queued) { JS_FreeValue(ctx, list); return; }                      /* step 1 */
    JS_SetProperty(ctx, list, g_atom_queued, JS_TRUE);                    /* step 2 */
    JS_FreeValue(ctx, list);
    /* Step 3, on the performance timeline task source. The callee is this realm's own function. */
    fn = realm_value_get(ctx, g_notify_slot);
    DCHECK(JS_IsFunction(ctx, fn),
           "§5.3's task was queued in a realm that never built its own notification driver");
    JS_EnqueueCallTask(ctx, fn, 0, NULL, TASK_SOURCE_PERFORMANCE_TIMELINE);
    JS_FreeValue(ctx, fn);
}

/* §5.1 step 4.1's test of one options dictionary. */
static bool po_options_want(JSContext *ctx, JSValueConst options, JSValueConst entry_type)
{
    JSValue types = idl_dict_get(ctx, options, "entryTypes");
    JSValue type;
    bool want = false;

    if (!JS_IsUndefined(types)) {
        uint32_t n = po_len(ctx, types), i;

        for (i = 0; i < n && !want; i++) {
            JSValue t = JS_GetPropertyUint32(ctx, types, i);

            want = JS_IsStrictEqual(ctx, t, entry_type);
            JS_FreeValue(ctx, t);
        }
    }
    JS_FreeValue(ctx, types);
    if (want) return true;
    type = idl_dict_get(ctx, options, "type");
    want = !JS_IsUndefined(type) && JS_IsStrictEqual(ctx, type, entry_type);
    JS_FreeValue(ctx, type);
    return want;
}

/* §5.1 steps 1 to 5 and 9: the interested observers hear of `entry`. */
void performance_observer_notify_entry(JSContext *ctx, JSValueConst entry)
{
    const PerfEntry *e = performance_entry_of(entry);
    JSValue list, interested;
    uint32_t n, i, k;

    DCHECK(e != NULL,
           "§5.1 Queue a PerformanceEntry was handed something that is not a PerformanceEntry — its callers are "
           "the mints of the timing standards in this build, each of which has just built one");
    interested = JS_NewArray(ctx);                                        /* step 1 */
    CHECK(!JS_IsException(interested), "§5.1 step 1's interested-observer set could not be allocated");
    /* Steps 2 and 3 are the entry's type and `ctx`. */
    list = po_reg_list(ctx);
    n = po_len(ctx, list);
    for (i = 0; i < n; i++) {                                             /* step 4 */
        JSValue rec = JS_GetPropertyUint32(ctx, list, i);
        JSValue opts = JS_GetPropertyUint32(ctx, rec, PO_R_OPTIONS);
        uint32_t no = po_len(ctx, opts), j;
        bool wants = false;

        for (j = 0; j < no && !wants; j++) {                              /* step 4.1 */
            JSValue o = JS_GetPropertyUint32(ctx, opts, j);

            wants = po_options_want(ctx, o, e->entry_type);
            JS_FreeValue(ctx, o);
        }
        if (wants && po_should_add_entry(ctx, e->entry_type))             /* step 4.1.1 */
            po_push(ctx, interested, JS_GetPropertyUint32(ctx, rec, PO_R_OBSERVER));
        JS_FreeValue(ctx, opts);
        JS_FreeValue(ctx, rec);
    }
    JS_FreeValue(ctx, list);
    n = po_len(ctx, interested);
    for (k = 0; k < n; k++) {                                             /* step 5 */
        JSValue po = JS_GetPropertyUint32(ctx, interested, k);
        JSValue st = po_state(ctx, po);
        JSValue buffer;

        DCHECK(!JS_IsException(st), "§5.1 step 5 met an interested observer that is not a PerformanceObserver");
        buffer = JS_GetPropertyUint32(ctx, st, PO_S_BUFFER);
        po_push(ctx, buffer, JS_DupValue(ctx, entry));                    /* step 5.1 */
        JS_FreeValue(ctx, buffer);
        JS_FreeValue(ctx, st);
        JS_FreeValue(ctx, po);
    }
    JS_FreeValue(ctx, interested);
    po_queue_task(ctx);                                                   /* step 9 */
}

void performance_observer_add_entry(JSContext *ctx, JSValueConst entry)
{
    const PerfEntry *e = performance_entry_of(entry);
    JSValue tuple = po_tuple(ctx, e->entry_type);                         /* step 6 */

    if (po_should_add_entry(ctx, e->entry_type) &&                        /* steps 7 and 8 */
        !po_buffer_full(ctx, tuple)) {                                    /* step 8.1 */
        JSValue buf = JS_GetPropertyUint32(ctx, tuple, PO_T_BUFFER);

        po_push(ctx, buf, JS_DupValue(ctx, entry));                       /* step 8.2 */
        JS_FreeValue(ctx, buf);
    }
    JS_FreeValue(ctx, tuple);
}

void performance_observer_queue_entry(JSContext *ctx, JSValueConst entry)
{
    /* Step 9's task is queued before steps 6 to 8, and no task runs between the two. */
    performance_observer_notify_entry(ctx, entry);
    performance_observer_add_entry(ctx, entry);
}

JSValue performance_observer_entries(JSContext *ctx, JSContext *realm, JSValueConst name, JSValueConst type)
{
    JSValue all, map = po_buffer_map(realm), out;
    int i;

    /* §5.4 steps 3 to 5. Every declared type is available from the timeline; a type that is not (`event`,
       `longtask`) is skipped here, by a flag of its declaration. Filtering the joined buffers and sorting once is
       step 5 and step 6 together, since step 5.3's own sort is of a part of the same list. */
    all = JS_NewArray(ctx);
    CHECK(!JS_IsException(all), "§5.4's joined buffers could not be allocated");
    for (i = 0; i < g_n_entry_types; i++) {
        JSValue t = JS_GetPropertyStr(ctx, map, g_entry_types[i]);
        JSValue buf = JS_GetPropertyUint32(ctx, t, PO_T_BUFFER);
        uint32_t n = po_len(ctx, buf), k;

        for (k = 0; k < n; k++) po_push(ctx, all, JS_GetPropertyUint32(ctx, buf, k));
        JS_FreeValue(ctx, buf);
        JS_FreeValue(ctx, t);
    }
    JS_FreeValue(ctx, map);
    out = performance_filter_buffer(ctx, all, name, type);
    JS_FreeValue(ctx, all);
    return out;
}

static JSValue js_po_observe(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = po_state(ctx, this_val), list, entry_types, type, rec, opts;
    bool et_present, type_present, other_present;
    PoObserverType otype;
    int at;

    (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    /* The declaration converts the dictionary even for a call with no argument. */
    DCHECK(argc >= 1 && JS_IsObject(argv[0]),
           "observe's options reached the body without the object the dictionary conversion builds — §4's IDL "
           "writes `optional PerformanceObserverInit options = {}` and this body reads it rather than "
           "inventing one");
    /* Step 1 is `ctx`. No member has a default, so an omitted one is absent here. */
    entry_types = idl_dict_get(ctx, argv[0], "entryTypes");
    type        = idl_dict_get(ctx, argv[0], "type");
    et_present   = !JS_IsUndefined(entry_types);
    type_present = !JS_IsUndefined(type);
    /* Step 3 throws for any member beside entryTypes. Chrome 159 throws for `type` alone: with `buffered` or
       Event Timing's durationThreshold it registers the observer and ignores the member, as step 6 does. */
    other_present = type_present;
    if (!et_present && !type_present) {                                   /* step 2 */
        JS_FreeValue(ctx, entry_types);
        JS_FreeValue(ctx, type);
        JS_FreeValue(ctx, state);
        return JS_ThrowTypeError(ctx, "PerformanceObserver.observe requires entryTypes or type");
    }
    if (et_present && other_present) {                                    /* step 3 */
        JS_FreeValue(ctx, entry_types);
        JS_FreeValue(ctx, type);
        JS_FreeValue(ctx, state);
        return JS_ThrowTypeError(ctx, "entryTypes cannot be used together with type");
    }
    {                                                                     /* step 4 */
        JSValue cur = JS_GetPropertyUint32(ctx, state, PO_S_TYPE);
        int32_t t = PO_TYPE_UNDEFINED;

        JS_ToInt32(ctx, &t, cur);
        JS_FreeValue(ctx, cur);
        otype = (PoObserverType)t;
        /* After steps 2 and 3, one of the two members is present and the other absent. */
        if (otype == PO_TYPE_UNDEFINED)                                   /* step 4.1 */
            otype = et_present ? PO_TYPE_MULTIPLE : PO_TYPE_SINGLE;       /* steps 4.1.1 and 4.1.2 */
        if ((otype == PO_TYPE_SINGLE && et_present) ||                    /* step 4.2 */
            (otype == PO_TYPE_MULTIPLE && type_present)) {                /* step 4.3 */
            JS_FreeValue(ctx, entry_types);
            JS_FreeValue(ctx, type);
            JS_FreeValue(ctx, state);
            return JS_ThrowDOMException(ctx, "InvalidModificationError",
                                        "this observer was already observing with the other of "
                                        "PerformanceObserverInit's two selectors");
        }
        JS_DefinePropertyValueUint32(ctx, state, PO_S_TYPE, JS_NewInt32(ctx, (int32_t)otype), JS_PROP_C_W_E);
    }
    JS_DefinePropertyValueUint32(ctx, state, PO_S_DROPPED, JS_TRUE, JS_PROP_C_W_E);              /* step 5 */
    list = po_reg_list(ctx);
    at = po_registration_of(ctx, list, this_val);
    if (otype == PO_TYPE_MULTIPLE) {                                      /* step 6 */
        JSValue kept = JS_NewArray(ctx);                                  /* steps 6.1 and 6.2 */
        uint32_t n = po_len(ctx, entry_types), i;

        CHECK(!JS_IsException(kept), "§4.2 step 6.1's entry types sequence could not be allocated");
        for (i = 0; i < n; i++) {
            JSValue t = JS_GetPropertyUint32(ctx, entry_types, i);

            /* Named residual. Not covered: the worlds of an unknown entry type, which is its example here and
               is dropped with none. Next diff builds: step 6.2's test asked of the unknown per supported type.
               Absence shows as: an observer whose entry types come from a reply observing one fixed set. */
            if (concolic_is(t)) {
                JSValue ex = concolic_example_string(ctx, t);

                JS_FreeValue(ctx, t);
                t = ex;
            }
            if (po_type_supported(ctx, t)) po_push(ctx, kept, t);
            else JS_FreeValue(ctx, t);
        }
        if (po_len(ctx, kept) == 0) {                                     /* step 6.3: abort these steps */
            JS_FreeValue(ctx, kept);
            JS_FreeValue(ctx, list);
            JS_FreeValue(ctx, entry_types);
            JS_FreeValue(ctx, type);
            JS_FreeValue(ctx, state);
            return JS_UNDEFINED;
        }
        /* Step 6.2 narrows the options' own sequence, which steps 6.4 and 6.5 store and §5.1 reads. The
           dictionary is the conversion's object, so a page does not see the write. */
        JS_SetPropertyStr(ctx, (JSValue)argv[0], "entryTypes", kept);
        opts = JS_NewArray(ctx);
        CHECK(!JS_IsException(opts), "§4.2 step 6.4's options list could not be allocated");
        po_push(ctx, opts, JS_DupValue(ctx, argv[0]));
        if (at >= 0) {                                                    /* step 6.4 */
            JSValue r = JS_GetPropertyUint32(ctx, list, (uint32_t)at);

            JS_DefinePropertyValueUint32(ctx, r, PO_R_OPTIONS, opts, JS_PROP_C_W_E);
            JS_FreeValue(ctx, r);
        } else {                                                          /* step 6.5 */
            rec = JS_NewArray(ctx);
            CHECK(!JS_IsException(rec), "§4.2 step 6.5's registered performance observer could not be allocated");
            JS_DefinePropertyValueUint32(ctx, rec, PO_R_OBSERVER, JS_DupValue(ctx, this_val), JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, rec, PO_R_OPTIONS, opts, JS_PROP_C_W_E);
            po_push(ctx, list, rec);
        }
    } else {                                                              /* step 7 */
        DCHECK(otype == PO_TYPE_SINGLE, "§4.2 step 7.1's assertion: the observer type is \"single\" here");
        if (!po_type_supported(ctx, type)) {                              /* step 7.2: abort these steps */
            JS_FreeValue(ctx, list);
            JS_FreeValue(ctx, entry_types);
            JS_FreeValue(ctx, type);
            JS_FreeValue(ctx, state);
            return JS_UNDEFINED;
        }
        if (at >= 0) {                                                    /* step 7.3 */
            JSValue r = JS_GetPropertyUint32(ctx, list, (uint32_t)at);
            uint32_t n, j;
            int found = -1;

            opts = JS_GetPropertyUint32(ctx, r, PO_R_OPTIONS);
            n = po_len(ctx, opts);
            for (j = 0; j < n && found < 0; j++) {                        /* step 7.3.1 */
                JSValue o = JS_GetPropertyUint32(ctx, opts, j);
                JSValue ot = idl_dict_get(ctx, o, "type");

                if (!JS_IsUndefined(ot) && JS_IsStrictEqual(ctx, ot, type)) found = (int)j;
                JS_FreeValue(ctx, ot);
                JS_FreeValue(ctx, o);
            }
            if (found >= 0) JS_DefinePropertyValueUint32(ctx, opts, (uint32_t)found, JS_DupValue(ctx, argv[0]),
                                                         JS_PROP_C_W_E);
            else po_push(ctx, opts, JS_DupValue(ctx, argv[0]));           /* step 7.3.2 */
            JS_FreeValue(ctx, opts);
            JS_FreeValue(ctx, r);
        } else {                                                          /* step 7.4 */
            opts = JS_NewArray(ctx);
            CHECK(!JS_IsException(opts), "§4.2 step 7.4's options list could not be allocated");
            po_push(ctx, opts, JS_DupValue(ctx, argv[0]));
            rec = JS_NewArray(ctx);
            CHECK(!JS_IsException(rec), "§4.2 step 7.4's registered performance observer could not be allocated");
            JS_DefinePropertyValueUint32(ctx, rec, PO_R_OBSERVER, JS_DupValue(ctx, this_val), JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, rec, PO_R_OPTIONS, opts, JS_PROP_C_W_E);
            po_push(ctx, list, rec);
        }
        /* Step 7.5. */
        {
            JSValue flag = idl_dict_get(ctx, argv[0], "buffered");
            bool buffered_set = JS_ToBool(ctx, flag) != 0;

            JS_FreeValue(ctx, flag);
            if (buffered_set) {
                JSValue tuple = po_tuple(ctx, type);                      /* step 7.5.1 */
                JSValue buf = JS_GetPropertyUint32(ctx, tuple, PO_T_BUFFER);
                JSValue obuf = JS_GetPropertyUint32(ctx, state, PO_S_BUFFER);
                uint32_t nb = po_len(ctx, buf), b;

                for (b = 0; b < nb; b++) {                                /* step 7.5.2 */
                    JSValue entry = JS_GetPropertyUint32(ctx, buf, b);

                    if (po_should_add_entry(ctx, type))
                        po_push(ctx, obuf, JS_DupValue(ctx, entry));
                    JS_FreeValue(ctx, entry);
                }
                JS_FreeValue(ctx, obuf);
                JS_FreeValue(ctx, buf);
                JS_FreeValue(ctx, tuple);
                po_queue_task(ctx);                                       /* step 7.5.3 */
            }
        }
    }
    JS_FreeValue(ctx, list);
    JS_FreeValue(ctx, entry_types);
    JS_FreeValue(ctx, type);
    JS_FreeValue(ctx, state);
    return JS_UNDEFINED;
}

/* §4.3 takeRecords(). */
static JSValue js_po_take(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = po_state(ctx, this_val), buffer, out;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    buffer = JS_GetPropertyUint32(ctx, state, PO_S_BUFFER);
    out = po_clone(ctx, buffer);
    JS_FreeValue(ctx, buffer);
    /* A new Array, since the page keeps the old one's copy. */
    JS_DefinePropertyValueUint32(ctx, state, PO_S_BUFFER, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_FreeValue(ctx, state);
    return out;
}

static JSValue js_po_disconnect(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = po_state(ctx, this_val), list;
    int at;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    list = po_reg_list(ctx);
    at = po_registration_of(ctx, list, this_val);
    if (at >= 0) {                                                        /* step 1 */
        uint32_t n = po_len(ctx, list), i;

        for (i = (uint32_t)at + 1; i < n; i++)
            JS_DefinePropertyValueUint32(ctx, list, i - 1, JS_GetPropertyUint32(ctx, list, i), JS_PROP_C_W_E);
        JS_SetPropertyStr(ctx, list, "length", JS_NewUint32(ctx, n - 1));
    }
    JS_FreeValue(ctx, list);
    /* Step 2. */
    JS_DefinePropertyValueUint32(ctx, state, PO_S_BUFFER, JS_NewArray(ctx), JS_PROP_C_W_E);
    /* Step 3's options list is a member of the registered observer, which step 1 has removed. */
    JS_FreeValue(ctx, state);
    return JS_UNDEFINED;
}

/* §4.5's static attribute. The array is made once per realm, as [SameObject] requires. */
static JSValue js_po_supported(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue types = realm_value_get(ctx, g_types_slot);

    (void)this_val; (void)magic;
    DCHECK(JS_IsArray(types),
           "§4.5's getter answered out of a realm that never built its own array — it is built EAGERLY with "
           "the realm, so an absence here is an install column that did not run rather than a page reading "
           "too early");
    return types;
}

typedef struct { uint8_t unused; } JSPoCtorState;
static void js_po_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

#define PO_CTOR_STAGES(X)                                                                                     \
    X(PO_CTOR_BUILD = IDL_STEP_FIRST,                                                                         \
      "PERFORMANCE TIMELINE §4 \"The PerformanceObserver interface\" new PerformanceObserver(callback) "     \
      "(\"create a new PerformanceObserver object "                                                            \
      "with its observer callback set to callback and then return it\", with §4's other three concepts at "    \
      "the initial values that section states)")
enum { PO_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PO_CTOR_STEPS[] = { PO_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_po_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                           JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValue obj, state, proto;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == PO_CTOR_BUILD,
           "the PerformanceObserver constructor resumed at a stage §4 does not have");
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "PerformanceObserver requires a callback"), -1;
    DCHECK(JS_IsFunction(ctx, argv[0]),
           "PerformanceObserver's callback reached the body unconverted — §4 declares it a "
           "PerformanceObserverCallback, and Web IDL §3.2.19 Callback function types' brand test is what makes "
           "a non-callable a TypeError before the object is built");
    proto = JS_GetClassProto(ctx, g_class);
    DCHECK(!JS_IsNull(proto), "a PerformanceObserver was constructed in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return -1;
    state = JS_NewArray(ctx);
    CHECK(!JS_IsException(state), "a PerformanceObserver's state could not be allocated");
    /* Every concept of §4 at its initial value, so no reader meets an absent one. */
    JS_DefinePropertyValueUint32(ctx, state, PO_S_CALLBACK, JS_DupValue(ctx, argv[0]), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, PO_S_BUFFER, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, PO_S_TYPE, JS_NewInt32(ctx, (int32_t)PO_TYPE_UNDEFINED), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, PO_S_DROPPED, JS_FALSE, JS_PROP_C_W_E);
    JS_DefinePropertyValue(ctx, obj, g_atom_state, state, 0);
    *presult = obj;
    return 0;
}

static const IdlStepDecl js_po_ctor_decl = {
    js_po_ctor_step, sizeof(JSPoCtorState), js_po_ctor_visit, NULL,
    "PERFORMANCE TIMELINE §4 \"The PerformanceObserver interface\" new PerformanceObserver(callback)",
    PO_CTOR_STEPS
};

void performance_observer_init(JSContext *ctx)
{
    /* §4.2.1's PerformanceObserverInit in the order that Web IDL §3.2.17 reads it. No member has a default. */
    static const IdlDictMember OBSERVE_INIT[] = {
        { "buffered",          IDL_BOOLEAN_NO_DEFAULT, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        /* Event Timing API §3.3's partial dictionary, for a type this build does not mint. */
        { "durationThreshold", IDL_DOUBLE,             false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "entryTypes",        IDL_SEQUENCE_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "type",              IDL_DOMSTRING,          false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    };
    static const IdlArgType OBSERVE_ARGS[1] = { IDL_DICT };
    static const IdlArgType CTOR_ARGS[1] = { IDL_CALLBACK };
    JSClassDef d = { "PerformanceObserver" };

    DCHECK(!g_ready, "performance_observer_init ran twice — §4's class is declared once per AGENT");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &d);
    performance_observer_entry_list_init(ctx);

    g_state_key = JS_NewPrivateSymbol(ctx, "performanceObserverState");
    CHECK(!JS_IsException(g_state_key), "the PerformanceObserver state slot key could not be allocated");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    g_atom_queued = JS_NewAtom(ctx, "queued");
    CHECK(g_atom_state != JS_ATOM_NULL && g_atom_queued != JS_ATOM_NULL,
          "a Performance Timeline slot key could not be interned");

    g_notify_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_po_notify_def);
    CHECK(g_notify_stepid >= 0, "no step id for §5.3's task machine");
    g_reg_slot    = realm_value_declare(ctx, "§2's list of registered performance observer objects");
    g_notify_slot = realm_value_declare(ctx, "§5.3's queued task callee");
    g_types_slot  = realm_value_declare(ctx, "§4.5's frozen array of supported entry types");
    g_buf_slot    = realm_value_declare(ctx, "§2's performance entry buffer map");

    g_id_ctor = idl_method_id_step(ctx, CTOR_ARGS, 1, NULL, 0, &js_po_ctor_decl, 0);
    g_id_observe = idl_method_id_dict(ctx, OBSERVE_ARGS, 1, OBSERVE_INIT, (int)COUNTOF(OBSERVE_INIT),
                                      js_po_observe, 0);
    idl_optional_from(0);                /* `optional PerformanceObserverInit options = {}` */
    g_id_take = idl_method_id(ctx, NULL, 0, js_po_take, 0);
    g_id_disconnect = idl_method_id(ctx, NULL, 0, js_po_disconnect, 0);

    realm_declare_intrinsic(performance_observer_install_realm);
    g_ready = 1;

    agent_state_flag("performance_observer", &g_ready, "the declaration latch");
    agent_state_class("performance_observer", &g_class, "§4's PerformanceObserver class");
    agent_state_value("performance_observer", &g_state_key, "the observer's state-slot key");
    agent_state_atom("performance_observer", &g_atom_state, "the observer's state-slot key, interned");
    agent_state_atom("performance_observer", &g_atom_queued,
                     "§5.3's performance observer task queued flag's field name");
    agent_state_realm_slot("performance_observer", &g_reg_slot,
                           "the per-realm slot §2's list of registered performance observer objects is held in");
    agent_state_realm_slot("performance_observer", &g_notify_slot, "the per-realm slot §5.3's callee is held in");
    agent_state_realm_slot("performance_observer", &g_types_slot,
                           "the per-realm slot §4.5's frozen array is held in");
    agent_state_realm_slot("performance_observer", &g_buf_slot,
                           "the per-realm slot §2's performance entry buffer map is held in");
    agent_state_id("performance_observer", &g_notify_stepid, "§5.3's task machine");
    agent_state_id("performance_observer", &g_id_ctor, "§4's constructor declaration");
    agent_state_id("performance_observer", &g_id_observe, "§4.2's observe declaration");
    agent_state_id("performance_observer", &g_id_take, "§4.3's takeRecords declaration");
    agent_state_id("performance_observer", &g_id_disconnect, "§4.4's disconnect declaration");
    /* The length alone: nothing past it is read. Declared as a flag because its value before the init is 0. */
    agent_state_flag("performance_observer", &g_n_entry_types,
                     "§4.5's set of the entry types this build can mint, its length");
}

/* §4 and §4.2.2 for one realm: its state, prototypes and interface objects. */
void performance_observer_install_realm(JSContext *ctx)
{
    JSValue proto, prev, list, types, ctor, global;
    int i, j;

    DCHECK(g_class != 0, "a realm asked for PerformanceObserver.prototype before the class was declared");
    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "performance_observer_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    performance_observer_entry_list_install(ctx);

    /* The realm's state is made with the realm. Made at a first observe(), it would belong to that flow alone. */
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "a realm's §4 registered-observer list could not be allocated");
    JS_SetProperty(ctx, list, g_atom_queued, JS_FALSE);
    realm_value_set(ctx, g_reg_slot, list);
    {
        /* §5.3's callee, a function no page can reach. */
        JSValue fn = JS_NewCFunction2(ctx, NULL, "queuePerformanceObserverTask", 0, JS_CFUNC_step,
                                      g_notify_stepid);

        CHECK(!JS_IsException(fn), "§5.3's task callee could not be allocated");
        realm_value_set(ctx, g_notify_slot, fn);
    }
    {
        /* §2's map, with one tuple for each declared type. */
        JSValue map = JS_NewObject(ctx);

        CHECK(!JS_IsException(map), "a realm's §2 performance entry buffer map could not be allocated");
        for (i = 0; i < g_n_entry_types; i++) {
            JSValue tuple = JS_NewArray(ctx);

            CHECK(!JS_IsException(tuple), "a realm's §2 performance entry tuple could not be allocated");
            JS_DefinePropertyValueUint32(ctx, tuple, PO_T_BUFFER, JS_NewArray(ctx), JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, tuple, PO_T_MAX, JS_NewFloat64(ctx, g_entry_type_max[i]), JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, tuple, PO_T_DROPPED, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
            JS_SetPropertyStr(ctx, map, g_entry_types[i], tuple);
        }
        realm_value_set(ctx, g_buf_slot, map);
    }

    /* §4.5's array, in alphabetical order. */
    types = JS_NewArray(ctx);
    CHECK(!JS_IsException(types), "§4.5's frozen array could not be allocated");
    for (i = 0; i < g_n_entry_types; i++) {
        for (j = i; j > 0; j--) {
            JSValue prev_s = JS_GetPropertyUint32(ctx, types, (uint32_t)(j - 1));
            const char *p = JS_ToCString(ctx, prev_s);
            bool after;

            CHECK(p != NULL, "§4.5's array could not read back a name it had just written");
            after = strcmp(p, g_entry_types[i]) <= 0;
            JS_FreeCString(ctx, p);
            JS_FreeValue(ctx, prev_s);
            if (after) break;
            JS_DefinePropertyValueUint32(ctx, types, (uint32_t)j,
                                         JS_GetPropertyUint32(ctx, types, (uint32_t)(j - 1)), JS_PROP_C_W_E);
        }
        JS_DefinePropertyValueUint32(ctx, types, (uint32_t)j, JS_NewString(ctx, g_entry_types[i]), JS_PROP_C_W_E);
    }
    CHECK(idl_freeze_array(ctx, types) >= 0, "§4.5's array could not be frozen");
    realm_value_set(ctx, g_types_slot, types);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "PerformanceObserver.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceObserver");
    idl_install_method(ctx, proto, "observe", g_id_observe);
    idl_install_method(ctx, proto, "disconnect", g_id_disconnect);
    idl_install_method(ctx, proto, "takeRecords", g_id_take);

    DCHECK(g_id_ctor >= 0, "PerformanceObserver was installed before performance_observer_init declared it");
    ctor = idl_step_constructor(ctx, "PerformanceObserver", g_id_ctor);
    CHECK(!JS_IsException(ctor), "the PerformanceObserver interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    /* A static attribute, so on the interface object (Web IDL §3.7.6). */
    idl_install_accessor(ctx, ctor, "supportedEntryTypes", js_po_supported, 0, -1);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceObserver", ctor);
    JS_FreeValue(ctx, global);

    JS_SetClassProto(ctx, g_class, proto);   /* the realm owns it from here */
}

void performance_observer_free(JSRuntime *rt)
{
    DCHECK(g_ready, "§4 was released in an agent that never declared it");
    performance_observer_entry_list_free(rt);
    JS_FreeValueRT(rt, g_state_key);
    JS_FreeAtomRT(rt, g_atom_state);
    JS_FreeAtomRT(rt, g_atom_queued);
    /* What the realms own goes with their contexts. The undo comes last because the lines above still read the
       slots. */
    agent_state_undo("performance_observer");
}
