#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/compose.h"   /* every census below is sized by what it writes — see composef */
#include "solver/result.h"
#include "solver/observed_world.h"
#include "solver/c_alloc.h"   /* the C heap's running total against the allocator's reading, per census */
#include "solver/realm_holders.h"   /* which resident flows hold each child realm's Window, per census */
#include "solver/endpoint.h"
#include "solver/env_record.h"   /* `environment`: the values this instance ran under */
#include "solver/novelty.h"
#include "solver/rung_entry.h"  /* the invoker rungs' denominator, read beside `stepUnitRuns` */
#include "solver/solve.h"
#include "solver/engine.h"
#include "solver/pending.h"   /* PROV_FORCED, the grade engine_prov_of_running_path answers a page error's path with */
#include "solver/flow.h"
#include "solver/net_reach.h"   /* how far the frontier stands from the request sites it has not run */
#include "solver/world.h"   /* what the cross-instance seam materialized here — see world_segment_stats */
#include "solver/concolic.h"
#include "solver/metrics.h"    /* the @S arrival census and the schema it is declared in */
#include "solver/cold.h"    /* …and what it parked, if the host asked this engine to page out */
/* The reply door's rate, asked of the component that owns both ends of its membership rather than recomputed. */
#include "solver/pending_index.h"
#include "solver/reply_record.h"
#include "solver/dom_cow.h"   /* the DOM half of the swap census — see result_swap_json */
#include "solver/driven_function.h"
#include "solver/gap_report.h"   /* `_instanceGaps`: the DFAIL sites this instance crossed */
#include "solver/decide.h"    /* …and which predicate grew the frontier — see decide_fork_json */
#include "solver/absent.h"    /* …and which names a standard owns this realm answered with silence */
#include "solver/source_cut.h" /* …and the snapshots first reads left, which candidates forked from */
/* …and what the order above them was denominated in, which decides whether two of these documents may be
   compared at all. Composed by its owner — see result.h and quantum.h. */
#include "solver/quantum.h"
#include "solver/post_index.h"
/* The realm count is the one heap-census row QuickJS cannot answer, and it is a browser fact: a child realm is
   built per flow that creates a navigable with an address, so the component holding the list answers. A
   per-flow capability must be reclaimed, so this count is a ceiling; navigable.c's OOM CHECK names it. */
#include "core/frame/navigable.h"
#include "core/css/css_cascade_pass.h"   /* what the run spent on css-cascade-5 §4.2's values — see the `_cascade` block */
#include "core/layout/flow_placement.h"   /* what the render spent on CSS 2.1 §9.4.1's positions — see the `_layout` block */
#include "core/layout/layout_job.h"   /* what the driven layout jobs hold — the `layoutJob*` rows */
#include "core/frame/window_proxy.h"   /* the ask behind the realm census — see window_proxy_destroy_releases */
/* §8.1.4.6 "Runtime script errors"'s throw site — one component derives it, this one reports it. */
#include "core/events/error_event.h"   /* errorInfo's five values, read off the event step 6.2 fired */
#include "core/events/report_exception.h"
#include "core/timing/event_loop.h"   /* whether the clock's licence was wanted and refused — see event_loop_advance_census */
#include "core/timing/timer.h"   /* the timer rung's called row: timer_init_steps_census */
#include "core/rendering/rendering.h"   /* why §8.1.7.3's in-parallel half declined — the `renderingDeclined*` rows */
#include "core/animation/style_change_event.h"   /* the style change event's walk — the `waStyleChange*` rows */
#include "core/timing/thread_work.h"   /* the thread work that clock does not see — see the `tw*` rows */
#include "solver/reclaim.h"
#include "solver/stretch_census.h"   /* the `stretchPass*` rows */

/* The page's own uncaught errors, deduped (see result.h). The message is the page's own and is not interpreted.
   The dedupe key is the pair (message, HTML §8.1.4.6 "Runtime script errors" throw site), so two scripts raising
   one message stay two rows. `at` is "" for a thrown value with no backtrace, which is §8.1.4.6's own answer.
   A row counts occurrences so a report is revocable: `standing` were reported and not taken back, `retracted`
   were taken back, and their sum is how many were reported. A row at standing 0 is a pair named and withdrawn,
   a different fact from a pair never recorded (no row). `unforced` counts the occurrences reported on a path
   engine_path_explored did not answer for; a retraction does not lower it, since which occurrence it
   took back is unknown and the cheap error is to call the pair the page's.
   One array of rows rather than parallel columns, so a growth failure cannot leave a half-grown row. */
typedef struct {
    char *msg;
    char *at;
    int   own;       /* whether the page's own run (solver/flow.h's flow_observed) reported one */
    int   standing;
    int   retracted;
    int   unforced;
} PageErrorRow;
static PageErrorRow *g_errs; static int g_errs_n, g_errs_cap;

/* The row for this pair, or NULL. The one place the (message, throw site) key is spelled, so the report and
   the retraction agree on what identifies a row. */
static PageErrorRow *errs_find(const char *msg, const char *filename) {
    for (int i = 0; i < g_errs_n; i++)
        if (!strcmp(g_errs[i].msg, msg) && !strcmp(g_errs[i].at, filename)) return &g_errs[i];
    return NULL;
}

/* The pairs this engine declared its own exploration (see result.h; only the raising site can declare one).
   Keyed on the same (message, throw site) pair as a row, through the same derivation, so a mark answers about
   the row it was filed for. Not a field on PageErrorRow: the declaration is made at the raise, before §8.1.4.6
   reports anything, so a row field would only be a second copy of this table.
   Process-lifetime, like the rows; a pair raised twice is one declaration. */
typedef struct { char *msg; char *at; } ExploredPair;
static ExploredPair *g_expl; static int g_expl_n, g_expl_cap;

/* Whether a raising site declared this pair. The declaration half of result_page_error_explored, kept apart
   because explored_add dedupes on it: deduping on the whole answer would skip the declaration of a pair whose
   occurrences so far were all forced, and a later unforced one would then file it as the page's. */
static int explored_declared(const char *msg, const char *filename) {
    for (int i = 0; i < g_expl_n; i++)
        if (!strcmp(g_expl[i].msg, msg) && !strcmp(g_expl[i].at, filename)) return 1;
    return 0;
}

int result_page_error_explored(const char *msg, const char *filename) {
    PageErrorRow *row;

    DCHECK(msg != NULL && filename != NULL,
           "the exploration question was asked with half a key — a page-error row is identified by (message, "
           "throw site) and a null half would answer about whichever row happened to carry the other, which is "
           "a wrong classification rather than a missing one");
    if (explored_declared(msg, filename)) return 1;
    row = errs_find(msg, filename);
    return row != NULL && row->unforced == 0;
}

static void explored_add(const char *msg, const char *filename) {
    if (explored_declared(msg, filename)) return;
    if (g_expl_n >= g_expl_cap) {
        int c = g_expl_cap ? g_expl_cap * 2 : 8;
        ExploredPair *a = realloc(g_expl, (size_t)c * sizeof(*g_expl));
        /* A lost declaration is not worth failing a run over: the line then lands among the errors a reader
           reads by hand rather than among the engine's own. Nothing here is a verdict. */
        if (!a) return;
        g_expl = a;
        g_expl_cap = c;
    }
    g_expl[g_expl_n].msg = reclaim_strdup(msg);
    g_expl[g_expl_n].at = reclaim_strdup(filename);
    if (g_expl[g_expl_n].msg && g_expl[g_expl_n].at) { g_expl_n++; return; }
    /* Half a pair is worse than none — it would match on the half that allocated — so it is discarded. */
    free(g_expl[g_expl_n].msg); free(g_expl[g_expl_n].at);
    g_expl[g_expl_n].msg = NULL; g_expl[g_expl_n].at = NULL;
}

/* Who prints a page error as it happens, and whether the host declared a route at all (see result.h). The
   latch is separate from the hook because "publishes the document" is a declaration of its own, and a NULL
   hook alone cannot tell it from a host that never considered the question. */
static void (*g_err_hook)(const char *msg, const char *filename, ResultPageErrorEdge edge);
static int g_err_route_declared;
void result_set_page_error_hook(void (*fn)(const char *msg, const char *filename, ResultPageErrorEdge edge)) {
    DCHECK(fn != NULL,
           "a host declared a page-error STREAM and handed it no printer. Clearing the hook is not how a host "
           "says it publishes the document — result_page_errors_ride_the_document is — so this would restore "
           "the silent default that declaration exists to end");
    g_err_hook = fn;
    g_err_route_declared = 1;
}
void result_page_errors_ride_the_document(void) { g_err_route_declared = 1; }

void result_page_error(const char *msg, const char *filename) {
    /* Whose occurrence it is, read off the standing flow at the report: HTML §8.1.4.6 and §8.1.4.7 report in the
       flow whose script or checkpoint raised it, and a report outside any flow is the page's. */
    int explored = engine_path_explored();
    const Flow *f = flow_running();
    const int own = f == NULL || flow_observed(f);

    if (!msg || !*msg) return;
    /* Never NULL: "" is §8.1.4.6's answer for no backtrace, and NULL would be a caller that never asked. */
    DCHECK(filename != NULL,
           "a page error was recorded with no throw-site field at all — §8.1.4.6's `filename` is \"\" for a "
           "thrown value carrying no backtrace and that is a positive answer, so a null one is a caller that "
           "did not ask rather than a value that had nothing to say");
    /* Asserted at the first uncaught page error: a page's throw names an unbuilt capability, and a host that
       declared neither route has no place that name can be read. The message is recorded either way. */
    DCHECK(g_err_route_declared,
           "the page threw and this host has never said where an uncaught page error is READ — call "
           "result_set_page_error_hook (this host's output is a stream of lines, so it must print the error "
           "when it occurs) or result_page_errors_ride_the_document (this host publishes result_json "
           "unconditionally and `pageErrors` is in it). A host that renders the document only at the END of a "
           "run is the FIRST of those, not the second: a run that is killed before it drains publishes "
           "nothing, and the throw that ended a <script> is then the one fact its report cannot state");
    {
        /* A repeat is an occurrence, not a duplicate to drop. The pair is still the dedupe key for what a reader
           sees (one line per pair), but the row counts occurrences so a retraction takes back exactly one. */
        PageErrorRow *row = errs_find(msg, filename);
        if (row) {
            /* The pair's latch, rising (see result.h): silent while it already stands, announced again after a
               retraction, because the retraction was the stream's last word on this pair. */
            int was_standing = row->standing;
            /* The classification falling, before the latch, so a STANDS printed below is asked after it. */
            int owned_now = !explored && row->unforced == 0 && !explored_declared(msg, filename);

            row->standing++;
            row->own |= own;
            if (!explored) row->unforced++;
            if (owned_now && g_err_hook) g_err_hook(msg, filename, RESULT_PAGE_ERROR_OWNED);
            if (!was_standing && g_err_hook) g_err_hook(msg, filename, RESULT_PAGE_ERROR_STANDS);
            return;
        }
    }
    /* Committed before it is announced, so the printer's exploration question reads this occurrence's
       provenance. An allocation failure still announces: it loses the row (and with it the provenance half of
       the classification, which then reads the page's) and not the line. */
    if (g_errs_n >= g_errs_cap) {
        int c = g_errs_cap ? g_errs_cap * 2 : 8;
        PageErrorRow *a = realloc(g_errs, (size_t)c * sizeof(*g_errs));
        /* One allocation, so there is no half-grown row; a lost diagnostic is not worth failing a run over. */
        if (!a) {
            if (g_err_hook) g_err_hook(msg, filename, RESULT_PAGE_ERROR_STANDS);
            return;
        }
        g_errs = a;
        g_errs_cap = c;
    }
    g_errs[g_errs_n].msg = reclaim_strdup(msg);
    g_errs[g_errs_n].at = reclaim_strdup(filename);
    g_errs[g_errs_n].standing = 1;
    g_errs[g_errs_n].retracted = 0;
    g_errs[g_errs_n].unforced = !explored;
    g_errs[g_errs_n].own = own;
    if (g_errs[g_errs_n].msg && g_errs[g_errs_n].at) {
        g_errs_n++;
    } else {
        free(g_errs[g_errs_n].msg); free(g_errs[g_errs_n].at);
        g_errs[g_errs_n].msg = NULL; g_errs[g_errs_n].at = NULL;
    }
    if (g_err_hook) g_err_hook(msg, filename, RESULT_PAGE_ERROR_STANDS);
}

/* Takes one occurrence back — result.h states the algorithm this serves and why a no-op is a positive answer. */
void result_page_error_retract(const char *msg, const char *filename) {
    PageErrorRow *row;
    if (!msg || !*msg) return;   /* the same description `result_page_error` declines to record */
    DCHECK(filename != NULL,
           "a page error was retracted with no throw-site field at all — the retraction keys on the same "
           "(message, throw site) pair the report does, so a null one cannot name the row it means to take "
           "back and would silently retract nothing");
    row = errs_find(msg, filename);
    /* No row, or nothing standing: §8.1.4.7 step 4.1.4 appends promises step 4.1.3 declined to report (the
       append is gated on [[PromiseIsHandled]], the report on notCanceled), so a page that cancels
       `unhandledrejection` is still owed a `rejectionhandled` this console never reported. Nothing to take
       back, and a row minted here would claim an error this engine never named. */
    if (!row || !row->standing) return;
    row->standing--;
    row->retracted++;
    /* The pair's latch, falling: a correction printed while another occurrence stands withdraws a true line. */
    if (!row->standing && g_err_hook) g_err_hook(msg, filename, RESULT_PAGE_ERROR_RETRACTED);
}

/* Describes a thrown value without running any page code (see result.h). Every slot on a thrown value is the
   page's to define, so it routes to the engine's describer `JS_DiagCString` (also used by §8.1.4.6's
   `extract_error_information`), which walks the prototype chain for data properties, falls back to the
   constructor's name, and answers `[object Class]` — never invoking an accessor or a Proxy trap. This function
   adds the concolic form and the throw site's frames.
   HTML §8.1.4.6 "Runtime script errors" extract error information leaves message and position
   "implementation-defined values derived from exception", so the choice is argued from what a reader can use. */
void result_error_text(JSContext *ctx, JSValueConst err, char *out, size_t outsz) {
    char *buf = out;
    JSValue stk;
    const char *ss = NULL, *what;
    char *owned = NULL;
    int n;

    DCHECK(out != NULL && outsz >= 64,
           "a thrown value was described into no buffer, or into one too small to hold a name and a message — "
           "the description is truncated at the caller's size and every caller must give it room to be one");
    *out = 0;
    /* A thrown concolic is named by its shape and source: the engine's describer would call it
       `[object Function]`, since its class is callable. Answered here and not in JS_DiagCString because that
       string is also §8.1.4.6's page-visible ErrorEvent `message`, which a solver shape must never reach.
       Both fields are the record's stored strings, so nothing runs. */
    if (concolic_is(err)) {
        const char *shape = concolic_shape_c(err), *src = concolic_src_c(err);
        /* The record's one writer stores `shape ? shape : "{}"` and `src ? strdup(src) : NULL`, so a shape is
           never NULL and a source legitimately is — a value derived from no minted source. */
        DCHECK(shape != NULL,
               "a concolic reached the page-error describer with no stored shape — its one writer defaults the "
               "shape to \"{}\", so a NULL here is a record built outside it");
        if (src) snprintf(buf, outsz, "an unknown value was thrown: %s (source %s)", shape, src);
        else     snprintf(buf, outsz, "an unknown value was thrown: %s (no source)", shape);
        return;
    }
    what = JS_DiagCString(ctx, err, &owned);
    /* A NULL gets a positive statement, never an empty one, because `result_page_error` drops an empty
       description. A Symbol is the one cause nameable here (the only primitive whose ToString throws); an
       allocation failure or a revoked Proxy is indistinguishable without reading the context's exception,
       which is not this function's to read or clear, so the text claims neither. */
    if (what)                  n = snprintf(buf, outsz, "%s", what);
    else if (JS_IsSymbol(err)) n = snprintf(buf, outsz, "a Symbol was thrown");
    else                       n = snprintf(buf, outsz, "a thrown value whose description this engine "
                                                        "could not compose");
    /* Where it threw. An Error keeps its stack in the [[ErrorData]] slot behind an accessor on Error.prototype,
       and calling the getter would run page code (Error.prepareStackTrace) outside any flow, so
       JS_GetErrorStackString reads the slot directly. */
    stk = JS_GetErrorStackString(ctx, err);
    if (JS_IsString(stk)) ss = JS_ToCString(ctx, stk);
    if (ss && n > 0 && (size_t)n < outsz) {
        /* the first two frames, on one line — the site and its caller, which is what identifies the call. */
        const char *l1 = ss + strspn(ss, " \t\n"), *l1e = l1 + strcspn(l1, "\n");
        const char *l2 = *l1e ? l1e + 1 : l1e, *l2e;
        l2 += strspn(l2, " \t");
        l2e = l2 + strcspn(l2, "\n");
        snprintf(buf + n, outsz - (size_t)n, "  [%.*s%s%.*s]",
                 (int)(l1e - l1), l1, (l2e > l2 ? " <- " : ""), (int)(l2e - l2), l2);
    }
    if (ss) JS_FreeCString(ctx, ss);
    if (what) JS_DiagFreeCString(ctx, what, owned);
    JS_FreeValue(ctx, stk);
}
/* Named residual: a thrown object is described by its kind, never its shape.
   Not covered: only `name`, `message` and `constructor` reach the description, so `{status,body}` and
   `{code,detail}` both read `Object` (or `[object Object]` with no prototype).
   Next diff: `JS_DiagCString` appends the own property keys — keys, never values, since describing a value is
   a coercion that runs page code; in the engine, so every C embedder shares one describer.
   Absence shows as an `enginePageErrors` row whose whole message is a kind (no colon, message or frames) at a
   count above one, naming no property. */

/* The (message, throw site) pair a thrown value keys on, derived once for the report, the retraction and the
   exploration mark so all three find the same row. */
static void page_error_key(JSContext *ctx, JSValueConst err, char *buf, size_t bufsz, char **at) {
    /* §8.1.4.6 "Runtime script errors"'s throw site, asked of its owner (core/events/report_exception.h)
       rather than re-parsed from the frames `result_error_text` appends: one parser of one backtrace. */
    uint32_t line = 0, col = 0;
    *at = report_exception_position(ctx, err, &line, &col);
    result_error_text(ctx, err, buf, bufsz);
}

void result_page_error_value(JSContext *ctx, JSValueConst err) {
    char buf[320];
    char *at;
    page_error_key(ctx, err, buf, sizeof buf, &at);
    result_page_error(buf, at);   /* an empty description is dropped by result_page_error's own first line */
    free(at);
}

void result_page_error_info(JSContext *ctx, JSValueConst error_info) {
    JSValue a[5];   /* message, filename, lineno, colno, error */
    const char *msg, *file;
    uint32_t line = 0, col = 0;
    char buf[320];
    int i;

    error_event_handler_arguments(ctx, error_info, a);
    if (!JS_IsNull(a[4])) {
        result_page_error_value(ctx, a[4]);
    } else {
        /* Engine-minted primitives: the message is a string the extraction wrote, the position two numbers. */
        DCHECK(JS_IsString(a[0]) && JS_IsString(a[1]) && JS_IsNumber(a[2]) && JS_IsNumber(a[3]),
               "§8.1.4.6's errorInfo reached the console with a message, filename or position that is not the "
               "primitive the extraction writes");
        msg = JS_ToCString(ctx, a[0]);
        file = JS_ToCString(ctx, a[1]);
        CHECK(msg && file, "result: OOM describing §8.1.4.6's errorInfo for the developer console");
        JS_ToUint32(ctx, &line, a[2]);
        JS_ToUint32(ctx, &col, a[3]);
        if (*file) snprintf(buf, sizeof buf, "%s  [at %s:%u:%u]", msg, file, line, col);
        else snprintf(buf, sizeof buf, "%s", msg);
        result_page_error(buf, file);
        JS_FreeCString(ctx, msg);
        JS_FreeCString(ctx, file);
    }
    for (i = 0; i < 5; i++) JS_FreeValue(ctx, a[i]);
}

/* Marks the pending exception as this engine's own exploration (see result.h). Runs at the raise and keys
   through `page_error_key` on the very value §8.1.4.6 will later be handed, whose backtrace is already
   captured, so the recorded pair is the pair its row will carry. Runs no page code. */
JSValue result_explored_throw(JSContext *ctx) {
    char buf[320];
    char *at;
    JSValue e;

    DCHECK(JS_HasException(ctx),
           "a site declared its throw to be this engine's own exploration with NO exception pending — the "
           "declaration is about the value the caller has just raised, so with nothing raised there is nothing "
           "to classify and the next page error to arrive would be the one this had marked as the engine's");
    e = JS_GetException(ctx);
    page_error_key(ctx, e, buf, sizeof buf, &at);
    explored_add(buf, at);
    free(at);
    /* Re-raised unchanged: JS_Throw takes this reference and returns JS_EXCEPTION, so the page sees the identical
       value and backtrace. */
    return JS_Throw(ctx, e);
}

/* §8.1.6.4 step 7.4's edge, keyed by the same derivation as the report — result.h states why a page that
   mutated the reason between the two events is a legitimate miss rather than something to assert on. */
void result_page_error_value_retract(JSContext *ctx, JSValueConst reason) {
    char buf[320];
    char *at;
    page_error_key(ctx, reason, buf, sizeof buf, &at);
    result_page_error_retract(buf, at);
    free(at);
}

/* Releases this component's eight slots; solver/engine.c's solver_agent_free calls it. A malloc'd row
 * appears in neither of JS_FreeRuntime's censuses, so nothing else would report a leak here.
 * `g_err_route_declared` is reset too: carried past its agent it would let the next host pass
 * `result_page_error`'s route DCHECK without ever declaring a route.
 * Not declared to core/agent_state.h: `platform_check_agent_state` requires a row of core/platform.c's list,
 * which this component has none of, and `agent_state_check_released` runs at the end of `platform_agent_free`,
 * before `solver_agent_free` releases these slots. This half's release column is `solver_agent_free`.
 * All eight or none: `errs_json_array` walks `g_errs[0 .. g_errs_n)` and dereferences both halves of every
 * row, so freeing the array but keeping the count is a use-after-free. Free, assert, then reset the handles. */
