/* HTML §8.7 "Timers": the timer task source. "Step" below means a step of the timer initialization steps.

   An expired timer queues a task, never a microtask, so every promise reaction already outstanding runs before
   its callback (HTML §8.1.7.3 "Processing model"). The task is a flow, because its handler is page code.

   Time is virtual. The clock (core/timing/event_loop.h) jumps to the next expiry when nothing else can run and no
   reply the host owes may come first. Timers run in the order of their expiry, then of being set.

   Each global has its own map of timers (core/realm.h), and it is a JS Array, so a flow's changes to it are
   captured in the flow's delta. Both arms of a fork give the same source line the same identifier. Nothing is
   queued before it is due, so clearing a timer is removing its entry.

   A string handler is a timer like any other. Step 9's task compiles and runs it at the expiry, and that is
   where this component reports it as an @S sink; eval and `new Function` are reported by the engine's own hook
   (JS_SetEvalSinkHook). */
#include "core/loader/script_compile.h"
#include "check.h"
#include "quickjs.h"
#include "cutils.h"
#include "quickjs-step.h"      /* the setters fork over an unknown `timeout`, the clearers over an unknown `id` */
#include "core/agent_state.h"
#include "core/timing/timer.h"
#include "core/timing/event_loop.h"
#include "core/events/report_exception.h"
#include "core/frame/navigable.h"
#include "core/frame/window_proxy.h"
#include "core/html/ensure_can_compile_strings.h"   /* §8.7 step 1.5 (CSP §4.4.1) */
#include "core/html/trusted_type.h"    /* a TimerHandler's TrustedScript */
#include "core/html/trusted_types.h"   /* §8.7 step 1.4 */
#include "core/idl_args.h"
#include "core/idl_name_chain.h"   /* the clearers' elimination chain over an unknown `id` */
#include "core/realm.h"
#include "core/scripting.h"   /* substep 9.5 */
#include "core/dom/document.h"   /* substep 9.8.3's base URL */
#include "solver/engine.h"
#include "solver/flow.h"        /* timer_due_stamp's work clock */
#include "solver/rung_entry.h"  /* the names a program must spell to use a timer */
#include "solver/concolic.h"
#include "solver/solve.h"      /* an unknown string handler is an @S sink */
#include "solver/decide.h"     /* an unknown expiry forks the order of two timers */
#include "solver/static_guard.h"

/* An entry of the map, as an Array: a timer of HTML §8.7's map of setTimeout and setInterval IDs, which lasts
   until substep 9.12, after its handler has run. TE_WHEN is also the timer's place in the map of active timers:
   it is undefined from the queueing of the task on, so a parked handler's timer does not fire twice while
   `clearInterval` still finds it. A cleared entry leaves `undefined`, a slot the next timer reuses.

   - TE_WHEN and TE_TIMEOUT may be unknown.
   - TE_THIS is step 2's thisArg, or undefined for run steps after a timeout, which states no this value.
   - TE_NEST is step 11's timer nesting level for the task, taken from the task that set the timer.
   - TE_HANDLER is a function, a string or an unknown: the task asks which (substeps 9.7 and 9.8).
   - TE_DUE is the task's arrival on the work clock (flow_work_seq_next), written by timer_stamp_due once the
     clock has reached the expiry, and 0 until then.
   - TE_ARG0 and later are the handler's arguments. */
enum { TE_HANDLE = 0, TE_WHEN, TE_REPEAT, TE_TIMEOUT, TE_THIS, TE_NEST, TE_SEQ, TE_DUE, TE_HANDLER, TE_ARG0 };

static JSClassID g_slot = JS_INVALID_CLASS_ID;
static JSAtom   g_atom_map = JS_ATOM_NULL, g_atom_next = JS_ATOM_NULL;
static int      g_ready;
/* Step 9's task, js_timer_task_step. */
static int      g_task_stepid = -1;
static int      g_id_set_timeout = -1, g_id_set_interval = -1,
                g_id_clear_timeout = -1, g_id_clear_interval = -1;
/* Substep 9.11's re-performance: the setters' own declaration with step 3's previousId as a further argument.
   It is installed on no global. */
static int      g_id_rearm = -1;

static void timer_install_map(JSContext *ctx);

/* This realm's timer record. Owned. */
static JSValue timer_store(JSContext *ctx)
{
    JSValue st;

    DCHECK(g_ready, "a Window's map of active timers was reached before §8.7 Timers was declared");
    st = realm_value_get(ctx, g_slot);
    DCHECK(JS_IsObject(st),
           "a realm answered §8.7 Timers's map of active timers with no map — every global is given one at creation, "
           "so this realm never ran timer_install_map and its `setTimeout` would register into nothing");
    return st;
}

/* This realm's map. Owned. */
static JSValue timer_map(JSContext *ctx)
{
    JSValue st = timer_store(ctx), q = JS_GetProperty(ctx, st, g_atom_map);

    JS_FreeValue(ctx, st);
    DCHECK(JS_IsArray(q), "§8.7 Timers's map of active timers lost its entry list");
    return q;
}

/* The realm of §8.7's `global`, which is the receiver and not the function's realm: `setTimeout.call(frames[0],
   f)` sets a timer of the frame. Identifiers are per global, so the wrong map would clear some other timer.
   window_proxy_this_navigable resolves the receiver (Web IDL §3.7.7 "Operations").

   NULL with a TypeError pending for a receiver that is no Window. `*pnav`, if asked for, is the receiver's
   WindowProxy, borrowed: step 2's thisArg. */
static JSContext *timer_global(JSContext *ctx, const JSStepHdr *hdr, JSValueConst *pnav)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, hdr->this_val);
    JSContext *gctx;

    if (JS_IsUninitialized(nav))
        return NULL;
    /* A cross-origin receiver has been refused by Web IDL §3.7.7's security check. */
    gctx = window_proxy_realm(ctx, nav);
    /* A realm has one WindowProxy for its own navigable. */
    DCHECK(JS_VALUE_GET_PTR(document_window_proxy(gctx)) == JS_VALUE_GET_PTR(nav),
           "§8.7 Timers's `global` resolved to a realm whose own navigable is a DIFFERENT one — the realm was "
           "asked for as the active document's realm of this very navigable, so a disagreement means the map "
           "this timer is about to be filed in, the identifier it is about to be given and the document its "
           "handler would be compiled in all belong to a window the page never named");
    if (pnav)
        *pnav = nav;
    return gctx;
}

static uint32_t arr_len(JSContext *ctx, JSValueConst q)
{
    JSValue len = JS_GetPropertyStr(ctx, q, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

static double timer_entry_num(JSContext *ctx, JSValueConst e, int field)
{
    JSValue v = JS_GetPropertyUint32(ctx, e, (uint32_t)field);
    double d = 0;

    DCHECK(field != TE_WHEN && field != TE_TIMEOUT,
           "an entry's EXPIRY or its `timeout` was read as a number — those are the two fields of the entry "
           "that can be unknown external input, so they are read as VALUES (timer_entry_when, and TE_TIMEOUT "
           "straight off the entry into the task's own argument)");
    DCHECK(JS_IsNumber(v), "an entry of §8.7 Timers's map of active timers lost one of its numeric fields — the "
                           "handle, the timer nesting level and the insertion order are all written at the set");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

/* An entry's expiry, owned: a number, an unknown (`setTimeout(f, unknown)` makes the sum unknown), or undefined
   once the timer's task is queued. */
static JSValue timer_entry_when(JSContext *ctx, JSValueConst e)
{
    JSValue v = JS_GetPropertyUint32(ctx, e, TE_WHEN);

    DCHECK(JS_IsNumber(v) || concolic_is(v) || JS_IsUndefined(v),
           "an entry of §8.7 Timers's map of active timers holds an expiry that is neither a moment on the "
           "event loop's clock, nor unknown external input, nor `run steps after a timeout` step 4.5's own "
           "removal — every writer here writes one of the three");
    return v;
}

/* The index of the entry with this identifier, or -1. An identifier is never used again (timer_next_handle), so
   substeps 9.3 and 9.10 need no uniqueHandle. */
static int timer_entry_index(JSContext *ctx, uint32_t handle)
{
    JSValue q = timer_map(ctx);
    uint32_t i, n = arr_len(ctx, q);
    int found = -1;

    for (i = 0; i < n && found < 0; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, q, i);

        if (JS_IsObject(e) && (uint32_t)timer_entry_num(ctx, e, TE_HANDLE) == handle)
            found = (int)i;
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, q);
    return found;
}

/* The index of this global's earliest timer, by expiry and then by the order of being set, or -1. Expiries are
   compared by the event loop (event_loop_before), so that one question about two moments has one constraint
   key. `*pwhen` is JS_UNDEFINED on entry and owned by the caller on return. */
static int timer_earliest_in(JSContext *ctx, JSValue *pwhen, double *pseq)
{
    JSValue q = timer_map(ctx);
    uint32_t i, n = arr_len(ctx, q);
    double seq_next = event_loop_task_seq_peek(ctx);
    int best = -1;

    DCHECK(JS_IsUndefined(*pwhen),
           "the timer walk was handed a running best it did not allocate — the expiry it carries is an owned "
           "value, so a caller that starts it at anything else leaks the one it was already holding");
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, q, i), when;
        double seq;

        if (!JS_IsObject(e)) { JS_FreeValue(ctx, e); continue; }
        when = timer_entry_when(ctx, e);
        /* Its task is queued already. */
        if (JS_IsUndefined(when)) { JS_FreeValue(ctx, when); JS_FreeValue(ctx, e); continue; }
        seq = timer_entry_num(ctx, e, TE_SEQ);
        JS_FreeValue(ctx, e);
        DCHECK(seq < seq_next,
               "a flow reached a timer that was queued with an event-loop insertion number this flow never "
               "allocated — §8.7 Timers's map of active timers and §8.1.7's insertion counter ride the SAME per-flow "
               "COW delta, so an entry another flow's timeline queued cannot be visible here. One of the two "
               "is being answered from outside the delta, and the effect is flow A's setTimeout firing in flow "
               "B's job queue under B's heap");
        if (best < 0 || event_loop_before(ctx, when, *pwhen)
                     || (event_loop_coincident(ctx, when, *pwhen) && seq < *pseq)) {
            JS_FreeValue(ctx, *pwhen);
            best = (int)i;
            *pwhen = when;
            *pseq = seq;
        } else {
            JS_FreeValue(ctx, when);
        }
    }
    JS_FreeValue(ctx, q);
    return best;
}

/* The realm of the event loop's next timer, over every fully active document of the agent, and in `*pidx` its
   index in that realm's map; NULL if there is none. `*pwhen` is JS_UNDEFINED on entry and owned by the caller
   on return. */