void result_free(void)
{
    /* Every host declares the route in its agent init, unconditionally, beside `platform_agent_init`. */
    DCHECK(g_err_route_declared,
           "the page-error console was released in an agent that never declared where an uncaught page error "
           "is READ. A host states that once, at its agent bring-up, so this is either a SECOND release of one "
           "agent's console — the first reset this latch, and the rows it would free are already given back — "
           "or a teardown reached without the bring-up that answers for this component at all");

    for (int i = 0; i < g_errs_n; i++) {
        DCHECK(g_errs[i].msg != NULL && g_errs[i].at != NULL,
               "a page-error row reached the release owning only half its key — `result_page_error` frees and "
               "ABANDONS a half-allocated pair rather than committing one, so a row visible here with a null "
               "half was committed by some other path, and it is the row the dedupe compares equal on "
               "whichever half did allocate");
        free(g_errs[i].msg);
        free(g_errs[i].at);
    }
    free(g_errs); g_errs = NULL; g_errs_n = g_errs_cap = 0;

    for (int i = 0; i < g_expl_n; i++) {
        DCHECK(g_expl[i].msg != NULL && g_expl[i].at != NULL,
               "an exploration declaration reached the release owning only half its key — `explored_add` frees "
               "and ABANDONS a half-allocated pair for the reason the row beside it does, so a null half here "
               "is a declaration filed under a key nobody made");
        free(g_expl[i].msg);
        free(g_expl[i].at);
    }
    free(g_expl); g_expl = NULL; g_expl_n = g_expl_cap = 0;

    /* The handles last. Resetting the latch makes a report after release loud: `result_page_error` would
       otherwise `realloc(NULL, …)` a console for an ended agent; instead its route DCHECK fires. */
    g_err_hook = NULL;
    g_err_route_declared = 0;
}

/* One entry per distinct message, the console shape readers expect (core/events/report_exception.c calls it
   a developer console). Rows are keyed per (message, throw site), so this is where the two shapes part: the
   per-script fact is carried by the stream (result.h).
   Three arrays, each per message across every row carrying it. `pageErrors`: some occurrence stands.
   `pageErrorsRetracted`: none stands and at least one was withdrawn because HTML §8.1.6.4 step 7.4 reported
   the rejection handled; disjoint from the first, since a message still standing somewhere did go wrong. A
   message in neither was never recorded. A retracted message is still a capability the page reached for, so
   the message is kept, not a count.
   `pageErrorsExplored` is orthogonal: messages this engine's exploration produced (a throw a raising site
   declared, or one whose every occurrence stood on a forced path), asked of `result_page_error_explored`.
   Evidence, still reported, but not a page error, so a consumer renders it apart. A declared pair with no row
   (an exploration throw the page caught) is in no array, since this walks what was reported. */
typedef enum {
    /* the page raised it and nothing took it back */
    ERRS_STANDING,
    /* named and then withdrawn, standing nowhere — disjoint from the above */
    ERRS_RETRACTED,
    /* whose throw it was — orthogonal to both, so a message may be in this and in one of them */
    ERRS_EXPLORED
} ErrsArray;

static int errs_json_array(JsonBuf *b, ErrsArray which) {
    int emitted = 0;
    json_buf_raw(b, "[");
    for (int i = 0; i < g_errs_n; i++) {
        int seen = 0, stands_somewhere = 0, retracted_somewhere = 0, owned_somewhere = 0;
        int want = 0;   /* the answer for a value outside ErrsArray — see the switch below */
        /* Per message, across every row carrying it: a message standing at one site is not retracted because
           another site withdrew it. */
        for (int j = 0; j < g_errs_n; j++) {
            if (strcmp(g_errs[j].msg, g_errs[i].msg)) continue;
            if (j < i) seen = 1;
            if (g_errs[j].standing) stands_somewhere = 1;
            if (g_errs[j].retracted) retracted_somewhere = 1;
            /* Asked with the row's own pair, since the classification is keyed per (message, throw site). A
               message is the engine's only when no site raising it is the page's: the same must-rest-on
               result_page_error_explored applies over occurrences, one level up. */
            if (!result_page_error_explored(g_errs[j].msg, g_errs[j].at)) owned_somewhere = 1;
        }
        if (seen) continue;
        /* Every row stands for at least one occurrence: minted at standing 1, and a retraction moves an occurrence
           between the counters, so their sum is invariant and the two arrays above stay a partition. */
        DCHECK(g_errs[i].standing || g_errs[i].retracted,
               "a page-error row stands for no occurrence at all — the row is minted at standing 1 and the "
               "retraction only MOVES an occurrence to the retracted counter, so a row at zero on both was "
               "created by a path that never reported anything, and the two arrays this file calls a partition "
               "would silently stop being one");
        /* No `default:` arm, so `-Wswitch` (in `-Wall`) names a missing arm when ErrsArray grows. `want = 0` above
           covers an out-of-range cast, unreachable here (the enum is static and callers pass literals), by
           emitting an empty array rather than every message. */
        switch (which) {
        case ERRS_STANDING:  want = stands_somewhere; break;
        case ERRS_RETRACTED: want = !stands_somewhere && retracted_somewhere; break;
        case ERRS_EXPLORED:  want = !owned_somewhere; break;
        }
        if (!want) continue;
        if (emitted++) json_buf_raw(b, ",");
        json_buf_str(b, g_errs[i].msg);   /* the page's own message text, so it can hold anything */
    }
    json_buf_raw(b, "]");
    return !b->lost;
}

void result_own_errors_json(JsonBuf *b)
{
    int n = 0;

    json_buf_raw(b, "[");
    for (int i = 0; i < g_errs_n; i++) {
        if (!g_errs[i].own || !g_errs[i].standing) continue;
        if (n++) json_buf_raw(b, ",");
        json_buf_str(b, g_errs[i].msg);
    }
    json_buf_raw(b, "]");
}

/* Every composer below is sized by what it writes: solver/compose.h's `composef` measures and allocates, so no
   call site here has a buffer or a byte count. A fit assert only fires on a document wide enough to reach the
   end of a buffer, so a hand count hides inside its own slack. */

/* The ordering, composed (see result.h). It decides nothing: it reads flow_wfq_census and renders it;
   solver/metrics/wfq.def and wfq_frontier.def declare its rows, their kinds and the readings that span rows.
   The job rows split the cold line's `jobs` total by what each job waits on — the host, the member finishing
   its own program (HTML §8.1.4.4 "Calling scripts" clean up after running script step 3), or rank — and only
   rank is the WFQ's to move, so a zero job count is charged to the ordering only through `jobsReady`. They
   count jobs and a fork byte-copies its parent's queue, so `(jobsReady + jobsFramed) / members` is the
   per-member depth; `_jobsQueued` on the work line counts queue operations.
   `jobs == jobsOwed + jobsFramed + jobsReady` is arithmetic within one sample, not asserted: cold_census sums
   `flow_job_pending` over `flow_at` (`g_flows[i]`) and flow_wfq_census partitions the same accessor over the
   same range, and result_json composes the two adjacently, so the assert could not fail — and a second
   census would raise `g_scan_runs[FLOW_SCAN_CENSUS]`. `framed == members - memUnframed` likewise. It becomes
   assertable when cold_census stops reaching its total that way. */
/* One end of a weight gap as its operands (solver/flow.h's FlowWeightOperands): doubles in %.17g, so a reader
   recomposes the weight to the bit. Freed by the caller. */
static char *weight_operands_json(const FlowWeightOperands *o) {
    return composef("{\"w\":%.17g,\"reward\":%.17g,\"coordNotch\":%lld,\"ownNotch\":%lld,\"siteServed\":%lld,"
                    "\"pullWork\":%lld,\"visits\":%lld,\"orphanSeen\":%lld,\"replay\":%.17g,"
                    "\"surv\":%.17g,\"rung\":%d,\"assumed\":%lld,\"againstEnv\":%lld,\"picks\":%lld,"
                    "\"hostOwed\":%d,\"running\":%d,"
                    "\"unit\":%d,\"nextArm\":%d,\"siteServedElsewhere\":%lld,\"siteKind\":%d}",
                    o->w, o->reward, (long long)o->coord_notch, (long long)o->own_notch, (long long)o->site_served,
                    (long long)o->pull_work, (long long)o->visits, (long long)o->orphan_seen, o->replay,
                    o->surv, o->rung, (long long)o->assumed, (long long)o->against_env,
                    (long long)o->picks, o->host_owed, o->running, (int)o->unit, o->next_arm,
                    (long long)o->site_served_elsewhere, o->site_kind);
}

int result_wfq_json(JsonBuf *b) {
    WfqCensus w;
    char *terms = NULL;
    char *never_terms = NULL;
    char *observed_terms = NULL, *observed_oldest = NULL, *cand_terms = NULL;
    char *assumed_terms = NULL;
    char *never_top = NULL;
    char *pick_fresh = NULL;
    NetReachCensus nr;
    /* A nested object the allocator refused: its row is stated absent so the family's decisions are whole, and
       the census composed over it is dropped. A set object row's text is borrowed until the rows are rendered. */
    int lost = 0;

    flow_wfq_census(&w);
    /* The four arming buckets in one read, since they are a partition (solver/flow.h). After the census,
       because flow_wfq_census calls flow_best — flow_pick_walk, which classifies every member it weighs — so an
       earlier read would be one walk older than the scan rows containing it. Nothing below steps anything. */
    FlowKeyChecks kc = flow_key_checks();
    /* …and the partition of the preempt hook's cache misses, in one read (solver/engine.h). */
    EngineRivalMiss rm = engine_rival_miss();
    /* …and which arm of flow_step took the step of a member holding a runnable task, in one read
       (solver/engine.h states the four rows and their identity with `run-a-task`); `readyPicksLifetime` says
       the dispatch reaches a job holder, these what the ladder did there. */
    EngineLadderTaskCensus lt;

    engine_ladder_task_census(&lt);
    /* The containment that holds in both builds: every bucket is raised on the statement after a scan's own
       `g_scan_weights[why]++`, so the four never sum above the weighings. Equality is not asserted here — the
       scan totals also carry the order index's weighings and the census walk — but inside flow_pick_walk, over
       one loop.
       In release all four are zero and this passes vacuously. Both sides are 64-bit (solver/flow.h's
       FlowKeyChecks static assertion): a `long` wraps past 2^31 on wasm32. If it fires, read the magnitudes
       first; near 2^31 with a negative right-hand side is a width, not the identity. */
    DCHECK(kc.armed + kc.stale_gen + kc.first_seen + kc.running
               <= flow_scan_weights(FLOW_SCAN_NEXT) + flow_scan_weights(FLOW_SCAN_RIVAL)
                + flow_scan_weights(FLOW_SCAN_OTHER) + flow_scan_weights(FLOW_SCAN_CENSUS),
           "the member-key check classified more members than this instance's scans ever weighed — every "
           "bucket is raised on the statement after the scan's own weight counter, so the four are a SUBSET "
           "of those weighings by construction. A count above them is a classification reached without a "
           "weighing, which means the block has been moved off the line it is about and `keyArmedLifetime` is "
           "no longer a count of comparisons this order made");
    /* `picksLifetime == _switches` (solver/flow.h), checked within one composition: `g_picks_total` and
       `g_switches` are raised in engine_sched_step's one `best != cur` block (flow_credit_pick's only caller),
       neither is reset with an agent, and composition steps nothing. Across two documents they may differ. A
       break is a second writer of one of them. */
    DCHECK(w.picks_lifetime == (int64_t)engine_switch_count(),
           "the scheduler's lifetime dispatch count and its context-switch count disagree WITHIN ONE "
           "COMPOSITION — flow_credit_pick has exactly one caller and engine_sched_step raises `g_switches` in "
           "the same straight-line block, so these are one event counted twice and nothing between the two "
           "reads can step the engine. One of them has acquired a writer that is not that block, and `_wfq`'s "
           "`picksLifetime` is about to be published beside a `_switches` it is defined to equal");
    /* `starvedPicksIdle` is a subset of `starvedPicks`: flow_pick raises both under one condition at one line,
       the subset behind a further predicate. Asserted because `starvedPicks - starvedPicksIdle` is published as
       a population; a break is a second writer. */
    DCHECK(flow_starved_picks_idle() <= flow_starved_picks(),
           "the scheduler reports MORE starved dispatches in which the re-dispatched member had nothing to "
           "continue than starved dispatches altogether — these are raised under one condition at one line in "
           "flow_pick, the second behind a further predicate, so the subset has acquired a writer that is not "
           "that line and `starvedPicks - starvedPicksIdle` is about to be published as a negative population");
    /* `starvedPicks / picksLifetime` is a share of dispatches: flow_pick raises it only where `best != seed`,
       the displacement engine.c credits flow_credit_pick for, so the containment holds by construction. A
       per-scan raise would count the value yield retaining an incumbent as starvation. */
    DCHECK(flow_starved_picks() <= w.picks_lifetime,
           "the scheduler reports MORE dispatches that passed over a never-run member than dispatches — "
           "flow_pick raises the starved count only where the pick DISPLACES the incumbent, which is exactly "
           "the branch engine.c credits flow_credit_pick in, so this cannot exceed unless one of the two has "
           "acquired a second writer; `starvedPicks / picksLifetime` is about to be published as a share "
           "above 1, which is the reading that says the two rows are counting different events again");
    /* The plateau identities: flow_pick raises the four in one evaluation, each subset inside its population's
       own `if`. Asserted because every reading of these rows is a quotient (`plateauHeld / plateauRuns` is a
       depth that cannot be below one); a break is a second writer. */
    DCHECK(flow_plateau_held() <= flow_plateau_asked(),
           "the scheduler reports MORE dispatch scans on which the incumbent kept the thread over a level "
           "never-run member than scans on which that comparison was makeable at all — the two are raised in "
           "one evaluation in flow_pick, the second inside the first's own condition, so the population has "
           "acquired a writer that is not that line and `plateauHeld / plateauAsked` is about to be published "
           "as a share above 1");
    DCHECK(flow_plateau_runs() <= flow_plateau_held(),
           "the scheduler reports MORE maximal plateau stretches than the retentions they are made of — a run "
           "is counted only on a scan that also raised a retention, so this is a second writer of one of them, "
           "and `plateauHeld / plateauRuns` is about to be published as a mean DEPTH below one, which would "
           "read as a queue rotating faster than it holds");
    DCHECK(flow_plateau_held_idle() <= flow_plateau_held(),
           "the scheduler reports MORE retentions in which the incumbent had nothing to continue than "
           "retentions altogether — the subset is raised behind a further predicate inside the superset's own "
           "`if`, so this is a second writer, and the remainder `plateauHeld - plateauHeldIdle` is about to be "
           "published as a negative population of incumbents that were finishing work");
    /* `scanRivalRuns` has a denominator: engine.c raises `preemptAsksLifetime` at the top of its preempt policy
       and calls flow_rival_of (its only caller) from the rescan branch below, so rescans are a subset of
       consultations. This spans two files, so it is the one check here that sees a writer on the other side of
       a header. */
    DCHECK((long long)flow_scan_runs(FLOW_SCAN_RIVAL) <= (long long)engine_preempt_asks(),
           "the scheduler reports MORE preempt-hook rescans than consultations of the preempt policy — the "
           "rescan branch is inside that policy and runs after it raises its own count, and flow_rival_of has "
           "no other caller, so one of the two has acquired a writer that is not that hook; "
           "`scanRivalRuns / preemptAsksLifetime` is about to be published as a cache miss rate above 1");
    /* …and the three miss arms partition those rescans: each is raised inside the rescan branch under the same
       `cur` test that decides whether flow_rival_of runs, so the sum is the walk counted twice. Asserted here,
       where the partition (engine.c) and the total (flow.c) are in one hand. All four counters are raised in
       every build, so this holds in release too. */
    DCHECK(rm.gen + rm.cur + rm.both == (uint64_t)flow_scan_runs(FLOW_SCAN_RIVAL),
           "the preempt hook's cache-miss partition does not sum to the rescans those misses bought — the "
           "three arms are raised inside the rescan branch under the same `cur` test that decides whether "
           "flow_rival_of is called, so they are that walk counted a second time. A sum BELOW the total is an "
           "arm that has been moved off the line that walks, or a second caller of flow_rival_of; a sum ABOVE "
           "it is a miss counted where no walk followed. Either way `rivalMissGen`, `rivalMissCur` and "
           "`rivalMissBoth` are about to be published as a partition of a number they are not a partition of, "
           "and the reading they exist for — which invalidator a rescan would have to lose to not happen — "
           "is no longer a question these rows can answer");
    /* An empty frontier says so and nothing else (result.h states why the term rows are absent rather than
       zero). `qjs_result` composes this shape, since a session that drains or parks leaves no members. */
    METRIC_SET(members, w.members);
    if (w.members == 0) {
        json_buf_raw(b, "{");
        metrics_family_members_json(METRIC_FAMILY_WFQ, b);
        json_buf_raw(b, "}");
        return !b->lost;
    }
    /* A member exists, so flow_new named the register's context, whose runtime holds every member's bodies. */
    net_reach_census(pending_ctx(), &nr);
    DCHECKF(nr.members == w.members, "the reach census walked %ld members and the WFQ census %ld, in one "
            "composition that steps nothing", nr.members, w.members);
    DCHECKF(nr.framed <= (long)(w.members - w.mem_unframed), "the reach census read a body frame in %ld "
            "members and the WFQ census found a frame in only %ld", nr.framed, (long)(w.members - w.mem_unframed));
    METRIC_SET_REAL(val_min, w.val_min);
    METRIC_SET_REAL(val_max, w.val_max);
    METRIC_SET_REAL(val_top, w.val_top);
    METRIC_SET_REAL(vt, w.vt);
    METRIC_SET(val_zero, w.val_zero);
    METRIC_SET(val_arrived, w.val_arrived);
    METRIC_SET(val_unplaced, w.val_unplaced);
    METRIC_SET(self_emit, w.self_emit);
    METRIC_SET(unrun, w.unrun);
    METRIC_SET(held_members, w.held_members);
    METRIC_SET(never_picked, w.never_picked);
    METRIC_SET_REAL(never_picked_gap, w.never_picked_gap);
    METRIC_SET(never_picked_at_top, w.never_picked_at_top);
    METRIC_SET(assumed_members, w.assumed_members);
    METRIC_SET(assumed_sum, w.assumed_sum);
    METRIC_SET(assumed_max, w.assumed_max);
    METRIC_SET(picks_live, w.picks_live);
    METRIC_SET(picks_max, w.picks_max);
    METRIC_SET(picks_lifetime, w.picks_lifetime);
    METRIC_SET(picks_departed, w.picks_departed);
    METRIC_SET(svc_max, w.svc_max);
    METRIC_SET(svc_min, w.svc_min);
    METRIC_SET(svc_fam_max, w.svc_fam_max);
    METRIC_SET(svc_fam_min, w.svc_fam_min);
    METRIC_SET(families, w.families);
    METRIC_SET(branches, w.branches);
    METRIC_SET(br_live_max, w.br_live_max);
    METRIC_SET(br_live_min, w.br_live_min);
    METRIC_SET(br_live_sum, w.br_live_sum);
    METRIC_SET(br_born_life_max, w.br_born_max);
    METRIC_SET(br_born_life_min, w.br_born_min);
    METRIC_SET(br_crowd_live, w.br_crowd_live);
    METRIC_SET(br_crowd_born_life, w.br_crowd_born);
    METRIC_SET(br_crowd_work_life, w.br_crowd_work);
    METRIC_SET(br_minter_live, w.br_minter_live);
    METRIC_SET(br_minter_gone_life, w.br_minter_gone);
    METRIC_SET(br_minter_work_life, w.br_minter_work);
    METRIC_SET(br_work_life_max, w.br_work_max);
    METRIC_SET(br_work_life_min, w.br_work_min);
    METRIC_SET(br_work_life_sum, w.br_work_sum);
    METRIC_SET(br_held_work_life, w.br_held_work);
    METRIC_SET(br_empty_work_life, w.br_empty_work);
    METRIC_SET(br_retired_work_life, w.br_retired_work);
    METRIC_SET(charged_work_life, w.charged_work);
    METRIC_SET(compile_work_life, w.compile_work);
    METRIC_SET(frameless_work_life, w.frameless_work);
    METRIC_SET(site_work_life, w.site_work);
    METRIC_SET(prefix_work_life, flow_prefix_work_lifetime());
    METRIC_SET(prefix_compile_site_work_life, flow_prefix_compile_site_work_lifetime());
    METRIC_SET(br_depth_max, w.br_depth_max);
    METRIC_SET(br_fan_max, w.br_fan_max);
    METRIC_SET(br_fan_sum, w.br_fan_sum);
    METRIC_SET(br_fan_depth, w.br_fan_depth);
    METRIC_SET(vis_min, w.vis_min);
    METRIC_SET(vis_max, w.vis_max);
    METRIC_SET(vis_zero, w.vis_zero);
    METRIC_SET(opt_den_min, w.opt_den_min);
    METRIC_SET(opt_den_max, w.opt_den_max);
    METRIC_SET(cands, w.cand_members);
    METRIC_SET(cand_unrun, w.cand_unrun);
    METRIC_SET(cand_svc_max, w.cand_svc_max);
    METRIC_SET(cand_dec_max, w.cand_dec_max);
    METRIC_SET(dec_max, w.dec_max);
    METRIC_SET_REAL(dist_max, w.dist_max);
    METRIC_SET_REAL(w_top, w.w_top);
    METRIC_SET_REAL(w_min, w.w_min);
    METRIC_SET_REAL(cand_wmax, w.cand_w_max);
    if (w.cand_top_ops.present) {
        char *top = weight_operands_json(&w.cand_top_ops), *cand = weight_operands_json(&w.cand_ops);
        cand_terms = composef("{\"ageQuantum\":%.17g,\"pricedWork\":%lld,\"rungs\":%d,\"gap\":%.17g,"
                              "\"top\":%s,\"cand\":%s}",
                              w.cand_top_ops.age_quantum, (long long)w.cand_top_ops.priced_work, FLOW_RUNGS_N,
                              w.w_top - w.cand_w_max, top, cand);
        if (top && cand && cand_terms) METRIC_SET_OBJECT(cand_terms, cand_terms);
        else { lost = 1; METRIC_ABSENT(cand_terms); }
        free(top); free(cand);
    } else {
        METRIC_ABSENT(cand_terms);
    }
    METRIC_SET(top_svc, w.top_svc);
    METRIC_SET(top_svc_fam, w.top_svc_fam);
    METRIC_SET(top_forgiven, w.top_forgiven);
    METRIC_SET_REAL(nonreward_max, w.nonreward_max);
    METRIC_SET(jobs_ready, w.jobs_ready);
    METRIC_SET(jobs_framed, w.jobs_framed);
    METRIC_SET(jobs_owed, w.jobs_owed);
    METRIC_SET_REAL(job_wgap, w.job_w_gap);
    METRIC_SET(jobs_ready_task, w.jobs_ready_task);
    METRIC_SET(jobs_ready_micro, w.jobs_ready_micro);
    METRIC_SET(mem_unframed, w.mem_unframed);
    METRIC_SET(unframed_picks_lifetime, w.unframed_picks_lifetime);
    METRIC_SET(ready_picks_lifetime, w.ready_picks_lifetime);
    METRIC_SET(task_held_deliv_lifetime, lt.task_held_deliv);
    METRIC_SET(task_held_seq_lifetime, lt.task_held_seq);
    METRIC_SET(task_arm_older_lifetime, lt.task_arm_older);
    METRIC_SET(task_arm_row_wait_lifetime, lt.task_arm_row_wait);
    METRIC_SET(task_arm_no_row_lifetime, lt.task_arm_no_row);
    METRIC_SET(deliv_ready, w.deliv_ready);
    METRIC_SET(deliv_framed, w.deliv_framed);
    METRIC_SET(deliv_owed, w.deliv_owed);
    METRIC_SET_REAL(deliv_wgap, w.deliv_w_gap);
    METRIC_SET(deliv_wgap_vis, w.deliv_w_gap_vis);
    METRIC_SET(w_top_vis, w.w_top_vis);
    METRIC_SET(cur_deep, w.cur_deep);
    METRIC_SET(cur_deep_live, w.cur_deep_live);
    METRIC_SET_REAL(cur_deep_wgap, w.cur_deep_w_gap);
    if (w.cur_deep_top_ops.present) {
        char *top = weight_operands_json(&w.cur_deep_top_ops), *deep = weight_operands_json(&w.cur_deep_ops);
        terms = composef("{\"ageQuantum\":%.17g,\"pricedWork\":%lld,\"rungs\":%d,\"gap\":%.17g,"
                         "\"top\":%s,\"deep\":%s}",
                         w.cur_deep_top_ops.age_quantum, (long long)w.cur_deep_top_ops.priced_work, FLOW_RUNGS_N,
                         w.cur_deep_w_gap, top, deep);
        if (top && deep && terms) METRIC_SET_OBJECT(cur_deep_terms, terms);
        else { lost = 1; METRIC_ABSENT(cur_deep_terms); }
        free(top); free(deep);
    } else {
        METRIC_ABSENT(cur_deep_terms);
    }
    if (w.never_picked_top_ops.present) {
        char *top = weight_operands_json(&w.never_picked_top_ops), *never = weight_operands_json(&w.never_picked_ops);
        never_terms = composef("{\"ageQuantum\":%.17g,\"pricedWork\":%lld,\"rungs\":%d,\"gap\":%.17g,"
                               "\"top\":%s,\"never\":%s}",
                               w.never_picked_top_ops.age_quantum, (long long)w.never_picked_top_ops.priced_work,
                               FLOW_RUNGS_N, w.never_picked_gap, top, never);
        if (top && never && never_terms) METRIC_SET_OBJECT(never_picked_terms, never_terms);
        else { lost = 1; METRIC_ABSENT(never_picked_terms); }
        free(top); free(never);
    } else {
        METRIC_ABSENT(never_picked_terms);
    }
    METRIC_SET(observed_members, w.observed_members);
    METRIC_SET_REAL(observed_wgap, w.observed_w_gap);
    if (w.observed_top_ops.present) {
        char *top = weight_operands_json(&w.observed_top_ops), *obs = weight_operands_json(&w.observed_ops);
        observed_terms = composef("{\"ageQuantum\":%.17g,\"pricedWork\":%lld,\"rungs\":%d,\"gap\":%.17g,"
                                  "\"top\":%s,\"observed\":%s}",
                                  w.observed_top_ops.age_quantum, (long long)w.observed_top_ops.priced_work,
                                  FLOW_RUNGS_N, w.observed_w_gap, top, obs);
        if (top && obs && observed_terms) METRIC_SET_OBJECT(observed_terms, observed_terms);
        else { lost = 1; METRIC_ABSENT(observed_terms); }
        free(top); free(obs);
    } else {
        METRIC_ABSENT(observed_terms);
    }
    METRIC_SET(observed_env_members, w.observed_env_members);
    METRIC_SET(observed_picks, w.observed_picks);
    METRIC_SET(share_observed_work, w.share_work[FLOW_SHARE_OBSERVED]);
    METRIC_SET(share_proof_work, w.share_work[FLOW_SHARE_PROOF]);
    METRIC_SET(share_explored_work, w.share_work[FLOW_SHARE_EXPLORED]);
    METRIC_SET(share_observed_contended_work, w.share_contended_work[FLOW_SHARE_OBSERVED]);
    METRIC_SET(share_proof_contended_work, w.share_contended_work[FLOW_SHARE_PROOF]);
    METRIC_SET(share_explored_contended_work, w.share_contended_work[FLOW_SHARE_EXPLORED]);
    METRIC_SET(priced_first_picks, w.priced_first_picks);
    METRIC_SET(assumed_first_picks, w.assumed_first_picks);
    if (w.observed_oldest.present) {
        char *ops = w.observed_oldest.ops.present ? weight_operands_json(&w.observed_oldest.ops) : NULL;

        /* The operands are absent, not null, for a held or cold member: a census object carries numbers only. */
        observed_oldest = w.observed_oldest.ops.present && !ops ? NULL : composef("{\"seq\":%llu,\"cursor\":%d,\"ownWork\":%lld,\"picks\":%lld,"
                                   "\"stepUnit\":%d,\"unit\":%d,\"hostOwed\":%d,\"indexed\":%d,\"cold\":%d,"
                                   "\"written\":%d%s%s}",
                                   (unsigned long long)w.observed_oldest.seq, w.observed_oldest.cursor,
                                   (long long)w.observed_oldest.own_work, (long long)w.observed_oldest.picks,
                                   (int)w.observed_oldest.step_unit, w.observed_oldest.unit,
                                   w.observed_oldest.host_owed, w.observed_oldest.indexed, w.observed_oldest.cold,
                                   w.observed_oldest.written,
                                   ops ? ",\"terms\":" : "", ops ? ops : "");
        free(ops);
        if (observed_oldest) METRIC_SET_OBJECT(observed_oldest, observed_oldest);
        else { lost = 1; METRIC_ABSENT(observed_oldest); }
    } else {
        METRIC_ABSENT(observed_oldest);
    }
    METRIC_SET_REAL(assumed_wgap, w.assumed_w_gap);
    {
        long pf[5][2];
        char *row;

        engine_pick_fresh(pf);
        row = composef("{\"start\":[%ld,%ld],\"between\":[%ld,%ld],\"program\":[%ld,%ld],\"parked\":[%ld,%ld],"
                       "\"checkpoint\":[%ld,%ld]}", pf[0][0], pf[0][1], pf[1][0], pf[1][1], pf[2][0], pf[2][1],
                       pf[3][0], pf[3][1], pf[4][0], pf[4][1]);
        pick_fresh = row;
        if (pick_fresh) METRIC_SET_OBJECT(picks_fresh_life, pick_fresh);
        else { lost = 1; METRIC_ABSENT(picks_fresh_life); }
    }
    METRIC_SET(never_sites, w.never_sites);
    METRIC_SET(never_codes, w.never_codes);
    METRIC_SET(never_sites_unserved, w.never_sites_unserved);
    METRIC_SET(all_sites, w.all_sites);
    METRIC_SET(all_codes, w.all_codes);
    {
        char *rows = strdup("{");
        /* A census row carries numbers only, so a site is the tuple
           [kind, key's high 32 bits, key's low 32 bits, seen, served, members], keyed by its rank "0".."4". */
        for (int k = 0; k < w.never_top_n && rows; k++) {
            char *next = composef("%s%s\"%d\":[%d,%llu,%llu,%lld,%lld,%ld]", rows, k ? "," : "", k,
                                  w.never_top[k].kind,
                                  (unsigned long long)(w.never_top[k].key >> 32),
                                  (unsigned long long)(w.never_top[k].key & 0xffffffffu),
                                  (long long)w.never_top[k].seen, (long long)w.never_top[k].served,
                                  w.never_top[k].members);
            free(rows);
            rows = next;
        }
        never_top = rows ? composef("%s}", rows) : NULL;
        free(rows);
        if (never_top) METRIC_SET_OBJECT(never_top_sites, never_top);
        else { lost = 1; METRIC_ABSENT(never_top_sites); }
    }
    if (w.assumed_top_ops.present) {
        char *top = weight_operands_json(&w.assumed_top_ops), *as = weight_operands_json(&w.assumed_ops);
        assumed_terms = composef("{\"ageQuantum\":%.17g,\"pricedWork\":%lld,\"rungs\":%d,\"gap\":%.17g,"
                                 "\"top\":%s,\"assumed\":%s}",
                                 w.assumed_top_ops.age_quantum, (long long)w.assumed_top_ops.priced_work,
                                 FLOW_RUNGS_N, w.assumed_w_gap, top, as);
        if (top && as && assumed_terms) METRIC_SET_OBJECT(assumed_terms, assumed_terms);
        else { lost = 1; METRIC_ABSENT(assumed_terms); }
        free(top); free(as);
    } else {
        METRIC_ABSENT(assumed_terms);
    }
    METRIC_SET(scan_next_runs, flow_scan_runs(FLOW_SCAN_NEXT));
    METRIC_SET(scan_next_weights, flow_scan_weights(FLOW_SCAN_NEXT));
    METRIC_SET(seed_visits, solve_seed_visits());
    METRIC_SET(seed_ready, solve_seed_ready());
    METRIC_SET(scan_rival_runs, flow_scan_runs(FLOW_SCAN_RIVAL));
    METRIC_SET(scan_rival_weights, flow_scan_weights(FLOW_SCAN_RIVAL));
    METRIC_SET(scan_other_runs, flow_scan_runs(FLOW_SCAN_OTHER));
    METRIC_SET(scan_other_weights, flow_scan_weights(FLOW_SCAN_OTHER));
    METRIC_SET(scan_census_runs, flow_scan_runs(FLOW_SCAN_CENSUS));
    METRIC_SET(scan_census_weights, flow_scan_weights(FLOW_SCAN_CENSUS));
    METRIC_SET(scan_index_entries, flow_ix_entries());
    METRIC_SET(scan_index_asks, flow_ix_asks());
    METRIC_SET(pick_oracle_asks, flow_pick_oracle_asks());
    METRIC_SET(pick_oracle_stubs_max, flow_pick_oracle_stubs_max());
    METRIC_SET(pick_oracle_ix_digest, flow_pick_oracle_digest(0));
    METRIC_SET(pick_oracle_walk_digest, flow_pick_oracle_digest(1));
    METRIC_SET(preempt_asks_lifetime, engine_preempt_asks());
    METRIC_SET(rival_miss_gen, rm.gen);
    METRIC_SET(rival_miss_cur, rm.cur);
    METRIC_SET(rival_miss_both, rm.both);
    METRIC_SET(key_armed_lifetime, kc.armed);
    METRIC_SET(key_stale_gen_lifetime, kc.stale_gen);
    METRIC_SET(key_first_seen_lifetime, kc.first_seen);
    METRIC_SET(key_running_lifetime, kc.running);
    METRIC_SET(epoch_away_live, w.epoch_away_live);
    METRIC_SET(epoch_away_walk, w.epoch_away_walk);
    METRIC_SET(epoch_rebuild_lifetime, flow_epoch_rebuild());
    METRIC_SET(epoch_resets_lifetime, flow_epoch_resets());
    METRIC_SET(starved_picks, flow_starved_picks());
    METRIC_SET(starved_picks_idle, flow_starved_picks_idle());
    METRIC_SET(plateau_asked, flow_plateau_asked());
    METRIC_SET(plateau_held, flow_plateau_held());
    METRIC_SET(plateau_runs, flow_plateau_runs());
    METRIC_SET(plateau_held_idle, flow_plateau_held_idle());
    METRIC_SET(arrivals, w.arrivals);
    METRIC_SET(departures, w.departures);
    METRIC_SET(credits_offered_lifetime, w.credit_calls);
    METRIC_SET(credits_paid_lifetime, w.credit_paid);
    METRIC_SET(credits_dropped_lifetime, w.credit_dropped);
    METRIC_SET_REAL(credits_paid_value_lifetime, flow_credit_paid_value());
    METRIC_SET_REAL(novelty_landed_lifetime, novelty_landed_value());
    METRIC_SET(sched_events, engine_sched_events());
    METRIC_SET(rank_changes, flow_rank_changes());
    METRIC_SET(reach_bodies, nr.sites.bodies);
    METRIC_SET(reach_bodies_ran, nr.sites.bodies_ran);
    METRIC_SET(reach_sites, nr.sites.sites);
    METRIC_SET(reach_sites_hit, nr.sites.hit);
    METRIC_SET(reach_sites_skipped, nr.sites.skipped);
    METRIC_SET(reach_sites_unrun, nr.sites.unrun);
    METRIC_SET(reach_sites_compiled_lifetime, nr.sites.compiled);
    METRIC_SET(reach_sites_hit_lifetime, nr.sites.hit_ever);
    METRIC_SET(reach_framed, nr.framed);
    METRIC_SET(reach_ahead_top, nr.ahead_top);
    METRIC_SET(reach_ahead_stack, nr.ahead_stack);
    METRIC_SET(reach_ahead_top_min, nr.top_min);
    METRIC_SET(reach_ahead_top_max, nr.top_max);
    METRIC_SET(reach_ahead_top_sum, nr.top_sum);
    json_buf_raw(b, "{");
    metrics_family_members_json(METRIC_FAMILY_WFQ, b);
    json_buf_raw(b, ",");
    metrics_family_members_json(METRIC_FAMILY_WFQ_FRONTIER, b);
    json_buf_raw(b, "}");
    free(terms);
    free(never_terms);
    free(observed_terms);
    free(observed_oldest);
    free(cand_terms);
    free(assumed_terms);
    free(never_top);
    free(pick_fresh);
    if (lost) {
        json_buf_lose(b);
        return 0;
    }
    return !b->lost;
}