static JSContext *timer_earliest(JSContext *ctx, int *pidx, JSValue *pwhen, double *pseq)
{
    JSValue all = navigable_tree_order(ctx);
    uint32_t i, n = arr_len(ctx, all);
    JSContext *best = NULL;

    DCHECK(JS_IsUndefined(*pwhen),
           "the event loop's timer walk was handed a running best it did not allocate — see timer_earliest_in");
    for (i = 0; i < n; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i), when = JS_UNDEFINED;
        JSContext *docctx = window_proxy_realm(ctx, proxy);
        double seq = 0;
        int idx;

        DCHECK(docctx != NULL, "a navigable in this agent's tree order answered with no realm — the walk "
                               "reports only materialized ones, and a materialized navigable has a realm");
        idx = timer_earliest_in(docctx, &when, &seq);
        if (idx >= 0 && (!best || event_loop_before(ctx, when, *pwhen)
                              || (event_loop_coincident(ctx, when, *pwhen) && seq < *pseq))) {
            JS_FreeValue(ctx, *pwhen);
            best = docctx;
            *pidx = idx;
            *pwhen = when;
            *pseq = seq;
        } else {
            JS_FreeValue(ctx, when);
        }
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
    return best;
}

/* Whether the next timer is due before `moment`, which forks where either is unknown. False when there is no timer. */
int timer_due_before(JSContext *ctx, JSValueConst moment)
{
    JSValue when = JS_UNDEFINED;
    double seq = 0;
    int idx = -1, r;

    if (!timer_earliest(ctx, &idx, &when, &seq))
        return 0;
    r = event_loop_before(ctx, when, moment);
    JS_FreeValue(ctx, when);
    return r;
}

/* Writes an element by definition (ECMA-262 §7.3.6 "CreateDataPropertyOrThrow"), because a [[Set]] would
   consult a setter the page put on %Array.prototype%. Takes `v`. */
static void timer_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "timer: OOM writing a timer list");
}

/* Stamps every entry the clock has reached that has no stamp (timer.h). It compares numbers only, and stops at
   an unknown, so it never forks. */
void timer_stamp_due(JSContext *ctx)
{
    JSValue all = navigable_tree_order(ctx);
    uint32_t i, n = arr_len(ctx, all);
    int unknown = 0;

    for (i = 0; i < n && !unknown; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);
        JSContext *docctx = window_proxy_realm(ctx, proxy);
        JSValue now = event_loop_now(docctx), q = timer_map(docctx);
        uint32_t k, m = arr_len(docctx, q);
        double t = 0;

        unknown = !JS_IsNumber(now);
        if (!unknown) JS_ToFloat64(docctx, &t, now);
        for (k = 0; k < m && !unknown; k++) {
            JSValue e = JS_GetPropertyUint32(docctx, q, k), when = JS_UNDEFINED;
            double w = 0;

            if (JS_IsObject(e)) when = timer_entry_when(docctx, e);
            if (JS_IsObject(e) && !JS_IsUndefined(when) && !(unknown = !JS_IsNumber(when))) {
                JS_ToFloat64(docctx, &w, when);
                if (w <= t && timer_entry_num(docctx, e, TE_DUE) == 0)
                    timer_list_put(docctx, e, TE_DUE, JS_NewFloat64(docctx, (double)flow_work_seq_next()));
            }
            JS_FreeValue(docctx, when);
            JS_FreeValue(docctx, e);
        }
        JS_FreeValue(docctx, q);
        JS_FreeValue(docctx, now);
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
}

/* The arrival of the timer that timer_run_due would fire next (timer.h), or 0 when it is not stamped yet or a
   moment is unknown. */
uint64_t timer_due_stamp(JSContext *ctx)
{
    JSValue all = navigable_tree_order(ctx);
    uint32_t i, n = arr_len(ctx, all);
    uint64_t best = 0;
    double best_when = 0, best_seq = 0;
    int unknown = 0, found = 0;

    for (i = 0; i < n && !unknown; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);
        JSContext *docctx = window_proxy_realm(ctx, proxy);
        JSValue now = event_loop_now(docctx), q = timer_map(docctx);
        uint32_t k, m = arr_len(docctx, q);
        double t = 0;

        unknown = !JS_IsNumber(now);
        if (!unknown) JS_ToFloat64(docctx, &t, now);
        for (k = 0; k < m && !unknown; k++) {
            JSValue e = JS_GetPropertyUint32(docctx, q, k), when = JS_UNDEFINED;
            double w = 0, seq;

            if (JS_IsObject(e)) when = timer_entry_when(docctx, e);
            if (JS_IsObject(e) && !JS_IsUndefined(when) && !(unknown = !JS_IsNumber(when))) {
                JS_ToFloat64(docctx, &w, when);
                seq = timer_entry_num(docctx, e, TE_SEQ);
                if (w <= t && (!found || w < best_when || (w == best_when && seq < best_seq))) {
                    found = 1;
                    best = (uint64_t)timer_entry_num(docctx, e, TE_DUE);
                    best_when = w;
                    best_seq = seq;
                }
            }
            JS_FreeValue(docctx, when);
            JS_FreeValue(docctx, e);
        }
        JS_FreeValue(docctx, q);
        JS_FreeValue(docctx, now);
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
    return unknown ? 0 : best;
}

/* Counts for this process, never reset (timer.h). */
STATIC_INSTRUMENT static long g_init_steps_run, g_init_steps_rearm;

void timer_init_steps_census(long *run, long *rearm)
{
    DCHECK(run != NULL && rearm != NULL, "the timer initialization census was asked for one of its two counts");
    *run = g_init_steps_run;
    *rearm = g_init_steps_rearm;
}

/* The entries with an expiry, over every global of the agent (timer.h). */
int timer_active_count(JSContext *ctx)
{
    JSValue all = navigable_tree_order(ctx);
    uint32_t i, n = arr_len(ctx, all);
    int count = 0;

    for (i = 0; i < n; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);
        JSContext *docctx = window_proxy_realm(ctx, proxy);
        JSValue q = timer_map(docctx);
        uint32_t k, m = arr_len(docctx, q);

        for (k = 0; k < m; k++) {
            JSValue e = JS_GetPropertyUint32(docctx, q, k);

            if (JS_IsObject(e)) {
                JSValue when = timer_entry_when(docctx, e);

                if (!JS_IsUndefined(when)) count++;
                JS_FreeValue(docctx, when);
            }
            JS_FreeValue(docctx, e);
        }
        JS_FreeValue(docctx, q);
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
    return count;
}

/* The name of a timer's deadline in the race against an arrival. TE_SEQ names one arming: only timer_set
   advances it. */
static void timer_deadline_name(EventLoopDeadlineName *name, double seq)
{
    DCHECK(seq >= 0 && seq == (double)(uint64_t)seq,
           "a timer's task insertion order is not a non-negative integer — timer_set writes the event loop's "
           "counter, which starts at 0 and only counts up");
    snprintf(name->s, sizeof name->s,
             "HTML §8.7 Timers: the expiry of the timer armed at task insertion order %llu", (unsigned long long)seq);
}

/* The timer source in the event loop's deadline race (event_loop.h's EventLoopDeadlineOps). */
static int timer_deadline_pending(JSContext *ctx) { return timer_active_count(ctx) > 0; }

static int timer_deadline(JSContext *ctx, JSValue *when, EventLoopDeadlineName *name)
{
    double seq = 0;
    int idx = -1;

    if (timer_earliest(ctx, &idx, when, &seq) == NULL) return 0;
    timer_deadline_name(name, seq);
    return 1;
}

static int timer_deadline_runs_page_code(JSContext *ctx) { (void)ctx; return 1; }

static const EventLoopDeadlineOps timer_deadline_ops = { timer_deadline_pending, timer_deadline, timer_run_due,
                                                         timer_deadline_runs_page_code };

/* A new timer identifier (step 3), from this global's own counter. The counter only grows, so an identifier is
   never used again. Captured in the flow's delta, so both arms of a fork get the same one. */
static uint32_t timer_next_handle(JSContext *ctx)
{
    JSValue st = timer_store(ctx), nv = JS_GetProperty(ctx, st, g_atom_next);
    uint32_t handle = 0;

    JS_ToUint32(ctx, &handle, nv);
    JS_FreeValue(ctx, nv);
    DCHECK(handle >= 1, "§8.7 Timers's timer identifier started below 1 — 0 is the handle a page gets back for "
                        "nothing, and `clearTimeout(0)` must name no entry");
    JS_SetProperty(ctx, st, g_atom_next, JS_NewUint32(ctx, handle + 1));
    JS_FreeValue(ctx, st);
    return handle;
}

/* Sets a timer in this global's map and returns its identifier: the timer initialization steps from step 11 on,
   and run steps after a timeout.

   - `timeout` may be unknown, and then the expiry is too.
   - `nest` is step 11's nesting level, 0 for a caller other than the timer initialization steps.
   - `prev_id` is step 3's previousId, whose entry is replaced in place, or 0 for a new timer.
   - `this_arg` and `handler` are as TE_THIS and TE_HANDLER say. Everything passed is borrowed.

   The order of setting is the event loop's counter and not the global's, because it breaks ties between globals. */
static int timer_set(JSContext *ctx, JSValueConst timeout, int repeat, int nest, uint32_t prev_id,
                     JSValueConst this_arg, JSValueConst handler, int argc, JSValueConst *argv)
{
    JSValue q, entry;
    uint32_t handle = prev_id ? prev_id : timer_next_handle(ctx), i, slot, n;

    entry = JS_NewArray(ctx);
    CHECK(!JS_IsException(entry), "timer: OOM recording a timer — a dropped one is work the page asked for "
                                  "and never gets");
    timer_list_put(ctx, entry, TE_HANDLE, JS_NewUint32(ctx, handle));
    {
        /* Run steps after a timeout steps 2 and 3. The start may be unknown too, after a timer with an unknown
           expiry has fired. */
        JSValue start = event_loop_now(ctx);

        timer_list_put(ctx, entry, TE_WHEN, event_loop_moment_plus(ctx, start, timeout));
        JS_FreeValue(ctx, start);
    }
    timer_list_put(ctx, entry, TE_REPEAT, JS_NewBool(ctx, repeat != 0));
    timer_list_put(ctx, entry, TE_TIMEOUT, JS_DupValue(ctx, timeout));
    timer_list_put(ctx, entry, TE_THIS, JS_DupValue(ctx, this_arg));
    DCHECK(nest >= 0,
           "§8.7 Timers's step 11 was handed a NEGATIVE timer nesting level to set on the task this entry "
           "queues — step 10 increments from a level that is 0 at worst, so every value it can produce is "
           "1 or above and every other caller of this passes step 3's own 0");
    timer_list_put(ctx, entry, TE_NEST, JS_NewInt32(ctx, nest));
    timer_list_put(ctx, entry, TE_SEQ, JS_NewFloat64(ctx, event_loop_task_seq(ctx)));
    timer_list_put(ctx, entry, TE_DUE, JS_NewFloat64(ctx, 0));
    timer_list_put(ctx, entry, TE_HANDLER, JS_DupValue(ctx, handler));
    for (i = 0; i < (uint32_t)argc; i++)
        timer_list_put(ctx, entry, TE_ARG0 + i, JS_DupValue(ctx, argv[i]));

    q = timer_map(ctx);
    if (prev_id) {
        /* Step 14 on an identifier the map already has. */
        int at = timer_entry_index(ctx, prev_id);

        DCHECK(at >= 0,
               "§8.7 Timers's substep 9.11 re-performed the timer initialization steps with a `previousId` "
               "that names no entry of this global's map of setTimeout and setInterval IDs — substep 9.9 is "
               "the check that this cannot happen, and it runs immediately before the re-performance");
        slot = (uint32_t)at;
    } else {
        n = arr_len(ctx, q);
        for (slot = 0; slot < n; slot++) {   /* reuse a cleared slot */
            JSValue e = JS_GetPropertyUint32(ctx, q, slot);
            int free_slot = !JS_IsObject(e);
            JS_FreeValue(ctx, e);
            if (free_slot) break;
        }
    }
    timer_list_put(ctx, q, slot, entry);
    JS_FreeValue(ctx, q);
    return (int)handle;
}

/* Removes a timer. An identifier that names none does nothing. */
static void timer_clear(JSContext *ctx, uint32_t want)
{
    int at = timer_entry_index(ctx, want);
    JSValue q;

    if (at < 0)
        return;
    q = timer_map(ctx);
    timer_list_put(ctx, q, (uint32_t)at, JS_UNDEFINED);
    JS_FreeValue(ctx, q);
}

/* HTML §7.5.9 step 18's clear window's map of active timers. */
void timer_clear_map(JSContext *ctx)
{
    JSValue q = timer_map(ctx);
    uint32_t i, n = arr_len(ctx, q);

    /* Element by element: a delta captures element writes, and would not capture what truncating the array deletes. */
    for (i = 0; i < n; i++)
        timer_list_put(ctx, q, i, JS_UNDEFINED);
    JS_FreeValue(ctx, q);
}

/* Step 9's task (HTML §8.7), as a step machine. Its steps go on after the handler, which parks: the nesting
   level it publishes in the event loop's record (step 11) must be there for a `setTimeout` anywhere in the
   handler, and substeps 9.9 to 9.12 follow it.

   Substep 9.11's re-arm is a call of the setters' machine (g_id_rearm), so its clamp forks as theirs does. It
   comes after the handler: a timer the handler sets for the same moment is ahead of the interval, and
   `clearInterval` in the handler stops it. The nesting level stays published until then, since step 4 of the
   re-arm reads it. */
enum { TT_ARG_HANDLER = 0, TT_ARG_THIS, TT_ARG_NEST, TT_ARG_ID, TT_ARG_REPEAT, TT_ARG_TIMEOUT, TT_ARG_N };

#define TT_STAGES(X)                                                                                          \
    X(TT_INVOKE,                                                                                              \
      "HTML §8.7 Timers timer initialization steps step 9.7 (if handler is a Function, then invoke handler "   \
      "given arguments and \"report\")")                                                                      \
    X(TT_SCRIPT,                                                                                              \
      "HTML §8.7 Timers timer initialization steps substeps 9.8.2-9.8.8 (otherwise: assert handler is a "      \
      "string, then create a classic script given handler, settings object, base URL, and fetch options, "     \
      "and run it)")                                                                                          \
    X(TT_REPORT,                                                                                              \
      "HTML §8.7 Timers timer initialization steps steps 9.7 and 9.8.8, the \"report\" of what the handler "    \
      "threw")                                                                                                \
    X(TT_TAIL,                                                                                                \
      "HTML §8.7 Timers timer initialization steps steps 9.9-9.12 (the id and uniqueHandle re-checks, then "   \
      "the repeat's re-performance of the timer initialization steps or the map removal)")
enum { TT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TT_STEPS[] = { TT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;
    /* Set once the fields below hold their initial values. */
    uint8_t   started;
    /* The call of substep 9.7 or of 9.8.6, of which a task makes only one. */
    uint8_t   cphase;
    uint8_t   rphase;   /* substep 9.11's call */
    /* What the handler threw, or a string that does not parse, until it is reported. A throw does not stop
       substeps 9.9 to 9.12: a `setInterval` handler that throws goes on firing. */
    uint8_t   threw;
    JSValue   exc;
    ScriptCompile sc;   /* substep 9.8.5's script */
    /* [this, handler, arguments] for substep 9.7, [global, script] for 9.8.6, or the report's call. NULL before
       the first step. */
    JSValue  *cb;
    int       ncb;
    /* [this, g_id_rearm's function, handler, timeout, previousId, arguments] for substep 9.11. Apart from `cb`,
       because one task makes both calls. */
    JSValue  *rcb;
    int       nrcb;
} TimerTask;

static void tt_val_elem(JSContext *ctx, void *elem, JSStepVisit *v) { v->val(ctx, (JSValue *)elem); }

static void tt_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    TimerTask *s = stp;
    int k;

    (void)k;
    v->array(ctx, (void **)&s->cb, sizeof(JSValue), s->ncb, s->ncb, tt_val_elem);
    v->array(ctx, (void **)&s->rcb, sizeof(JSValue), s->nrcb, s->nrcb, tt_val_elem);
    v->val(ctx, &s->exc);
    script_compile_visit(ctx, &s->sc, v);
}