/* One row composer for the two state-kind histograms, which differ only in the side of the pair counted.
   It holds no list of its own: the bound is cow_state_kind_count() and the names cow_state_kind_name(), both
   expansions of solver/cow.h's COW_STATE_KINDS, so a capture unit added there renders with no edit here. A
   selector rather than an array, so a kind's index means something in one place only. `what` names the
   histogram in the width assert. Asserts no sum: the pair's identity is per kind (`made <= asks`), asserted
   in cow.c. */
static void cow_state_hist_json(char *buf, size_t cap, int want_made, const char *what) {
    int hi = 0, k, n = cow_state_kind_count();

    DCHECK(buf != NULL, "a COW state-kind histogram was composed into nothing");
    buf[hi++] = '{';
    for (k = 0; k < n; k++) {
        long asks = 0, made = 0;
        int w;
        cow_state_kind_stats(k, &asks, &made);
        w = snprintf(buf + hi, cap - (size_t)hi, "%s\"%s\":%ld",
                     k ? "," : "", cow_state_kind_name(k), want_made ? made : asks);
        DCHECKF(w > 0 && (size_t)w < cap - (size_t)hi,
                "the `%s` COW state-kind histogram did not fit the width its own list derives — "
                "COW_STATE_KINDS_JSON_MAX is computed from solver/cow.h's names, so a row that does not fit "
                "means a count wider than a `long`'s 20 digits or a name that reached this buffer from "
                "somewhere else", what);
        hi += w;
    }
    buf[hi++] = '}';
    buf[hi] = 0;
}

/* Which component asked: the per-site split of the `hostRec` row of `cowStateAsks`, a population only a run
   can know, so it is composed on the heap and sized from its own rows (key plus 36: quotes, colon, comma, an
   `int` line and a `long`'s widest twenty). The keys are `__FILE__` at call sites in this repository, made
   repo-relative by the build's `-ffile-prefix-map`, so they are not escaped; the DCHECK states that. A site
   never reached is absent, not 0 — an ask count makes no claim about reachability — and `{}` is the positive
   statement that no component record was reached. NULL on allocation failure, which result_swap_json passes
   on as an absent census (solver/compose.h). */
static char *cow_site_hist_json(void) {
    const CowHostRecSite *head = cow_host_rec_sites(), *s;
    size_t n = 3;            /* "{}" and the NUL */
    size_t len = 0;
    char *out;

    for (s = head; s; s = s->next) n += strlen(s->file) + 36;
    out = json_buf_block(n);
    if (!out) return NULL;
    out[len++] = '{';
    for (s = head; s; s = s->next) {
        int w;
        DCHECKF(strcspn(s->file, "\"\\") == strlen(s->file),
                "a component-record capture site is named by a source path carrying a quote or a backslash — "
                "`%s` at line %d. These keys are written with no escaping pass because they are this "
                "repository's own paths and not a page's bytes; one that needs escaping does not make a wrong "
                "row, it makes a census that will not parse and a page that reports nothing at all",
                s->file, s->line);
        if (len > 1) out[len++] = ',';
        w = snprintf(out + len, n - len, "\"%s:%d\":%ld", s->file, s->line, s->asks);
        DCHECKF(w > 0 && (size_t)w < n - len,
                "the per-site component-record census overran the size counted from its own rows at %s:%d — "
                "the count above walks the same list this loop walks, so a row that does not fit is a key "
                "that grew between the two passes or a count wider than the twenty digits priced for it",
                s->file, s->line);
        len += (size_t)w;
    }
    out[len++] = '}';
    out[len] = 0;
    DCHECK(len < n, "the per-site component-record census overran its buffer at the closing brace — a "
                    "truncation here does not lose a row, it loses the brace, so the document that embeds it "
                    "will not parse and every finding for this page is discarded");
    return out;
}

/* The slots captured on objects whose class composes [[GetOwnProperty]], by class name (cow.h's census): which
   of those classes a flow wrote while shared, the population whose baseline JS_GetOwnSlotDesc reads past the
   hook. `{}` is no such capture. Class names are this engine's identifiers, unescaped, as the DCHECK states.
   NULL on allocation failure. */
static char *cow_composing_json(void) {
    uint32_t rows = cow_composing_capture_rows(), i;
    size_t n = 3, len = 0;
    char *out;
    long c;

    for (i = 0; i < rows; i++) {
        const char *name = cow_composing_capture_row(i, &c);
        if (name) n += strlen(name) + 26;
    }
    out = json_buf_block(n);
    if (!out) return NULL;
    out[len++] = '{';
    for (i = 0; i < rows; i++) {
        const char *name = cow_composing_capture_row(i, &c);
        int w;

        if (!name) continue;
        DCHECKF(strcspn(name, "\"\\") == strlen(name), "a composing class is named `%s`, carrying a quote", name);
        if (len > 1) out[len++] = ',';
        w = snprintf(out + len, n - len, "\"%s\":%ld", name, c);
        DCHECKF(w > 0 && (size_t)w < n - len, "the composing-class census overran its counted size at `%s`", name);
        len += (size_t)w;
    }
    out[len++] = '}';
    out[len] = 0;
    return out;
}

/* What a context switch costs and what the two chains still hold, rendered from cow.c's and dom_cow.c's own
   stats (see result.h); it decides nothing. Rows are grouped below at their format lines.
   `installs`/`entries`/`worst`/`mean` are the cost of a switch: lifetime counts `installs` and `entries`
   (cow.c's `g_swap_count`/`g_swap_entries`), `worst` a high-water mark, and `mean` the division
   `entries / installs`, which is not a count and sums with nothing. `entries >= worst` whenever
   `installs > 0`. Sized by composef (solver/compose.h). */
int result_swap_json(JsonBuf *b) {
    long sc = 0, st = 0, sm = 0, hs = 0, he = 0, ds = 0, de = 0;
    long gc = 0, gm = 0, ac = 0, am = 0, agc = 0, agm = 0;
    long dw = 0, dsi = 0, du = 0, dn = 0;
    long df = 0, dr = 0, dss = 0;
    long roa = 0, rog = 0, ros = 0, rod = 0;
    long ka[DOM_COW_KEYED_CLASSES], ko[DOM_COW_KEYED_CLASSES], kh[DOM_COW_KEYED_CLASSES], kp[DOM_COW_KEYED_CLASSES];
    const CowSwapSample ss = cow_swap_sample();
    const FlowTieSample ts = flow_tie_sample();
    const EngineSwitchCensus sw = engine_switch_census();
    RenderingCensus rc;
    char asks[COW_STATE_KINDS_JSON_MAX], made[COW_STATE_KINDS_JSON_MAX];
    char *sites, *composing;

    cow_swap_stats(&sc, &st, &sm);
    cow_coro_swap_stats(&gc, &gm, &ac, &am, &agc, &agm);
    cow_chain_stats(&hs, &he);
    dom_cow_chain_stats(&ds, &de);
    dom_cow_site_stats(&dw, &dsi, &du, &dn);
    dom_cow_site_set_stats(&df, &dr, &dss);
    dom_cow_keyed_stats(ka, ko, kh, kp);
    dom_cow_rendering_stats(&roa, &rog, &ros, &rod);
    rendering_census(&rc);
    cow_state_hist_json(asks, sizeof asks, 0, "cowStateAsks");
    cow_state_hist_json(made, sizeof made, 1, "cowStateMade");
    sites = cow_site_hist_json();
    if (!sites) { json_buf_lose(b); return 0; }   /* this census is absent: the allocator refused a row */
    composing = cow_composing_json();
    if (!composing) { free(sites); json_buf_lose(b); return 0; }
    json_buf_printf(b,
                 "{\"installs\":%ld,\"entries\":%ld,\"worst\":%ld,\"mean\":%.1f,"
                 /* One install in 64 (cow.h's CowSwapSample), one dispatch in 1024 (flow.h's FlowTieSample), and what
                    became of the member each switch left (engine.h's EngineSwitchCensus). */
                 "\"sampledInstalls\":%ld,\"sampledEntries\":%ld,\"sampledSlots\":%ld,"
                 "\"tiePicks\":%ld,\"tieLevel\":%ld,\"tieCost\":%ld,\"tieLeast\":%ld,"
                 "\"leftEnded\":%ld,\"leftWaiting\":%ld,\"leftUnseated\":%ld,\"leftUnseatedForked\":%ld,\"turnsRepeated\":%ld,"
                 /* Retention, which the cost rows are blind to: gauges of the live frozen chains
                    (`g_seg_live`/`g_seg_entries_live`), falling whenever a segment is released — a few flows
                    holding tens of thousands of segments is a lifetime bug that reads healthy above. */
                 "\"heapSegs\":%ld,\"heapSegEntries\":%ld,\"domSegs\":%ld,\"domSegEntries\":%ld,"
                 /* Which of the page's own lines changed the document, which a delta cannot say of its author:
                    one `innerHTML` assignment and four hundred `appendChild`s are one `domSegEntries`. Lifetime
                    counts from solver/dom_cow.h's `dom_cow_site_stats` (identities asserted in dom_cow.c):
                    `domWrites == domWritesSited + domWritesUnsited` and `domSites <= domWritesSited`. A
                    `domSites` 0 is no page code writing (traffic in `domWritesUnsited`) or no writes at all.
                    `domSites` is also a high-water mark — a complete alphabet plateaus — and counts names over
                    the session, the alphabet a surface's per-flow site set would be drawn from, not surfaces.
                    It is keyed by QuickJS's JS_RunningSiteHash over page JavaScript and shares nothing with
                    `cowHostRecAsksBySite`, which names this engine's C call sites. */
                 "\"domWrites\":%ld,\"domWritesSited\":%ld,\"domWritesUnsited\":%ld,\"domSites\":%ld,"
                 /* The per-flow site sets: lifetime counts from solver/dom_cow.h's `dom_cow_site_set_stats`,
                    asserted in dom_cow.c: `domWritesSited == domSiteFolds + domSiteRepeats`,
                    `domSiteSetsSeen <= domSiteFolds` and `domSites <= domSiteFolds` (a name new to the session
                    was new to its flow), so `domSiteFolds / domSites` is how many flows ran the average site.
                    `domSiteSetsSeen` is a ceiling on surfaces, not a count: a flow passes through every prefix
                    of its set, and when a set has settled cannot be decided from inside the flow. */
                 "\"domSiteFolds\":%ld,\"domSiteRepeats\":%ld,\"domSiteSetsSeen\":%ld,"
                 /* The keyed captures by class, lifetime counts from solver/dom_cow.h's `dom_cow_keyed_stats`:
                    `Asks == Own + Held + Pushed` per class, asserted in dom_cow.c. `Held` and `Own` are writes
                    that took no entry; `Pushed` is the entries the class added to some head. */
                 "\"domAttrAsks\":%ld,\"domAttrOwn\":%ld,\"domAttrHeld\":%ld,\"domAttrPushed\":%ld,"
                 "\"domTextAsks\":%ld,\"domTextOwn\":%ld,\"domTextHeld\":%ld,\"domTextPushed\":%ld,"
                 "\"domAttrNodeAsks\":%ld,\"domAttrNodeOwn\":%ld,\"domAttrNodeHeld\":%ld,\"domAttrNodePushed\":%ld,"
                 "\"domNodeDocAsks\":%ld,\"domNodeDocOwn\":%ld,\"domNodeDocHeld\":%ld,\"domNodeDocPushed\":%ld,"
                 /* The moment the standard names: HTML §8.1.7.3 "Processing model"'s rendering opportunity,
                    from solver/dom_cow.h's `dom_cow_rendering_stats` (asserted in dom_cow.c):
                    `renderingOpportunities <= renderingOpportunityAsks`, `renderingOpportunitiesSited <=
                    renderingOpportunities`, `renderingDigests <= renderingOpportunitiesSited + 1`. They can
                    refute the moment: opportunities near zero make it unreachable (zero asks is the rung never
                    reached, asks without grants the gate declining); digests near opportunities mean the
                    collapse buys nothing; digests well below are the collapse working. A low
                    `renderingOpportunitiesSited` means opportunities land on flows that rendered nothing (the
                    empty set). Declines are derived, not a row. Not bounded by `domSiteSetsSeen`: a flow at the
                    empty set has never folded. */
                 "\"renderingOpportunityAsks\":%ld,\"renderingOpportunities\":%ld,"
                 "\"renderingOpportunitiesSited\":%ld,\"renderingDigests\":%ld,"
                 /* The declines by arm (core/rendering/rendering.h's RenderingCensus), lifetime counts whose sum
                    with the grants is at least the asks; and for step 1's declines, the documents its walk set
                    aside by clause and the declines that found no navigable at all. */
                 "\"renderingDeclinedNoOpportunity\":%ld,"
                 "\"renderingDeclinedTimerFirst\":%ld,\"renderingDeclinedReplyOwed\":%ld,"
                 "\"renderingStep1NoNavigable\":%ld,\"renderingStep1Hidden\":%ld,"
                 "\"renderingStep1RenderBlocked\":%ld,\"renderingStep1NoWork\":%ld,"
                 /* The per-flow coroutine-activation swap, the `is_gendata` entry kind (a shared generator's or
                    async closure's execution-state pointer) that `cowStateAsks`/`cowStateMade` cannot see.
                    `Calls` because they are raised before any gate cow.c owns. The gap is per sub-kind and the
                    two are not added: the generator and async generator producers' only early return is the
                    dedup replace of a second clone in one flow, so `GenCalls - GenMade` and `AgenCalls -
                    AgenMade` are replacements; the async hook's is the decline, so `AsyncCalls - AsyncMade` is
                    declines. Lifetime counts (cow.c's `g_coro_*`); `Made <= Calls`
                    is DCHECKed in cow.c. A nonzero `coroSwapGenMade` proves the counting reaches this census,
                    not that the async hook (the interpreter's await-resume) is reachable. */
                 "\"coroSwapGenCalls\":%ld,\"coroSwapGenMade\":%ld,"
                 "\"coroSwapAsyncCalls\":%ld,\"coroSwapAsyncMade\":%ld,"
                 "\"coroSwapAgenCalls\":%ld,\"coroSwapAgenMade\":%ld,"
                 /* Which state units were exercised: per-kind lifetime counts (cow.c's `g_state_asks`/
                    `g_state_made`). A pair because `made` 0 is nothing reached under a running flow, a gate
                    correctly refusing a flow-private object, or a broken unit (solver/cow.h). Not a ratio: a walk
                    asks once per key and records once, so `asks` far ahead of `made` is healthy; `made <= asks`
                    is asserted in cow.c. `cowHostRecAsksBySite` splits the `hostRec` asks per component site, a
                    per-site lifetime count summing to `cowStateAsks.hostRec`, asserted over the counters in
                    cow.c's `cow_host_rec_sites` and over the rendered rows by engine/build.mjs's @SWAP reader. */
                 "\"cowStateAsks\":%s,\"cowStateMade\":%s,\"cowHostRecAsksBySite\":%s,"
                 /* Slots captured on a composing class's object, by class: cow_composing_json. */
                 "\"cowComposingCaptures\":%s}",
                 sc, st, sm, sc ? (double)st / (double)sc : 0.0, ss.installs, ss.entries, ss.slots,
                 ts.picks, ts.level, ts.cost, ts.least, sw.ended, sw.waiting, sw.unseated, sw.unseated_forked, sw.turns_repeated, hs, he, ds, de,
                 dw, dsi, du, dn, df, dr, dss,
                 ka[0], ko[0], kh[0], kp[0], ka[1], ko[1], kh[1], kp[1],
                 ka[2], ko[2], kh[2], kp[2], ka[3], ko[3], kh[3], kp[3],
                 roa, rog, ros, rod,
                 rc.declines[RENDERING_DECLINE_NO_OPPORTUNITY],
                 rc.declines[RENDERING_DECLINE_TIMER_FIRST], rc.declines[RENDERING_DECLINE_REPLY_OWED],
                 rc.step1_no_navigable, rc.step1_hidden, rc.step1_render_blocked, rc.step1_no_work,
                 gc, gm, ac, am, agc, agm, asks, made, sites, composing);
    free(sites);
    free(composing);
    return !b->lost;
}

/* What the frontier is made of and what its parked snapshots weigh: solver/cold.h's ColdCensus, this
   instance's totals (solver/engine.h's EngineFrontierCensus), the step-unit runs, the replay and refinement
   ledgers, the park preview, and what a resume rebuilt (see result.h). Each row's kind is declared in the
   block above result_cold_json and follows its accessor; `instanceUs` is a span (one subtraction of two clock
   readings), not an accumulator, and `perFlowKiB`/`sharedKiB` are sums of gauges from one walk.
   Per-flow rows multiply by the frontier's size; shared rows are counted once, since a frozen segment is
   referenced by every flow forked below it, so `perFlowKiB` and `sharedKiB` are what a pager trades. `dynKiB`
   is priced with the shared half: a program's text is one buffer however many timelines hold it
   (solver/dyn_body.h).
   Every row is emitted, zeroes included, and engine/build.mjs's `coldFields()` derives its required set from
   this format string, so a row dropped or renamed fails there. These are reports, never bounds: nothing in
   the engine reads them to decide anything. Sized by composef (solver/compose.h), which measures the length
   this run writes. */
/* One row composer for the step-unit histograms: they differ only in the population counted, so one loop
   spells solver/step_unit.h's row format. `what` names the histogram in the width assert, since a shared
   helper's DCHECK stamps this line for every caller. Returns the sum and asserts nothing about it: each
   caller's identity has a different other side (the live members, the step count). */
static long cold_hist_json(char *buf, size_t cap, const long *counts, const char *what) {
    int hi = 0, k;
    long seen = 0;

    DCHECK(buf != NULL && counts != NULL, "a step-unit histogram was composed from nothing or into nothing");
    buf[hi++] = '{';
    for (k = 0; k < STEP_UNIT_N; k++) {
        int w = snprintf(buf + hi, cap - (size_t)hi, "%s\"%s\":%ld",
                         k ? "," : "", step_unit_name((StepUnit)k), counts[k]);
        DCHECKF(w > 0 && (size_t)w < cap - (size_t)hi,
                "the `%s` step-unit histogram did not fit the width its own list derives — "
                "STEP_UNITS_JSON_MAX is computed from solver/step_unit.h's names, so a row that does not fit "
                "means a count wider than a `long`'s 20 digits or a name that reached this buffer from "
                "somewhere else", what);
        hi += w;
        seen += counts[k];
    }
    buf[hi++] = '}';
    buf[hi] = 0;
    return seen;
}

/* The composer for a histogram whose row set is the population's own (solver/cold.h): there is no list to
   derive a width from, so it applies compose.h's mechanism to a row list — measure, allocate exactly, write.
   C99 §7.19.6.5 "The snprintf function" ("If n is zero, nothing is written, and s may be a null pointer")
   makes the measuring pass legal. Both passes read one array, so they disagree only if a count changed; a
   truncation would lose the closing brace. */
static char *cursor_hist_json(const long *counts, int n, const char *what)
{
    int k, need = 2, hi;   /* the two braces, then each row as it measures */
    char *out;

    DCHECK(what != NULL, "a population-sized histogram was composed with no name — the asserts below are the "
                         "only thing that says WHICH of this composer's histograms a crash is about, and this "
                         "helper stamps one file and line for every caller");
    DCHECKF(counts != NULL && n > 0,
            "the %s histogram was composed from nothing, or over an empty row set — solver/cold.c gives it "
            "row 0 even on an empty frontier precisely so that `{}` never reaches a reader that refuses one, "
            "so an extent of zero here is that walk having been skipped rather than a frontier with nobody "
            "standing in it", what);
    for (k = 0; k < n; k++) {
        int w = snprintf(NULL, 0, "%s\"%d\":%ld", k ? "," : "", k, counts[k]);
        CHECKF(w > 0, "a %s row could not be MEASURED — snprintf reported an encoding error, so there is no "
                      "length to allocate against, and any size chosen instead would be the hand-counted "
                      "guess solver/compose.h replaced", what);
        need += w;
    }
    out = json_buf_block((size_t)need + 1);
    if (!out) return NULL;
    out[0] = '{';
    hi = 1;
    for (k = 0; k < n; k++)
        hi += snprintf(out + hi, (size_t)(need + 1 - hi), "%s\"%d\":%ld", k ? "," : "", k, counts[k]);
    out[hi++] = '}';
    out[hi] = 0;
    DCHECKF(hi == need,
            "the %s histogram was WRITTEN to a different length than it was MEASURED for — the two passes "
            "read one array of counts, so they can only disagree if a count changed between them, and the "
            "row about to be spliced into the census is truncated at its closing brace", what);
    return out;
}