static int js_timer_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    TimerTask *s = stp;
    JSValueConst handler = step_arg(&s->hdr, TT_ARG_HANDLER);
    JSValue out = JS_UNDEFINED;
    int32_t nest = 0;
    int r;

    JS_ToInt32(ctx, &nest, step_arg(&s->hdr, TT_ARG_NEST));

    STEP_DISPATCH(TT_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(TT_INVOKE);
        if (!s->started) {
            int k;

            s->started = 1;
            s->cphase = 0;
            s->rphase = 0;
            s->threw = 0;
            s->exc = JS_UNDEFINED;
            script_compile_init(&s->sc);
            DCHECK(s->hdr.argc >= TT_ARG_N,
                   "§8.7 Timers's step 9 task was queued with fewer arguments than timer_run_due produces — the "
                   "handler, step 1's `thisArg`, its task's timer nesting level, and the `id`, `repeat` and "
                   "`timeout` substep 9.11 hands back come first, then the handler's arguments");
            s->ncb = 2 + max_int(s->hdr.argc - TT_ARG_N, 1);   /* the report's call has one argument */
            s->nrcb = 5 + (s->hdr.argc - TT_ARG_N);
            s->cb = js_malloc(ctx, sizeof(JSValue) * (size_t)s->ncb);
            s->rcb = js_malloc(ctx, sizeof(JSValue) * (size_t)s->nrcb);
            CHECK(s->cb != NULL && s->rcb != NULL, "timer: OOM building a timer task's call buffers");
            for (k = 0; k < s->ncb; k++) s->cb[k] = JS_UNDEFINED;
            for (k = 0; k < s->nrcb; k++) s->rcb[k] = JS_UNDEFINED;
            /* HTML §8.1.7.3 step 2.5. */
            /* A C function runs in the realm that made it, and timer_run_due makes this one in the realm of the
               entry's map, so `ctx` is §8.7's `global`. */
            DCHECK(JS_IsUndefined(step_arg(&s->hdr, TT_ARG_THIS))
                       || window_proxy_receiver_is_own_realm(ctx, step_arg(&s->hdr, TT_ARG_THIS)),
                   "§8.7 Timers's step 9 task is running in a realm that is not the `global` its entry was "
                   "set on — the task is minted in the realm whose map of setTimeout and setInterval IDs "
                   "holds it, so substeps 9.9-9.12 read that map out of this realm; a disagreement means the "
                   "re-arm and the removal are about a different window than the fire was");
            DCHECK(event_loop_timer_nesting(ctx) == 0,
                   "§8.7 Timers's step 9 task began while the event loop already had a timer task as its "
                   "currently running task — §8.1.7.3 Processing model step 2.7 sets that back to null "
                   "before step 2.8's checkpoint, so two of them overlapping means a task started inside "
                   "another's steps and the inner one's level is about to be attributed to the outer");
            event_loop_set_timer_nesting(ctx, nest);
            /* Substep 9.5: with scripting disabled neither the handler nor substeps 9.9 to 9.12 run, so a
               sandboxed interval fires once and its identifier stays. Run steps after a timeout, which gives no
               thisArg, has no such substep. */
            if (!JS_IsUndefined(step_arg(&s->hdr, TT_ARG_THIS)) && scripting_disabled_for_settings(ctx)) {
                JS_FreeValue(ctx, cb_result);
                event_loop_set_timer_nesting(ctx, 0);   /* §8.1.7.3 step 2.7 */
                return JS_STEP_DONE;
            }
        }
        /* Substep 9.7 or 9.8. An unknown is asked about before callability, because every unknown is callable
           in this engine: calling it would run nothing, and the string arm is the one with an @S sink. A run
           with a concrete string takes the same arm. */
        if (concolic_is(handler) || !JS_IsFunction(ctx, handler)) {
            /* no request was made to consume it */
            JS_FreeValue(ctx, cb_result);
            STEP_GOTO(s->hdr.stage, TT_SCRIPT, &s->cphase, NULL);
            return JS_STEP_YIELD;
        }
        /* Substep 9.7. `this` is step 2's thisArg, the WindowProxy, which a strict handler can see. */
        r = step_call_run(ctx, &s->cphase, s->cb, s->ncb, handler, step_arg(&s->hdr, TT_ARG_THIS),
                          s->hdr.argc - TT_ARG_N, s->hdr.argv + TT_ARG_N, cb_result, &out, out_cb, out_argc);
        if (r > 0)
            return r;   /* parked, with the nesting level still published */
        if ((r < 0) || JS_IsException(out)) {
            /* Reported by substep 9.7, so the task goes on. */
            s->exc = JS_GetException(ctx);
            s->threw = 1;
            DCHECK(!JS_IsNull(s->exc),
                   "§8.7 Timers's substep 9.7 reported an abrupt completion with nothing pending on the "
                   "context — a call that answers JS_EXCEPTION leaves its completion live, so a null here "
                   "means something between the call and this line already took it");
        }
        JS_FreeValue(ctx, out);
        if (s->threw) STEP_GOTO(s->hdr.stage, TT_REPORT, &s->cphase, NULL);
        else          STEP_GOTO(s->hdr.stage, TT_TAIL, &s->cphase, NULL);
        return JS_STEP_YIELD;

    /* Substep 9.8: compiles the string as a classic script and runs it as a call, so it is preemptible page
       code. Its `this` is the global's. JS_EVAL_FLAG_INLINE_SCRIPT makes it an inline script to
       solver/absent.h, which reads whether a program was served to this visitor alone.

       Named residual. Not covered: substep 9.8.4, which takes the fetch options and the base URL of the script
       that set the timer. Next diff builds: the active script (HTML §8.1.4.1 "Scripts"), which is the running
       function's and not the flow's current program. Absence shows as: `setTimeout("import('./y.js')")` in
       /assets/app.js resolves against the page and not /assets/. */
    STEP_ARM(TT_SCRIPT);
    {
        DCHECK(s->started,
               "§8.7 Timers's step 9 task reached substep 9.8 without having run its entry stage — TT_INVOKE "
               "is the only writer of the state this reads and it is where the handler union is split");
        if (s->cphase != 0) {
            /* the resumed call */
            r = step_call_run(ctx, &s->cphase, s->cb, s->ncb, JS_UNDEFINED, JS_UNDEFINED, 0, NULL,
                              cb_result, &out, out_cb, out_argc);
        } else {
            const char *src, *base;
            JSValue prog = JS_UNDEFINED;
            size_t src_n = 0;
            JSValue text;
            int announced;

            if (script_compile_pending(&s->sc))
                goto compile;
            DCHECK(JS_IsString(handler) || concolic_is(handler),
                   "§8.7 Timers's substep 9.8 was reached over a handler that is neither a string nor unknown "
                   "external input — 9.8.2 is \"Assert: handler is a string\", the arm above sends every "
                   "callable that is not a concolic to 9.7, and idl_args.c's `(DOMString or Function)` "
                   "conversion admits exactly those three values, so a fourth here is an entry of this "
                   "global's map that reached it without going through timer_set");
            /* Reports the @S sink and returns the program's text, in one operation so that every string
               compiled here has been reported. JS_UNINITIALIZED means an unknown without an example: there is
               no text to compile, and the @S search supplies one. */
            text = solve_eval_sink_source(ctx, handler);
            if (JS_IsUninitialized(text)) {
                JS_FreeValue(ctx, cb_result);   /* no request was made to consume it */
                STEP_GOTO(s->hdr.stage, TT_TAIL, &s->cphase, NULL);
                return JS_STEP_YIELD;
            }
            /* With its length, since a program may hold U+0000. */
            src = JS_ToCStringLen(ctx, &src_n, text);
            JS_FreeValue(ctx, text);
            if (!src) {
                /* Clears the seam's mark, which must not stand for the next program. */
                (void)solve_eval_sink_announced();
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
            /* Read outside the DCHECK, because reading it clears it, and a release build must clear it too. */
            announced = solve_eval_sink_announced();
            DCHECK(announced,
                   "a §8.7 Timers string handler became a program without passing the @S host seam — "
                   "solve_eval_sink_source is where these bytes are announced as a JS-context sink AND where the program text comes from, in one operation so the two "
                   "cannot be spelled apart again. A caller that compiles bytes it obtained some other way "
                   "fails SILENTLY in the worst direction there is: the timer fires, the page runs, the sink "
                   "is still DETECTED by the concolic arm, and every candidate run after it is invisible — no "
                   "witness is learned, no ECMAScript §12 escape is derived, and the search parks for ever "
                   "reporting that it tried. Take the text from solve_eval_sink_source; never relax this");
            (void)announced;
            base = document_base_url(ctx);
            DCHECK(base != NULL,
                   "§8.7 Timers's substep 9.8.5 base URL is \"settings object's API base URL\" and this "
                   "document has none — HTML §2.4.3 \"Document base URLs\" ends its fallback base URL at "
                   "\"return document's URL\", so every Document has one, and an absent one is a document "
                   "built somewhere that never set its URL");
            script_compile_begin(ctx, &s->sc, src, src_n, base);
            JS_FreeCString(ctx, src);
        compile:
            r = script_compile_run(ctx, &s->sc, JS_EVAL_FLAG_INLINE_SCRIPT, &prog);
            if (r) {
                JS_FreeValue(ctx, cb_result);   /* no request was made to consume it */
                return r;
            }
            if (JS_IsException(prog)) {
                /* A string that does not parse is a script with an error to rethrow (HTML §8.1.4.3 "Creating
                   scripts"), reported when it runs. */
                s->exc = JS_GetException(ctx);
                s->threw = 1;
                DCHECK(!JS_IsNull(s->exc),
                       "§8.7 Timers's substep 9.8.7 answered an exception with nothing pending on the "
                       "context — a compile that answers JS_EXCEPTION leaves its completion live, so a null "
                       "here means something between the compile and this line already took it");
                JS_FreeValue(ctx, cb_result);   /* no request was made to consume it */
                STEP_GOTO(s->hdr.stage, TT_REPORT, &s->cphase, NULL);
                return JS_STEP_YIELD;
            }
            /* Substep 9.8.6. */
            {
                JSValue global = JS_GetGlobalThisValue(ctx);

                r = step_call_run(ctx, &s->cphase, s->cb, s->ncb, prog, global, 0, NULL,
                                  cb_result, &out, out_cb, out_argc);
                JS_FreeValue(ctx, global);
                JS_FreeValue(ctx, prog);
            }
        }
        if (r > 0)
            return r;   /* parked, with the nesting level still published */
        if ((r < 0) || JS_IsException(out)) {
            /* Reported, as in substep 9.7. */
            s->exc = JS_GetException(ctx);
            s->threw = 1;
            DCHECK(!JS_IsNull(s->exc),
                   "§8.7 Timers's substep 9.8.8 reported an abrupt completion with nothing pending on the "
                   "context — a call that answers JS_EXCEPTION leaves its completion live, so a null here "
                   "means something between the call and this line already took it");
        }
        JS_FreeValue(ctx, out);
        if (s->threw) STEP_GOTO(s->hdr.stage, TT_REPORT, &s->cphase, NULL);
        else          STEP_GOTO(s->hdr.stage, TT_TAIL, &s->cphase, NULL);
        return JS_STEP_YIELD;
    }

    /* Reported for the global of the handler's realm (Web IDL "invoke a callback function"), a string's for this
       one's, before the repeat is read: an `error` listener that clears the interval ends it. */
    STEP_ARM(TT_REPORT);
    {
        JSValue callee = s->cphase == 0 ? report_exception_callee(JS_GetCallRealm(ctx, handler)) : JS_UNDEFINED;

        DCHECK(s->threw, "a timer task reached the report of a handler that threw nothing");
        r = step_call_run(ctx, &s->cphase, s->cb, s->ncb, callee, JS_UNDEFINED, 1, (JSValueConst *)&s->exc,
                          cb_result, &out, out_cb, out_argc);
        JS_FreeValue(ctx, callee);
        if (r > 0) return r;
        DCHECK(r == 0 && !JS_IsException(out), "HTML §8.1.4.6 report an exception completed abruptly: its listeners' "
                                               "throws are caught by DOM's inner invoke, so a step of it threw");
        JS_FreeValue(ctx, out);
        JS_FreeValue(ctx, s->exc);
        s->exc = JS_UNDEFINED;
        s->threw = 0;
        STEP_GOTO(s->hdr.stage, TT_TAIL, &s->cphase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(TT_TAIL);
    {
        uint32_t id = 0;
        int repeat = JS_ToBool(ctx, step_arg(&s->hdr, TT_ARG_REPEAT));
        int at;

        DCHECK(s->started,
               "§8.7 Timers's step 9 task reached substep 9.9 without having run substep 9.7 — the invoke "
               "stage is the machine's entry stage and it is the only writer of the state this reads");
        {
            double d = 0;
            JS_ToFloat64(ctx, &d, step_arg(&s->hdr, TT_ARG_ID));
            id = (uint32_t)d;
        }
        /* Substeps 9.9 and 9.10, which see a `clearInterval` made by the handler. */
        at = timer_entry_index(ctx, id);
        DCHECK(s->rphase == 0 || (at >= 0 && repeat),
               "§8.7 Timers's substeps 9.9-9.12 resumed from substep 9.11's call and no longer agree that "
               "there is a repeat to re-perform — a stage holding a request must reach the same request site "
               "on the way back in, and nothing between the two runs a line of the page's code");
        if (at >= 0 && repeat) {
            /* Substep 9.11, a call of the setters' machine, on which its forks and rests park. */
            if (s->rphase == 0) {
                JSValueConst *rargv = js_malloc(ctx, sizeof(JSValue) * (size_t)(s->nrcb - 2));
                JSValue door;

                CHECK(rargv != NULL, "timer: OOM composing substep 9.11's arguments");

                DCHECK(g_id_rearm >= 0,
                       "§8.7 Timers's substep 9.11 was reached before timer_init declared the re-performance "
                       "door — it is declared once per agent beside the two page-facing setters");
                door = idl_step_function(ctx, "timerInitializationSteps", g_id_rearm);
                CHECK(!JS_IsException(door),
                      "timer: §8.7 Timers's substep 9.11 door could not be allocated — a dropped re-arm is an "
                      "interval that silently stops, which is invisible from outside");
                rargv[0] = handler;
                rargv[1] = step_arg(&s->hdr, TT_ARG_TIMEOUT);
                rargv[2] = step_arg(&s->hdr, TT_ARG_ID);
                for (int a = 0; a < s->hdr.argc - TT_ARG_N; a++) rargv[3 + a] = s->hdr.argv[TT_ARG_N + a];
                /* `global` goes as the receiver. */
                DCHECK(window_proxy_is(step_arg(&s->hdr, TT_ARG_THIS)),
                       "§8.7 Timers's substep 9.11 is re-performing the timer initialization steps for a task "
                       "whose step 1 `thisArg` is not a WindowProxy — `run steps after a timeout` leaves that "
                       "slot `undefined` and states no this value, and its entries never repeat, so a repeat "
                       "standing here means an entry reached the map without going through the timer "
                       "initialization steps and 9.11 has no `global` to hand back");
                r = step_call_run(ctx, &s->rphase, s->rcb, s->nrcb, door, step_arg(&s->hdr, TT_ARG_THIS),
                                  s->nrcb - 2, rargv, cb_result, &out, out_cb, out_argc);
                js_free(ctx, rargv);
                JS_FreeValue(ctx, door);
            } else {
                r = step_call_run(ctx, &s->rphase, s->rcb, s->nrcb, JS_UNDEFINED, JS_UNDEFINED, s->nrcb - 2,
                                  NULL, cb_result, &out, out_cb, out_argc);
            }
            if (r > 0)
                return r;
            DCHECK(r == 0 && !JS_IsException(out),
                   "§8.7 Timers's substep 9.11 completed abruptly — the timer initialization steps throw only "
                   "out of a §3.6 argument conversion, and this call's three arguments are a callable the map "
                   "held, the `timeout` it was armed with and an integer this engine minted");
            {
                double got = -1;
                JS_ToFloat64(ctx, &got, out);
                DCHECK((uint32_t)got == id,
                       "§8.7 Timers's substep 9.11 returned an identifier that is not the `id` it was given — "
                       "step 2 is \"If previousId was given, let id be previousId\", so a different number "
                       "means the re-performance minted a fresh handle and the page's own `clearInterval` now "
                       "names an entry nothing will ever fire");
            }
            JS_FreeValue(ctx, out);
        } else if (at >= 0) {
            /* Substep 9.12. */
            JSValue q = timer_map(ctx);

            timer_list_put(ctx, q, (uint32_t)at, JS_UNDEFINED);
            JS_FreeValue(ctx, q);
        }
        /* HTML §8.1.7.3 step 2.7. */
        event_loop_set_timer_nesting(ctx, 0);
        return JS_STEP_DONE;
    }
}

/* catches_abrupt, because a throw of the handler is reported and substeps 9.9 to 9.12 run after it. */
static const JSTrampStepDef TT_DEF = {
    sizeof(TimerTask), js_timer_task_step, NULL, 0,
    .catches_abrupt = 1,
    .visit = tt_visit,
    .algorithm = "HTML §8.7 Timers timer initialization steps step 9's task",
    .steps = TT_STEPS,
    .host_steps = 1
};

/* Queues the task of the running flow's earliest timer. The driver calls it when the flow has nothing else to run,
   since a timer's task exists only from its expiry on: queued earlier, it would run ahead of work that is due
   before it. A flow's maps are its own (the delta in force), so another flow's timer waits for that flow's turn.

   Returns 1 when it queued one, and 0 when none is due: the map is empty, or the clock may not yet move to the
   next expiry. */
int timer_run_due(JSContext *ctx)
{
    JSValue whenv = JS_UNDEFINED;
    double seq = 0, due = 0;
    int idx = -1, nest = 0, repeat = 0;
    JSContext *docctx = timer_earliest(ctx, &idx, &whenv, &seq);
    JSValue q, e, handler, timeout, this_arg, *args = NULL;
    EventLoopDeadlineName name;
    uint32_t n, handle;

    if (!docctx)
        return 0;
    timer_deadline_name(&name, seq);

    /* The clock moves to the expiry, which may be unknown, and then so is the time. It never moves back: a
       timer whose expiry has passed is due at the current moment. Each comparison with an unknown forks, and
       event_loop_advance_to asserts against the decisions recorded here. Clamping, or reading the unknown's
       example, would answer what a fork has decided. */
    {
        JSValue now = event_loop_now(docctx);

        if (event_loop_before(docctx, whenv, now)) {
            /* Passed: due at the current moment.

               Named residual. Not covered: a reply asked for before this expiry and still in flight, which may
               have arrived first; this arm and the next fire without asking. Next diff builds: both asking
               event_loop_deadline_first's predicate against the earliest request in flight, where an arrival
               that is first answers that no timer is due. Absence shows as: a timer that the clock reached
               during a task always runs before a reply that was asked for before its deadline. */
        } else if (!event_loop_before(docctx, now, whenv)) {
            /* Due exactly now. */
            event_loop_advance_to(docctx, whenv, whenv);
        } else if (!event_loop_deadline_first(docctx, EVENT_LOOP_DEADLINE_TIMER, whenv, name.s)) {
            /* Still ahead, and in this timeline an owed reply arrives first. The timer stays in its map, and
               the flow waits for the host. */
            JS_FreeValue(docctx, now);
            JS_FreeValue(docctx, whenv);
            return 0;
        } else {
            /* event_loop_deadline_first may itself have moved the clock there. */
            event_loop_reach(docctx, whenv, whenv);
        }
        JS_FreeValue(docctx, now);
    }
    JS_FreeValue(docctx, whenv);

    q = timer_map(docctx);
    e = JS_GetPropertyUint32(docctx, q, (uint32_t)idx);
    DCHECK(JS_IsObject(e), "the timer the event loop selected is no longer in its global's map — nothing runs "
                           "between the selection and this read");
    /* Everything the task needs is taken now, because the entry may be cleared or replaced before substep 9.11. */
    handler = JS_GetPropertyUint32(docctx, e, TE_HANDLER);
    DCHECK(JS_IsFunction(docctx, handler) || JS_IsString(handler),
           "§8.7 Timers's map held an entry whose handler is neither a Function nor a string — those are the "
           "two arms of the `(DOMString or Function)` union the declaration converts to, and unknown external "
           "input arrives carrying a [[Call]], so a value that is neither reached this map without going "
           "through the timer initialization steps");
    n = arr_len(docctx, e);
    DCHECK(n >= TE_ARG0,
           "an entry of §8.7 Timers's map of active timers is shorter than its own fixed head — the handle, "
           "expiry, repeat, timeout, thisArg, timer nesting level, insertion order and handler are all "
           "written at the set, and the extra arguments HTML passes the callback are what follows them");
    n -= TE_ARG0;
    if (n) {
        args = js_malloc(docctx, sizeof(JSValue) * n);
        CHECK(args != NULL, "timer: OOM taking a timer's arguments into its task");
        for (uint32_t k = 0; k < n; k++) args[k] = JS_GetPropertyUint32(docctx, e, TE_ARG0 + k);
    }
    nest = (int)timer_entry_num(docctx, e, TE_NEST);
    handle = (uint32_t)timer_entry_num(docctx, e, TE_HANDLE);
    due = timer_entry_num(docctx, e, TE_DUE);
    {
        JSValue rep = JS_GetPropertyUint32(docctx, e, TE_REPEAT);

        DCHECK(JS_IsBool(rep),
               "an entry of §8.7 Timers's map of setTimeout and setInterval IDs lost its `repeat` — it is the "
               "boolean the timer initialization steps were given and it decides substep 9.11 against 9.12, "
               "so a value that is not one means a writer of this map skipped timer_set");
        repeat = JS_ToBool(docctx, rep);
        JS_FreeValue(docctx, rep);
    }
    timeout = JS_GetPropertyUint32(docctx, e, TE_TIMEOUT);
    this_arg = JS_GetPropertyUint32(docctx, e, TE_THIS);
    DCHECK(JS_IsUndefined(this_arg) || window_proxy_is(this_arg),
           "an entry of §8.7 Timers's map holds a step 1 `thisArg` that is neither a WindowProxy nor the "
           "`undefined` `run steps after a timeout` leaves — step 1's two arms are a WorkerGlobalScope global "
           "and \"the WindowProxy that corresponds to global\", and this engine installs §8.7's members on no "
           "worker global, so a third value means a writer of this map skipped timer_set");
    JS_FreeValue(docctx, e);
    JS_FreeValue(docctx, q);

    /* Step 12: queues step 9's task, made in the realm of the map that held the entry, which is `global`. */
    {
        JSValueConst *targ = js_malloc(docctx, sizeof(JSValue) * (TT_ARG_N + n));
        JSValue task, lvl, idv, repv;

        CHECK(targ != NULL, "timer: OOM queuing a timer's task");

        DCHECK(g_task_stepid >= 0,
               "§8.7 Timers's step 9 task was queued before timer_init registered its machine — the machine "
               "is declared once per agent and every expiry goes through it");
        lvl = JS_NewInt32(docctx, nest);
        idv = JS_NewUint32(docctx, handle);
        repv = JS_NewBool(docctx, repeat != 0);
        targ[TT_ARG_HANDLER] = handler;
        targ[TT_ARG_THIS] = this_arg;
        targ[TT_ARG_NEST] = lvl;
        targ[TT_ARG_ID] = idv;
        targ[TT_ARG_REPEAT] = repv;
        targ[TT_ARG_TIMEOUT] = timeout;
        for (uint32_t k = 0; k < n; k++) targ[TT_ARG_N + k] = args[k];
        task = JS_NewCFunction2(docctx, NULL, "timerTask", TT_ARG_N, JS_CFUNC_step, g_task_stepid);
        CHECK(!JS_IsException(task),
              "timer: §8.7 Timers's step 9 task could not be allocated — a dropped task is a callback the "
              "page asked for and never gets, which is invisible from outside");
        if (due != 0) engine_task_arrival((uint64_t)due);
        JS_EnqueueCallTask(docctx, task, (int)(TT_ARG_N + n), targ, TASK_SOURCE_TIMER);
        engine_task_arrival(0);
        js_free(docctx, targ);
        JS_FreeValue(docctx, task);
        JS_FreeValue(docctx, lvl);
        JS_FreeValue(docctx, idv);
        JS_FreeValue(docctx, repv);
    }
    for (uint32_t k = 0; k < n; k++) JS_FreeValue(docctx, args[k]);
    js_free(docctx, args);
    JS_FreeValue(docctx, timeout);
    JS_FreeValue(docctx, this_arg);
    JS_FreeValue(docctx, handler);

    /* Run steps after a timeout step 4.5: the timer leaves the map of active timers once its task is queued, or
       it would fire again while the handler is parked. The entry stays for substeps 9.9 to 9.12. */
    {
        int at = timer_entry_index(docctx, handle);
        JSValue m;

        DCHECK(at >= 0,
               "the entry whose task was just queued is no longer in its global's map of setTimeout and "
               "setInterval IDs — queuing a task runs none of the page's code, and substep 9.12 is what "
               "removes it, from inside the task that has not started");
        m = timer_map(docctx);
        {
            JSValue ent = JS_GetPropertyUint32(docctx, m, (uint32_t)at);

            timer_list_put(docctx, ent, TE_WHEN, JS_UNDEFINED);
            JS_FreeValue(docctx, ent);
        }
        JS_FreeValue(docctx, m);
    }
    return 1;
}

#define TI_MAGIC_TIMEOUT   0   /* setTimeout: repeat false, no previousId */
#define TI_MAGIC_INTERVAL  1   /* setInterval: repeat true, no previousId */
#define TI_MAGIC_REARM     2   /* substep 9.11: repeat true, previousId at position 2 */

#define TI_STAGES(X)                                                                                          \
    X(TI_STRING,                                                                                              \
      "HTML §8.7 Timers timer initialization steps steps 1.1-1.5 (if handler is not a Function and "          \
      "previousId was not given: the sink name, get trusted type compliant string with TrustedScript, "       \
      "global, handler, sink and \"script\", whose default policy's createScript is the page's code, and "   \
      "EnsureCSPDoesNotBlockStringCompilation with compilationType timer, whose throw returns 0)")            \
    X(TI_THISARG,                                                                                             \
      "HTML §8.7 Timers timer initialization steps step 1 (let thisArg be global if that is a "                \
      "WorkerGlobalScope object; otherwise let thisArg be the WindowProxy that corresponds to global)")       \
    X(TI_NESTING,                                                                                             \
      "HTML §8.7 Timers timer initialization steps step 3 (if the surrounding agent's event loop's currently " \
      "running task is a task that was created by this algorithm, then let nestingLevel be the task's timer "  \
      "nesting level; otherwise let nestingLevel be 0)")                                                      \
    X(TI_TIMEOUT,                                                                                             \
      "HTML §8.7 Timers timer initialization steps step 4 (if timeout is less than 0, then set timeout to 0)") \
    X(TI_CLAMP,                                                                                               \
      "HTML §8.7 Timers timer initialization steps step 5 (if nestingLevel is greater than 5, and timeout is " \
      "less than 4, then set timeout to 4)")                                                                  \
    X(TI_SCHEDULE,                                                                                            \
      "HTML §8.7 Timers timer initialization steps steps 12-15 (the completion step that queues a global "     \
      "task on the timer task source, run steps after a timeout given that timeout, and return id)")
enum { IDL_STEP_STAGE_BASE(TI_STAGES) TI_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TI_STEPS[] = { TI_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The operations of the forks of steps 5 and 6: two questions about one value, with two keys. Static, because
   the driver reads them after the machine returns. */
static const char TI_STEP4_OP[] = "HTML §8.7 timer initialization steps step 4 (timeout < 0)";
static const char TI_STEP5_OP[] = "HTML §8.7 timer initialization steps step 5 (timeout < 4)";

/* The timer initialization steps (HTML §8.7), as a step machine, because an unknown `timeout` forks at steps 5
   and 6 and each arm needs a place to resume. setTimeout, setInterval and substep 9.11 are three declarations
   of it, told apart by the magic.

   Each `has_` or done byte says that its value was written: a zeroed JSValue is the integer 0, and 0 is a
   legitimate nesting level. `handler` and `this_arg` are owned. */
typedef struct {
    JSValue timeout;
    JSValue this_arg;
    int     nest;
    uint8_t placed;
    uint8_t nested;
    uint8_t has_this;
    /* Step 1's handler, once `has_handler`, and its Trusted Types request, once `tt_begun`. */
    uint8_t has_handler;
    uint8_t tt_begun;
    JSValue handler;
    TrustedTypesCompliantRun tt;
} TimerInitState;

static void ti_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    TimerInitState *s = st;

    if (s->tt_begun)
        trusted_types_compliant_run_visit(ctx, &s->tt, v);
    if (s->has_handler)
        v->val(ctx, &s->handler);
    if (s->has_this)
        v->val(ctx, &s->this_arg);
    if (s->placed)
        v->val(ctx, &s->timeout);
}

static int js_set_timer(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    TimerInitState *s = state;
    int magic = idl_step_magic(hdr);
    int repeat = (magic != TI_MAGIC_TIMEOUT);
    uint32_t prev_id = 0;
    /* Resolved again at each entry, since the receiver is on the header and no page code runs in between. A
       JSContext pointer must not be on a state that parks. */
    JSValueConst nav = JS_UNDEFINED;
    JSContext *gctx;

    /* Only step 1's Trusted Types request delivers a value. */
    if (hdr->stage != TI_STRING) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    *presult = JS_UNDEFINED;
    /* The declaration supplies `timeout` and requires `handler`. The arguments start at position 2, or 3 for
       substep 9.11. */
    DCHECK(argc >= (magic == TI_MAGIC_REARM ? 3 : 2),
           "§8.7's timer initialization steps reached their body with fewer arguments than any declaration of "
           "them produces — the two page-facing members have position 0 required and position 1 carrying the "
           "IDL's `= 0`, and substep 9.11's door declares those two plus step 2's `previousId`");
    if (magic == TI_MAGIC_REARM) {
        double d = 0;

        JS_ToFloat64(ctx, &d, argv[2]);
        prev_id = (uint32_t)d;
        DCHECK(prev_id >= 1,
               "§8.7's substep 9.11 re-performed the timer initialization steps with a `previousId` below 1 — "
               "step 2 hands out identifiers \"greater than zero\", so 0 is the handle that names nothing and "
               "cannot be an id the task was queued with");
    }
    gctx = timer_global(ctx, hdr, &nav);
    if (!gctx)
        return JS_STEP_ABRUPT;

    STEP_DISPATCH(TI_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(TI_STRING);
    /* Step 1. An unknown handler takes the string arm, as in the task. Substep 9.11 gives previousId and skips
       the step. */
    if (magic == TI_MAGIC_REARM || (JS_IsFunction(ctx, argv[0]) && !concolic_is(argv[0]))) {
        JS_FreeValue(ctx, cb_result);
        s->handler = JS_DupValue(ctx, argv[0]);
        s->has_handler = 1;
    } else {
        JSValue compliant;
        int r;

        if (!s->tt_begun) {
            trusted_types_compliant_run_init(&s->tt);
            s->tt_begun = 1;
        }
        /* Step 1.4, whose exception is not caught. */
        r = trusted_types_compliant_string_run(gctx, hdr, &s->tt, TRUSTED_TYPE_SCRIPT, argv[0],
                                               repeat ? "Window setInterval" : "Window setTimeout", cb_result,
                                               &compliant, out_cb, out_argc);
        if (r > 0)
            return r;
        if (r < 0)
            return JS_STEP_ABRUPT;
        s->handler = compliant;
        s->has_handler = 1;
        /* Step 1.5. A refused handler is still reported as an @S sink, though no candidate for it can run. */
        if (!ensure_csp_allows_string_compilation(gctx, s->handler)) {
            solve_eval_sink(ctx, s->handler);
            *presult = JS_NewInt32(ctx, 0);
            return JS_STEP_DONE;
        }
    }
    STEP_GOTO(hdr->stage, TI_THISARG, &s->tt.phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(TI_THISARG);
    /* Step 2: the WindowProxy of `global`, which is the receiver's and not this realm's.

       Named residual. Not covered: a WorkerGlobalScope, whose thisArg is the global itself. Next diff builds:
       these members on a worker's global, over that realm's map. Absence shows as: `setTimeout` is undefined in
       a worker. */
    {
        DCHECK(window_proxy_is(nav),
               "§8.7's step 1 resolved its `global` to something whose WindowProxy is not one — every global "
               "§8.7's members are installed on is a Window's, and a WorkerGlobalScope (step 1's other arm, "
               "which would be `thisArg` itself) is a global this engine does not build");
        s->this_arg = JS_DupValue(ctx, nav);
        s->has_this = 1;
    }
    STEP_GOTO(hdr->stage, TI_NESTING, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(TI_NESTING);
    /* Step 4. The level is 0 when no timer's task is running. It is the agent's, so it is not read through
       `global`. */
    s->nest = event_loop_timer_nesting(ctx);
    s->nested = 1;
    STEP_GOTO(hdr->stage, TI_TIMEOUT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(TI_TIMEOUT);
    {
        double delay = 0;

        DCHECK(s->nested,
               "§8.7's timer initialization steps reached step 4 with no `nestingLevel` — step 3 is the only "
               "writer of it and the stage before this one is step 3, so an unwritten value means this "
               "machine was entered at a stage it did not leave");

        /* `timeout` is a Web IDL `long`, already converted, or an unknown. Every unknown forks step 5, with an
           example or without: the conversion is total, so either sign is possible. The example only says which
           arm a real session takes. */
        if (concolic_is(argv[1])) {
            /* Outcome 0 is the ordinary one, not negative. `real` is the comparison run on the example, and
               unstated without one. */
            int have = idl_number_of(ctx, IDL_LONG, argv[1], &delay);
            int real = have ? (delay < 0) : JS_OUTCOME_REAL_UNSTATED;
            int arm = 0, rc = step_fork_run(ctx, hdr, argv[1], TI_STEP4_OP, 2, real, &arm);

            if (rc)
                return rc;
            DCHECK(arm == 0 || arm == 1,
                   "a two-armed outcome fork answered with an arm that is neither of them");
            /* The argument vector keeps its own reference. */
            s->timeout = (arm == 1) ? JS_NewFloat64(ctx, 0)   /* step 5's assignment */
                                    : JS_DupValue(ctx, argv[1]);
        } else {
            int have = idl_number_of(ctx, IDL_LONG, argv[1], &delay);

            DCHECK(have,
                   "§3.2.4.5's conversion produced no number for a position this arm has already established "
                   "is NOT unknown external input — idl_number_of answers 0 only for an unknown carrying no "
                   "example, so a 0 here is a value that is neither a Number nor a concolic reaching a body "
                   "whose declaration converts every numeric argument");
            DCHECK(delay >= -2147483648.0 && delay <= 2147483647.0 && delay == (double)(int32_t)delay,
                   "§3.2.4.5's `long` conversion answered something that is not a long — its result is the "
                   "integer part taken modulo 2**32 and folded into range, so a value outside it, or one with "
                   "a fraction, means this position was never converted by anything");
            /* Step 5. */
            if (delay < 0)
                delay = 0;
            s->timeout = JS_NewFloat64(ctx, delay);
        }
        s->placed = 1;
        STEP_GOTO(hdr->stage, TI_CLAMP, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(TI_CLAMP);
    /* Step 6. The nesting level is a number the engine counted, so it is tested first and only a deeply nested
       timer forks. The clamp is no bound on work: without it a `setTimeout(f, 0)` chain would stay at one
       moment of the virtual clock for ever, ahead of every later timer. */
    DCHECK(s->nested && s->placed,
           "§8.7's timer initialization steps reached step 5 without both of the values it compares — step 3 "
           "writes `nestingLevel` and step 4 writes `timeout`, and both stages precede this one");
    if (s->nest > 5) {
        if (concolic_is(s->timeout)) {
            /* Outcome 0 is the ordinary one, not under 4. */
            double delay = 0;
            int have = idl_number_of(ctx, IDL_LONG, s->timeout, &delay);
            int real = have ? (delay < 4) : JS_OUTCOME_REAL_UNSTATED;
            int arm = 0, rc = step_fork_run(ctx, hdr, s->timeout, TI_STEP5_OP, 2, real, &arm);

            if (rc)
                return rc;
            DCHECK(arm == 0 || arm == 1,
                   "a two-armed outcome fork answered with an arm that is neither of them");
            if (arm == 1) {
                /* Step 6's assignment. */
                JS_FreeValue(ctx, s->timeout);
                s->timeout = JS_NewFloat64(ctx, 4);
            }
        } else {
            double delay = 0;
            /* Outside the DCHECK, since it writes `delay`, which a release build needs too. */
            int have = idl_number_of(ctx, IDL_LONG, s->timeout, &delay);

            DCHECK(have,
                   "§8.7's step 5 reached a `timeout` that is neither unknown external input nor a number — "
                   "step 4 writes one of exactly those two on every arm it has");
            if (delay < 4) {
                JS_FreeValue(ctx, s->timeout);
                s->timeout = JS_NewFloat64(ctx, 4);
            }
        }
    }
    STEP_GOTO(hdr->stage, TI_SCHEDULE, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(TI_SCHEDULE);
    DCHECK(s->placed && s->nested && s->has_this,
           "§8.7's timer initialization steps reached step 12 with no `timeout`, no `nestingLevel` or no "
           "`thisArg` — steps 4, 3 and 1 are their only writers and all three stages precede this one, so an "
           "unwritten value means this machine was entered at a stage it did not leave");

    /* Steps 10 to 15, the same for every handler: the task asks which arm of the union it is. */
    DCHECK(s->has_handler && (JS_IsString(s->handler) || JS_IsFunction(ctx, s->handler)),
           "§8.7 Timers's `handler` reached step 12 neither a string nor callable — `TimerHandler` is "
           "`(DOMString or Function)` and its conversion is the declaration's, not this body's; unknown "
           "external input arrives carrying a [[Call]], so a value that is neither means position 0 was never "
           "converted by anything");

    /* `nest + 1` is step 10. timer_set borrows `timeout`. The returned identifier is step 3's previousId for a
       re-arm. */
    g_init_steps_run++;
    if (prev_id) g_init_steps_rearm++;
    {
        int first = magic == TI_MAGIC_REARM ? 3 : 2;

        *presult = JS_NewInt32(ctx, timer_set(gctx, s->timeout, repeat, s->nest + 1, prev_id, s->this_arg,
                                              s->handler, argc - first, argv + first));
    }
    return JS_STEP_DONE;
}

static const IdlStepDecl TI_DECL = {
    js_set_timer, sizeof(TimerInitState), ti_visit, NULL,
    "HTML §8.7 Timers timer initialization steps", TI_STEPS
};

/* HTML §8.7's run steps after a timeout (timer.h), on the timer source that setTimeout uses, so that the
   engine's own waits and the page's are ordered on one clock. The completion steps are a callable, because
   steps that run page code must be able to park. No ordering identifier is taken: on one virtual clock an
   earlier call with a shorter wait always completes first. */
int timer_after(JSContext *ctx, JSValueConst ms, JSValueConst steps)
{
    double x = 0;

    DCHECK(JS_IsFunction(ctx, steps),
           "§8.7 Timers's completion steps must be callable — they are performed at the expiry and an engine algorithm "
           "that runs page code has to be a flow when it does, which is what a callable makes it");
    DCHECK(JS_IsNumber(ms) || concolic_is(ms), "run steps after a timeout was handed milliseconds that are neither "
                                               "a Number nor unknown input");
    /* A number that is negative or not finite counts as 0. An unknown goes into the map as itself. */
    if (!concolic_is(ms)) {
        JS_ToFloat64(ctx, &x, ms);
        if (!(x >= 0))
            x = 0;
    }
    /* Nesting level 0, because this task is not one of the timer initialization steps, so a `setTimeout` that
       the steps make is not nested. */
    {
        JSValue msv = concolic_is(ms) ? JS_DupValue(ctx, ms) : JS_NewFloat64(ctx, x);
        int key = timer_set(ctx, msv, 0, 0, 0, JS_UNDEFINED, steps, 0, NULL);
        JS_FreeValue(ctx, msv);
        return key;
    }
}

/* Removes a timer that timer_after set in this global. */
void timer_cancel(JSContext *ctx, int key)
{
    timer_clear(ctx, (uint32_t)key);
}

/* The smallest identifier in this global's map at or above `from`, or 0. A scan and not a kept list, because
   the map is the flow's own state and a C list would not be. */
static uint32_t timer_id_from(JSContext *ctx, uint32_t from)
{
    JSValue q = timer_map(ctx);
    uint32_t i, n = arr_len(ctx, q), best = 0;

    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, q, i);

        if (JS_IsObject(e)) {
            uint32_t h = (uint32_t)timer_entry_num(ctx, e, TE_HANDLE);

            DCHECK(h >= 1,
                   "an entry of §8.7 Timers's map of setTimeout and setInterval IDs is filed under the "
                   "identifier 0 — step 2 hands out integers \"greater than zero\", so 0 is the handle a page "
                   "gets back for nothing and the one this walk reads as \"no entry at or above the cursor\"");
            if (h >= from && (best == 0 || h < best))
                best = h;
        }
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, q);
    return best;
}

/* HTML §8.7's clearTimeout(id) and clearInterval(id), which are one algorithm: remove an entry of the map of
   IDs, whether its timer is still armed or its task is running. A step machine, because an unknown `id` may
   name any entry, or none.

   The unknown is asked about one identifier at a time, in ascending order: is `id` the timer with this
   identifier. The link is core/idl_name_chain.h's, keyed by the identifier. A position in the map must not be
   the key, because the page changes the map, and a recorded answer would then name another timer.

   Outcome 0 is no, so the flow without an example ends by removing nothing, and each removal is a sibling's. */
#define CT_STAGES(X)                                                                                          \
    X(CT_REMOVE,                                                                                              \
      "HTML §8.7 Timers the clearTimeout(id) and clearInterval(id) method steps (remove this's map of "        \
      "setTimeout and setInterval IDs[id])")
enum { IDL_STEP_STAGE_BASE(CT_STAGES) CT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CT_STEPS[] = { CT_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* `next` is the smallest identifier not asked about yet; 0 is none, since identifiers start at 1. `key` is the
   fork's constraint key (core/idl_name_chain.h). Nothing is owned, but the visit is declared because a machine
   without one cannot be forked. */
typedef struct {
    uint32_t        next;
    IdlNameChainKey key;
} ClearTimerState;

/* The predicate of a link. It names §8.7, because an identifier means something only in one global's map, and not
   which of the two members was called. IDL_NAME_CHAIN_SPELLS refuses a build in which the key could be cut short. */
#define CT_PREDICATE "HTML §8.7 Timers clearTimeout/clearInterval (id is the timer with identifier"
IDL_NAME_CHAIN_SPELLS(CT_PREDICATE, IDL_NAME_CHAIN_U32_BYTES);

/* The member's name, for its declaration and for the asserts of the shared chain. */
#define CT_DECL_ALGORITHM "HTML §8.7 Timers the clearTimeout / clearInterval method steps"

static void ct_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_clear_timer(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ClearTimerState *s = state;
    double id = 0;
    int have;
    /* The receiver's realm: identifiers start at 1 in every global, so another realm's map would lose an
       unrelated timer. */
    JSContext *gctx;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == CT_REMOVE,
           "§8.7's clearTimeout/clearInterval resumed into a stage the algorithm does not have — it is ONE "
           "step, and the chain of questions it may ask is a cursor on this machine's own state rather than a "
           "stage apiece, so a second stage means a resume landed in another algorithm's numbering");
    DCHECK(argc == 1,
           "§8.7's `clearTimeout`/`clearInterval` reached its body with an argument count its declaration does "
           "not produce — its one position is optional and carries the IDL's `= 0`, so §3.6 steps 15.4.1 "
           "and 16.1 place a "
           "value at it on every call");
    gctx = timer_global(ctx, hdr, NULL);
    if (!gctx)
        return JS_STEP_ABRUPT;

    /* Read once, so that every question of this entry uses one reading. 0 means an unknown without an example. */
    have = idl_number_of(ctx, IDL_LONG, argv[0], &id);

    if (!concolic_is(argv[0])) {
        DCHECK(have,
               "§3.2.4.5's conversion produced no number for a position this arm has already established is NOT "
               "unknown external input — idl_number_of answers 0 only for an unknown carrying no example, so a "
               "0 here is a value that is neither a Number nor a concolic reaching a body whose declaration "
               "converts its one numeric argument");
        DCHECK(id >= -2147483648.0 && id <= 2147483647.0 && id == (double)(int32_t)id,
               "§3.2.4.5's `long` conversion answered something that is not a long — its result is the integer "
               "part taken modulo 2**32 and folded into range, so a value outside it, or one with a fraction, "
               "means this position was never converted by anything");
        timer_clear(gctx, (uint32_t)(int32_t)id);
        return JS_STEP_DONE;
    }

    for (;;) {
        uint32_t h = timer_id_from(gctx, s->next);
        char name[IDL_NAME_CHAIN_U32_BYTES + 1];
        int real, rc;
        bool yes = false;

        /* `id` names no entry. */
        if (h == 0)
            return JS_STEP_DONE;
        /* The comparison run on the example. The cast is the one of the known case: identifiers from 2^31 up
           are negative as a `long`. */
        real = have ? ((uint32_t)(int32_t)id == h) : JS_OUTCOME_REAL_UNSTATED;
        snprintf(name, sizeof name, "%u", (unsigned)h);
        rc = idl_name_chain_ask(ctx, hdr, &s->key, argv[0], CT_PREDICATE, name, real, CT_DECL_ALGORITHM, &yes);
        if (rc)
            return rc;
        /* Named residual. Not covered: the value's domain, which the answer does not narrow; only the flow's
           decisions hold it. Next diff builds: decide.c's pin on the matching arm and its exclusion on the
           other, taken over the operand's identity, since there is no comparison result here to take it from.
           Absence shows as: a flow that has matched `id` to one timer forks again for every other timer at a
           second `clearTimeout(id)`. */
        if (yes) {
            DCHECK(timer_entry_index(gctx, h) >= 0,
                   "§8.7's clearTimeout resolved `id` to an identifier this global's map of setTimeout and "
                   "setInterval IDs no longer holds — the identifier was read out of that map one line above "
                   "the fork, so the map has been mutated by something that ran while this flow was inside a "
                   "single link of its own elimination chain");
            timer_clear(gctx, h);
            return JS_STEP_DONE;
        }
        /* Advanced after the answer, so the sibling asks about the same identifier. */
        DCHECK(h < UINT32_MAX,
               "§8.7's elimination chain answered NO at the largest identifier a uint32 can hold — advancing "
               "the cursor past it would wrap it to 0 and re-ask the whole chain for ever, and this global has "
               "handed out every identifier there is");
        s->next = h + 1;
    }
}

static const IdlStepDecl CT_DECL = {
    js_clear_timer, sizeof(ClearTimerState), ct_visit, NULL,
    CT_DECL_ALGORITHM, CT_STEPS
};

/* HTML §8.8 "Microtask queuing"'s queueMicrotask, which runs ahead of every task. */
static JSValue js_queue_microtask(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)this_val;
    if (argc < 1 || !JS_IsFunction(ctx, argv[0]))
        return JS_ThrowTypeError(ctx, "queueMicrotask requires a callback");
    JS_EnqueueCallJob(ctx, argv[0], 0, NULL);
    return JS_UNDEFINED;
}

/* HTML §8.1.6.6.3 HostEnqueueGenericJob(job, realm): "Queue a global task on the JavaScript engine task source
   given global to perform job()". */
static void timer_host_generic_job(JSContext *realm, JSValueConst job, void *opaque)
{
    (void)opaque;
    JS_EnqueueCallTask(realm, job, 0, NULL, TASK_SOURCE_JAVASCRIPT_ENGINE);
}

/* HTML §8.1.6.6.5's timeoutStep, the steps run after the timeout: queue the job as HostEnqueueGenericJob does. */
static JSValue timer_timeout_step(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic,
                                  JSValueConst *data)
{
    (void)this_val; (void)argc; (void)argv; (void)magic;
    JS_EnqueueCallTask(ctx, data[0], 0, NULL, TASK_SOURCE_JAVASCRIPT_ENGINE);
    return JS_UNDEFINED;
}

/* HTML §8.1.6.6.5 HostEnqueueTimeoutJob(job, realm, milliseconds): "run steps after a timeout" in realm's global,
   whose timeoutStep queues job on the JavaScript engine task source. */
static void timer_host_timeout_job(JSContext *realm, JSValueConst job, double milliseconds, void *opaque)
{
    JSValue step = JS_NewCFunctionData(realm, timer_timeout_step, 0, 0, 1, &job);

    (void)opaque;
    CHECK(!JS_IsException(step), "timer: a HostEnqueueTimeoutJob step could not be allocated");
    {
        JSValue ms = JS_NewFloat64(realm, milliseconds);

        timer_after(realm, ms, step);
        JS_FreeValue(realm, ms);
    }
    JS_FreeValue(realm, step);
}

static bool timer_handler_is_trusted_script(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return trusted_type_is(v, TRUSTED_TYPE_SCRIPT);
}

void timer_init(JSContext *ctx)
{
    static const IdlArgType SET_TIMER[3] = { IDL_STRING_UNLESS_CALLABLE, IDL_LONG, IDL_ANY };
    /* Substep 9.11's arguments: the setters' two, previousId, and the handler's. All required, as only the task
       calls it. */
    static const IdlArgType REARM_TIMER[4] = { IDL_STRING_UNLESS_CALLABLE, IDL_LONG, IDL_LONG, IDL_ANY };
    static const IdlArgType CLEAR_TIMER[1] = { IDL_LONG };

    DCHECK(!g_ready, "timer_init ran twice — §8.7 Timers's members are declared once per agent");
    /* HTML §8.2's `optional long timeout = 0` and `any... arguments`. */
    g_id_set_timeout = idl_method_id_step(ctx, SET_TIMER, 3, NULL, 0, &TI_DECL, TI_MAGIC_TIMEOUT);
    idl_arg_iface(0, timer_handler_is_trusted_script, "TrustedScript");
    idl_optional_from(1);
    idl_arg_default(1, IDL_DEFAULT_ZERO, NULL);
    idl_variadic();
    g_id_set_interval = idl_method_id_step(ctx, SET_TIMER, 3, NULL, 0, &TI_DECL, TI_MAGIC_INTERVAL);
    idl_arg_iface(0, timer_handler_is_trusted_script, "TrustedScript");
    idl_optional_from(1);
    idl_arg_default(1, IDL_DEFAULT_ZERO, NULL);
    idl_variadic();
    /* Never installed on a global. js_timer_task_step reaches it through idl_step_function. */
    g_id_rearm = idl_method_id_step(ctx, REARM_TIMER, 4, NULL, 0, &TI_DECL, TI_MAGIC_REARM);
    idl_arg_iface(0, timer_handler_is_trusted_script, "TrustedScript");
    idl_variadic();
    g_id_clear_timeout = idl_method_id_step(ctx, CLEAR_TIMER, 1, NULL, 0, &CT_DECL, 0);
    idl_optional_from(0);
    idl_arg_default(0, IDL_DEFAULT_ZERO, NULL);
    g_id_clear_interval = idl_method_id_step(ctx, CLEAR_TIMER, 1, NULL, 0, &CT_DECL, 0);
    idl_optional_from(0);
    idl_arg_default(0, IDL_DEFAULT_ZERO, NULL);
    g_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &TT_DEF);
    CHECK(g_task_stepid >= 0,
          "timer: §8.7 Timers's step 9 task machine could not be registered — every expiry runs through it, so "
          "an agent without it has no way to fire a timer at all");
    g_atom_map = JS_NewAtom(ctx, "activeTimers");
    g_atom_next = JS_NewAtom(ctx, "timerIdentifier");
    CHECK(g_atom_map != JS_ATOM_NULL && g_atom_next != JS_ATOM_NULL,
          "timer: the map's own keys could not be interned");
    g_slot = realm_value_declare(ctx, "§8.7 Timers map of active timers");
    g_ready = 1;
    realm_declare_intrinsic(timer_install_map);
    /* The scheduler must not name the browser half, so it is given its hooks here, once per agent. */
    engine_set_timer_hook(timer_run_due);
    engine_set_timer_due_hooks(timer_due_stamp, timer_stamp_due);
    event_loop_deadline_source_set(EVENT_LOOP_DEADLINE_TIMER, &timer_deadline_ops);
    engine_set_timer_active_hook(timer_active_count);
    /* ECMA-262 §9.5's job hooks for Atomics, which HTML §8.1.6.6 defines over this event loop. No clock,
       because a window agent cannot block. */
    {
        static const JSHostJobHooks hooks = { .enqueue_generic = timer_host_generic_job,
                                              .enqueue_timeout = timer_host_timeout_job };
        JS_SetHostJobHooks(JS_GetRuntime(ctx), &hooks);
    }
    agent_state_flag("timer", &g_ready, "the declaration latch");
    agent_state_atom("timer", &g_atom_map, "§8.7 Timers's map key on a global's timer record");
    agent_state_atom("timer", &g_atom_next, "§8.7 Timers's next-handle key on that record");
    agent_state_realm_slot("timer", &g_slot, "the per-realm slot §8.7 Timers's map is held in");
    agent_state_id("timer", &g_id_set_timeout, "§8.7 Timers's setTimeout declaration");
    agent_state_id("timer", &g_id_set_interval, "§8.7 Timers's setInterval declaration");
    agent_state_id("timer", &g_id_clear_timeout, "§8.7 Timers's clearTimeout declaration");
    agent_state_id("timer", &g_id_clear_interval, "§8.7 Timers's clearInterval declaration");
    agent_state_id("timer", &g_id_rearm, "§8.7 Timers's substep 9.11 re-performance declaration");
    agent_state_id("timer", &g_task_stepid, "§8.7 Timers's step 9 task machine");
}

/* Built with the realm and not at the first `setTimeout`, so that the map is baseline and not in one flow's delta. */
static void timer_install_map(JSContext *ctx)
{
    JSValue st;

    DCHECK(g_ready, "a realm asked for §8.7 Timers's map before the interface was declared");
    st = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(st), "timer: this global's map of active timers could not be allocated");
    {
        JSValue q = JS_NewArray(ctx);
        CHECK(!JS_IsException(q), "timer: this global's entry list could not be allocated");
        JS_SetProperty(ctx, st, g_atom_map, q);
    }
    JS_SetProperty(ctx, st, g_atom_next, JS_NewUint32(ctx, 1));   /* identifiers start at 1 */
    realm_value_set(ctx, g_slot, st);
}

/* The names installed below, which are also the entry table of the timer source's census, so that a document
   that names one and runs no timer is a finding there (solver/rung_entry.h). */
static const char TIMER_SET_TIMEOUT_NAME[]  = "setTimeout";
static const char TIMER_SET_INTERVAL_NAME[] = "setInterval";
static const char *const TIMER_ENTRY_NAMES[] = { TIMER_SET_TIMEOUT_NAME, TIMER_SET_INTERVAL_NAME, NULL };

void timer_install(JSContext *ctx, JSValueConst global)
{
    JSValue g = (JSValue)global;
    idl_install_method(ctx, g, TIMER_SET_TIMEOUT_NAME, g_id_set_timeout);
    idl_install_method(ctx, g, TIMER_SET_INTERVAL_NAME, g_id_set_interval);
    /* clearTimeout and clearInterval are not in the table, because they ask the timer source for nothing. */
    rung_entry_declare(STEP_UNIT_TIMER, TIMER_ENTRY_NAMES);
    idl_install_method(ctx, g, "clearTimeout", g_id_clear_timeout);
    idl_install_method(ctx, g, "clearInterval", g_id_clear_interval);
    CHECK(JS_DefinePropertyValueStr(ctx, g, "queueMicrotask",
                                    JS_NewCFunction(ctx, js_queue_microtask, "queueMicrotask", 1),
                                    JS_PROP_C_W_E) >= 0,
          "timer: queueMicrotask could not be defined on the global");
}

void timer_free(JSRuntime *rt)
{
    DCHECK(g_ready, "§8.7 Timers's timer machinery was released in an agent that never declared it");
    g_ready = 0;
    /* Each hook points into this file. solver_agent_free asserts that they were released. */
    engine_set_timer_hook(NULL);
    engine_set_timer_due_hooks(NULL, NULL);
    event_loop_deadline_source_set(EVENT_LOOP_DEADLINE_TIMER, NULL);
    engine_set_timer_active_hook(NULL);
    /* The maps go with their realms. */
    JS_FreeAtomRT(rt, g_atom_map);
    JS_FreeAtomRT(rt, g_atom_next);
    g_atom_map = g_atom_next = JS_ATOM_NULL;
    g_slot = JS_INVALID_CLASS_ID;
    /* Pool ids and the step id index the runtime's tables, so the next agent must not find them. */
    g_id_set_timeout = g_id_set_interval = g_id_clear_timeout = g_id_clear_interval = -1;
    g_id_rearm = -1;
    g_task_stepid = -1;
}