int result_cold_json(JsonBuf *b) {
    ColdCensus c;
    /* The step-unit histograms, each composed into its own buffer and spliced as one `%s`. Their width
       STEP_UNITS_JSON_MAX is derived from solver/step_unit.h's list, so an arm added there widens them all.
       `hist` is the members standing in each arm now; `runs` the steps this instance ran in each arm — neither
       derivable from the other (an arm never entered and one entered and left before every census both read 0
       in `hist`). `ladder` is `hist` restricted to members at the orphan ladder, whose identity is a subset sum
       (solver/cold.h). Every row is emitted including zeroes, since an absent row and a zero row differ.
       `programCursors` is keyed on the frontier's own `script_i` (closed at `dyn_n`), so cursor_hist_json
       measures it instead. */
    char hist[STEP_UNITS_JSON_MAX];
    char runs[STEP_UNITS_JSON_MAX];
    /* …`recs`: the floor's component records by owner class (engine_floor_rec_json). */
    char recs[ENGINE_FLOOR_REC_JSON_MAX];
    /* …`rest_bits`: the refused compositions between steps by their refused request's bit length. */
    char rest_bits[ENGINE_REST_REFUSED_JSON_MAX];
    /* …`owners`: the floor's live bytes by owner (engine_floor_owners_json). */
    char owners[ENGINE_FLOOR_OWNERS_JSON_MAX];
    /* …`now`: this census's live bytes by owner (engine_live_owners_json). */
    char now[ENGINE_FLOOR_OWNERS_JSON_MAX];
    /* …`js_floor`, `js_now`: the `js` row of each by what holds it inside the runtime; `js_frames`: this census's
       `frames` row by each frame's bit length. */
    char js_floor[ENGINE_FLOOR_OWNERS_JSON_MAX], js_now[ENGINE_FLOOR_OWNERS_JSON_MAX];
    char js_frames[ENGINE_FLOOR_OWNERS_JSON_MAX];
    /* …`snap`, `born`, `rework`, `conc`: the members by snapshot, birth and re-execution work, and the values'
       records (engine_members_json, engine_concolic_records_json). The samples point at these until composed. */
    char snap[ENGINE_MEMBERS_JSON_MAX], born[ENGINE_MEMBERS_JSON_MAX], rework[ENGINE_MEMBERS_JSON_MAX], conc[256];
    int64_t rework_work;
    long table_holders, paid_holders;
    /* …`frozen`, `chain_recs`: the record entries freezes have frozen, and the frozen chains' records now. */
    char frozen[ENGINE_FLOOR_REC_JSON_MAX], chain_recs[ENGINE_FLOOR_REC_JSON_MAX];
    /* …`ladder`: the same list restricted to members at the orphan ladder (solver/cold.h). */
    char ladder[STEP_UNITS_JSON_MAX];
    /* …`over`: restricted to the turns that overran the cooperative slice. */
    char over[STEP_UNITS_JSON_MAX];
    /* …`seam`: of those, the turns that offered no suspend point; a row because `over` and the seamless scalar
       cannot be joined (solver/engine.h's `over_seamless_arms`). */
    char seam[STEP_UNITS_JSON_MAX];
    /* …`oask`: of the overrunning turns that did offer a point, how many points each arm's offered; the scalar
       sums every arm, and arms' densities differ (solver/engine.h's `over_ask_arms`). */
    char oask[STEP_UNITS_JSON_MAX];
    /* …`ogap`: not a count but a maximum — each arm's widest stretch of work during which
       one of its non-seamless overrunning turns offered nothing (solver/engine.h's `over_gap_arms`). */
    char ogap[STEP_UNITS_JSON_MAX];
    /* The two frontier-extent histograms live on the heap, since there is no list width to derive; see
       cursor_hist_json, which takes each one's name for its asserts. */
    char *cursors;
    JsonBuf sale = JSON_BUF_AT_REST;   /* sized by the sales' gap kinds and shapes, so held in pages */
    JsonBuf park_gaps = JSON_BUF_AT_REST;   /* and by the parks' */
    char *ahead;
    ColdResumed resumed;
    /* The park preview ask census, taken in one call so the partition over its arms is one moment. */
    ColdPreviewCensus pv;
    EngineFrontierCensus e;
    EngineStepUnitRuns r;
    int ran;
    /* The replay ledger, taken in one call (decide.h) so the identity below is about one moment. */
    long rp_hits, rp_left, rp_left_arms, rp_delivered, rp_contradicted;
    /* The refinement pair, in one call (decide.h): decide_arm's third arm, beside `replayHits` and `_forkAt`. */
    long rf_asked, rf_refined;
    long fk_total, fk_pinned;
    long fo_total, fo_observed, fo_unobserved, fo_mechanism;
    long orph_pref;
    long orph_scripts;
    /* The clock licence's pair — see core/timing/event_loop.h. Both or neither at the accessor. */
    long adv_asked, adv_declined, adv_raced, adv_raced_arrival;
    long awaiting_rows;   /* the awaited-rows gauge */
    /* what the emitted @H array is a fraction of, and what of it predates any program — endpoint.h */
    long ep_assets, ep_emitted, ep_pre_program;
    long ep_asks, ep_ask_pre, ep_ask_sup, ep_ask_merged, ep_ask_minted, ep_ask_merged_pre;
    long ep_ask_origin_finding, ep_ask_origin_driven;
    /* …and what stands in front of the door those six are counted at: solver/endpoint.h states the contract,
       its three identities, and that the stage arms are a partition. Spliced as rows beside `epAsks`, so
       consumers of `_cold` render them with no edit. */
    char *edge;
    char *xedge;
    /* …and the invoker rungs' own denominator, beside `stepUnitRuns`: a rung's arm there is an `else if` in
       flow_step, so its zero cannot separate a document that hangs nothing off the rung from a ladder that
       never gave it a turn (solver/rung_entry.h). */
    char *rungs;
    /* …the same surface partitioned by the mechanism that composed each address (solver/endpoint.h). */
    char *doors;
    /* …by whether the run had determined each address at all: a second observation, since no door implies it
       (solver/endpoint.h states each class). */
    char *acls;
    /* …and how many addresses rest on a path that had pinned a source (`path_pinned`, set in flow.c and stamped
       onto requests at engine.c's pending_push sites). It bounds reproducibility: bytes this engine chose rather
       than a server sent (solver/endpoint.h). */
    char *witness;
    /* …and the stretch census's two rows (solver/stretch_census.h). */
    char *swide, *sover;

    if (!cold_census(&c)) return 0;
    engine_step_unit_runs(&r);
    cursors = cursor_hist_json(c.program_cursors, c.program_cursor_n, "program-cursor");
    ahead   = cursor_hist_json(c.programs_ahead, c.programs_ahead_n, "remaining-rows");
    {
        /* The compositions run outside the asserts because a DCHECK's condition is compiled out in release; only
           the comparisons are asserted. */
        long standing = cold_hist_json(hist, sizeof hist, c.step_units, "stepUnits");
        long stepped  = cold_hist_json(runs, sizeof runs, r.arms, "stepUnitRuns");
        long atladder = cold_hist_json(ladder, sizeof ladder, c.at_the_ladder_units,
                                       "outOfProgramsAtTheLadderUnits");
        long overran  = cold_hist_json(over, sizeof over, r.over_arms, "stepUnitOverruns");
        long seamless = cold_hist_json(seam, sizeof seam, r.over_seamless_arms,
                                       "stepUnitOverrunSeamlessArms");
        long askarms = cold_hist_json(oask, sizeof oask, r.over_ask_arms,
                                      "stepUnitOverrunAskArms");
        /* `ogap` goes through the same row composer for the shared row format, and its return — a sum of maxima —
           is discarded; its own identity is the maximum re-folded below. */
        (void)cold_hist_json(ogap, sizeof ogap, r.over_gap_arms, "stepUnitOverrunGapArms");
        long atcursor = 0;
        long atahead = 0;
        int k;
        for (k = 0; k < c.program_cursor_n; k++) atcursor += c.program_cursors[k];
        for (k = 0; k < c.programs_ahead_n; k++) atahead += c.programs_ahead[k];
        /* Every live member carries exactly one arm, so the counts sum to the frontier. */
        DCHECK(standing == c.flows,
               "the step-unit histogram does not account for every member of the frontier — each live flow "
               "carries exactly one arm, so a total that is not `flows` means the census walk and the "
               "histogram disagree about who is standing");
        /* The lifetime histogram's identity, asked again at the boundary the number crosses (engine.c asserts it
           at the convergence point): a difference only here is a row lost on the way into this document. */
        DCHECK(stepped == r.steps,
               "the lifetime step histogram does not account for every scheduler step — the arms are counted "
               "at the convergence point and the steps at flow_step's entry, so a total that is not `steps` "
               "means one of the two stopped being written, and every reading of which rung the ladder stops "
               "at is then about a ladder this document did not climb");
        /* The same contract over the overrunning subset (engine.c asserts it in the raising branch). This
           histogram is normally sparse, so a lost row would read as a loop that rested more often. */
        DCHECK(overran == r.slice_overruns,
               "the slice-overrun histogram does not account for every overrunning turn — the arm and the "
               "total are raised on one line from one turn's clock readings, so a total that is not "
               "`sliceOverruns` means a row was lost crossing into this document, and a sparse histogram "
               "losing a row reads as a loop that rested more often rather than as a broken count");
        /* One restriction further: a lost row here reads as an arm whose overruns offered suspend points, when the
           truth may be a C activation with no step boundary. */
        DCHECK(seamless == r.slice_overrun_seamless,
               "the seamless-overrun histogram does not account for every seamless turn — the arm and the "
               "scalar are raised one statement apart from one turn's arm and one turn's consultation delta, "
               "so a total that is not `sliceOverrunSeamless` means a row was lost crossing into this "
               "document, and the loss reads as an arm that DID offer suspend points");
        /* The complement's identity: a lost row reads as turns that offered fewer points than they did. The cast
           is the narrowing solver/engine.h's `over_ask_arms` states: the scalar is 64-bit, the row a `long`. */
        DCHECK((uint64_t)askarms == r.slice_overrun_asks,
               "the per-arm ask histogram does not account for every suspend point an overrunning turn "
               "offered — the arm and the scalar are raised one statement apart in the same branch from one "
               "turn's arm and one turn's consultation delta, so a total that is not `sliceOverrunAsks` means "
               "a row was lost crossing into this document, and the loss reads as turns that offered fewer "
               "points than they did");
        /* `ogap`'s identity is a maximum, re-folded here from the array the row was composed from. A lost row
           moves the maximum down, which would read as points offered more evenly. The per-arm containment
           against the scalar is entailed (solver/engine.h's `over_gap_arms`). */
        {
            long gapmax = 0;
            int g;

            for (g = 0; g < STEP_UNIT_N; g++)
                if (r.over_gap_arms[g] > gapmax) gapmax = r.over_gap_arms[g];
            DCHECK((int64_t)gapmax == r.slice_overrun_gap_work,
                   "the per-arm worst-gap row and `sliceOverrunGapWork` disagree — the two are folded from ONE "
                   "turn's interval one statement apart in the engine's overrun branch and the fold is a "
                   "MAXIMUM rather than a sum, so a scalar the arms do not reach means a row was lost "
                   "crossing into this document, and the loss reads as a turn that offered its suspend "
                   "points more evenly than it did");
        }
        /* Every live member stands at exactly one program cursor, so the counts sum to the frontier; a short walk
           would misreport where the mass stands. */
        DCHECK(atcursor == c.flows,
               "the program-cursor histogram does not account for every member of the frontier — each live "
               "flow stands at exactly one cursor, so a total that is not `flows` means the census walk and "
               "the histogram disagree about who is standing, and this is the one row a reader consults to "
               "decide whether the mass advanced or a few members ran deep ahead of it");
        /* Every live member has one distance to the end of its own sequence, so these sum to the frontier. */
        DCHECK(atahead == c.flows,
               "the remaining-rows histogram does not account for every member of the frontier — each live "
               "flow has exactly one distance to the end of its own program sequence, so a total that is not "
               "`flows` means the census walk and the histogram disagree about who is standing, and every "
               "reading of whether the frontier is converging on a retirement is then composed from a "
               "population nobody enumerated");
        /* `out_of_programs` selects `script_i == dyn_n` and this histogram buckets `dyn_n - script_i`, so bucket 0
           is that row counted by a second walk of the same pass. */
        DCHECKF(c.programs_ahead[0] == c.out_of_programs,
                "the remaining-rows histogram's ZERO bucket (%ld) and `outOfPrograms` (%ld) disagree — they "
                "are the same predicate written two ways over the same two fields on the same pass "
                "(`dyn_n - script_i == 0` and `script_i == dyn_n`), so a difference is one of the two walks "
                "having been given a member the other was not, and the census is about a frontier that is not "
                "the one standing",
                c.programs_ahead[0], c.out_of_programs);
        /* The orphan ladder's histogram is over a subset, so it sums to the row raised on the same if/else chain;
           a disagreement is that chain gaining an arm without a row, a selection read as a partition. */
        DCHECK(atladder == c.out_of_programs_at_the_ladder,
               "the orphan-ladder step-unit histogram does not account for every member standing at the "
               "ladder — the two are raised in one pass over one if/else arm, so a total that is not "
               "`outOfProgramsAtTheLadder` means the breakdown is a SELECTION being read as a partition and "
               "the arm the members are actually stopping at is not the one this row names");
    }
    cold_resumed(&resumed);
    cold_preview_census(&pv);
    engine_frontier_census(&e);
    awaiting_rows = engine_rows_awaiting_bytes();
    /* What the emitted @H array holds, read once beside the other gauges. */
    endpoint_surface_census(&ep_assets, &ep_emitted, &ep_pre_program);
    endpoint_ask_census(&ep_asks, &ep_ask_pre, &ep_ask_sup, &ep_ask_merged, &ep_ask_minted,
                        &ep_ask_merged_pre, &ep_ask_origin_finding, &ep_ask_origin_driven);
    decide_replay_stats(&rp_hits, &rp_left, &rp_left_arms);
    decide_delivery_stats(&rp_delivered, &rp_contradicted);
    decide_refine_stats(&rf_asked, &rf_refined);
    /* The fork pair's containment, at the one moment both are in one hand (solver/decide.h); decide.c raises
       them at two lines. `fk_total` is read only for this assert. */
    decide_fork_pinned_stats(&fk_total, &fk_pinned);
    /* …and which arms those forks minted that no observation of this session picked (solver/decide.h). */
    decide_fork_observation_stats(&fo_total, &fo_observed, &fo_unobserved, &fo_mechanism);
    DCHECK(fo_total == fk_total,
           "the two fork censuses read in one moment disagree about how many forks there were — both are "
           "decide.c's `g_fork_total`, so the observation split is about a different set of forks");
    /* The orphan walk's order witnesses, read here because their denominator `_orphansDriven` is in hand only
       here. `JS_OrphanTakeOne` prefers a body whose source resolved a network door's entry name against the
       global object and falls through otherwise, so a run with no such body is byte-identical to no order.
       Nonzero: read the addresses. Zero beside nonzero `epFetchAskNamedLife`: the `fetch` occurrences are in
       program bodies, which this walk skips by construction. */
    orph_pref = engine_orphan_preferred();
    orph_scripts = engine_orphan_scripts();
    event_loop_advance_census(&adv_asked, &adv_declined);
    event_loop_deadline_race_census(&adv_raced, &adv_raced_arrival);
    DCHECK(adv_raced <= adv_declined,
           "the deadline race was asked more often than the clock licence was refused — it is asked only after a "
           "refusal");
    DCHECK(adv_declined <= adv_asked,
           "the clock licence was refused more often than it was asked for — both are raised in ONE "
           "evaluation at the ask, ahead of the answer, so a refusal above the ask count is a second "
           "writer of one of them and the partition this pair exists to be is no longer one");
    {
        /* A preferred take is a take. The two counts come from different mechanisms (a runtime field bumped in the
           walk, and engine_orphan_seed's take count, raised after the visitor it calls has recorded the body), so
           the inequality is what ties them to one walk: it fires on a take that marks a body and returns without
           the visitor. The drives are not the bound: a take a recorded drive claims (routed) or whose document is
           gone (retired) seeds no flow. */
        const long took = engine_orphan_exits().took;

        DCHECKF(orph_pref >= 0 && orph_pref <= took,
                "the orphan walk reports %ld PREFERRED takes against %ld takes — a preferred take is a take, "
                "so a numerator above this denominator means the walk marked a body `entered` and returned "
                "without its visitor recording it, which loses that body for the life of the instance and "
                "publishes an order that fired over work that never happened", orph_pref, took);
        /* The fairness witness's containment, asserted apart so the abort names which witness disagreed: a script
           enters the take table only when a take is charged to it. */
        DCHECKF(orph_scripts >= 0 && orph_scripts <= took,
                "the orphan walk reports takes charged to %ld distinct SCRIPTS against %ld takes — a script is "
                "charged only when a take is made, so a numerator above this denominator means the per-script "
                "take table gained a row for a body that was never handed to a visitor", orph_scripts, took);
    }
    DCHECKF(fk_pinned >= 0 && fk_pinned <= fk_total,
            "forks taken over an already-proved subject (%ld) outnumber the forks this session took (%ld) — "
            "the two are raised in decide.c at the SAME decision, the subset's raise being gated on the very "
            "`forked` answer the total counts, so this is a numerator that outran its denominator and the "
            "share is about to be published above 1", fk_pinned, fk_total);
    /* The cursor histogram against the maximum it is read beside. A cursor `c > 0` means the member left row
       `c - 1`, and every cursor advance is engine.c's ENGINE_LEAVE_ROW, which raises `deepestLeft` to the row
       before leaving it; so the top index is at most `deepestLeft + 1`. An empty frontier has row 0 and
       `deepestLeft` -1. Not `deepest` (the deepest program started): HTML §4.12.1.1 "Processing model"'s
       execute-the-script-element step 4 skips a row whose result is null, so a failed external script is left
       without being started. A break is a cursor advanced elsewhere, or that macro failing to raise the row;
       the width is measured, so do not widen it here. */
    DCHECK(c.program_cursor_n - 1 <= e.deepest_left + 1,
           "the frontier's deepest STANDING cursor is more than one past the deepest row this document has "
           "ever LEFT — a cursor is one-past-the-row-it-left, so those two numbers are the same fact read "
           "twice and a member cannot stand beyond a row nothing reached. Either a cursor advanced somewhere "
           "other than engine.c's ENGINE_LEAVE_ROW, or that macro moved one without raising `deepestLeft`. "
           "This is NOT `deepest`: a row HTML §4.12.1.1's step 4 skipped is left without being started, so a "
           "failed external script legitimately puts a cursor one past a program that never began");
    /* The reply door's pair is one population: pending_index_key DCHECKs a record is keyed at most once and
       pending_index_answered untracks the record it credits, so a break is a record credited elsewhere. */
    DCHECK(pending_index_answered_total() <= pending_index_asked_total(),
           "the reply door was answered more times than it was asked — a record is keyed once and untracked "
           "when it is answered, so a payment credited without a key is a reply settling a record the host was "
           "never shown, and `replyAnswered/replyAsked` is about to be published as a rate over two different "
           "populations. Both terms are written in solver/pending_index.c and nowhere else");
    /* …and the gap between them is a partition: every record the door has keyed is, at this instant, answered,
       declined by the trusted zone, dropped with the flow that asked, or still owed. solver/pending_index.c
       credits each at the one line that puts it there (`pend_untrack`'s three callers, and `pend_unkey` for
       the fourth). Three terms are lifetime counts and `keyed_now` is a gauge, so the identity holds only
       with all five in one hand, here. */
    DCHECK(pending_index_asked_total() ==
               pending_index_answered_total() + pending_index_declined_total() +
               pending_index_dropped_total() + pending_index_keyed_now(),
           "the reply door's four ends do not sum to what it was asked — every keyed record is answered, "
           "declined, dropped with the flow that asked, or still outstanding, and those are the only four "
           "ends solver/pending_index.c has. A difference means a record left the set without being credited "
           "to any of them, and `replyAsked - replyAnswered` is about to be published as a gap whose reading "
           "a reader cannot recover: a host that still owes replies and a surface this tool refused to ask "
           "for are opposite findings and only one of them is about the reply door");
    /* Two subset chains over one cold_census walk of one frontier, so an excess is two sums over different
       populations: `pend_ready` (entries flow_deliver_one_reply may take) within `pend_count` (every register
       entry), and `can_deliver` (the delivery arm's whole guard) within `stack_empty` (its left conjunct)
       within the member count. */
    DCHECK(c.can_deliver <= c.stack_empty && c.stack_empty <= c.flows,
           "the frontier holds more members that can DELIVER than members whose execution context stack is "
           "empty, or more of the latter than there are members at all — the two rows are the whole of "
           "flow_stack_empty's guard and its left conjunct, counted in one pass of cold_census over one "
           "frontier, so this is two sums over different populations and `canDeliver`/`stackEmpty` are about "
           "to be published as a reading of a frontier that was never walked");
    DCHECK(c.pend_ready <= c.pend_count,
           "more of the frontier's register entries are DELIVERABLE than there are register entries — the two "
           "rows are counted in one pass of cold_census over one frontier and the deliverable set is a subset "
           "of the register by construction, so this is two sums over different populations and the census is "
           "about to publish a delivery debt larger than the registers it was read out of");
    ran = resumed.flows + resumed.cands > 0;
    /* A rebuild is all of itself or none of it. cold_resume memsets its census on entry and ends with
       `DCHECK(flows > 0)`, so `flows + cands == 0` is the never-called state and must carry no segments,
       foreign worlds or orphan locators; `resumed: 0` is a positive claim that no residue was handed over. */
    DCHECK(ran || (resumed.segs == 0 && resumed.worlds == 0 && resumed.orphans == 0),
           "the cold tier reported a rebuild that landed no flow and yet rebuilt segments, foreign worlds or "
           "orphan locators — `resumed` is about to be emitted as 0, which STATES that this session was handed "
           "no residue, and that would be a lie about a residue that was read back. cold_resume's own "
           "`flows > 0` is the other side of this pair");
    /* A claim counted here is evidence of an inherited drive, never one this session started: these rows count
       only waits cold.c's 'o' record rebuilt, and a wait does not spread by fork; a candidate's seated wait is
       counted apart (engine_orphan_wait_seat). The comparison holds because engine_sched_begin calls
       cold_resume at most once per session; met and unmet may exceed `orphans` (a drive's arms are one drive),
       so the implication runs one way. */
    DCHECK(resumed.orphans > 0 || (e.claims_met == 0 && e.claims_unmet == 0),
           "an inherited-drive claim was met or lost in a session whose rebuild carried no orphan locator — the "
           "three orphanClaims rows are about to describe a round trip that this document also says did not "
           "happen");
    /* The park preview's partition, at the boundary the numbers cross; cold.c asserts it at every ask, so a
       difference only here is a row lost between the accessor and this document. */
    DCHECK(pv.asks_empty + pv.asks_writable == pv.asks,
           "the park preview's ask census does not partition itself — `previewAsksEmpty` and "
           "`previewAsksWritable` are the two arms of one `if` over one ask and sum to `previewAsks` by "
           "construction, so a difference is a row lost crossing into this document");
    /* The replay ledger's identity, at the one moment all three are in one hand (decide.h returns them in one
       call). Both clauses are needed: `left_arms >= left` alone permits `left == 0` beside a nonzero arm sum.
       dec_leave_path's precondition (`g_c < dec_total()`) makes every divergence abandon at least one arm. */
    DCHECK(rp_left_arms >= rp_left && (rp_left == 0) == (rp_left_arms == 0),
           "the replay ledger's two divergence rows contradict each other — every call of dec_leave_path "
           "abandons AT LEAST ONE arm (its own precondition is that the cursor is short of the end), so the "
           "arm total can be neither smaller than the event count nor zero beside a non-zero one. "
           "`replayLeft` and `replayLeftArms` are about to be published as the statement of what a resume did "
           "with its recorded path, and they are counted at one site two lines apart");
    /* `refined` is raised one line below the test that raises `asked`, on the same `key`, so an excess is a
       second writer. One clause only: `refined == 0` beside `asked == 0` is the legitimate state of no
       spellable question reached (decide.h's witness paragraph). */
    DCHECK(rf_refined <= rf_asked,
           "more decisions were refined out of a flow's own constraint than were ASKED over a spellable "
           "question — decide_arm raises the denominator on the `key` test and the numerator one line below "
           "it, so a subset larger than its population is a second writer of one of the two. "
           "`branchRefined / branchAsked` is about to be published as the share of this session's spellable "
           "decisions that cost nothing at all");
    /* A histogram that could not be allocated makes the census absent (composef's NULL contract), never a census
       with a row missing, which readers that assert the shape would report as a broken relay. */
    edge = endpoint_fetch_edge_rows();
    xedge = endpoint_xhr_edge_rows();
    rungs = rung_entry_rows();
    doors = endpoint_door_hist_json();
    acls  = endpoint_address_hist_json();
    witness = endpoint_witness_hist_json();
    swide = stretch_widest_json();
    sover = stretch_overruns_json();
    engine_sale_census_json(&sale);
    cold_park_cross_gaps_json(&park_gaps);
    if (!cursors || !ahead || !edge || !xedge || !rungs || !doors || !acls || !witness || !swide || !sover ||
        sale.lost || park_gaps.lost) {
        json_buf_free(&park_gaps);
        json_buf_free(&sale);
        free(swide);
        free(sover);
        free(cursors);
        free(ahead);
        free(edge);
        free(xedge);
        free(rungs);
        free(doors);
        free(acls);
        free(witness);
        cold_census_release(&c);
        return 0;
    }
    METRIC_SET(live, c.flows);
    METRIC_SET(framed, c.framed);
    METRIC_SET(blocked, c.blocked);
    METRIC_SET(owed, e.host_owed);
    METRIC_SET(finished, e.finished);
    METRIC_SET(finished_flows, e.finished_flows);
    METRIC_SET(finished_cands, e.finished_cands);
    METRIC_SET(deepest, e.deepest);
    METRIC_SET(completed, e.completed);
    METRIC_SET(deepest_left, e.deepest_left);
    METRIC_SET(root_programs, e.root_programs);
    METRIC_SET(root_programs_held_at_seed, e.root_programs_held_at_seed);
    METRIC_SET(root_programs_awaited_at_seed, e.root_programs_awaited_at_seed);
    METRIC_SET(rows_awaiting_bytes, awaiting_rows);
    METRIC_SET(prog_starts, e.prog_starts);
    METRIC_SET(net_prog_queued_life, e.net_prog_queued);
    METRIC_SET(net_prog_fetch_asks_life, e.net_prog_fetch_asks);
    METRIC_SET(net_prog_fetch_queued_life, e.net_prog_fetch_queued);
    METRIC_SET(net_prog_xhr_asks_life, e.net_prog_xhr_asks);
    METRIC_SET(net_prog_xhr_queued_life, e.net_prog_xhr_queued);
    METRIC_SET(sold, e.sold);
    METRIC_SET(sold_flows, e.sold_flows);
    METRIC_SET(sold_cands, e.sold_cands);
    METRIC_SET(cold, flow_cold_count());
    METRIC_SET(sale_unfunded, e.sale_unfunded);
    METRIC_SET(sold_restores, e.sold_restores);
    METRIC_SET(sold_waits_unfunded, e.sold_waits_unfunded);
    METRIC_SET(sold_waits_gap, e.sold_waits_gap);
    METRIC_SET(sold_waits_other, e.sold_waits_other);
    METRIC_SET(restored, e.restored);
    METRIC_SET(rebuilt, flow_rebuilt_count());
    METRIC_SET(sold_spilled, e.sold_spilled);
    METRIC_SET(sold_dom_entries, e.sold_dom_entries);
    METRIC_SET(sold_dom_segs, e.sold_dom_segs);
    METRIC_SET(sold_dom_kib, e.sold_dom_kib);
    METRIC_SET(sold_dom_kept, e.sold_dom_kept);
    METRIC_SET(snaps_shed, e.snaps_shed);
    METRIC_SET(restored_spilled, e.restored_spilled);
    METRIC_SET(sold_pick_asks, flow_sold_pick_asks());
    METRIC_SET(sold_pick_reads, flow_sold_pick_reads());
    METRIC_SET(sold_pick_families, flow_sold_pick_families());
    METRIC_SET(sold_pick_standing_max, flow_sold_pick_standing_max());
    METRIC_SET(sold_pick_oracle_asks, flow_sold_pick_oracle_asks());
    METRIC_SET(chain_spilled, e.chain_spilled);
    METRIC_SET(chain_filled, e.chain_filled);
    METRIC_SET(chain_out_segs, e.chain_out_segs);
    METRIC_SET(chain_out_kib, e.chain_out_bytes / 1024);
    {
        long segs, bytes, spills, fills;

        concolic_chain_out_stats(&segs, &bytes, &spills, &fills);
        METRIC_SET(pin_seg_spilled, spills);
        METRIC_SET(pin_seg_filled, fills);
        METRIC_SET(pin_seg_out_segs, segs);
        METRIC_SET(pin_seg_out_kib, bytes / 1024);
    }
    METRIC_SET(chain_pick_asks, e.chain_pick_asks);
    METRIC_SET(chain_pick_reads, e.chain_pick_reads);
    METRIC_SET(chain_pick_slept, e.chain_pick_slept);
    METRIC_SET(chain_pick_woken, e.chain_pick_woken);
    METRIC_SET(chain_pick_oracle_asks, e.chain_pick_oracle_asks);
    METRIC_SET(chain_loose, e.chain_loose);
    {
        long kib, same;

        METRIC_SET(rec_frozen, engine_rec_frozen_json(frozen, sizeof frozen, &kib, &same));
        METRIC_SET(rec_frozen_kib, kib);
        METRIC_SET(rec_frozen_same, same);
        METRIC_SET_OBJECT(rec_frozen_by_class, frozen);
        METRIC_SET(chain_rec_kib, engine_chain_rec_json(chain_recs, sizeof chain_recs));
        METRIC_SET_OBJECT(chain_rec_by_class, chain_recs);
    }
    METRIC_SET(sold_named, e.sold_named);
    METRIC_SET(sale_over_reserve, e.sale_over_reserve);
    METRIC_SET(sale_refused, e.sale_refused);
    METRIC_SET(sale_reserve_kib, e.sale_reserve_kib);
    METRIC_SET(sale_need_max_kib, e.sale_need_max_kib);
    METRIC_SET(floor_live_kib, e.floor_live_kib);
    METRIC_SET(floor_footprint_kib, e.floor_footprint_kib);
    METRIC_SET(floor_wanted_bytes, e.floor_wanted_bytes);
    METRIC_SET(floor_largest_bytes, e.floor_largest_bytes);
    METRIC_SET(floor_js_kib, e.floor_js_kib);
    METRIC_SET(floor_reserve_kib, e.floor_reserve_kib);
    METRIC_SET(floor_stubs, e.floor_stubs);
    METRIC_SET(floor_stubs_spilled, e.floor_stubs_spilled);
    METRIC_SET(floor_sold_kib, e.floor_sold_kib);
    METRIC_SET(floor_stub_held_kib, e.floor_stub_held_kib);
    METRIC_SET(floor_chain_resident_kib, e.floor_chain_resident_kib);
    METRIC_SET(floor_chain_stub_kib, e.floor_chain_stub_kib);
    METRIC_SET(floor_chain_stub_pod_kib, e.floor_chain_stub_pod_kib);
    METRIC_SET(floor_chain_stub_rec_kib, e.floor_chain_stub_rec_kib);
    engine_floor_rec_json(recs, sizeof recs);
    METRIC_SET_OBJECT(floor_chain_stub_rec_by_class, recs);
    engine_floor_owners_json(owners, sizeof owners);
    METRIC_SET_OBJECT(floor_owners_kib, owners);
    METRIC_SET(live_kib, engine_live_owners_json(now, sizeof now));
    METRIC_SET_OBJECT(live_owners_kib, now);
    engine_floor_js_owners_json(js_floor, sizeof js_floor);
    METRIC_SET_OBJECT(floor_js_owners_kib, js_floor);
    METRIC_SET(js_flow_born_kib, engine_live_js_owners_json(js_now, sizeof js_now));
    METRIC_SET_OBJECT(js_owners_kib, js_now);
    engine_live_js_frame_bits_json(js_frames, sizeof js_frames);
    METRIC_SET_OBJECT(js_frame_bits, js_frames);
    {
        long sharers, kib;

        METRIC_SET(js_frame_shared_bufs, engine_live_js_frame_shared(&sharers, &kib));
        METRIC_SET(js_frame_sharers, sharers);
        METRIC_SET(js_frame_shared_kib, kib);
    }
    METRIC_SET(members_counted, engine_members_json(snap, born, rework, ENGINE_MEMBERS_JSON_MAX, &rework_work));
    METRIC_SET_OBJECT(member_snap_bits, snap);
    METRIC_SET_OBJECT(member_born, born);
    METRIC_SET_OBJECT(member_rework_bits, rework);
    METRIC_SET(member_rework_work, rework_work);
    {
        double restored_value;

        METRIC_SET(restored_credits, flow_credit_restored(&restored_value));
        METRIC_SET(restored_credit_value, (long)restored_value);
        METRIC_SET(rebuilt_credits, flow_credit_rebuilt(&restored_value));
        METRIC_SET(rebuilt_credit_value, (long)restored_value);
    }
    METRIC_SET(row_tables, engine_row_tables(&table_holders));
    METRIC_SET(row_table_holders, table_holders);
    METRIC_SET(paid_lists, engine_paid_lists(&paid_holders));
    METRIC_SET(paid_list_holders, paid_holders);
    {
        int64_t minted;

        METRIC_SET(arms_unminted, flow_arm_nodes(&minted));
        METRIC_SET(arm_nodes_minted, (long)minted);
    }
    METRIC_SET(concolic_records, engine_concolic_records_json(conc, sizeof conc));
    METRIC_SET_OBJECT(concolic_kib, conc);
    METRIC_SET(forks, e.forks);
    METRIC_SET(resumed, ran);
    METRIC_SET(resumed_segs, resumed.segs);
    METRIC_SET(resumed_flows, resumed.flows);
    METRIC_SET(resumed_cands, resumed.cands);
    METRIC_SET(resumed_worlds, resumed.worlds);
    METRIC_SET(resumed_refused, resumed.refused);
    DCHECKF(!resumed.writer_disagrees || (resumed.refused && ran == 0),
            "a residue whose claimed writer disagreed with the host's record was rebuilt (%ld rebuilds, refused "
            "%ld) — cold_resume refuses it whole", (long)ran, resumed.refused);
    METRIC_SET(resumed_writer_disagrees, resumed.writer_disagrees);
    DCHECKF(resumed.build_unstated + resumed.binary_differs + resumed.baseline_differs + resumed.same_build == ran,
            "the resumed residue's build rows sum to %ld against %ld rebuilds — cold_resume decides one per rebuild",
            resumed.build_unstated + resumed.binary_differs + resumed.baseline_differs + resumed.same_build, (long)ran);
    METRIC_SET(resumed_build_unstated, resumed.build_unstated);
    METRIC_SET(resumed_binary_differs, resumed.binary_differs);
    METRIC_SET(resumed_baseline_differs, resumed.baseline_differs);
    METRIC_SET(resumed_same_build, resumed.same_build);
    /* How the residue's members crossed: those it restores, whose stubs are installed as picks reach them
       (`restored` counts the installs so far), and those it replays. */
    DCHECKF(resumed.restored <= resumed.restores_owed && resumed.restores_owed <= resumed.flows + resumed.cands,
            "the resumed residue installed %ld restoring members of %ld it restores, of %ld landed — an install "
            "is of a restoring stub, and a restoring member is a landed one",
            resumed.restored, resumed.restores_owed, resumed.flows + resumed.cands);
    METRIC_SET(resumed_restored, resumed.restores_owed);
    METRIC_SET(resumed_replayed, resumed.flows + resumed.cands - resumed.restores_owed);
    {
        ColdParkCross cross;
        ColdParked parked;

        cold_park_cross(&cross);
        cold_parked(&parked);
        DCHECKF(cross.unstarted + cross.restorable + cross.replays == parked.flows + parked.cands,
                "the cross-session census counted %ld members against %ld flows and candidates parked — "
                "cold_park_flow counts each member it writes once",
                cross.unstarted + cross.restorable + cross.replays, parked.flows + parked.cands);
        METRIC_SET(park_cross_unstarted, cross.unstarted);
        METRIC_SET(park_cross_restorable, cross.restorable);
        METRIC_SET(park_cross_replays, cross.replays);
        METRIC_SET_OBJECT_BUF(park_cross_gaps, &park_gaps);
    }
    METRIC_SET(replay_hits, rp_hits);
    METRIC_SET(replay_left, rp_left);
    METRIC_SET(replay_left_arms, rp_left_arms);
    METRIC_SET(replay_delivered, rp_delivered);
    METRIC_SET(replay_contradicted, rp_contradicted);
    METRIC_SET(branch_asked, rf_asked);
    METRIC_SET(branch_refined, rf_refined);
    METRIC_SET(fork_over_pinned, fk_pinned);
    METRIC_SET(fork_observed, fo_observed);
    METRIC_SET(fork_unobserved, fo_unobserved);
    METRIC_SET(fork_mechanism, fo_mechanism);
    METRIC_SET(orphan_preferred, orph_pref);
    METRIC_SET(orphan_scripts, orph_scripts);
    METRIC_SET(orphan_claims, resumed.orphans);
    METRIC_SET(orphan_claims_met, e.claims_met);
    METRIC_SET(orphan_claims_unmet, e.claims_unmet);
    METRIC_SET(host_asked, e.host_asked);
    METRIC_SET(host_answered, e.host_answered);
    METRIC_SET(host_answers_extra, e.host_answers_extra);
    METRIC_SET(answer_standbys, e.answer_standbys);
    METRIC_SET(answer_standbys_retired, e.answer_standbys_retired);
    METRIC_SET(drive_rows_retired, e.drive_rows_retired);
    METRIC_SET(cands_contradicted, e.cands_contradicted);
    METRIC_SET(cands_measured, e.cands_measured);
    METRIC_SET(perform_exhausted, e.perform_exhausted);
    METRIC_SET(joins_taken, e.joins_taken);
    METRIC_SET(joins_replayed, e.joins_replayed);
    METRIC_SET(host_exhausted, e.host_exhausted);
    METRIC_SET(host_answers_late, e.host_answers_late);
    METRIC_SET(host_answers_refused, e.host_answers_refused);
    METRIC_SET(host_answers_foreclosed, e.host_answers_foreclosed);
    METRIC_SET(host_terminated, e.host_terminated);
    METRIC_SET(reply_asked, pending_index_asked_total());
    METRIC_SET(reply_answered, pending_index_answered_total());
    METRIC_SET(reply_declined, pending_index_declined_total());
    {
        long by_rule = 0;

#define PEND_DECLINE_SET_(id, is_signal, token, metric) \
        METRIC_SET(metric, pending_index_declined_by(PEND_DECLINE_##id)); \
        by_rule += pending_index_declined_by(PEND_DECLINE_##id);
        PEND_DECLINE_RULES(PEND_DECLINE_SET_)
#undef PEND_DECLINE_SET_
        DCHECKF(by_rule == pending_index_declined_total(),
                "the refusals filed by rule sum to %ld and the reply door counted %ld declined records",
                by_rule, pending_index_declined_total());
    }
    METRIC_SET(reply_unaddressed, engine_unaddressed_total());
    METRIC_SET(reply_dropped, pending_index_dropped_total());
    METRIC_SET(reply_outstanding, pending_index_keyed_now());
    METRIC_SET(reply_records, (long)reply_record_last_id());
    METRIC_SET(reply_answers, (long)reply_record_answers());
    METRIC_SET(reply_trail_rows, reply_trail_rows_total());
    METRIC_SET(paged_reqs, e.paged_reqs);
    METRIC_SET(paged_asks, e.paged_asks);
    METRIC_SET(paged_unarmed, e.paged_unarmed);
    METRIC_SET(paged_over, e.paged_over);
    METRIC_SET(paged_floor, e.paged_floor);
    METRIC_SET(paged_shed, e.paged_shed);
    METRIC_SET(paged_sales, e.paged_sales);
    METRIC_SET(paged_reserve, e.paged_reserve);
    METRIC_SET(paged_withdrawn, e.paged_withdrawn);
    METRIC_SET(paged_raised, e.paged_raised);
    METRIC_SET(paged_park_spent, e.paged_park_spent);
    DCHECKF(e.park_moved_segs <= e.chain_spilled,
            "a park's funding moved %ld frozen segments and cow.c counts %ld moved in all — each is one of those",
            e.park_moved_segs, e.chain_spilled);
    METRIC_SET(park_moved_stubs, e.park_moved_stubs);
    METRIC_SET(park_moved_segs, e.park_moved_segs);
    METRIC_SET(park_given_back, e.park_given_back);
    DCHECKF(e.park_shed_stubs <= e.snaps_shed,
            "the stop's park shed %ld written stubs' snapshots and flow.c counts %ld shed in all — each is one of "
            "those", e.park_shed_stubs, e.snaps_shed);
    METRIC_SET(park_shed_stubs, e.park_shed_stubs);
    METRIC_SET(pressure_sold, e.pressure_sold);
    METRIC_SET(pressure_collects, e.pressure_collects);
    METRIC_SET(pressure_slices, e.pressure_slices);
    DCHECKF(e.pressure_batch_free_max <= e.pressure_batch_asks_max,
            "a pressure batch took %ld unpaid reclaims and the most any batch took is %ld — each unpaid one is one "
            "of its batch's", e.pressure_batch_free_max, e.pressure_batch_asks_max);
    METRIC_SET(pressure_batch_asks_max, e.pressure_batch_asks_max);
    METRIC_SET(pressure_batch_free_max, e.pressure_batch_free_max);
    DCHECK(e.rest_compose_attempts >= e.rest_compositions,
           "the census counted fewer composition attempts than compositions — every composition is one attempt "
           "or more");
    METRIC_SET(rest_compositions, e.rest_compositions);
    METRIC_SET(rest_compose_attempts, e.rest_compose_attempts);
    METRIC_SET(rest_compose_attempts_max, e.rest_compose_attempts_max);
    METRIC_SET(rest_refusals, e.rest_refusals);
    engine_rest_refused_json(rest_bits, sizeof rest_bits);
    METRIC_SET_OBJECT(rest_refused_bits, rest_bits);
    METRIC_SET(rest_refused_ask_kib, e.rest_refused_ask_kib);
    METRIC_SET(rest_refused_req_kib, e.rest_refused_req_kib);
    METRIC_SET(rest_refused_mapped_kib, e.rest_refused_mapped_kib);
    METRIC_SET(rest_refused_resident_kib, e.rest_refused_resident_kib);
    METRIC_SET(rest_refused_untouched_kib, e.rest_refused_untouched_kib);
    METRIC_SET(rest_refused_room_kib, e.rest_refused_room_kib);
    METRIC_SET(rest_refused_ceiling_kib, e.rest_refused_ceiling_kib);
    METRIC_SET(rest_refused_frag_kib, e.rest_refused_frag_kib);
    METRIC_SET(ram_limit_kib, e.ram_limit_kib);
    METRIC_SET_OBJECT(ram_limit_source, e.ram_limit_source);
    METRIC_SET(ram_nonheap_kib, e.ram_nonheap_kib);
    METRIC_SET(ram_ceiling_kib, e.ram_ceiling_kib);
    METRIC_SET(pressure_frag_kib, e.pressure_frag_kib);
    METRIC_SET(ram_share, e.ram_share);
    METRIC_SET(preview_asks, pv.asks);
    METRIC_SET(preview_asks_empty, pv.asks_empty);
    METRIC_SET(preview_asks_writable, pv.asks_writable);
    METRIC_SET(preview_asks_with_flows, pv.asks_with_flows);
    METRIC_SET(preview_asks_with_cands, pv.asks_with_cands);
    METRIC_SET(preview_asks_with_deep, pv.asks_with_deep);
    METRIC_SET(preview_asks_with_deep_cands, pv.asks_with_deepcands);
    METRIC_SET(preview_asks_with_worlds, pv.asks_with_worlds);
    METRIC_SET(preview_asks_with_orphans, pv.asks_with_orphans);
    METRIC_SET(preview_asks_with_commits, pv.asks_with_commits);
    METRIC_SET(preview_asks_with_delivers, pv.asks_with_delivers);
    METRIC_SET(preview_asks_after_commit, pv.asks_after_commit);
    METRIC_SET(preview_commit_rows_written, pv.commit_rows_written);
    METRIC_SET(dec_entries, c.dec_entries);
    METRIC_SET(dec_kib, c.dec_bytes / 1024);
    METRIC_SET(head_entries, c.head_entries);
    METRIC_SET(head_kib, c.head_bytes / 1024);
    METRIC_SET(dom_head_entries, c.dom_head_entries);
    METRIC_SET(dom_head_kib, c.dom_head_bytes / 1024);
    METRIC_SET(jobs, c.job_count);
    METRIC_SET(pend, c.pend_count);
    METRIC_SET(pend_ready, c.pend_ready);
    METRIC_SET(stack_empty, c.stack_empty);
    METRIC_SET(can_deliver, c.can_deliver);
    METRIC_SET(pend_kib, c.pend_bytes / 1024);
    METRIC_SET(flow_kib, c.flow_bytes / 1024);
    METRIC_SET(rows_kib, c.rows_bytes / 1024);
    METRIC_SET(misc_kib, c.misc_bytes / 1024);
    {
        LayoutJobHeld lj;

        layout_job_held(&lj);
        METRIC_SET(layout_jobs, (long)lj.jobs);
        METRIC_SET(layout_job_kib, (long)(lj.bytes / 1024));
        METRIC_SET(layout_sheds, lj.sheds);
        METRIC_SET(layout_shed_kib, (long)(lj.shed_bytes / 1024));
        METRIC_SET(layout_shed_placement_kib, (long)(lj.shed_placement_bytes / 1024));
        METRIC_SET(per_flow_kib, (c.dec_bytes + c.head_bytes + c.dom_head_bytes + c.pend_bytes + c.flow_bytes +
                                  c.rows_bytes + c.misc_bytes + (long)lj.bytes) / 1024);
    }
    METRIC_SET(seg_kib, c.seg_bytes / 1024);
    METRIC_SET(dom_seg_kib, c.dom_seg_bytes / 1024);
    METRIC_SET(pin_segs, c.pin_seg_count);
    METRIC_SET(pin_seg_entries, c.pin_seg_entries);
    METRIC_SET(pin_seg_kib, c.pin_seg_bytes / 1024);
    METRIC_SET(dec_segs, c.dec_seg_count);
    METRIC_SET(dec_seg_entries, c.dec_seg_entries);
    METRIC_SET(dec_seg_kib, c.dec_seg_bytes / 1024);
    METRIC_SET(dyn_bodies, c.dyn_count);
    METRIC_SET(dyn_kib, c.dyn_bytes / 1024);
    METRIC_SET(shared_kib, (c.seg_bytes + c.dom_seg_bytes + c.pin_seg_bytes + c.dec_seg_bytes + c.dyn_bytes) / 1024);
    METRIC_SET(steps, r.steps);
    METRIC_SET(step_us, r.step_us);
    METRIC_SET(step_work, r.step_work);
    METRIC_SET(service_work, r.service_work);
    METRIC_SET(residency_work, engine_residency_work());
    METRIC_SET(instance_us, r.instance_us);
    METRIC_SET(loop_us, r.loop_us);
    METRIC_SET(between_slices_us, r.between_slices_us);
    METRIC_SET(slices, r.slices);
    METRIC_SET(pick_digest, r.pick_digest);
    METRIC_SET(stand_series, r.stand_series);
    METRIC_SET(stand_moves, r.stand_moves);
    METRIC_SET(slice_us, r.slice_us);
    METRIC_SET(sched_us, r.sched_us);
    METRIC_SET(slice_overruns, r.slice_overruns);
    METRIC_SET_OBJECT(step_unit_runs, runs);
    {
        ThreadWorkCensus tw;

        thread_work_census(&tw);
        METRIC_SET(tw_banked_units, (long long)tw.banked_units);
        METRIC_SET(tw_charged_units, (long long)tw.charged_units);
        METRIC_SET(tw_discarded_units, (long long)tw.discarded_units);
        {
            JSFlowWorkLedger wl;

            JS_FlowWorkLedgerRead(&wl);
            METRIC_SET(tw_birth_units, (long long)wl.births);
        }
        METRIC_SET(tw_script_parse_bytes_all, (long long)tw.script_parse_bytes_all);
        METRIC_SET(tw_script_parse_spans, tw.spans[THREAD_WORK_SCRIPT_PARSE]);
        METRIC_SET(tw_script_parse_bytes, (long long)tw.bytes[THREAD_WORK_SCRIPT_PARSE]);
        METRIC_SET(tw_script_parse_us, tw.cpu_us[THREAD_WORK_SCRIPT_PARSE]);
        METRIC_SET(tw_regexp_compile_bytes, (long long)JS_RegExpCompileBytesLife());
        METRIC_SET(tw_regexp_compile_rests, (long long)JS_RegExpCompileRestsLife());
        METRIC_SET(tw_script_codegen_input, (long long)JS_FlowCodegenInputLife());
        METRIC_SET(tw_script_codegen_rests, (long long)JS_FlowCodegenRestsLife());
        METRIC_SET(wa_style_change_elements, (long long)style_change_walk_elements_life());
        METRIC_SET(wa_style_change_rests, (long long)style_change_walk_rests_life());
        METRIC_SET(tw_decode_spans, tw.spans[THREAD_WORK_DECODE]);
        METRIC_SET(tw_decode_bytes, (long long)tw.bytes[THREAD_WORK_DECODE]);
        METRIC_SET(tw_decode_us, tw.cpu_us[THREAD_WORK_DECODE]);
        METRIC_SET(tw_html_parse_spans, tw.spans[THREAD_WORK_HTML_PARSE]);
        METRIC_SET(tw_html_parse_bytes, (long long)tw.bytes[THREAD_WORK_HTML_PARSE]);
        METRIC_SET(tw_html_parse_us, tw.cpu_us[THREAD_WORK_HTML_PARSE]);
        METRIC_SET(tw_css_parse_spans, tw.spans[THREAD_WORK_CSS_PARSE]);
        METRIC_SET(tw_css_parse_bytes, (long long)tw.bytes[THREAD_WORK_CSS_PARSE]);
        METRIC_SET(tw_css_parse_us, tw.cpu_us[THREAD_WORK_CSS_PARSE]);
        METRIC_SET(tw_xml_parse_spans, tw.spans[THREAD_WORK_XML_PARSE]);
        METRIC_SET(tw_xml_parse_bytes, (long long)tw.bytes[THREAD_WORK_XML_PARSE]);
        METRIC_SET(tw_xml_parse_us, tw.cpu_us[THREAD_WORK_XML_PARSE]);
        METRIC_SET(tw_intl_spans, tw.spans[THREAD_WORK_INTL]);
        METRIC_SET(tw_intl_bytes, (long long)tw.bytes[THREAD_WORK_INTL]);
        METRIC_SET(tw_intl_us, tw.cpu_us[THREAD_WORK_INTL]);
        METRIC_SET(tw_layout_box_spans, tw.spans[THREAD_WORK_LAYOUT_BOX]);
        METRIC_SET(tw_layout_box_bytes, (long long)tw.bytes[THREAD_WORK_LAYOUT_BOX]);
        METRIC_SET(tw_layout_box_us, tw.cpu_us[THREAD_WORK_LAYOUT_BOX]);
        METRIC_SET(tw_layout_line_input, (long long)tw.charged_input[THREAD_WORK_LAYOUT_LINE]);
        METRIC_SET(tw_selector_match_spans, tw.spans[THREAD_WORK_SELECTOR_MATCH]);
        METRIC_SET(tw_selector_match_bytes, (long long)tw.bytes[THREAD_WORK_SELECTOR_MATCH]);
        METRIC_SET(tw_selector_match_us, tw.cpu_us[THREAD_WORK_SELECTOR_MATCH]);
        METRIC_SET(tw_dom_walk_input, (long long)tw.charged_input[THREAD_WORK_DOM_WALK]);
        METRIC_SET(tw_style_ask_input, (long long)tw.charged_input[THREAD_WORK_STYLE_ASK]);
        METRIC_SET(tw_image_decode_spans, tw.spans[THREAD_WORK_IMAGE_DECODE]);
        METRIC_SET(tw_image_decode_bytes, (long long)tw.bytes[THREAD_WORK_IMAGE_DECODE]);
        METRIC_SET(tw_image_decode_us, tw.cpu_us[THREAD_WORK_IMAGE_DECODE]);
        METRIC_SET(tw_image_made_spans, tw.spans[THREAD_WORK_IMAGE_MADE]);
        METRIC_SET(tw_image_made_bytes, (long long)tw.bytes[THREAD_WORK_IMAGE_MADE]);
        METRIC_SET(tw_image_made_us, tw.cpu_us[THREAD_WORK_IMAGE_MADE]);
        METRIC_SET(tw_text_shape_spans, tw.spans[THREAD_WORK_TEXT_SHAPE]);
        METRIC_SET(tw_text_shape_code_points, (long long)tw.bytes[THREAD_WORK_TEXT_SHAPE]);
        METRIC_SET(tw_text_shape_us, tw.cpu_us[THREAD_WORK_TEXT_SHAPE]);
        METRIC_SET(tw_string_domain_spans, tw.spans[THREAD_WORK_STRING_DOMAIN]);
        METRIC_SET(tw_string_domain_words, (long long)tw.bytes[THREAD_WORK_STRING_DOMAIN]);
        METRIC_SET(tw_string_domain_us, tw.cpu_us[THREAD_WORK_STRING_DOMAIN]);
        METRIC_SET(tw_canvas_raster_input, (long long)tw.charged_input[THREAD_WORK_CANVAS_RASTER]);
        METRIC_SET(tw_box_read_spans, tw.spans[THREAD_WORK_BOX_READ]);
        METRIC_SET(tw_box_read_input, (long long)tw.bytes[THREAD_WORK_BOX_READ]);
        METRIC_SET(tw_box_read_us, tw.cpu_us[THREAD_WORK_BOX_READ]);
        METRIC_SET(tw_header_read_input, (long long)tw.charged_input[THREAD_WORK_HEADER_READ]);
        METRIC_SET(tw_sheet_emit_spans, tw.spans[THREAD_WORK_SHEET_EMIT]);
        METRIC_SET(tw_sheet_emit_rules, (long long)tw.bytes[THREAD_WORK_SHEET_EMIT]);
        METRIC_SET(tw_sheet_emit_us, tw.cpu_us[THREAD_WORK_SHEET_EMIT]);
        METRIC_SET(tw_cssom_build_spans, tw.spans[THREAD_WORK_CSSOM_BUILD]);
        METRIC_SET(tw_cssom_build_bytes, (long long)tw.bytes[THREAD_WORK_CSSOM_BUILD]);
        METRIC_SET(tw_cssom_build_us, tw.cpu_us[THREAD_WORK_CSSOM_BUILD]);
        METRIC_SET(tw_orphan_walk_spans, tw.spans[THREAD_WORK_ORPHAN_WALK]);
        METRIC_SET(tw_orphan_walk_bytes, (long long)tw.bytes[THREAD_WORK_ORPHAN_WALK]);
        METRIC_SET(tw_orphan_walk_us, tw.cpu_us[THREAD_WORK_ORPHAN_WALK]);
    }
    METRIC_SET_OBJECT(step_unit_overruns, over);
    METRIC_SET_OBJECT(step_unit_overrun_seamless_arms, seam);
    METRIC_SET_OBJECT(step_unit_overrun_ask_arms, oask);
    METRIC_SET_OBJECT(step_unit_overrun_gap_arms, ogap);
    METRIC_SET_OBJECT(stretch_pass_widest, swide);
    METRIC_SET_OBJECT(step_widest, engine_step_widest_json());
    METRIC_SET_OBJECT(stretch_pass_overruns, sover);
    METRIC_SET(slice_overrun_asks, r.slice_overrun_asks);
    METRIC_SET(slice_overrun_seamless, r.slice_overrun_seamless);
    METRIC_SET(slice_overrun_gap_work, r.slice_overrun_gap_work);
    METRIC_SET(classic_compiles, r.classic_compiles);
    METRIC_SET(classic_compile_overruns, r.classic_compile_overruns);
    METRIC_SET(classic_compile_again, r.classic_compile_again);
    METRIC_SET(classic_compile_again_bytes, r.classic_compile_again_bytes);
    METRIC_SET(classic_compile_own_decode, r.classic_compile_own_decode);
    METRIC_SET(classic_parse_shared, r.classic_parse_shared);
    METRIC_SET(module_compiles, r.module_compiles);
    METRIC_SET(module_compile_bytes, r.module_compile_bytes);
    METRIC_SET(module_parse_shared, r.module_parse_shared);
    METRIC_SET(compile_paid_work, r.compile_paid_work);
    METRIC_SET(compile_rederived, r.compile_rederived);
    METRIC_SET(classic_compile_resumed, r.classic_compile_resumed);
    METRIC_SET(unit_mid_program, r.unit_mid_program);
    METRIC_SET(unit_parked, r.unit_parked);
    METRIC_SET(unit_checkpoint_owed, r.unit_checkpoint_owed);
    METRIC_SET(unframed_steps_lifetime, r.unframed_steps);
    METRIC_SET(step_reached_rendering_life, r.clock_render_asks);
    METRIC_SET(step_reached_timer_life, r.clock_timer_asks);
    METRIC_SET(step_reached_idle_life, r.clock_idle_asks);
    METRIC_SET(clock_advance_asked_life, adv_asked);
    METRIC_SET(clock_advance_declined_life, adv_declined);
    METRIC_SET(clock_deadline_race_asked_life, adv_raced);
    {
        long init_run, init_rearm;

        timer_init_steps_census(&init_run, &init_rearm);
        DCHECK(init_rearm <= init_run, "more timer re-arms than runs of the timer initialization steps");
        METRIC_SET(timer_init_steps_life, init_run);
        METRIC_SET(timer_init_rearms_life, init_rearm);
    }
    METRIC_SET(timer_holders_framed, c.timer_holders_framed);
    METRIC_SET(timer_holders_unframed, c.timer_holders_unframed);
    METRIC_SET(timer_holders_unread, c.timer_holders_unread);
    METRIC_SET(drives_undispatched, c.drives_undispatched);
    METRIC_SET(drives_undispatched_framed, c.drives_undispatched_framed);
    METRIC_SET(journal_entries, c.journal_entries);
    METRIC_SET(journal_entries_max, c.journal_entries_max);
    METRIC_SET(journal_rows, c.journal_rows);
    METRIC_SET(journal_bytes, c.journal_bytes);
    METRIC_SET(clock_deadline_arrival_race_asked_life, adv_raced_arrival);
    METRIC_SET(out_of_programs, c.out_of_programs);
    METRIC_SET(out_of_programs_unrun, c.out_of_programs_unrun);
    METRIC_SET(out_of_programs_framed, c.out_of_programs_framed);
    METRIC_SET(out_of_programs_at_the_ladder, c.out_of_programs_at_the_ladder);
    METRIC_SET_OBJECT(out_of_programs_at_the_ladder_units, ladder);
    METRIC_SET_OBJECT(step_units, hist);
    METRIC_SET_OBJECT(program_cursors, cursors);
    METRIC_SET_OBJECT(programs_ahead, ahead);
    METRIC_SET_OBJECT_BUF(sale_census, &sale);
    METRIC_SET(ep_assets, ep_assets);
    METRIC_SET(ep_emitted, ep_emitted);
    METRIC_SET(ep_pre_program, ep_pre_program);
    METRIC_SET_OBJECT(ep_doors, doors);
    METRIC_SET_OBJECT(ep_address_class, acls);
    METRIC_SET_OBJECT(ep_witness_class, witness);
    METRIC_SET(ep_asks, ep_asks);
    METRIC_SET(ep_ask_pre_program, ep_ask_pre);
    METRIC_SET(ep_ask_suppressed, ep_ask_sup);
    METRIC_SET(ep_ask_merged, ep_ask_merged);
    METRIC_SET(ep_ask_minted, ep_ask_minted);
    METRIC_SET(ep_ask_merged_pre_program, ep_ask_merged_pre);
    METRIC_SET(ep_ask_origin_finding, ep_ask_origin_finding);
    METRIC_SET(ep_ask_origin_driven, ep_ask_origin_driven);
    /* The edges' and the rungs' rows are spliced after this family's: each text carries its own leading
       comma, and the empty string is a host with no population (solver/endpoint.h, solver/rung_entry.h). */
    json_buf_raw(b, "{");
    metrics_family_members_json(METRIC_FAMILY_COLD, b);
    json_buf_raw(b, edge);
    json_buf_raw(b, xedge);
    json_buf_raw(b, rungs);
    json_buf_raw(b, "}");
    json_buf_free(&sale);
    free(swide);
    free(sover);
    free(cursors);
    free(ahead);
    free(edge);
    free(xedge);
    free(rungs);
    free(doors);
    free(acls);
    free(witness);
    json_buf_free(&park_gaps);
    cold_census_release(&c);
    return !b->lost;
}

/* What the runtime and the C allocator under it hold, every row O(1) but the realm-holder rows: the counts QuickJS keeps where it allocates
   and frees (JS_GetLiveCounts: its allocator's live blocks and bytes, the JS objects, atoms and hashed shapes), the
   child realms navigable.c built, and the C allocator's running total (see result.h). A climbing `allocations`
   with a flat `objects` is memory no JS object owns (atoms, strings, property tables, bytecode); the walk that
   names those owners is JS_ComputeMemoryUsage, O(heap), read once at the session's close in a dev build
   (result_heap_walk_json). `childRealmsMade` (lifetime) and `childRealmsPeak` (high-water) ride beside the live
   `childRealms`: `made == peak` within one sample says no realm was reclaimed (HTML §7.5.10 "Destroying
   documents" step 7's reference drop), `made > peak` says reclamation ran. `stepMachines` and `trampFrames` are
   the two largest things in `mallocBytes` QuickJS cannot name. `childRealmHolders*` and `childRealmsUnheld` are
   solver/realm_holders.h's walk of every member's delta chain, taken while a child realm is live. Kinds: every row is a gauge except
   `childRealmsMade` and the `gc` rows but `gcOwed`, lifetime counts and the only rows that may be differenced,
   and `childRealmsPeak`, a high-water mark. Sized by composef. */
int result_heap_json(JsonBuf *b, JSContext *ctx) {
    JSLiveCounts live;
    JSGCCycleStats gc;
    JSFlowWorkLedger ledger;
    JSRuntime *rt;
    /* Who holds the child realms, taken in one call beside the three counts it explains (see navigable.h).
       Gauges: the identity holds within one sample and none may be differenced. -1 for min and max is the
       empty set, which a live realm's refcount cannot be. */
    int rmin = -1, rmax = -1;
    long rtotal = 0;
    /* Which resident flows' deltas name each realm's Window (solver/realm_holders.h), the same instant. */
    RealmHolders hold;
    /* …and which function took each reference, at the same instant (see core/frame/navigable.h). A map
       keyed by origin, whose keys are discovered data and so cannot be format literals; each value is the
       positional `[min, max, total]`, safe because that triple is fixed here. The rows are composed one at a
       time and spliced, since their number is not known to a format string. */
    NavigableRealmRefSite rsites[NAVIGABLE_REALM_REF_SITES_MAX];
    long rreleased = 0;
    int  rsites_n, ri;
    char *rsites_json;
    /* The C allocator under the JS heap, which JS_ComputeMemoryUsage cannot see (Lexbor arenas, COW deltas, every
       other malloc): its running total, its free rest pages, and its own reading checked against that total
       (solver/c_alloc.h). A flat live total with a climbing arena is fragmentation, not a leak. `null` residue where
       no reading exists. */
    CAllocCensus ca;
    char residue[24];
    /* The world reaches standing (quickjs.h's JS_FlowMarkCensus) and their bytes, beside the orphan takes open,
       which are the flows resting inside a take: gauges of one instant. */
    uint64_t marks, mark_bytes;
    JSOrphanWalkCost walk;

    DCHECK(ctx != NULL, "the heap census was asked for against no realm — every row of it is a walk of ONE "
                        "runtime, so a census with no runtime to walk is a reading of nothing");
    rt = JS_GetRuntime(ctx);
    JS_GetLiveCounts(rt, &live);
    /* The cycle collector's rows (quickjs.h's JSGCCycleStats, engine.h's engine_gc_slices): work, steps,
       restarted trials, finished collections, objects freed as cycles, the scheduler's collector slices and their
       thread time on the pricing clock; `gcOwed` is 1 while a collection is owed or standing. The three `StepMax`
       rows are the largest step of each phase in the collector's unit, `gcObjectWorkMax` the largest visit of
       one object, which a step can exceed its budget by, and `gcSliceWorkMax` the largest slice in
       engine work. `gcSaleBatches` counts the batches RAM pressure sold a member in.
       `gcCollections` counts whole-heap collections; `gcScoped` the collections over one release scope's
       neighbourhood, `gcScopedWork` their work, `gcScopedJoined` the JS objects their trials joined and
       `gcScopedLive` the JS objects live when each was seeded. `gcBirths` counts the births a crossing is counted from, and
       `gcInput` the JS objects live at the begin of each whole-heap collection answering one, summed; `gcBirthWork`
       is the engine work those births retired as their share of the collector's (quickjs.h's JSFlowWorkLedger). */
    JS_GCCycleStats(rt, &gc);
    JS_FlowWorkLedgerRead(&ledger);
    JS_FlowMarkCensus(rt, &marks, &mark_bytes);
    walk = JS_OrphanWalkCost(rt);
    navigable_realm_refs(NULL, &rmin, &rmax, &rtotal);   /* `live` is navigable_realm_count() one line down */
    if (!realm_holders_census(&hold)) {
        json_buf_lose(b);   /* refused at the RAM floor: an absent census, which the caller's loop answers */
        return 0;
    }
    rsites_n = navigable_realm_ref_sites(rsites, NAVIGABLE_REALM_REF_SITES_MAX, &rreleased);
    /* `null` for a build that watches no references, never `[]`: an empty array is a run holding no live
       realm, the opposite fact. */
    c_alloc_census(&ca);
    if (ca.residue < 0) snprintf(residue, sizeof residue, "null");
    else                snprintf(residue, sizeof residue, "%lld", ca.residue);
    {
        /* At most NAVIGABLE_REALM_REF_SITES_MAX rows, so one small block. */
        JsonBuf rs = JSON_BUF_AT_REST;

        json_buf_raw(&rs, rsites_n < 0 ? "null" : "{");
        for (ri = 0; ri < rsites_n; ri++) {
            /* The origin is the engine's own `__func__`, emitted unescaped; the DCHECK makes that an assertion. */
            DCHECK(rsites[ri].site != NULL && strcspn(rsites[ri].site, "\"\\") == strlen(rsites[ri].site),
                   "a realm's reference origin is not a plain identifier — the origins are the engine's own "
                   "function names, so a quotation mark or a backslash here is a row that came from somewhere "
                   "else and would close this census's JSON string in the middle of a key");
            json_buf_printf(&rs, "%s\"%s\":[%d,%d,%lld]", ri ? "," : "", rsites[ri].site, rsites[ri].min,
                            rsites[ri].max, (long long)rsites[ri].total);
        }
        if (rsites_n >= 0) json_buf_raw(&rs, "}");
        rsites_json = json_buf_take(&rs);
    }
    if (!rsites_json) { json_buf_lose(b); return 0; }
    /* The spliced rows are this function's and die here. */
    json_buf_printf(b,
                 "{\"allocations\":%lld,\"mallocBytes\":%lld,\"atoms\":%lld,\"objects\":%lld,"
                 "\"shapes\":%lld,\"childRealms\":%d,"
                 "\"childRealmsMade\":%d,\"childRealmsPeak\":%d,\"destroyStep9Releases\":%lld,"
                 "\"childRealmRefsMin\":%d,\"childRealmRefsMax\":%d,\"childRealmRefsTotal\":%lld,"
                 "\"childRealmRefsReleased\":%lld,\"childRealmRefSites\":%s,"
                 "\"childRealmHoldersMin\":%d,\"childRealmHoldersMax\":%d,\"childRealmHoldersTotal\":%lld,"
                 "\"childRealmsUnheld\":%d,\"childRealmsUnheldRooted\":%d,\"childRealmUnheldOutsideRefs\":%lld,"
                 "\"stepMachines\":%d,\"trampFrames\":%d,"
                 "\"cLiveKiB\":%lld,\"arenaKiB\":%lld,\"pagePoolKiB\":%lld,\"cResidueBytes\":%s,"
                 "\"gcWork\":%llu,\"gcSteps\":%llu,\"gcRestarts\":%llu,\"gcCollections\":%llu,"
                 "\"gcFreed\":%llu,\"gcSlices\":%lld,\"gcUs\":%lld,\"gcOwed\":%d,"
                 "\"gcObjectWorkMax\":%llu,"
                 "\"gcDecrefStepMax\":%llu,\"gcScanStepMax\":%llu,\"gcFreeStepMax\":%llu,"
                 "\"gcSliceWorkMax\":%lld,\"gcSaleBatches\":%lld,"
                 "\"gcScoped\":%llu,\"gcScopedWork\":%llu,\"gcScopedJoined\":%llu,\"gcScopedLive\":%llu,"
                 "\"gcBirths\":%llu,\"gcInput\":%llu,\"gcBirthWork\":%llu,"
                 "\"worldReaches\":%llu,\"worldReachKiB\":%llu,\"orphanTakesOpen\":%llu}",
                 (long long)live.malloc_count, (long long)live.malloc_size, (long long)live.atoms,
                 (long long)live.objects, (long long)live.hashed_shapes,
                 navigable_realm_count(), navigable_realm_made(), navigable_realm_peak(),
                 (long long)window_proxy_destroy_releases(),
                 rmin, rmax, (long long)rtotal, (long long)rreleased, rsites_json,
                 hold.min, hold.max, (long long)hold.total, hold.unheld, hold.unheld_rooted,
                 (long long)hold.unheld_outside,
                 JS_StepMachineCount(rt), JS_TrampFrameCount(rt),
                 (long long)c_alloc_live() / 1024, (long long)ca.arena / 1024, (long long)ca.page_pool / 1024, residue,
                 (unsigned long long)gc.work, (unsigned long long)gc.steps, (unsigned long long)gc.restarts,
                 (unsigned long long)gc.collections, (unsigned long long)gc.freed, engine_gc_slices(),
                 engine_gc_us(), (int)JS_GCOwed(rt),
                 (unsigned long long)gc.object_work_max,
                 (unsigned long long)gc.decref_step_max, (unsigned long long)gc.scan_step_max,
                 (unsigned long long)gc.free_step_max, engine_gc_slice_work_max(),
                 engine_gc_sale_batches(),
                 (unsigned long long)gc.scoped, (unsigned long long)gc.scoped_work,
                 (unsigned long long)gc.scoped_joined, (unsigned long long)gc.scoped_live,
                 (unsigned long long)gc.births_life, (unsigned long long)gc.input,
                 (unsigned long long)ledger.births,
                 (unsigned long long)marks, (unsigned long long)mark_bytes / 1024,
                 (unsigned long long)walk.open);
    free(rsites_json);
    return !b->lost;
}

#if APICLIENT_DEV
char *result_heap_walk_json(JSContext *ctx) {
    JSMemoryUsage mem;
    JSRuntime *rt;

    DCHECK(ctx != NULL, "the heap walk was asked for against no realm");
    rt = JS_GetRuntime(ctx);
    JS_ComputeMemoryUsage(rt, &mem);
    DCHECKF(JS_LiveCountsAgree(rt, &mem),
            "the runtime's running count of JS objects disagrees with its own heap walk (%lld walked) — an object "
            "was created or freed past add_gc_object or free_object, so every census's `objects` row is off",
            (long long)mem.obj_count);
    return composef("{\"strings\":%lld,\"props\":%lld,\"funcs\":%lld,\"funcCode\":%lld,\"arrays\":%lld,"
                    "\"miscBytes\":%lld,\"miscParts\":%lld,\"objBytes\":%lld,\"propBytes\":%lld,"
                    "\"shapeBytes\":%lld,\"strBytes\":%lld,\"atomBytes\":%lld,\"funcBytes\":%lld,"
                    "\"arrayElemBytes\":%lld,\"unattributed\":%lld}",
                    (long long)mem.str_count, (long long)mem.prop_count, (long long)mem.js_func_count,
                    (long long)mem.js_func_code_size, (long long)mem.array_count,
                    (long long)mem.memory_used_size, (long long)mem.memory_used_count,
                    (long long)mem.obj_size, (long long)mem.prop_size, (long long)mem.shape_size,
                    (long long)mem.str_size, (long long)mem.atom_size, (long long)mem.js_func_size,
                    (long long)mem.fast_array_elements * (long long)sizeof(JSValue),
                    (long long)mem.malloc_size - (long long)mem.memory_used_size);
}
#endif

/* One attempt of result_json_at_rest's composition (engine_compose_at_rest's `compose`). */
typedef struct {
    JSContext *ctx;
    const ResultCensus *c;   /* borrowed until an attempt is refused */
    JsonBuf *doc;
    ResultRows rows;
} ResultAtRest;

static int result_compose_at_rest(void *arg) {
    ResultAtRest *r = arg;

    *r->doc = (JsonBuf)JSON_BUF_AT_REST;
    if (result_json_census(r->doc, r->ctx, r->c, r->rows)) return 1;
    /* A sale changes the frontier the borrowed census describes, so a retry composes its own. */
    r->c = NULL;
    return 0;
}

/* See result.h. Every row of one document describes one instant, so the composition never sells mid-walk; `need`
   is the last fitted composition's span. */
int result_json_at_rest(JsonBuf *doc, JSContext *ctx, const ResultCensus *c, ResultRows rows) {
    static size_t need;
    ResultAtRest r = { ctx, c, doc, rows };

    DCHECK(doc->head == NULL && doc->n == 0, "a result document was composed into a buffer that holds bytes");
    return engine_compose_at_rest(result_compose_at_rest, &r, &need);
}

void result_census_free(ResultCensus *c) {
    json_buf_free(&c->swap); json_buf_free(&c->cold); json_buf_free(&c->heap); json_buf_free(&c->wfq);
    json_buf_free(&c->fork_at);
}

/* The composition, and nothing else. Each surface serializes itself — endpoint.c walks its deduped endpoints,
   solve.c its fire-verified sinks — and this only decides that they are one document and what it is called,
   so no host assembles structure again. Each member is composed into its own buffer and copied in a page at a
   time, so no member is flattened. */
int result_json_census(JsonBuf *doc, JSContext *ctx, const ResultCensus *c, ResultRows rows) {
    JsonBuf eps = JSON_BUF_AT_REST;
    JsonBuf sinks = JSON_BUF_AT_REST;
    JsonBuf refires = JSON_BUF_AT_REST;
    /* The routed posts this sender made whose messages held unknowns (solver/post_index.h). */
    JsonBuf posts = JSON_BUF_AT_REST;
    /* The environment this instance ran under (solver/env_record.h), which a host hands a later instance. */
    JsonBuf env = JSON_BUF_AT_REST;
    /* What the person's world observed, for the differential oracle (solver/observed_world.h); null elsewhere. */
    JsonBuf observed = JSON_BUF_AT_REST;
    JsonBuf errs = JSON_BUF_AT_REST;
    /* …and the ones this engine took back (see errs_json_array). Kept apart from `pageErrors`: a page that
       raised nothing and one that handled everything it raised are different pages. */
    JsonBuf errsRetracted = JSON_BUF_AT_REST;
    /* …and the ones this engine minted itself: orthogonal to those two, so a message here is also in exactly
       one of them. errs_json_array states the three facts. */
    JsonBuf errsExplored = JSON_BUF_AT_REST;
    /* The ordering, on the one surface that crosses the ABI — see result.h. Composed here rather than by a host
       so the production entry carries it. */
    JsonBuf wfq = JSON_BUF_AT_REST;
    /* …and what the frontier is made of, what the runtime holds, and what a context switch costs (see
       result.h); `decide.c`'s table joins them as the same question one level down — which predicate grows
       the frontier. Borrowed from `c` when the host has just composed them for its census lines, since each is
       a walk of the frontier and the two consumers are one instant. */
    JsonBuf cold = JSON_BUF_AT_REST;
    JsonBuf heap = JSON_BUF_AT_REST;
    JsonBuf swap = JSON_BUF_AT_REST;
    JsonBuf forkAt = JSON_BUF_AT_REST;
    /* …and what the document asked a standard for that this realm did not answer. An unbuilt API a page
       feature-detects answers `undefined`, so every endpoint and sink behind that guard is unreachable with
       nothing else saying so. Emitted on every document, including ones with no rows, because the run that
       finds nothing is the one whose reasons are wanted. solver/absent.c states the population, denominator,
       kinds and identity. */
    JsonBuf absent = JSON_BUF_AT_REST, splits = JSON_BUF_AT_REST, left = JSON_BUF_AT_REST;
    /* …and what the order was denominated in: solver/quantum.h's composer, a property of the host, without
       which two `_wfq` orderings are not comparable (see result.h). */
    JsonBuf quantum = JSON_BUF_AT_REST;
    /* …and what this instance's emissions were worth against the product (solver/novelty.h): the credit census,
       and every identity it filed, which is how the trusted zone's known set grows. */
    JsonBuf novelty = JSON_BUF_AT_REST;
    /* …and the unbuilt code this instance crossed (solver/gap_report.h). Emitted on every document, an empty
       list included, since an absent field and a run that crossed none are different statements. */
    JsonBuf gaps = JSON_BUF_AT_REST, pageRun = JSON_BUF_AT_REST;
    /* …and what the records' paths assumed, which they name by number (solver/endpoint.h). */
    JsonBuf facts = JSON_BUF_AT_REST, sets = JSON_BUF_AT_REST;
    /* …and the name and place of each driven function a record's value names (solver/driven_function.h). */
    JsonBuf driven = JSON_BUF_AT_REST;
    SourceCutCensus cuts = source_cut_census();
    /* No `probeResults` surface: a probe answer is the reply to a deliberately malformed request, which this
       engine cannot make (its only network edge is the pending register, and the host performs a GET through
       the zone). Nothing about a probe crosses this seam. */
    int ok = 1;
    ok &= endpoint_json_array(&eps);
    endpoint_facts_json(&facts);
    endpoint_sets_json(&sets);
    ok &= !facts.lost && !sets.lost;
    ok &= solve_json_array(&sinks, ctx);
    ok &= solve_refires_json(&refires);
    ok &= post_index_json(&posts);
    ok &= env_record_json(&env);
    ok &= observed_world_json(&observed);
    ok &= errs_json_array(&errs, ERRS_STANDING);
    ok &= errs_json_array(&errsRetracted, ERRS_RETRACTED);
    ok &= errs_json_array(&errsExplored, ERRS_EXPLORED);
    DCHECK(rows == RESULT_WHOLE || rows == RESULT_SURFACE, "a result document was asked for an unnamed row set");
    DCHECK(rows == RESULT_WHOLE || c == NULL,
           "a surface document was handed a borrowed census — it states the three frontier walks as null, so the "
           "census its caller composed would be discarded unread");
    if (rows == RESULT_SURFACE) {
        json_buf_raw(&wfq, "null");
        json_buf_raw(&cold, "null");
        json_buf_raw(&heap, "null");
        ok &= !wfq.lost && !cold.lost && !heap.lost;
    } else if (!c) {
        ok &= result_wfq_json(&wfq);
        ok &= result_cold_json(&cold);
        ok &= result_heap_json(&heap, ctx);
    }
    if (!c) ok &= result_swap_json(&swap);
    if (!c) ok &= decide_fork_json(&forkAt);
    ok &= absent_json(&absent) & decide_observed_splits_json(&splits) & decide_observed_left_json(&left);
    ok &= quantum_json(&quantum);
    ok &= novelty_json(&novelty);
    ok &= gap_report_json(&gaps);
    engine_page_run_json(&pageRun);
    ok &= !pageRun.lost;
    if (ok) ok &= driven_functions_json(&driven, (const JsonBuf *const[]){ &eps, &facts, &sinks, &posts }, 4);
    /* The census objects, borrowed from `c` when the host has just composed them for its census lines. */
    const JsonBuf *wfqp = c ? &c->wfq : &wfq;
    const JsonBuf *coldp = c ? &c->cold : &cold;
    const JsonBuf *heapp = c ? &c->heap : &heap;
    const JsonBuf *swapp = c ? &c->swap : &swap;
    const JsonBuf *forkAtp = c ? &c->fork_at : &forkAt;

    if (!ok) {
        json_buf_free(&facts); json_buf_free(&sets);
        json_buf_free(&eps); json_buf_free(&sinks); json_buf_free(&refires); json_buf_free(&posts); json_buf_free(&errs);
        json_buf_free(&env); json_buf_free(&observed);
        json_buf_free(&errsRetracted); json_buf_free(&errsExplored); json_buf_free(&wfq); json_buf_free(&cold);
        json_buf_free(&heap); json_buf_free(&swap); json_buf_free(&forkAt); json_buf_free(&absent); json_buf_free(&splits); json_buf_free(&left);
        json_buf_free(&quantum); json_buf_free(&novelty); json_buf_free(&gaps); json_buf_free(&pageRun); json_buf_free(&driven);
        json_buf_lose(doc);
        return 0;
    }
    /* Sized by composef (solver/compose.h), so a field added below needs no count, slack or margin. The fit is
       measured in every build, on the same argument list, so release is right for the same reason dev is. */
    /* The park document rides the result, since it is what this engine has left to say about a page it did not
       finish. "[]" — the ordinary case — says this engine drained rather than paged out, which is what makes
       the host delete the origin's cold entry instead of resuming a stale residue. */
    {
        /* The three cost numbers together: a switch count alone cannot say whether a slower run grew its frontier
           or the work inside each flow, which need opposite fixes. And what the cross-instance seam did. */
        /* Held and made are two numbers. `_worldSegmentsHeld` is the live table (`world_segments_held`, lowered
           by world_release on a sender's flow death); `_worldSegmentsMade` is `world_segment_stats`' cumulative
           history, lowered only by world_segment_counts_reset. Together, as cold.c's park hook also prints them:
           held far below made is a seam that materialized and released. `world_segments_held`'s own DCHECK (a
           table larger than its history) rides along. */
        int held = world_segments_held(), made = 0, segf = 0;
        /* …and why the security array is the length it is: solver/metrics/scensus.def's rows, spliced at the
           top level, and the schema that declares them, which a reader takes the row set and kinds from. On
           the document because the renderer does not tee stdout. */
        JsonBuf scensus = JSON_BUF_AT_REST;
        /* …and core/layout/layout_job.h's census, solver/metrics/layout.def's rows, spliced the same way. */
        JsonBuf layoutm = JSON_BUF_AT_REST;
        /* …and solver/metrics/concolic.def's asks of unknown input, spliced the same way. */
        JsonBuf concolicm = JSON_BUF_AT_REST;
        JsonBuf schema = JSON_BUF_AT_REST;
        /* …and what this instance did with the records a peer sent it — see engine.h for why the pair travels
           together and why a host's routed count is not comparable to a page's handler invocations. */
        long routedDelivered = 0, routedRefused = 0, routedZeroDelivery = 0;
        long parkFunded = 0, parkUnfunded = 0;   /* the park's member writes, by whether the sale's block funded them */
        /* …and whether the uncalled-code surface ran at all: solver/engine.h's orphan census. `_orphansAsked`
           tells "this bundle ships no uncalled code" from "no flow reached the end of its own work". A zero has
           two more readings: the walk found nothing, or the session is non-forking and returns at the ask's
           gate before the counter moves (engine_session_forks tells it apart). The only host composing this
           document begins its sessions forking, so that reading cannot arise here; a host that begins
           non-forking owes the regime beside the pair. */
        long orphansDriven = 0, orphansAsked = 0;
        /* …and which exit each ask took, read at the same instant as the pair, since the four terms of one
           equality may not come from two moments. See solver/engine.h's `EngineOrphanExits`. */
        EngineOrphanExits orphanExits;
        /* …and the gate those asks passed, read at the same instant. */
        EngineOrphanGateCensus gate;
        JSOrphanWalkCost orphanWalk;
        WorldAncestryCensus ancestry;
        /* …and what became of the tasks those deliveries queued: a listener running fewer times than delivered
           covers "the spec declined it" (§9.3.3 step 8.1), "no Document left to fire at" (§7.5.10 step 5) and
           "the scheduler lost the task", and only the last is a defect. */
        long routedEnds[ROUTED_TASK_END_N];
        /* The render's geometry census, read once into a local so the rows a reader divides share one moment. */
        FlowPlacementCensus place;
        /* …and what the run spent on the cascade, into a local for the same reason. This is these counters' only
           reader on a path the product takes; core/css/css_cascade_pass.h states each row. */
        CssCascadePassCensus casc;

        flow_placement_census(&place);
        css_cascade_pass_census(&casc);
        world_segment_stats(&made, &segf);
        engine_routed_census(&routedDelivered, &routedRefused, &routedZeroDelivery);
        engine_orphan_census(&orphansDriven, &orphansAsked);
        gate = engine_orphan_gate_census();
        orphanExits = engine_orphan_exits();
        orphanWalk = JS_OrphanWalkCost(JS_GetRuntime(ctx));
        engine_park_fund_census(&parkFunded, &parkUnfunded);
        ancestry = world_ancestry_census();
        /* The orphan exits partition the asks: the memo, an empty walk, a take, and a walk that is still resting
           (`open`) or was freed before it ended (`abandoned`). Asserted here, where the terms are in one hand
           (engine.c asserts it again at engine_step_unit_runs). */
        DCHECK((uint64_t)(orphanExits.memo + orphanExits.empty + orphanExits.took) + orphanWalk.abandoned +
                   orphanWalk.open == (uint64_t)orphansAsked,
               "the orphan surface's exits do not account for every ask this document is about to publish — "
               "the total is raised at engine_orphan_seed's entry past the forking gate and each part at "
               "exactly one of its exits, so a difference is an exit that records nothing");
        /* Each ask the memo did not answer had one source: the path's list, a walk of its own or a kept walk. */
        DCHECK(orphanWalk.walks + orphanWalk.listed + orphanWalk.kept ==
                   (uint64_t)(orphanExits.empty + orphanExits.took) + orphanWalk.abandoned + orphanWalk.open,
               "the orphan asks answered by a list, a walk or a kept walk are not the asks the memo passed on — an "
               "ask read two sources or none");
        /* A nest take is a take: the walk counts it where its visitor records the enclosing closure. */
        DCHECKF(orphanWalk.nest_takes <= (uint64_t)orphanExits.took,
                "the orphan walk reports %llu takes through an enclosing closure against %ld takes",
                (unsigned long long)orphanWalk.nest_takes, orphanExits.took);
        engine_routed_task_census(routedEnds);
        /* A text the allocator refused makes the document absent, which the caller's composition at rest funds. */
        metrics_family_members_json(METRIC_FAMILY_SCENSUS, &scensus);
        metrics_family_members_json(METRIC_FAMILY_LAYOUT, &layoutm);
        metrics_family_members_json(METRIC_FAMILY_CONCOLIC, &concolicm);
        metrics_schema_json(&schema);
        {
            const JsonBuf *const pieces[] = { &facts, &sets, &eps, &sinks, &refires, &errs, &errsRetracted,
                                              &errsExplored, &posts, &env,
                                              &observed, &driven, &gaps, &pageRun,
                                              &scensus, &layoutm, &concolicm, &schema, wfqp, coldp, heapp, swapp, forkAtp,
                                              &absent, &splits, &left, &novelty, &quantum };
        json_buf_printf_pieces(doc, pieces, sizeof pieces / sizeof *pieces, "{\"facts\":%s,\"sets\":%s,\"fetchCallSites\":%s,"
                             "\"securitySinks\":%s,"
                             /* …and the re-fires of recipes this instance was handed (solve_refires_json). */
                             "\"securityRefires\":%s,\"pageErrors\":%s,"
                             /* The ones this engine named and then took back — beside `pageErrors` because the two
                                are disjoint and read together; errs_json_array states the three facts they keep
                                apart. */
                             "\"pageErrorsRetracted\":%s,"
                             /* …and the ones this engine minted: orthogonal to the pair above, so a message here
                                is also in exactly one of them and a consumer renders it once, under the context
                                this array decides. */
                             "\"pageErrorsExplored\":%s,"
                             "\"routedPosts\":%s,"
                             "\"environment\":%s,"
                             "\"observedWorld\":%s,"
                             "\"drivenFunctions\":%s,"
                             "\"_instanceGaps\":%s,\"pageRun\":%s,"
                             /* `_switches` is not `_unitsDone`'s denominator. A switch is counted only where the
                                pick returns a different member (engine.c, beside flow_credit_pick); a unit at
                                every entry into flow_step, so `_unitsDone / _switches` can exceed 1. The
                                denominator is `steps` in result_cold_json's `engine_step_unit_runs` block, the
                                total solver/engine.h's `unit_mid_program` partition is asserted against; it is not
                                re-emitted here, because one number spelled twice in one document drifts. */
                             "\"_switches\":%d,\"_flows\":%ld,\"_candidates\":%d,"
                             "\"_jobsQueued\":%ld,\"_jobsRun\":%ld,\"_unitsDone\":%ld,"
                             "\"_worldSegmentsHeld\":%d,\"_worldSegmentsMade\":%d,"
                             "\"_worldSegmentsForked\":%d,"
                             "\"_routedDelivered\":%ld,\"_routedRefused\":%ld,"
                             /* …and the one of the three about a record rather than an attachment — see
                                solver/engine.h. Emitted only with the pair: alone, the pair invites comparing a
                                host's routed count with a sum of attachments, which assumes the receiver has one
                                timeline. A gauge: it rises on arrival and falls when a timeline admits the record,
                                so it is a backlog until the receiver drains to a stall, and a loss only after. */
                             "\"_routedZeroDelivery\":%ld,"
                             /* Arrivals refused for their peer marks word, before any timeline (engine.h). */
                             "\"_peerMarksRefused\":%ld,"
                             /* …and for a world vector none world_serialize writes, world-gone notices included. */
                             "\"_peerVectorsRefused\":%ld,"
                             "\"_routedTasksFired\":%ld,\"_routedTasksTargetOrigin\":%ld,"
                             "\"_routedTasksTargetGone\":%ld,\"_routedTasksThrew\":%ld,"
                             "\"_routedTasksRetracted\":%ld,"
                             "%s,%s,%s,\"_metricsSchema\":%s,"
                             /* …and the frontier's order at composition — result.h says why it rides here and what
                                its two shapes mean. One nested object, because its rows are mostly readings of an
                                instant. The nesting separates subsystems, never kinds. Every `_`-prefixed sibling
                                above is a lifetime count of events except `_worldSegmentsHeld` and
                                `_routedZeroDelivery`, which are gauges; `_worldSegmentsMade` is the former's
                                lifetime half, and the latter is read only at a drained receiver. The key is not
                                renamed because its consumers assert it (engine/solvergate.mjs, engine/route.mjs).
                                "Lifetime" means this agent's: solve_init, world_registry_free and
                                solver_agent_free (which releases the metrics block) zero the resettable rows,
                                each once per agent on every host; the rest are reset by nothing. So the totals
                                are the agent cluster's: a second document taken through `qjs_join` calls none
                                of those inits, and a same-origin frame's reads sum into the root's. A second
                                call site of those inits within one agent would show as a row falling between
                                two `qjs_result` calls of one instance. */
                             "\"_orphansDriven\":%ld,\"_orphansAsked\":%ld,"
                             /* …and which exit each ask took. `_orphanAskMemo` is an ask the generation cache
                                answered with no walk; `_orphanAskEmpty` a walk that found nothing, a fact about
                                the heap rather than the bundle (engine_orphan_seed's residual). They sum with
                                `_orphanAskTook` to `_orphansAsked`, asserted above. A low `memo` with a high
                                `took` is priced by `_orphanWalks`: a list or a kept walk answers most takes. */
                             "\"_orphanAskMemo\":%ld,\"_orphanAskEmpty\":%ld,\"_orphanAskTook\":%ld,"
                             /* …and which arm of the orphan rungs' gate decided each of its asks (engine.h's
                                EngineOrphanGateCensus); the arms sum to `asks`, asserted at the accessor. */
                             "\"_orphanGate\":{\"asks\":%ld,\"none\":%ld,\"program\":%ld,"
                             "\"reaction\":%ld,\"uninspected\":%ld},"
                             /* …and what those walks cost, with both denominators. `_orphanWalkEntries /
                                _orphanWalks` is the mean object-list length one take reads.
                                `_orphanWalkFullCandidates / _orphanWalksFull` is the mean candidate population
                                over the walks that ended, each having reached its world; a walk freed before it
                                ended saw a prefix. That population is what separates the two readings of
                                `_orphansDriven: 0` — no uncalled code shipped, or a frontier that never reached
                                the question (engine_orphan_seed's residual). */
                             "\"_orphanWalks\":%llu,\"_orphanWalkEntries\":%llu,"
                             "\"_orphanWalksFull\":%llu,\"_orphanWalkFullCandidates\":%llu,"
                             /* …and the entries the running timeline could see, the walk's charged input; the
                                rest of `_orphanWalkEntries` is other timelines' closures. Then what the minted
                                table's ancestry question cost every caller (world.h's WorldAncestryCensus):
                                `_worldAncestrySteps / _worldAncestryAsks` is the mean chain one question walks
                                and `_worldAncestryStepsMax` the longest, read against `_worldDepthMax`. */
                             "\"_orphanWalkVisible\":%llu,"
                             /* …and the asks whose walk was freed first or rests now (a gauge); the objects every
                                walk's reach of its flow's world marked; the constants read under reached enclosing
                                closures that ran, and the takes that handed a body over through one
                                (JS_OrphanNestClosure) or handed over a further closure of a body that ran or was
                                taken, both subsets of `_orphanAskTook`; and the takes a path's list of held
                                closures answered, and the asks a walk answered past its first. */
                             "\"_orphanWalksAbandoned\":%llu,\"_orphanWalksOpen\":%llu,"
                             "\"_orphanWalkReached\":%llu,"
                             "\"_orphanWalkNestRead\":%llu,\"_orphanNestTakes\":%llu,\"_orphanMoreTakes\":%llu,"
                             "\"_orphanListTakes\":%llu,\"_orphanWalkKept\":%llu,"
                             "\"_worldAncestryAsks\":%llu,\"_worldAncestrySteps\":%llu,"
                             "\"_worldAncestryStepsMax\":%u,\"_worldDepthMax\":%u,"
                             "\"_wfq\":%s,"
                             /* The subsystem censuses, each one nested object for `_wfq`'s reason; a reader
                                compares within a census, never across (result.h). The nesting does not state any
                                row's kind — `_cold` carries many lifetime counts — so each composer states its own
                                grouping: see result_cold_json, result_heap_json and result_swap_json. */
                             "\"_cold\":%s,\"_heap\":%s,\"_swap\":%s,\"_forkAt\":%s,"
                             /* …and the names a standard owns that this realm answered with silence, a fifth
                                nested object. Lifetime counts zeroed with the published-namespace registry at the
                                agent's release; solver/absent.c states that at its composer. */
                             "\"_absent\":%s,"
                             /* …and the values with no example the page's own run split over (solver/decide.h). */
                             "\"_observedSplits\":%s,"
                             "\"_observedLeft\":%s,"
                             /* …and what the render spent on geometry: lifetime counters of this agent, every one
                                differenceable. `childTopAsks` counts asks for a box's position under CSS 2.1
                                §9.4.1 "Block formatting contexts", `childTopServed` those
                                core/layout/flow_placement.h served from a layout job's record,
                                `childTopWalks` those that ran §9.4.1's walk over the container's whole child list;
                                the three close, asserted there. A `childTopWalks` growing with the square of a
                                container's children is one layout per box. `placements / childTopWalks` is what
                                one walk pays for. `origin*` is CSS 2 §8.1 "Box
                                dimensions"' border-box origin, derived from the containing block's (§10.1 second
                                case), in or out of a render; read `originDerived` against a document's depth.
                                Each `*Asks == *Served + *Derived` closes and is asserted. */
                             "\"_layout\":{\"childTopAsks\":%lld,\"childTopServed\":%lld,"
                             "\"childTopWalks\":%lld,\"placements\":%lld,"
                             "\"originAsks\":%lld,\"originServed\":%lld,\"originDerived\":%lld},"
                             /* What the run spent on css-cascade-5 §4.2 "Cascaded Values".
                                core/css/css_cascade_pass.h states the two shapes that compound: §7.2 inheritance
                                makes an inherited read climb, and css-logical-1 §4 makes two inherited properties
                                a prerequisite of every box-side cascade. All six are lifetime counts, so the
                                suffix says so; the record's live size is not among them because it could not be.
                                `asksLife == servedLife + resolvedLife` is asserted by css_cascade_pass_census
                                before copying, and the `computed*` three close the same way for the computed
                                value. The record is a layout job's, so `servedLife` counts answers reused inside
                                one job: a driven one (`scrollIntoView`, a paint) or a drive of the synchronous
                                one. */
                             "\"_cascade\":{\"asksLife\":%lld,\"servedLife\":%lld,"
                             "\"resolvedLife\":%lld,\"computedAsksLife\":%lld,"
                             "\"computedServedLife\":%lld,\"computedResolvedLife\":%lld},"
                             /* …and what all of the above was denominated in: a property of the host that decides
                                whether two of these documents may be compared at all. result.h and
                                solver/quantum.h state the argument; nothing in this file composes it. */
                             /* The time-travel points (solver/source_cut.h): snapshots taken before a first source
                                read, asks withdrawn unparked, snapshots shed, candidates forked off one, cuts a
                                search held, the most held at once, and records an arm delivered where its path
                                did; the work retired at the first finding (solve_first_fire_work, -1 before
                                one), and in the whole session. */
                             "\"_sourceCuts\":{\"taken\":%ld,\"unparked\":%ld,\"shed\":%ld,\"armsSeeded\":%ld,"
                             "\"served\":%ld,\"heldPeak\":%ld,\"holdsMet\":%ld},"
                             "\"_firstFireWork\":%lld,\"_workRetired\":%lld,"
                             "\"_novelty\":%s,"
                             "\"_quantum\":%s,\"_parkRecords\":%ld,\"_parkBytes\":%lld,\"_parkLeft\":%ld,\"_parkMembers\":%ld,\"_parkBlocksSpilled\":%ld,"
                             "\"_parkFunded\":%ld,\"_parkUnfunded\":%ld,\"_parkWhy\":\"%s\"}",
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     engine_switch_count(), flow_created_count(), solve_candidate_count(),
                     engine_jobs_queued(), engine_jobs_run(), engine_units_done(), held, made, segf,
                     routedDelivered, routedRefused, routedZeroDelivery, engine_peer_marks_refused(),
                     engine_peer_vectors_refused(),
                     routedEnds[ROUTED_TASK_FIRED], routedEnds[ROUTED_TASK_TARGET_ORIGIN],
                     routedEnds[ROUTED_TASK_TARGET_GONE], routedEnds[ROUTED_TASK_THREW],
                     routedEnds[ROUTED_TASK_RETRACTED],
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     orphansDriven, orphansAsked,
                     orphanExits.memo, orphanExits.empty, orphanExits.took,
                     gate.asks, gate.none, gate.program, gate.reaction, gate.uninspected,
                     (unsigned long long)orphanWalk.walks, (unsigned long long)orphanWalk.entries,
                     (unsigned long long)orphanWalk.walks_full,
                     (unsigned long long)orphanWalk.full_candidates,
                     (unsigned long long)orphanWalk.visible,
                     (unsigned long long)orphanWalk.abandoned, (unsigned long long)orphanWalk.open,
                     (unsigned long long)orphanWalk.reached,
                     (unsigned long long)orphanWalk.nest_read, (unsigned long long)orphanWalk.nest_takes,
                     (unsigned long long)orphanWalk.more_takes,
                     (unsigned long long)orphanWalk.listed, (unsigned long long)orphanWalk.kept,
                     (unsigned long long)ancestry.asks, (unsigned long long)ancestry.steps,
                     ancestry.steps_max, ancestry.depth_max,
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     JSON_BUF_PIECE, JSON_BUF_PIECE, JSON_BUF_PIECE,
                     place.asks, place.served, place.walks, place.placements,
                     place.origin_asks, place.origin_served, place.origin_derived,
                     casc.asks_life, casc.served_life, casc.resolved_life,
                     casc.computed_asks_life, casc.computed_served_life, casc.computed_resolved_life,
                     cuts.taken, cuts.unparked, cuts.shed, cuts.arms, cuts.served, cuts.held_peak, cuts.holds_met,
                     (long long)solve_first_fire_work(), (long long)engine_work_retired(),
                     JSON_BUF_PIECE,
                     JSON_BUF_PIECE, cold_park_records(), (long long)cold_park_bytes(), cold_park_left(),
                     cold_park_members(), cold_park_blocks_spilled(),
                     parkFunded, parkUnfunded, engine_park_why());
        }
        json_buf_free(&scensus);
        json_buf_free(&layoutm);
        json_buf_free(&concolicm);
        json_buf_free(&schema);
    }
    json_buf_free(&facts); json_buf_free(&sets);
    json_buf_free(&eps); json_buf_free(&sinks); json_buf_free(&refires); json_buf_free(&posts); json_buf_free(&errs);
        json_buf_free(&env); json_buf_free(&observed);
    json_buf_free(&errsRetracted); json_buf_free(&errsExplored); json_buf_free(&wfq); json_buf_free(&cold);
    json_buf_free(&heap); json_buf_free(&swap); json_buf_free(&forkAt); json_buf_free(&absent); json_buf_free(&splits); json_buf_free(&left);
    json_buf_free(&quantum); json_buf_free(&novelty); json_buf_free(&gaps); json_buf_free(&pageRun); json_buf_free(&driven);
    return !doc->lost;
}
