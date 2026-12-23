/* "UPDATE THE RENDERING" — HTML §8.1.7.3. See rendering.h for what this is, why it is not §14.3, and why it
   holds no loop of its own. */
#include <math.h>          /* HUGE_VAL — RESIZE OBSERVER §3.4.5 step 1's ∞, which step 16.2.6.1's assert reads */

#include "check.h"
#include <lexbor/core/base.h>   /* lexbor_calloc: the allocator the engine gives its refusal edge */
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/canvas/canvas_rendering_context_2d.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/encoding/encoding.h"
#include "core/dom/element_scrolling.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/report_exception.h"
#include "core/frame/window_proxy.h"
#include "core/frame/navigable.h"
#include "core/frame/navigation.h"
#include "core/frame/viewport.h"
#include "core/frame/visual_viewport.h"
#include "core/html/autofocus.h"
#include "core/html/focus.h"
#include "core/html/html_iframe.h"   /* iframe_child_navigable */
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"   /* step 22 asks the root's author match first */
#include "core/css/media_query_list.h"
#include "core/css/top_layer.h"
#include "core/animation/document_animations.h"
#include "core/animation/style_change_event.h"
#include "core/dom/page_visibility.h"
#include "core/dom/render_blocking.h"
#include "core/dom/scroll_events.h"
#include "core/intersection_observer/intersection_observer.h"
#include "core/layout/layout_job.h"   /* the job step 22's paint asks its layout on */
#include "core/paint/document_paint.h"
#include "core/paint/painted_frame.h"
#include "core/rendering/animation_frame.h"
#include "core/rendering/page_reveal.h"
#include "core/rendering/rendering.h"
#include "core/rendering/visual_update.h"
#include "core/resize_observer/resize_observer.h"
#include "core/timing/event_loop.h"
#include "core/timing/hr_time.h"
#include "core/timing/timer.h"
#include "solver/engine.h"
#include "solver/flow.h"          /* FLOW_WORK_SEQ_AHEAD */
#include "solver/rest_unit.h"   /* how many §E.2 offers step 22 paints per rest */
#include "solver/metrics.h"     /* `_layoutPaintRests` */
#include "solver/dom_cow.h"   /* the site-set census this half is asked from — see dom_cow_rendering_asked */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

/* How long rendering waits, since its last task ended, before its next goes ahead of every other ready task but the
   user interaction's; until then the other sources go first. HTML §8.1.7.3 Processing model step 2.1 leaves the choice
   to the user agent, and this is Blink's kDefaultRenderingStarvationThreshold
   (platform/scheduler/main_thread/main_thread_scheduler_impl.h). It is counted in work on the flow's reply clock
   (event_loop_since_rendering), never in time. Chrome 158.0.8127.88, sixteen ready tasks of 30 ms each behind frames of
   60 ms, for window messages, port messages and timers alike: exactly one frame after every fourth task.
   Named residual. Not covered: below the threshold Chrome's rendering task keeps its place by arrival, so a chain of
   messages that posts its next one at a time gets a frame between any two; here it gets one per threshold. Next diff
   builds: the rendering task queued where its frame falls due, with that arrival. Absence shows as: a
   requestAnimationFrame callback called every sixth frame beside a MessageChannel loop. */
#define RENDERING_STARVED_MS 100.0

/* §8.1.7.1's LAST RENDER OPPORTUNITY TIME LIVES WITH THE CLOCK IT IS A MOMENT ON — core/timing/event_loop.c.
   It belongs to the event LOOP, which is the agent's, and this file used to say exactly that while holding it
   in a `static double` "rather than in the heap: it is not a document's state and no flow owns it, exactly as
   `timer_now()` is not a flow's clock". Both halves of that were wrong the same way. A flow IS a timeline of
   this event loop: it queues its own rendering task and advances its own clock, so a frame flow A took moved
   flow B's next frame and, through the clock move below it, B's clock with it — a parked flow resuming into a
   moment another timeline reached, which §Time-travel-resume's razor calls a cap. The record it moved to is a heap
   object whose property writes the per-flow COW delta captures, so the field is still ONE per agent and is
   now also one per timeline. */
static int       g_stepid = -1;
/* THE DRIVER SLOT IS SPLIT OFF `g_stepid` BECAUSE THEY ARE NOT THE SAME QUANTITY. One `static int` held a
   step id and a per-realm value slot, and a slot is a CLASS ID — the erasure core/realm.h's declare entry
   is about, arriving as a declaration list. */
static JSClassID g_driver_slot = JS_INVALID_CLASS_ID;
static int    g_ready;
/* The decline census (rendering.h's RenderingCensus): process lifetime counts, reset by nothing. */
STATIC_INSTRUMENT static RenderingCensus g_census;
static int    g_shows;      /* rendering_shows_frames: this agent's pictures are read */
STATIC_INSTRUMENT static int g_updated;   /* an update the rendering has asked it, so it can no longer be stated */

/* What step 1's walk set aside, by clause; filled only for the in-parallel step 1's ask. */
typedef struct { long none, hidden, blocked, idle; } RenderingExclusions;

/* ---- steps 2 to 5 ----------------------------------------------------------------------------------------
 *
 * A STEP OF §8.1.7.3 WHOSE SPECIFICATION IS NOT IN THIS BUILD. Eleven of the twenty-three steps are calls into
 * ANOTHER standard — CSSOM View's resize and scroll steps, Fullscreen, the canvas context lost steps, Resize Observer §3.4, CSS View Transitions §7.2, Intersection Observer §3.2.2 — and this engine
 * has none of those standards. Their work-sets are therefore EMPTY BY CONSTRUCTION: the list a step drains is
 * filled by an interface that does not exist, so nothing can have filled it, and the page's own ReferenceError
 * on that interface is the forcing function §NO STUBS asks for.
 *
 * THAT IS AN ASSERTION AND NOT A SKIP, and the mechanism is `realm_awaits` — core/realm.h, which states the
 * whole of how it works and why. It is two-sided: the path names the member whose arrival would give the step
 * work, so the moment somebody lands ResizeObserver, or a viewport, or Web Animations, the DCHECK fires AT the
 * step of update-the-rendering that must then be written. It stood here as a static of this file; §6.6.7's
 * flush autofocus candidates needed the same assertion for two conditions of its OWN, so it moved to the one
 * place every realm goes through rather than being copied — a two-sided assertion's second copy is worse than
 * ordinary duplication, because the copy nobody maintains goes on being silent.
 *
 * STEP 7 IS NO LONGER ONE OF THEM. Its producer — §6.6's focus model, and the FocusEvent its focusing steps
 * fire — landed, this assertion fired at exactly this place in the order, and the step it named was built:
 * core/html/autofocus.c is HTML §6.6.7, and UR_AUTO below is the step that flushes it. NEITHER IS STEP 19:
 * Intersection Observer landed, the DCHECK that named it fired here, and UR_INTERSECT below is that step. */

/* Does this document give §8.1.7.3 anything to do? Step 4 removes a doc "for which the user agent believes
   updating the rendering would have no visible effect AND whose map of animation frame callbacks is empty" —
   a document that has never been revealed has a visible effect pending by definition, so the two clauses are
   these two. Asked of the doc's OWN realm, because both pieces of state are per-Window.
   INTERSECTION OBSERVER §3.4.2 ADDS ONE TERM TO THIS STEP BY NAME, and it is not decoration: it says the
   "Unnecessary rendering" step "should be modified to add an additional requirement for skipping the rendering
   update — the document does NOT HAVE PENDING INITIAL IntersectionObserver TARGETS". Without it a document
   whose only pending work is an observation is removed here, no frame is ever queued for it, and step 19 is
   written and UNREACHABLE — which is what CSSOM VIEW §4.2's own term one line up already exists to prevent.
   CSSOM VIEW §13.2's TERM IS HERE FOR EXACTLY THAT REASON AND THE STANDARD DOES NOT SPELL IT. §13.2 gives a
   Document a list of pending scroll events and step 9 below is its only drain, so a document whose only
   pending work is a queued `scroll` is removed by this step, no frame is ever queued for it, and the page's
   `scroll` listener never runs — the same shape as the observer term above, arrived at from the same place.
   It is a VISIBLE EFFECT in the step's own words: a scrolled document that has not been re-rendered is the
   canonical one. */
static bool doc_has_rendering_work(JSContext *docctx)
{
    /* visual_update_pending is the step's "would have no visible effect" for a document whose tree changed
       since its last update (core/rendering/visual_update.h), and viewport_resize_pending for one whose viewport
       the person resized since CSSOM View §13.1's resize steps last ran (core/frame/viewport.h). */
    return page_reveal_pending(docctx) || visual_update_pending(docctx) || animation_frame_pending(docctx)
        || document_animations_pending(docctx)
        || media_query_list_pending(docctx) || intersection_observer_pending(docctx)
        || scroll_events_pending(docctx) || viewport_resize_pending(docctx);
}

/* Steps 2-5, as ONE walk, and the fusion is the spec's rather than a shortcut: step 2 collects the fully
   active documents of this event loop in container-precedes-contained order, and steps 3, 4 and 5 REMOVE from
   that list. Collecting only what survives is the same list.
 *
 * THE ORDER IS THE NAVIGABLE TREE's, and the walk that produces it belongs to navigable.c because the tree
 * does — the per-document LOAD LIFECYCLE needs the same order for a different reason, and a second copy of a
 * tree walk is the second answer that is always subtly wrong. Step 3's last clause (a navigable with no
 * rendering opportunity) is what removes the ones that walk does not report: an unmaterialized navigable holds
 * the initial about:blank Document §7.4 created it with, which has no scripts, so nothing in it can have
 * called `requestAnimationFrame` and the only listener that could observe its `pagereveal` would have to be
 * registered by code in it — which is what materializing it means.
 *
 * A RENDER-BLOCKED DOCUMENT IS REMOVED BY STEP 3's first clause, which is HTML §3.1.6 Render-blocking mechanism's
 * own predicate (core/dom/render_blocking.h). */
static JSValue rendering_collect_docs(JSContext *ctx, RenderingExclusions *ex)
{
    JSValue docs = JS_NewArray(ctx), all = navigable_tree_order(ctx), len;
    uint32_t ndocs = 0, n = 0, i;

    CHECK(!JS_IsException(docs), "update the rendering: OOM collecting this event loop's documents");
    len = JS_GetPropertyStr(ctx, all, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);
        JSContext *docctx = window_proxy_realm(ctx, proxy);

        /* STEP 3's VISIBILITY CLAUSE — "remove any doc whose visibility state is `hidden`". ONE fact, two
           readers, no second answer: the page reads it through §6.6's members and a branch there FORKS, while
           this read is C and cannot, so it concretizes on what the flow already decided (page_visibility.h).
           A flow exploring the backgrounded world therefore gets no rendering opportunity, which is what a
           browser does to a hidden tab. */
        if (page_visibility_hidden(docctx)) {
            if (ex) ex->hidden++;
        } else if (render_blocking_document_render_blocked(docctx)) {
            if (ex) ex->blocked++;
        } else if (!doc_has_rendering_work(docctx)) {
            if (ex) ex->idle++;
        } else {
            /* `docs` is this step's own list, so it is defined (ECMA-262 §7.3.6 CreateDataPropertyOrThrow),
               never set through the page's %Array.prototype%. */
            CHECK(JS_DefinePropertyValueUint32(ctx, docs, ndocs++, JS_DupValue(ctx, proxy), JS_PROP_C_W_E) >= 0,
                  "update the rendering: OOM collecting this event loop's documents");
        }
        JS_FreeValue(ctx, proxy);
    }
    if (ex && n == 0) ex->none++;
    JS_FreeValue(ctx, all);
    return docs;
}

/* Can the frame the in-parallel step would queue now run or queue the page's code? Asked of each document steps 2-5
   keep, step by step: 6's `pagereveal`, 7's focusing steps, 8's `resize`, 9's `scroll`, 10's `change`, 11's
   animation events and promise reactions, 14's callbacks, 16's ResizeObserver callbacks, 17's fixup unless the
   viewport holds the focus, and 19's IntersectionObserver task. A step that can is counted as one whose listeners
   are not inspected, except 6's, whose one target is asked for a listener. The walk's end asserts the answer
   (`quiet_framed`). */
static bool rendering_frame_runs_page_code(JSContext *ctx)
{
    JSValue docs = rendering_collect_docs(ctx, NULL), len = JS_GetPropertyStr(ctx, docs, "length");
    uint32_t n = 0, i;
    bool runs = false;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n && !runs; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, docs, i);
        JSContext *docctx = window_proxy_realm(ctx, proxy);

        runs = page_reveal_runs_page_code(docctx) || autofocus_candidates_pending(docctx) ||
               viewport_resize_pending(docctx) || scroll_events_pending(docctx) ||
               media_query_list_pending(docctx) || document_animations_run_page_code(docctx) ||
               animation_frame_pending(docctx) || resize_observer_any(docctx) ||
               !focus_focused_area_is_viewport(docctx) || intersection_observer_pending(docctx);
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, docs);
    return runs;
}

/* ---- the machine ------------------------------------------------------------------------------------------ */

#define UPDATE_RENDERING_STAGES(X)                                                                             \
    X(UR_DOCS,   "HTML §8.1.7.3 update the rendering steps 1-5 (frameTimestamp is the event loop's last "       \
                 "render opportunity time; docs is every fully active Document of this event loop, a "          \
                 "container before what it contains; remove the non-renderable, the unnecessary and the "       \
                 "user-agent-skipped)")                                                                        \
    X(UR_REVEAL, "HTML §8.1.7.3 update the rendering step 6 (for each doc: reveal doc — HTML §7.4.6.3 fires "   \
                 "pagereveal at its relevant global object), one document per rest")                           \
    X(UR_AUTO,   "HTML §8.1.7.3 update the rendering step 7 (for each doc whose node navigable is a "           \
                 "TOP-LEVEL TRAVERSABLE: flush autofocus candidates — HTML §6.6.7 drains the document's "       \
                 "candidates and runs §6.6.4's focusing steps for the first one that is still focusable, "      \
                 "firing blur/focusout/focus/focusin), one document per rest")                                 \
    X(UR_RESIZE, "HTML §8.1.7.3 update the rendering step 8 (for each doc: run the resize steps — CSSOM VIEW "  \
                 "§13.1 fires `resize` at the Window when doc's viewport has had its width or height changed "  \
                 "since the last run, and at the VisualViewport when its scale, width or height has), one "     \
                 "target per rest")                                                                            \
    X(UR_SCROLL, "HTML §8.1.7.3 update the rendering step 9 (for each doc: run the SCROLL STEPS — CSSOM VIEW " \
                 "§13.2 takes doc's PENDING SCROLL EVENTS, fires each (target, type) pair in the order they "  \
                 "were added, then empties the taken list), one pair per rest")                              \
    X(UR_MEDIA,  "HTML §8.1.7.3 update the rendering step 10 (for each doc: evaluate media queries and report " \
                 "changes — CSSOM VIEW §4.2 fires `change` at each MediaQueryList whose matches state has "     \
                 "changed, in the order they were created, oldest first), one MediaQueryList per rest")         \
    X(UR_ANIM,   "HTML §8.1.7.3 update the rendering step 11 (for each doc: update animations and send events "  \
                 "— Web Animations §4.4 updates doc's timelines and their animations, then dispatches doc's "  \
                 "pending animation events in their sorted order), one event per rest")                       \
    X(UR_FRAMES, "HTML §8.1.7.3 update the rendering step 14 (for each doc: run the animation frame callbacks " \
                 "with the relative high resolution time given frameTimestamp and doc's relevant global "       \
                 "object — HTML §8.12 Animation frames), one callback per "                                                      \
                 "rest")                                                                                       \
    X(UR_BROADCAST, "HTML §8.1.7.3 update the rendering step 16 (for each doc: step 16.2's `While true` "     \
                 "loop — recalculate styles and update layout, GATHER ACTIVE RESIZE OBSERVATIONS at "          \
                 "resizeObserverDepth (RESIZE OBSERVER §3.4.1) and, while doc has active resize observations, " \
                 "BROADCAST them (§3.4.5), which INVOKES the page's ResizeObserver callbacks and returns the "  \
                 "shallowest target depth the next gather runs at; then step 16.3 DELIVERS THE RESIZE LOOP "    \
                 "ERROR (§3.4.6) for a document with skipped observations), one CALLBACK per rest")            \
    X(UR_FOCUS,  "HTML §8.1.7.3 update the rendering step 17, the FOCUS FIXUP RULE (for each doc: if doc's "    \
                 "focused area is no longer a focusable area, run HTML §6.6.4's focusing steps for doc's "      \
                 "viewport — which fires `blur` and `focusout` down the old focus chain and `focus` and "       \
                 "`focusin` up the new one), one document per rest")                                           \
    X(UR_INTERSECT, "HTML §8.1.7.3 update the rendering step 19 (for each doc: run the UPDATE INTERSECTION "   \
                 "OBSERVATIONS steps — INTERSECTION OBSERVER §3.2.10 computes each target's intersection "     \
                 "rectangle, decides its threshold index and QUEUES an IntersectionObserverEntry, which "      \
                 "QUEUES A TASK on the IntersectionObserver task source; the callbacks run from that task and " \
                 "NOT from this step), resting inside the targets' layout")                                      \
    X(UR_PAINT,  "HTML §8.1.7.3 update the rendering steps 20-23 (record rendering time; mark paint timing; "  \
                 "update the rendering or user interface, which paints doc's frame; process top layer "       \
                 "removals), resting between CSS 2.1 §E.2's offers")
enum { UPDATE_RENDERING_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UPDATE_RENDERING_STEPS[] = { UPDATE_RENDERING_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct JSUpdateRendering {
    JSStepHdr hdr;          /* FIRST — the driver writes the def and the operand bounds through it */
    JSValue   docs;         /* step 2's surviving list, as each document's WindowProxy (owned) */
    JSValue   ev;           /* the event a per-document step is holding across its dispatch (owned) */
    JSValue   target;       /* step 10's MediaQueryList, held across its dispatch (owned) */
    JSValue   fn;           /* step 14's callback, taken from the map and held across its call (owned) */
    EventFireCb   cb;        /* the request buffer: a fire needs [this, fn, target, event], a call three */
    /* THE TWO MOMENTS ARE VALUES AND NOT `double`s, and they are OWNED (js_update_rendering_visit's list is
       what discharges them). §8.7's `timeout` can be unknown external input, so firing that timer moves the
       event loop's clock to a moment nothing computed — see core/timing/event_loop.h — and both of these are
       read straight off that clock. A `double` here would have had to pick a number for it. */
    JSValue   frame_ts;     /* step 1 (owned) */
    JSValue   layout_start; /* step 15's unsafeStyleAndLayoutStartTime (owned) */
    uint32_t  ndocs, i;     /* the cursor every "for each doc of docs" step shares */
    uint32_t  nframe, k;    /* §8.12 Animation frames step 2's key snapshot for the current doc, and step 3's cursor */
    uint32_t  nmedia, m;    /* §4.2's collection snapshot for the current doc, and its cursor */
    uint32_t  nanev, av;    /* Web Animations §4.4 step 4's events to dispatch for the current doc, and step 7's cursor */
    /* §13.2's step 2 EXTENT for the current doc, and its cursor. The extent is measured once per document,
       by step 1, because a `scroll` listener that scrolls again APPENDS — and an append cannot move a pair
       already in the list, so an index below the extent names one pair for the whole walk. */
    uint32_t  nsev, sv;
    IoUpdateWalk iow;       /* step 19's walk over docs[i]'s observers */
    /* STEP 16's PER-DOCUMENT STATE. §3.4.5 step 2's observer snapshot for the current TURN of step 16.2's
       loop and its cursor; the triple step 2.4's invoke is built from, held across that invoke (owned); step
       16.1's `resizeObserverDepth`, which is step 16.2.5's argument and step 16.2.6.1's assignment; and the
       §3.4.6 delivery step 16.3 performs, whose record is THIS machine's for report_exception_work's reason —
       reporting the event runs the page's `error` listeners, so it parks, and what it parks with belongs to
       whoever is doing the reporting. */
    uint32_t  nro, ro;
    JSValue   robc;         /* §3.4.5 step 2.4's [callback, observer, entries] (owned) */
    int32_t   rodepth;
    ResizeObserverWalk row; /* step 16.2.5's gather, or §3.4.5 step 2.3 for observer `ro`, while it rests */
    uint8_t   rostyled;     /* step 16.2.1 has run for THIS turn, whose gather rests */
    uint8_t   robegun;      /* §3.4.5 step 1 has run for THIS turn of step 16.2's loop */
    uint8_t   ro16;         /* where docs[i] stands inside step 16 — UR16_* below */
    ResizeObserverLoopError roerr;
    uint8_t   fphase;       /* the fire request steps 6, 8 and 10 park on */
    /* WHICH OF STEP 8's TWO FIRES docs[i] is on — CSSOM VIEW §13.1 is two ordered conditions over two
       different targets, the Window and its VisualViewport, and each fire runs the page's listeners. So it is a
       cursor like `m` is over step 10's MediaQueryLists rather than two stages: the walk rests between them. */
    uint8_t   rhalf;
    /* The CALL request steps 7, 14 and 17 park on. One byte for all three because one call is ever in flight —
       a stage leaves its loop only with the request finished, which is what makes it also the flag that says
       whether a resume is landing inside the step's call or at the top of its walk. */
    uint8_t   cphase;
    uint8_t   snapped;      /* §8.12 Animation frames step 2 has been taken for docs[i] */
    uint8_t   msnapped;     /* §4.2's collection snapshot has been taken for docs[i] */
    uint8_t   ssnapped;     /* §13.2's step 1 has run and its step 2's extent has been taken for docs[i] */
    uint8_t   asnapped;     /* Web Animations §4.4 steps 1-5 have run for docs[i] */
    struct StyleChangeWalk *swalk;   /* step 16.2.1's style change event over docs[i] while it rests (a cache) */
    bool      not_canceled;
    /* §8.1.4.6's REPORT AN EXCEPTION, for a callback that threw. The work record is THIS machine's, the way
       abort.h's AbortSignalWork and the dispatch machine's own are their callers' — reporting fires an `error`
       event, so it parks, and the state it parks with belongs to whoever is doing the reporting. */
    ReportExceptionWork rep;
    JSValue   exc;          /* the exception being reported, taken off the context (owned) */
    uint8_t   reporting;    /* the report is in flight and must be resumed before the walk continues */
    uint8_t   checkpointing;   /* a callback returned: its clean up's checkpoint is owed before the report */
    struct UrPaint *paint;  /* step 22's paint of docs[i] while it rests between offers (owned, a cache) */
    /* The flow's framed coordinate where steps 1-5 found that this frame runs no page code
       (rendering_frame_runs_page_code), -1 where it can: the walk's end asserts the coordinate did not move. */
    int64_t   quiet_framed;
} JSUpdateRendering;

/* Step 22 of one document across its rests: the layout job its asks are made on, the frame being walked, whose walk
   has `painted` once it is published, and the child navigables sized so far. A fork sheds it and the copy paints the
   document again from its first offer: the walk is re-derivable from the tree and cascade the copy stands on, and both
   arms' trees are equal at the fork. */
typedef struct UrPaint {
    LayoutJob          *job;
    DocumentPaintFrame *frame;
    DocumentPaintFrame *patched;   /* in a dev build, the frame `frame` is painted to be compared with, NULL where there is none */
    bool                painted;
    int                 sized;
} UrPaint;

static void ur_paint_destroy(JSContext *ctx, void *p)
{
    UrPaint *u = p;

    /* NULL while the root's style ask rests: document_paint_begin has not run yet. */
    if (u->frame != NULL) document_paint_frame_free(ctx, u->frame);
    if (u->patched != NULL) document_paint_frame_free(ctx, u->patched);
    layout_job_release(u->job);
    free(u);
}

/* Step 22's paint begins by reading the document element's computed `display` (document_paint_begin), so its
   author match is asked first under a resting drive on the paint's job: a page-sized sheet rests between rules,
   and a rule a §17.3 match cannot decide is declined and forked by this machine (layout_job_fork) instead of
   aborting a build that cannot keep the arm. Returns a step code for the machine to return, or 0 when the
   root's style can be read.
   Named residual. Not covered: the elements §E.2's walk visits after the root read their styles with no ask.
   Next diff builds: box_paint's visit asking cssom_style_ask per element before its reads, resting there.
   Absence shows as: selector_match.c's no-`out_undet` abort reached from box_paint_step. */
static int ur_paint_root_style_ask(JSContext *ctx, JSUpdateRendering *s, JSContext *docctx, UrPaint *u)
{
    lxb_dom_document_t *doc = document_associated(docctx);
    lxb_dom_node_t *root = document_document_element_of(lxb_dom_interface_node(doc));
    LayoutJobDrive d;
    bool done;
    int rc;

    rc = layout_job_fork(ctx, &s->hdr, u->job);
    if (rc) return rc;
    if (root == NULL) return 0;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(u->job);
    done = layout_job_drive_begin_resting(&d) && cssom_style_ask(lxb_dom_interface_element(root));
    layout_job_drive_end(&d);
    layout_job_leave(u->job);
    rest_unit_end();
    if (layout_job_declined(u->job)) {
        rc = layout_job_fork(ctx, &s->hdr, u->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(u->job);
        METRIC_ADD(paint_rests, 1);
        return JS_STEP_YIELD;
    }
    return 0;
}

static void js_update_rendering_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSUpdateRendering *s = st;
    int k;

    v->val(ctx, &s->docs);
    v->val(ctx, &s->ev);
    v->val(ctx, &s->target);
    v->val(ctx, &s->fn);
    v->val(ctx, &s->robc);
    /* Step 16.3's record holds an ErrorEvent and a fire request across the page's `error` listeners, and its
       references are discharged HERE rather than through a release in fini — exactly as the report's are.
       A second free in fini would be a double free of the same two things. */
    resize_observer_loop_error_visit(ctx, &s->roerr, v);
    v->val(ctx, &s->exc);
    v->val(ctx, &s->frame_ts);
    v->val(ctx, &s->layout_start);
    intersection_observer_walk_visit(ctx, &s->iow, v);
    resize_observer_walk_visit(ctx, &s->row, v);
    report_exception_work_visit(ctx, &s->rep, v);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
    v->cache(ctx, (void **)&s->paint, ur_paint_destroy);
    v->cache(ctx, (void **)&s->swalk, style_change_walk_destroy);
}

static JSValue js_update_rendering_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx;
    (void)st;
    (void)take_result;
    return JS_UNDEFINED;
}

/* The realm of docs[i] — the document these per-document steps are FOR, which is where their events are
   dispatched and their callbacks invoked. A member run in the machine's own realm instead would fire every
   child document's `pagereveal` at the root window, which is the defect §3.7 exists to prevent one link up. */
static JSContext *doc_realm(JSContext *ctx, JSUpdateRendering *s)
{
    JSValue proxy = JS_GetPropertyUint32(ctx, s->docs, s->i);
    JSContext *docctx;

    DCHECK(window_proxy_is(proxy), "update the rendering: step 2's list held something that is not a document");
    docctx = window_proxy_realm(ctx, proxy);
    JS_FreeValue(ctx, proxy);
    return docctx;
}

/* STEP 7 IS WRITTEN — it is UR_AUTO, below, and its assertion is GONE rather than relaxed. That is the whole
   point of the mechanism: HTML §6.6's focus model and its FocusEvent arrived, the DCHECK fired at this exact
   place in the order, and the step it named was built (core/html/autofocus.c is HTML §6.6.7). A probe that
   outlived the work it demanded would be a claim that the step is still unwritten.

   STEP 8 IS WRITTEN TOO — it is UR_RESIZE, below, and its assertion is gone for the same reason. It named
   `innerWidth` and said "this build now models a viewport, so step 8 must compare it and fire": the members
   arrived (core/frame/viewport.c installs CSSOM VIEW §4's), the DCHECK fired here, and CSSOM VIEW §13.1's two
   conditions were built. What this component does NOT own is the comparison — `viewport_resize_changed` and
   `visual_viewport_resize_changed` are the two halves, each latching in the component that owns the geometry,
   because a viewport this file remembered for itself would be a second answer to the one fact.

   STEP 9 IS WRITTEN TOO — it is UR_SCROLL, below, and its assertion is GONE rather than relaxed, which is
   this mechanism working for the fourth time in this file. It asked `realm_awaits(docctx, "scrollTo", …)`
   first and that was the wrong instrument: this step's producer is not a member, because CSSOM VIEW §13.2
   "Scrolling" fills doc's list when a viewport or an element GETS SCROLLED, which is §3.1's perform a scroll
   and is an INTERNAL ALGORITHM with no name on any global to probe for. Asked instead of the component that
   owns the scrolling box, the assert fired the day §2's viewport row gave the clamp somewhere to land, and
   the step it named is now built: core/dom/scroll_events.c is §13.2 and UR_SCROLL is its drain. */

/* STEP 10 IS WRITTEN — it is UR_MEDIA, below. Its assert is gone rather than relaxed, which is the whole point
   of the mechanism: the producer (`matchMedia`) arrived, the DCHECK fired at this exact place in the order, and
   the step it named was built here.

   Step 11 is UR_ANIM, below. Steps 12 and 13, asserted in order at the place the algorithm runs them. */
static void steps_12_to_13(JSContext *docctx)
{
    realm_awaits(docctx, "Document.prototype.exitFullscreen",
                "update the rendering step 12 runs the FULLSCREEN STEPS, firing fullscreenchange/"
                "fullscreenerror and resolving requestFullscreen()'s promise — this build now has fullscreen, "
                "so step 12 must be written");
    /* STEP 13 IS WRITTEN — its `realm_awaits` is GONE rather than relaxed, which is this mechanism working for
       the fifth time in this file. It named `CanvasRenderingContext2D` and said the step "must be written" the
       day that interface exists; core/canvas/canvas_rendering_context_2d.c is HTML §4.12.5.1, the DCHECK fired
       at this exact place in the order, and the step it named is now a call.
       WHAT THE STEP IS, in §8.1.7.3's own words: "For each doc of docs, IF THE USER AGENT DETECTS THAT THE
       BACKING STORAGE associated with a CanvasRenderingContext2D or an OffscreenCanvasRenderingContext2D,
       context, has been lost, then it must run the context lost steps for each such context". The condition is
       a DETECTION THIS AGENT MAKES, and the component that owns the bitmap is what knows whether it has made
       one — which is why this is a call into that component and not a test written here. See
       canvas_rendering_context_2d_step_13 for why this agent's answer is that the condition is false, and for
       what would have to exist for it to be true. */
    canvas_rendering_context_2d_step_13(docctx);
}

/* STEP 16 IS WRITTEN — it is UR_BROADCAST, below, and its assertion is GONE rather than relaxed. It named
   `ResizeObserver` and said the step "must be written, and its loop cannot be one stage"; the producer landed
   (core/resize_observer/resize_observer.c is RESIZE OBSERVER §2 and §3), the DCHECK fired at this exact place
   in the order, and the step it asked for was built. Both halves of what it demanded are honoured: the loop is
   not one stage, and it rests at every one of the page's callbacks.

   THE TWO HALVES OF THIS DIFF CANNOT BE SPLIT, and this is the site that says why. `realm_awaits` fires when
   the member IS PRESENT — that is the whole of its two-sidedness — so installing the interface object in
   core/platform.c while this assertion still stood would have aborted the FIRST update-the-rendering of EVERY
   page, whether or not it had ever heard of a ResizeObserver. Whole-unlanded and whole-landed are both
   coherent; the state between them is the one where the product does not run.

   WHAT STEP 16.1 AND STEP 16.2's SUB-STEPS ARE, in HTML §8.1.7.3 "Processing model"'s own words and its own
   nesting — step 16 is ONE top-level step of the twenty-three, holding ONE `<ol>` at every level, so these
   sub-numbers name one step each and nothing here has to say which list it counted:
     16.1     "Let resizeObserverDepth be 0."
     16.2     "While true:"
     16.2.1   "Recalculate styles and update layout for doc."
     16.2.2   "Let hadInitialVisibleContentVisibilityDetermination be false."
     16.2.3   "For each element element with 'auto' used value of 'content-visibility':" — three sub-steps
     16.2.4   "If hadInitialVisibleContentVisibilityDetermination is true, then continue."
     16.2.5   "Gather active resize observations at depth resizeObserverDepth for doc."
     16.2.6   "If doc has active resize observations:"
     16.2.6.1 "Set resizeObserverDepth to the result of broadcasting active resize observations given doc."
     16.2.6.2 "Continue."
     16.2.7   "Otherwise, break."
     16.3     "If doc has skipped resize observations, then deliver resize loop error given doc."

   STEP 16.2.1's values are derived at the read and its one effect is the style change event. "Recalculate
   styles and update layout" flushes nothing cached: this engine derives every used and computed value at the
   read (core/layout/used_value.h, core/css/css_computed_value.h), so the geometry §3.4.1 reads next is current.
   What resolving style does produce is CSS Animations' animations (core/animation/css_animations.h), so the step
   runs the style change event's resting walk over doc (ur_style_recalc) when a cascade input was written since
   its last one. In an agent that paints no frame it is also where a text's font loads start. */

/* Step 16.2.1's style change event over docs[i]'s document, run when doc's cascade inputs moved since its last
   one. Returns a step code for the machine to return, or 0 when doc's CSS animations are current. */
static int ur_style_recalc(JSContext *ctx, JSUpdateRendering *s, JSContext *docctx)
{
    return g_shows ? style_change_event_run(ctx, &s->hdr, &s->swalk, docctx)
                   : style_change_event_run_frame(ctx, &s->hdr, &s->swalk, docctx);
}

/* WHERE docs[i] STANDS INSIDE STEP 16. The step is three parts per document, and they are NOT three stages,
   because §8.1.7.3 runs all three of them for docs[0] before docs[1]'s 16.1: a stage per part would deliver
   every document's loop error after every document's loop, which is a different order from the one the
   standard states and one a page with two frames can observe. */
enum { UR16_ENTER = 0,   /* 16.1 has not run for this document */
       UR16_LOOP,        /* inside 16.2's `While true` */
       UR16_SKIPPED,     /* 16.2 broke; 16.3's condition has not been asked */
       UR16_DELIVER };   /* 16.3's delivery is in flight */

/* STEP 17 IS WRITTEN — it is UR_FOCUS, below, and its assert is GONE rather than relaxed. §6.6's focus model
   landed, the producer the probe named existed, the DCHECK fired at this exact place in the order, and the step
   it asked for was built. A probe that outlived the work it demanded would go on describing an absence that is
   no longer there, which is the one way this mechanism can lie.

   Step 18, still asserted at the place the algorithm runs it. */
static void step_18(JSContext *docctx)
{
    /* Asked of the realm's interface census rather than a global name, which a page can define itself. The
       census is dev-only (core/realm.h), as the assert is. */
#if APICLIENT_DEV
    DCHECK(!realm_built_interface_prototype_object(docctx, "ViewTransition"),
           "update the rendering step 18 performs pending transition operations (CSS View Transitions §7.2): "
           "setup view transition calls the author's ViewTransitionUpdateCallback and settles "
           "ready/updateCallbackDone/finished. This realm has built ViewTransition, so step 18 must be written");
#else
    (void)docctx;
#endif
}

/* STEP 19 IS WRITTEN — it is UR_INTERSECT, below, and its assertion is GONE rather than relaxed. It named
   INTERSECTION OBSERVER "§3.2.2" for the update intersection observations steps, and §3.2.2 is OBSERVE A
   TARGET ELEMENT; the steps it described are §3.2.10, and they are now run there. The thing it was easiest to
   get backwards is the part that survived the check: those steps run NO author callbacks — they compute
   geometry, QUEUE an IntersectionObserverEntry (§3.2.6) and QUEUE A TASK on the IntersectionObserver task
   source (§3.2.4), and the observer's callback is invoked from THAT later task (§3.2.5 step 3.5). That is the
   opposite of ResizeObserver in step 16, and swapping them changes observable ordering.

   Steps 20 and 21. */
static void steps_20_and_21(JSContext *docctx)
{
    /* THIS SAID "this build now has a performance timeline to queue them on", AND IT NEVER DID. The phrase
       "performance timeline" occurred exactly ONCE in the whole tree — in this assert, asserting its own
       premise — while core/timing/performance.h said the opposite of it in prose, so two components stated
       contradictory facts about the same absent mechanism and only one of them was right. That is the
       stale-`DFAIL` failure mode running in the direction that is hardest to catch: a crash claiming a
       capability EXISTS sends its reader looking for something to call, and finding nothing teaches them to
       distrust the crash rather than the claim.
       AND THE SUBJECT HAS MOVED, WHICH IS WHY THIS PROBE NOW NAMES A DIFFERENT INTERFACE. The paragraph above
       is still exactly right about the failure mode and was WRONG about two of the three things it listed as
       absent: PERFORMANCE TIMELINE §5.1 Queue a PerformanceEntry and §4's PerformanceObserver are both built
       (core/timing/performance_observer.c), so a probe asking about `PerformanceObserver` would fire on every
       document while naming steps whose real prerequisite is somewhere else entirely — the stale-probe defect
       arriving through the instrument that exists to catch it.
       WHAT IS ACTUALLY THERE NOW is PERFORMANCE TIMELINE §3's PerformanceEntry (core/timing/performance_entry.c),
       USER TIMING §2.2's PerformanceMark over it, §5.1 and §4's observer. What is still absent is the ENTRY
       THESE TWO STEPS WOULD MINT: PerformancePaintTiming, whose entry type nothing in this build produces and
       whose interface object is on no realm's global — so these steps have no object to construct and §5.1 has
       nothing to receive. That interface is the member whose ARRIVAL gives these steps work, which is what
       core/realm.h says a probe's path must name; the buffer map is a separate absence that
       core/timing/performance_entry.h states where the buffer would live. */
    realm_awaits(docctx, "PerformancePaintTiming",
                "update the rendering steps 20 and 21 RECORD RENDERING TIME and MARK PAINT TIMING queue "
                "performance entries of the `paint` entry type, and this build has no producer for one: "
                "PerformancePaintTiming is absent, so there is no object for these steps to mint. What "
                "receives one already exists — PERFORMANCE TIMELINE §5.1 Queue a PerformanceEntry, in "
                "core/timing/performance_observer.c — so build the interface, declare its entry type through "
                "performance_observer_declare_entry_type, then both steps");
}

/* HTML §15.3.2's sizes of doc's child navigables, from its container's layout. Returns a step code for the machine to
   return where an ask rests, or 0 when each is written. */
static int ur_size_children(JSContext *ctx, JSUpdateRendering *s, JSContext *docctx, UrPaint *u)
{
    JSValue nav;

    while (nav = iframe_child_navigable(docctx, u->sized), window_proxy_is(nav)) {
        int rc = layout_job_fork(ctx, &s->hdr, u->job);
        bool done;

        if (rc) { JS_FreeValue(ctx, nav); return rc; }
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(u->job);
        done = viewport_size_child(docctx, nav);
        layout_job_leave(u->job);
        rest_unit_end();
        JS_FreeValue(ctx, nav);
        if (layout_job_declined(u->job)) {
            rc = layout_job_fork(ctx, &s->hdr, u->job);
            return rc ? rc : JS_STEP_YIELD;
        }
        if (!done) {
            layout_job_rested(u->job);
            METRIC_ADD(paint_rests, 1);
            return JS_STEP_YIELD;
        }
        u->sized++;
    }
    JS_FreeValue(ctx, nav);
    return 0;
}

#if APICLIENT_DEV
/* A document whose frame no write raised (core/rendering/visual_update.h) looks as it did: `f` has the ink of the last
   one. */
static void ur_assert_ink_raised(JSContext *docctx, const DocumentPaintFrame *f)
{
    const DocumentPaintFrame *last = painted_frame_last(docctx);

    if (last == NULL || visual_update_moves(docctx) || document_paint_is_patched(last) || document_paint_is_patched(f)) return;
    DCHECKF(display_list_ink(document_paint_list(last)) == display_list_ink(document_paint_list(f)),
            "frame %llu draws other ink than frame %llu and no write between them raised a visual update, so a page with "
            "nothing else to do would have kept the old picture: the write of what changed is to call "
            "visual_update_element_changed or visual_update_document_changed",
            (unsigned long long)document_paint_serial(f), (unsigned long long)document_paint_serial(last));
}
#define DCHECK_INK_RAISED(docctx, f) ur_assert_ink_raised(docctx, f)
/* Whether two frames of one size draw the same pixels, at `at` and `bt`; where they do not, `*x` and `*y` is the first that
   differs. */
static bool ur_draws_alike(const DocumentPaintFrame *a, const double (*at)[2], const DocumentPaintFrame *b, const double (*bt)[2],
                           size_t *x, size_t *y)
{
    RasterSurface p, q;
    DocumentPaintCount count;
    size_t i = 0, end;
    bool alike;

    (void)document_paint_raster(a, at, &p, &count);
    (void)document_paint_raster(b, bt, &q, &count);
    end = raster_surface_bytes(&p) < raster_surface_bytes(&q) ? raster_surface_bytes(&p) : raster_surface_bytes(&q);
    while (i + 4 <= end && memcmp(p.px + i, q.px + i, 4) == 0) i += 4;
    alike = i >= end && raster_surface_bytes(&p) == raster_surface_bytes(&q);
    *x = p.width ? i / 4 % (size_t)p.width : 0;
    *y = p.width ? i / 4 / (size_t)p.width : 0;
    raster_surface_free(&p);
    raster_surface_free(&q);
    return alike;
}
/* A document only whose scroll positions were written looks as its last frame does at them: `f`, painted there, draws those
   pixels. */
static void ur_assert_scrolled(JSContext *docctx, const DocumentPaintFrame *f)
{
    const DocumentPaintFrame *last = painted_frame_last(docctx);
    double (*scroll)[2];
    size_t n, x, y;

    if (last == NULL || !visual_update_moves(docctx) || visual_update_repaints(docctx) ||
        (scroll = document_paint_scroll_ask(last, docctx, &n)) == NULL)
        return;
    if (!ur_draws_alike(last, (const double (*)[2])scroll, f, NULL, &x, &y))
        DCHECKF(false, "frame %llu, its window at (%g, %g) and %zu scroll containers at theirs, does not draw what painting the "
                "document there does, first at device pixel (%zu, %zu): a mark of it reads a scroll position its place "
                "(core/paint/paint_property_tree_builder.h) does not move by and is not bound to it (display_list_bind_scroll)",
                (unsigned long long)document_paint_serial(last), scroll[0][0], scroll[0][1], n - 1, x, y);
    free(scroll);
}
/* A frame that took the marks that stand from the last one painted whole draws what painting the document whole does. */
static void ur_assert_patched(JSContext *docctx, const DocumentPaintFrame *patched, const DocumentPaintFrame *f)
{
    size_t n, x, y;
    double (*scroll)[2] = document_paint_scroll_ask(patched, docctx, &n);

    DCHECK(scroll != NULL, "a frame that takes marks from the last whole one does not draw the scroll positions it was made at");
    DCHECKF(ur_draws_alike(patched, (const double (*)[2])scroll, f, NULL, &x, &y),
            "frame %llu, which lays the marks of what was written and takes the others from the last frame painted whole, does "
            "not draw what painting the document whole does, first at device pixel (%zu, %zu): the write of what differs is to "
            "name the element it reaches (visual_update_element_ink_changed), or raise a layout input",
            (unsigned long long)document_paint_serial(patched), x, y);
    free(scroll);
}
#define DCHECK_SCROLLED(docctx, f) ur_assert_scrolled(docctx, f)
#define DCHECK_PATCHED(docctx, patched, f) ur_assert_patched(docctx, patched, f)
#else
#define DCHECK_INK_RAISED(docctx, f) ((void)0)
#define DCHECK_SCROLLED(docctx, f) ((void)0)
#define DCHECK_PATCHED(docctx, patched, f) ((void)0)
#endif

/* Whether step 22 paints a frame it need not: a dev build paints the first, second, fourth and so on of a path's all the
   same, to compare. */
static bool ur_paints_anyway(JSContext *docctx)
{
#if APICLIENT_DEV
    const uint32_t n = visual_update_frame_unraised(docctx);

    return (n & (n - 1)) == 0;
#else
    (void)docctx;
    return false;
#endif
}

/* Step 22's frame of doc, begun on the entered job: one that paints what was written since the last where that will do. One
   painted though nothing was written is whole, to be compared with the last. */
static DocumentPaintFrame *ur_paint_begin(JSContext *docctx, UrPaint *u)
{
    DocumentPaintFrame *f = u->patched == NULL && visual_update_repaints(docctx) ? document_paint_begin_patch(docctx) : NULL;

    return f != NULL ? f : document_paint_begin(docctx, document_associated(docctx));
}

/* The frame `u` painted is what doc looks like: publishes it. False where doc is to be painted once more first, whole, which a
   dev build does of the first, second, fourth and so on of a path's patched frames, to compare the two. */
static bool ur_publish(JSContext *docctx, UrPaint *u)
{
    DocumentPaintFrame *f = u->frame;
    double (*scroll)[2] = NULL;
    size_t n = 0;

    u->frame = NULL;
    if (document_paint_is_patched(f)) {
        METRIC_ADD(frames_patched, 1);
        if (ur_paints_anyway(docctx)) {
            u->patched = f;
            return false;
        }
        scroll = document_paint_scroll_ask(f, docctx, &n);
        CHECK(scroll != NULL, "a frame that takes marks from the last whole one does not draw the scroll positions it was made at");
    } else {
        DCHECK_INK_RAISED(docctx, f);
        DCHECK_SCROLLED(docctx, f);
        if (u->patched != NULL) {
            DCHECK_PATCHED(docctx, u->patched, f);
            document_paint_frame_free(docctx, u->patched);
            u->patched = NULL;
        }
    }
    painted_frame_publish(docctx, f);
    if (scroll != NULL) painted_frame_scroll(docctx, (const double (*)[2])scroll, n);
    free(scroll);
    return true;
}

/* Whether doc looks as its last frame does, so step 22 leaves that one standing: no write since raised a visual update, or
   its scroll positions' alone, which the frame then stands at. */
static bool ur_shows_last(JSContext *docctx)
{
    const DocumentPaintFrame *last = painted_frame_last(docctx);
    double (*scroll)[2];
    size_t n;

    if (last == NULL || visual_update_repaints(docctx)) return false;
    if (!visual_update_moves(docctx)) {
        if (ur_paints_anyway(docctx)) return false;
        METRIC_ADD(frames_standing, 1);
        return true;
    }
    if (ur_paints_anyway(docctx) || (scroll = document_paint_scroll_ask(last, docctx, &n)) == NULL) return false;
    painted_frame_scroll(docctx, (const double (*)[2])scroll, n);
    free(scroll);
    METRIC_ADD(frames_moved, 1);
    return true;
}

/* The tab of doc's node navigable shows doc's title, as step 22's user interface. */
static void ur_title(JSContext *docctx)
{
    size_t raw_n, n;
    char *raw = document_title(lxb_dom_interface_node(document_associated(docctx)), &raw_n);
    char *title = encoding_scalar_value_string(raw, raw_n, &n);

    painted_frame_titled(docctx, title, n);
    free(title);
    free(raw);
}

/* Step 22's close and step 23: doc reflects its current state, so its pending visual update is taken. */
static void step_22_close_and_23(JSContext *docctx)
{
    visual_update_taken(docctx);
    /* STEP 23 — "process top layer removals given doc", which is CSS Positioned Layout Level 4 §3.3 Top Layer
       Manipulation's own algorithm and whose note names this step as its ONE caller: "this is intended to be
       called during the 'Update the Rendering' step of HTML's rendering algorithm. It is not intended to be
       called by other algorithms."
       IT IS A CALL AND NOT A `realm_awaits` ANY MORE, and the probe that stood here is deleted rather than
       re-aimed because its sentence has become false: it said the top layer "is filled by `dialog.showModal()`
       and by fullscreen", and neither of those is in this build while the layer is filled anyway — HTML §6.12
       The popover attribute's show popover step 18 adds an element to it and its hide a popover step 12
       REQUESTS a removal, which is exactly the pending set this step drains. */
    top_layer_process_removals(docctx, document_object(docctx));
}

static int js_update_rendering_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSUpdateRendering *s = st;
    JSContext *docctx;
    int r, k;

    /* THE PAGE'S CODE THREW, AND THAT IS NOT THIS TASK'S COMPLETION. §8.12 Animation frames invokes an animation frame callback
       with "report" and §2.9 says the same of a listener: the exception is REPORTED and the walk CONTINUES. So
       this machine DECLARES catches_abrupt and the throw arrives here as a value instead of tearing the
       machine down — which is what used to happen, and it cost more than it looked like: steps 15 through 23
       of that frame were skipped, the remaining callbacks were left for the NEXT frame, and the exception
       itself was swallowed with nothing anywhere to say a page had thrown.
       REPORTING IT IS §8.1.4.6, and it is a COMPONENT — core/events/report_exception.c, which fires `error` at
       the global carrying an ErrorEvent. This site named it as absent and it was built for exactly this caller
       (error_event.c's own comment says so); DOM §2.9's throwing listener is the second caller and RESIZE
       OBSERVER §3.4.6's loop error is the third, all through the one operation.
       THE REPORT PARKS, because firing that event runs the page's code — so the work record is this machine's
       and the walk resumes at `report_throw` with the report finished. Reporting a throw by RESUMING rather
       than by returning is what keeps steps 15-23 of the frame running, which is what "report and continue"
       means. */
    if (JS_IsException(cb_result)) {
        cb_result = JS_UNDEFINED;
        s->exc = JS_GetException(ctx);
        s->reporting = 1;
        /* The abandoned request's buffer is this machine's, so it is released HERE rather than left for a new
           request to overwrite — step_call_run only frees what it placed when it is RESUMED, and this one
           never will be. */
        STEP_CB_FOREACH(s->cb, k) { JS_FreeValue(ctx, s->cb[k]); s->cb[k] = JS_UNDEFINED; }
        if (s->hdr.stage == UR_REVEAL) {
            s->fphase = 0;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->i++;                      /* this document is revealed; the reveal is not retried */
        } else if (s->hdr.stage == UR_MEDIA) {
            s->fphase = 0;
            JS_FreeValue(ctx, s->ev);
            JS_FreeValue(ctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            s->m++;                      /* §4.2 latched the new state before the fire: on to the next target */
        } else if (s->hdr.stage == UR_RESIZE) {
            s->fphase = 0;
            JS_FreeValue(ctx, s->ev);
            JS_FreeValue(ctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            /* §13.1 latched the new dimensions before the fire — the condition is "changed since the last time
               these steps were RUN", and they ran — so the same size never fires twice and the walk moves to
               the other half of the step rather than re-asking. */
            if (++s->rhalf > 1) { s->rhalf = 0; s->i++; }
        } else if (s->hdr.stage == UR_SCROLL) {
            s->fphase = 0;
            JS_FreeValue(ctx, s->ev);
            JS_FreeValue(ctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            /* §13.2's step 2 walks the list ONCE and step 3 empties it, so a pair whose fire completed
               abruptly is spent either way — the walk moves to the next pair rather than re-firing one the
               page has already been given. The list is emptied at the end of this document's walk exactly as
               it would have been. */
            s->sv++;
        } else if (s->hdr.stage == UR_ANIM) {
            s->fphase = 0;
            JS_FreeValue(ctx, s->ev);
            JS_FreeValue(ctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            s->av++;                     /* §4.4 step 4 cleared the queue: the event is spent, on to the next */
        } else if (s->hdr.stage == UR_FRAMES) {
            s->cphase = 0;
            JS_FreeValue(ctx, s->fn);
            s->fn = JS_UNDEFINED;
            s->k++;                      /* §8.12 Animation frames removed the callback before invoking it: on to the next */
            s->checkpointing = 1;
        } else if (s->hdr.stage == UR_BROADCAST) {
            if (s->ro16 == UR16_DELIVER) {
                /* AN ABRUPT COMPLETION HERE IS THIS ENGINE'S, NOT THE PAGE'S, for UR_FOCUS's reason below.
                   RESIZE OBSERVER §3.4.6 states three steps and none of them throws, and an `error` listener's
                   own exception is REPORTED inside §2.9's dispatch, so a listener never reaches this far.
                   What is left is an allocation failure or a capability of the fire machine that is not built,
                   and this document's error is then undelivered — the page is not told that its observations
                   were skipped, which is the one thing §3.4.6 exists to say. */
                DFAIL("update the rendering step 16.3's DELIVER RESIZE LOOP ERROR completed abruptly — RESIZE "
                      "OBSERVER §3.4.6 states no step that throws and §2.9 reports an `error` listener's own "
                      "exception inside the dispatch, so this is the engine's own failure and doc's skipped "
                      "observations were never reported to the page");
                resize_observer_loop_error_release(ctx, &s->roerr);
                resize_observer_loop_error_start(&s->roerr);
                /* THIS DOCUMENT'S DELIVERY IS SPENT, exactly as UR_AUTO's and UR_FOCUS's are, and here the
                   walk MUST say so rather than merely may: nothing between here and the next gather clears
                   [[skippedTargets]], so a walk that re-entered step 16.3 would mint a second ErrorEvent,
                   fail the same way and never advance — an abrupt completion turned into a spin. */
                s->ro16 = UR16_ENTER;
                s->i++;
            } else {
                DCHECK(s->ro16 == UR16_LOOP,
                       "update the rendering step 16 took an abrupt completion at a position inside the step "
                       "that runs none of the page's code — only step 16.2.6.1's invoke calls it");
                /* RESIZE OBSERVER §3.4.5 "Broadcast active resize observations" STEP 2.4's OWN SECOND
                   SENTENCE: "If this throws an exception, report the exception."
                   So the throw is not this algorithm's completion — step 2.5 still runs, this observer's
                   [[activeTargets]] is still cleared, and the walk still moves to the next observer rather
                   than re-invoking a callback the page has already been given. */
                s->cphase = 0;
                JS_FreeValue(ctx, s->robc);
                s->robc = JS_UNDEFINED;
                resize_observer_broadcast_finish(doc_realm(ctx, s), s->ro);
                s->ro++;
                s->checkpointing = 1;
            }
        } else if (s->hdr.stage == UR_AUTO) {
            /* AN ABRUPT COMPLETION HERE IS THIS ENGINE'S, NOT THE PAGE'S, for UR_FOCUS's reason one arm down:
               §6.6.7 states no step that throws, and a `focus` listener's own exception is REPORTED inside
               §2.9's dispatch. What is left is an allocation failure or a capability of §6.6.7's machine that
               is not built — and the candidates list was emptied and the flag set before the focusing steps
               ran (§6.6.7 steps 5.11.1-5.11.2), so this document's autofocus is spent either way and the walk
               moves on rather than re-flushing a list that is now empty. */
            DFAIL("update the rendering step 7's FLUSH AUTOFOCUS CANDIDATES completed abruptly — §6.6.7 states "
                  "no step that throws and §2.9 reports a focus listener's own exception inside the dispatch, "
                  "so this is the engine's own failure and doc's autofocus candidates were left half-drained");
            s->cphase = 0;
            s->i++;
        } else if (s->hdr.stage == UR_FOCUS) {
            /* AN ABRUPT COMPLETION HERE IS THIS ENGINE'S, NOT THE PAGE'S — which is what makes it a crash and
               not a report. §6.6.4 states no step that throws, and a `blur` listener that throws is REPORTED
               inside §2.9's dispatch (that machine declares catches_abrupt and reports there), so a listener's
               exception never reaches this far. What is left is an allocation failure or a capability of the
               focus machine that is not built, and the fixup then did NOT happen: the focused area is still
               designating something that is not a focusable area, so the next frame runs the same repair and
               fails the same way. A release build cannot build the missing capability, so there the exception
               takes §8.1.4.6's path above with every other one that escapes a task. */
            DFAIL("update the rendering step 17's FOCUSING STEPS completed abruptly — §6.6.4 states no step "
                  "that throws and §2.9 reports a listener's own exception inside the dispatch, so this is "
                  "the engine's own failure and doc's focused area was left unrepaired");
            s->cphase = 0;
            s->i++;
        }
    }

    /* Web IDL §3.12 "Invoking callback functions"' return step after an animation frame callback or a
       ResizeObserver callback: clean up after running script, whose HTML §8.1.4.4 step 3 performs a microtask
       checkpoint, and only then the report of a "report" exception. */
    if (s->checkpointing) {
        r = step_checkpoint_run(ctx, &s->hdr);
        if (r) return r;
        s->checkpointing = 0;
    }

    /* §8.1.4.6, PERFORMED AND RESUMED. The report fires an `error` event, so it parks inside its own dispatch
       and this machine is re-entered with that dispatch's answer — which is why the flag is sticky and the
       resume is here rather than in the branch that set it. Reporting by RESUMING is the whole of what "report
       and continue" buys: steps 15-23 of the frame still run, and the remaining callbacks are still this
       frame's rather than the next one's. */
    if (s->reporting) {
        int rr = report_exception_run(ctx, &s->rep, s->exc, cb_result, out_cb, out_argc);

        cb_result = JS_UNDEFINED;
        if (rr > 0)
            return rr;
        s->reporting = 0;
        JS_FreeValue(ctx, s->exc);
        s->exc = JS_UNDEFINED;
    }

    if (s->hdr.stage == UR_DOCS) {
        /* EVERY OWNED FIELD IS ON THE STATE BEFORE ANYTHING THAT CAN FAIL — the failure path tears the machine
           down through fini, which frees exactly what the state holds. */
        s->docs = s->ev = s->target = s->fn = s->exc = s->robc = JS_UNDEFINED;
        s->frame_ts = s->layout_start = JS_UNDEFINED;
        intersection_observer_walk_start(&s->iow);
        resize_observer_walk_start(&s->row);
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        /* The report's own record, zeroed before anything can throw — a step state arrives with the INTEGER 0
           in every JSValue slot, and the report's teardown frees exactly what it holds. */
        report_exception_work_start(&s->rep);
        s->reporting = s->checkpointing = 0;
        /* Step 16.3's record, for the same reason and on the same terms: its ErrorEvent and its fire buffer
           are on the state before anything that can fail, so a teardown frees exactly what it holds. */
        resize_observer_loop_error_start(&s->roerr);
        s->nro = s->ro = 0;
        s->rodepth = 0;
        s->rostyled = s->robegun = s->ro16 = 0;
        s->i = s->ndocs = s->nframe = s->k = s->nmedia = s->m = 0;
        s->nsev = s->sv = 0;
        s->nanev = s->av = 0;
        s->fphase = s->cphase = s->snapped = s->msnapped = s->ssnapped = s->asnapped = 0;
        STEP_GOTO(s->hdr.stage, UR_REVEAL, &s->cphase, &s->fphase, NULL);
        /* STEP 1: frameTimestamp is the event loop's LAST RENDER OPPORTUNITY TIME — the moment the in-parallel
           loop recorded when it decided there was one, not the moment this task happens to run. */
        s->frame_ts = event_loop_last_render(ctx);
        /* STEPS 2-5 */
        s->quiet_framed = rendering_frame_runs_page_code(ctx) ? -1 : engine_framed_coord();
        s->docs = rendering_collect_docs(ctx, NULL);
        {
            JSValue len = JS_GetPropertyStr(ctx, s->docs, "length");
            JS_ToUint32(ctx, &s->ndocs, len);
            JS_FreeValue(ctx, len);
        }
        JS_FreeValue(ctx, cb_result);
        /* The walk is O(the page's frame tree), which is the page's to choose — so the machine offers the
           scheduler the chance to take the flow before the first document's author code runs. */
        return JS_STEP_YIELD;
    }

    if (s->hdr.stage == UR_REVEAL) {
        /* STEP 6: "For each doc of docs: reveal doc." */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                STEP_GOTO(s->hdr.stage, UR_AUTO, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (s->fphase == 0 && JS_IsUndefined(s->ev)) {
                s->ev = page_reveal_begin(docctx);   /* §7.4.6.3 steps 1-3, and mint the event */
                if (JS_IsUndefined(s->ev)) { s->i++; continue; }   /* step 1: already revealed */
            }
            {
                JSValue g = JS_GetGlobalObject(docctx);
                r = event_target_fire_run(docctx, &s->fphase, STEP_CB(s->cb), g, s->ev, JS_UNDEFINED, cb_result,
                                          &s->not_canceled, out_cb, out_argc);
                JS_FreeValue(docctx, g);
            }
            if (r > 0) return r;                     /* parked on the page's listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->i++;
        }
    }

    if (s->hdr.stage == UR_AUTO) {
        /* STEP 7: "For each doc of docs, FLUSH AUTOFOCUS CANDIDATES for doc IF ITS NODE NAVIGABLE IS A
           TOP-LEVEL TRAVERSABLE."
           THE CONDITION IS THE STEP'S, so it is asked here rather than inside the algorithm — and it is not
           decoration. §6.6.7's insertion steps append to the TOP-LEVEL traversable's active document's list
           however deeply nested the element is, so every other document's list is empty by construction;
           flushing one would set a processed flag on a document whose candidates all live somewhere else.
           §6.6.7 asserts the same condition at its own entry, from the other side.
           IT IS ITS OWN STAGE, AND ONE DOCUMENT PER REST, because §6.6.7 step 5.11.3 runs §6.6.4's focusing
           steps at the page's `blur`, `focusout`, `focus` and `focusin` listeners — a stage that spanned two
           documents would be a stage the scheduler cannot preempt between. The WALK OF THE CANDIDATES is
           §6.6.7's own machine and rests once per candidate there, which is what makes a document whose markup
           marked a hundred controls resumable mid-list rather than drained in one step. */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                s->rhalf = 0;
                STEP_GOTO(s->hdr.stage, UR_RESIZE, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (s->cphase == 0 && !window_proxy_is_top_level(document_window_proxy(docctx))) {
                s->i++;
                continue;
            }
            r = autofocus_flush_run(docctx, &s->cphase, STEP_CB(s->cb), cb_result, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's focus listeners */
            cb_result = JS_UNDEFINED;
            s->i++;
        }
    }

    if (s->hdr.stage == UR_RESIZE) {
        /* STEP 8: "For each doc of docs: run the RESIZE STEPS for doc." CSSOM VIEW §13.1 is those steps, and it
           is TWO ordered conditions over two different targets:
             1. if doc's viewport has had its width or height changed since the last time these steps were run,
                fire an event named `resize` at the Window object associated with doc;
             2. if the VisualViewport associated with doc has had its scale, width or height changed since the
                last time these steps were run, fire `resize` at the VisualViewport.
           NEITHER COMPARISON IS MADE HERE. The viewport is viewport.c's fact and the visual viewport is
           visual_viewport.c's, and each latches what it saw into a per-realm record whose writes the COW delta
           captures — so a flow that reached this frame has its own answer to "since the last time", which is
           what makes the question meaningful when several flows are exploring one document. A width remembered
           in this machine's state would be a second answer to the one fact, and it would be the frame's rather
           than the flow's.
           `resize` IS A PLAIN Event, not bubbling and not cancelable: §13.1 says "fire an event named resize",
           and DOM §2.4's fire uses the Event interface and leaves both flags unset unless the caller says
           otherwise. It is TRUSTED, because the user agent is what fired it.
           IT IS ITS OWN STAGE, AND ONE TARGET PER REST, because each fire runs the page's `resize` listeners —
           and a page's resize handler is characteristically the most expensive one it has. */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                s->ssnapped = 0;
                STEP_GOTO(s->hdr.stage, UR_SCROLL, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (s->fphase == 0 && JS_IsUndefined(s->ev)) {
                bool changed = s->rhalf == 0 ? viewport_resize_changed(docctx)
                                             : visual_viewport_resize_changed(docctx);
                if (!changed) {
                    if (++s->rhalf > 1) { s->rhalf = 0; s->i++; }
                    continue;
                }
                s->ev = event_new(docctx, "resize", false, false);
                CHECK(!JS_IsException(s->ev), "the resize steps could not allocate their event");
                /* THE TARGET IS HELD ACROSS THE FIRE, because the fire parks: §13.1's two targets are the
                   Window and the object `visualViewport` answers with, and the second is only reachable while
                   doc is fully active — which it is, because step 2 collected only fully active documents. */
                s->target = s->rhalf == 0 ? JS_GetGlobalObject(docctx) : visual_viewport_object(docctx);
                DCHECK(JS_IsObject(s->target),
                       "the resize steps found no target for a document step 2 collected — step 2's list is "
                       "fully active documents, and a fully active document has both a Window and the "
                       "VisualViewport §4 says its `visualViewport` answers with");
            }
            r = event_target_fire_run(docctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED,
                                      cb_result, &s->not_canceled, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's `resize` listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->ev);
            JS_FreeValue(docctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            if (++s->rhalf > 1) { s->rhalf = 0; s->i++; }
        }
    }

    if (s->hdr.stage == UR_SCROLL) {
        /* Step 9: "For each doc of docs: run the scroll steps for doc." CSSOM View §13.2 "Scrolling" is those
           steps: the pending scroll events are taken, each pair is fired in the order it was added, and the
           taken list is emptied (core/dom/scroll_events.h owns the list and the order). This machine owns the
           firing, which runs the page's listeners and parks, so the stage rests once per pair. `ssnapped`
           keeps the take and the empty at the walk's two ends: a resume landing mid-drain must not take again. */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                s->msnapped = 0;
                STEP_GOTO(s->hdr.stage, UR_MEDIA, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (!s->ssnapped) {
                s->nsev = scroll_events_scroll_steps_begin(docctx);   /* step 1, and step 2's extent */
                s->sv = 0;
                s->ssnapped = 1;
            }
            if (s->sv >= s->nsev) {
                scroll_events_scroll_steps_end(docctx);               /* step 3 */
                s->ssnapped = 0;
                s->i++;
                continue;
            }
            if (s->fphase == 0 && JS_IsUndefined(s->ev)) {
                /* THE TARGET IS HELD ACROSS THE FIRE for step 10's reason one stage down: the pair names it,
                   and the fire parks between naming it and dispatching at it. */
                scroll_events_item(docctx, s->sv, &s->target, &s->ev);
                DCHECK(JS_IsObject(s->target),
                       "§13.2's scroll steps step 2 produced a pair whose target is not an object — every "
                       "append in core/dom/scroll_events.c places an `EventTarget`, which is what §13.2 says "
                       "the pair's first half is");
            }
            r = event_target_fire_run(docctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED,
                                      cb_result, &s->not_canceled, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's `scroll` listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->ev);
            JS_FreeValue(docctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            s->sv++;
        }
    }

    if (s->hdr.stage == UR_MEDIA) {
        /* STEP 10: "For each doc of docs: evaluate media queries and report changes for doc." CSSOM VIEW §4.2's
           own walk is the inner loop — every MediaQueryList that has doc as its document, IN THE ORDER THEY
           WERE CREATED, oldest first — and it fires at each one whose matches state has changed.
           IT IS ITS OWN STAGE, AND ONE TARGET PER REST, because firing runs the page's `change` listeners: a
           stage that spanned two targets would be a stage the scheduler cannot preempt between, which is the
           unsuspendable span CLAUDE.md forbids wherever author code runs. */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                s->asnapped = 0;
                STEP_GOTO(s->hdr.stage, UR_ANIM, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (!s->msnapped) {                      /* the collection, snapshotted — see media_query_list.h */
                s->nmedia = media_query_list_count(docctx);
                s->m = 0;
                s->msnapped = 1;
            }
            if (s->m >= s->nmedia) {
                s->msnapped = 0;
                s->i++;
                continue;
            }
            if (s->fphase == 0 && JS_IsUndefined(s->ev)) {
                s->ev = media_query_list_change(docctx, s->m, &s->target);   /* §4.2, including its latch */
                if (JS_IsUndefined(s->ev)) { s->m++; continue; }   /* this target's state has not changed */
            }
            r = event_target_fire_run(docctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED, cb_result,
                                      &s->not_canceled, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's `change` listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->ev);
            JS_FreeValue(docctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            s->m++;
        }
    }

    if (s->hdr.stage == UR_ANIM) {
        /* STEP 11: "For each doc of docs, update animations and send events for doc, passing in the relative high
           resolution time given frameTimestamp and doc's relevant global object as the timestamp." Web Animations
           §4.4 steps 1-5 are core/animation/document_animations.c's; steps 6-7 dispatch, one event per rest,
           because each dispatch runs the page's listeners. Steps 12 and 13 follow for every doc. */
        for (;;) {
            if (s->i >= s->ndocs) {
                for (s->i = 0; s->i < s->ndocs; s->i++)
                    steps_12_to_13(doc_realm(ctx, s));
                s->i = 0;
                s->snapped = 0;
                STEP_GOTO(s->hdr.stage, UR_FRAMES, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (!s->asnapped) {
                JSValue now = hr_time_relative(docctx, s->frame_ts);

                s->nanev = document_animations_update(docctx, now);
                JS_FreeValue(docctx, now);
                s->av = 0;
                s->asnapped = 1;
            }
            if (s->av >= s->nanev) {
                document_animations_dispatch_end(docctx);
                s->asnapped = 0;
                s->i++;
                continue;
            }
            if (s->fphase == 0 && JS_IsUndefined(s->ev))
                document_animations_event_at(docctx, s->av, &s->target, &s->ev);
            r = event_target_fire_run(docctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED,
                                      cb_result, &s->not_canceled, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's animation event listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->ev);
            JS_FreeValue(docctx, s->target);
            s->ev = s->target = JS_UNDEFINED;
            s->av++;
        }
    }

    if (s->hdr.stage == UR_FRAMES) {
        /* STEP 14: "For each doc of docs: run the animation frame callbacks for doc, passing the relative high
           resolution time of frameTimestamp." HTML §8.12 Animation frames's own three steps are the inner loop. */
        for (;;) {
            if (s->i >= s->ndocs) {
                /* STEP 15: unsafeStyleAndLayoutStartTime. It is the moment step 20's "record rendering time"
                   measures from, so it is READ here from the one clock rather than invented at the step that
                   consumes it — and the two are asserted against each other, which is the only thing that
                   makes reading it worth anything while the consumer is absent.
                   IT IS READ HERE BECAUSE STEP 15 IS HERE. It used to be read at UR_PAINT, after steps 16-18,
                   which was invisible while every one of those was an assertion and stopped being invisible
                   the moment step 17 became an algorithm that runs the page's `blur` listeners: the interval
                   step 20 reports would then have excluded the style and layout it is named after and included
                   none of it. */
                JS_FreeValue(ctx, s->layout_start);
                s->layout_start = event_loop_now(ctx);
                /* READ FROM THE CLOCK'S OWN ORDER, NOT RE-COMPUTED — over two known moments this is exactly
                   the `>=` that stood here, and over an unknown one a comparison is an arm to take rather
                   than a fact to test, so it asks what this flow already DECIDED and fires on a decided
                   contradiction (core/timing/event_loop.h). */
                DCHECK(event_loop_before_decided(ctx, s->layout_start, s->frame_ts) != 1,
                       "update the rendering step 15 recorded a style-and-layout start time BEFORE the "
                       "frameTimestamp its task was queued with — both come from the ONE virtual clock, and "
                       "step 20 records the interval between them");
                s->i = 0;
                s->ro16 = UR16_ENTER;
                STEP_GOTO(s->hdr.stage, UR_BROADCAST, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (!s->snapped) {                       /* §8.12 Animation frames step 2: the keys, snapshotted */
                s->nframe = animation_frame_snapshot(docctx);
                s->k = 0;
                s->snapped = 1;
            }
            if (s->k >= s->nframe) {
                animation_frame_run_end(docctx, s->nframe);
                s->snapped = 0;
                s->i++;
                continue;
            }
            if (s->cphase == 0 && JS_IsUndefined(s->fn)) {
                s->fn = animation_frame_take(docctx, s->k);   /* §8.12 Animation frames step 3, including its re-check */
                if (JS_IsUndefined(s->fn)) { s->k++; continue; }
            }
            {
                /* THE RELATIVE HIGH RESOLUTION TIME GIVEN frameTimestamp AND doc's RELEVANT GLOBAL OBJECT —
                   HR-TIME §4's operation, and the argument list of this step names it rather than describing
                   it, so it is COMPUTED here and not approximated. frameTimestamp is an UNSAFE moment (step 1
                   takes it from the event loop's last render opportunity time, and step 15 takes
                   unsafeStyleAndLayoutStartTime off the same clock); what a callback receives is that moment
                   coarsened and measured from ITS OWN document's time origin. This used to pass frameTimestamp
                   itself under a comment claiming it was already the relative time — equal only while every
                   environment's origin is zero, which stops being true the moment a page has a second
                   document, and wrong in exactly the direction that makes a child frame's animation clock run
                   ahead of the document it is in.
                   IT IS ASKED OF docctx, because the step says doc's relevant global object: a conversion done
                   in the machine's own realm would measure every child document's frame from the top-level
                   traversable's origin, which is the defect §3.7 exists to prevent one link up.
                   Web IDL §3.12 invokes a callback with thisArg UNDEFINED when none is given, which is what
                   §8.12 Animation frames gives; a sloppy callback still sees the global because that substitution is the
                   language's, and a strict one must see undefined. */
                JSValue now = hr_time_relative(docctx, s->frame_ts), out;
                JSValueConst argv[1];

                argv[0] = now;
                r = step_call_run(docctx, &s->cphase, STEP_CB(s->cb), s->fn, JS_UNDEFINED, 1, argv, cb_result,
                                  &out, out_cb, out_argc);
                JS_FreeValue(docctx, now);
                if (r > 0) return r;                 /* parked on the page's animation callback */
                /* §8.12 Animation frames invokes with "report": the callback's return value is discarded. */
                JS_FreeValue(docctx, out);
            }
            cb_result = JS_UNDEFINED;
            JS_FreeValue(docctx, s->fn);
            s->fn = JS_UNDEFINED;
            s->k++;
            s->checkpointing = 1;            /* a park here re-enters at the checkpoint above the report */
            r = step_checkpoint_run(ctx, &s->hdr);
            if (r) return r;
            s->checkpointing = 0;
        }
    }

    if (s->hdr.stage == UR_BROADCAST) {
        /* STEP 16, whose sub-steps are quoted in full above the UR16_* enumeration.
           ONE CALLBACK PER REST, and the rest point is step 16.2.6.1's invoke rather than the document or the
           turn: §3.4.5 step 2.4 INVOKES the page's ResizeObserver callback, which may loop, await, mutate the
           DOM, fork or park to the cold tier, so a stage that spanned two of them would be a stage the
           scheduler cannot preempt between and a `While true` around them would be the drive-to-completion
           this engine aborts on.
           THIS LOOP IS UNBOUNDED AND THAT IS THE STANDARD'S DESIGN, not an omission. What ends it is
           §3.4.1's DEPTH NARROWING — each turn gathers only observations DEEPER than everything already
           broadcast — and an observation the narrowing skips is REPORTED by step 16.3 rather than dropped,
           which is the opposite of a cap. */
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                STEP_GOTO(s->hdr.stage, UR_FOCUS, &s->cphase, &s->fphase, &s->roerr.phase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);

            if (s->ro16 == UR16_ENTER) {
                s->rodepth = 0;                                  /* STEP 16.1 */
                s->robegun = 0;
                s->ro16 = UR16_LOOP;
                continue;
            }

            if (s->ro16 == UR16_LOOP) {
                if (!s->robegun) {
                    if (!s->rostyled) {
                        r = ur_style_recalc(ctx, s, docctx);             /* STEP 16.2.1 — see above */
                        if (r) return r;
                        s->rostyled = 1;
                    }
                    /* STEPS 16.2.2 THROUGH 16.2.4 ARE A WORK-SET THAT IS EMPTY BY CONSTRUCTION, asserted
                       two-sidedly rather than skipped. 16.2.3 walks "each element element with 'auto' used
                       value of 'content-visibility'", and this engine's cascade carries no such property at
                       all, so that walk has nothing to visit, `hadInitialVisibleContentVisibilityDetermination`
                       is still false at 16.2.4 and its `continue` cannot be taken.
                       IT IS ASKED OF THE CASCADE AND NOT THROUGH `realm_awaits`, and that is core/realm.h's
                       own rule rather than a preference: the producer here is not a member a page could name.
                       An element gets that used value from a STYLESHEET as readily as from any IDL attribute,
                       so a member probe would answer NO for a document that had it, and core/realm.h records
                       what that mistake cost the last time it was made. `css_computed_models` is this tree's
                       canonical way to ask the cascade what it carries — seven other files ask it of some
                       property — and core/dom/element_view.c asks it of THIS one, at the disjunct of
                       `scrollIntoView` step 7 that wants the very walk 16.2.3 wants. So this ROUTES to the
                       existing spelling rather than adding a second answer to one question, and the day the
                       property lands both sites fire together. */
                    DCHECK(!css_computed_models("content-visibility"),
                           "css-contain-2's `content-visibility` is in this engine's cascade now, so update "
                           "the rendering step 16.2.3 has elements to walk: DETERMINE PROXIMITY TO THE "
                           "VIEWPORT for each element with an 'auto' used value, and step 16.2.4's `continue` "
                           "then restarts step 16.2's loop before it gathers — which is what makes an initial "
                           "visibility determination reach the style and layout of the SAME frame. Build the "
                           "walk and 16.2.2's flag; core/dom/element_view.c's scrollIntoView wants it too");
                    r = resize_observer_gather(docctx, &s->hdr, &s->row, s->rodepth);   /* STEP 16.2.5 */
                    if (r) return r;
                    s->rostyled = 0;
                    if (!resize_observer_has_active(docctx)) {    /* STEP 16.2.7: "Otherwise, break." */
                        s->ro16 = UR16_SKIPPED;
                        continue;
                    }
                    /* STEP 16.2.6.1's broadcast — §3.4.5 step 1 and step 2's list, snapshotted. */
                    s->nro = resize_observer_broadcast_begin(docctx);
                    s->ro = 0;
                    s->robegun = 1;
                }
                if (s->ro < s->nro) {
                    /* §3.4.5 step 2 for observer `ro`. The prepare runs steps 2.1 to 2.3 and returns
                       JS_UNDEFINED for step 2.1's "continue"; it is asked ONCE per observer and held across
                       the invoke, because asking again on the resume would mint a second set of entries and
                       overwrite the lastReportedSizes step 2.3.3 has already latched. */
                    if (s->cphase == 0 && JS_IsUndefined(s->robc)) {
                        r = resize_observer_broadcast_prepare(docctx, &s->hdr, &s->row, s->ro, &s->robc);
                        if (r) return r;
                        if (JS_IsUndefined(s->robc)) { s->ro++; continue; }   /* step 2.1 */
                    }
                    {
                        /* STEP 2.4: "Invoke observer.[[callback]] with entries as the first argument and
                           observer as the second argument and callback this value." Three operands, in the
                           order §3.4.5 names them and the order resize_observer.h states the triple in — the
                           OBSERVER is both the `this` value and the second argument, which is what lets a
                           callback written as an arrow function still reach the observer it was given. */
                        JSValue fn = JS_GetPropertyUint32(docctx, s->robc, 0);
                        JSValue observer = JS_GetPropertyUint32(docctx, s->robc, 1);
                        JSValue entries = JS_GetPropertyUint32(docctx, s->robc, 2);
                        JSValueConst argv[2];
                        JSValue out;

                        argv[0] = entries;
                        argv[1] = observer;
                        r = step_call_run(docctx, &s->cphase, STEP_CB(s->cb), fn, observer, 2, argv,
                                          cb_result, &out, out_cb, out_argc);
                        JS_FreeValue(docctx, fn);
                        JS_FreeValue(docctx, observer);
                        JS_FreeValue(docctx, entries);
                        if (r > 0) return r;             /* parked on the page's ResizeObserver callback */
                        /* §3.4.5 states no use for the callback's return value — a ResizeObserverCallback is
                           `undefined (...)` in §2.2's IDL — so it is discarded rather than read. */
                        JS_FreeValue(docctx, out);
                    }
                    cb_result = JS_UNDEFINED;
                    JS_FreeValue(docctx, s->robc);
                    s->robc = JS_UNDEFINED;
                    resize_observer_broadcast_finish(docctx, s->ro);          /* step 2.5 */
                    s->ro++;
                    s->checkpointing = 1;    /* a park here re-enters at the checkpoint above the report */
                    r = step_checkpoint_run(ctx, &s->hdr);
                    if (r) return r;
                    s->checkpointing = 0;
                    continue;
                }
                {
                    /* §3.4.5 step 3's return value, into STEP 16.2.6.1's assignment.
                       THE DEPTH IS FINITE HERE AND THAT IS WHAT KEEPS THIS LOOP PREEMPTIBLE. §3.4.2's "has
                       active resize observations" is true exactly when some observer's [[activeTargets]] is
                       non-empty, and that is exactly the condition step 2.1 does NOT continue past — so a turn
                       that reached this point invoked at least one callback, which is at least one rest point,
                       and step 2.3.5 lowered step 1's ∞ to a real node depth. Were both false the `for` above
                       would spin inside ONE C activation with the interpreter never regaining control, which
                       is why the invariant is asserted here rather than assumed. */
                    double shallowest = resize_observer_broadcast_depth(docctx);

                    DCHECK(shallowest < HUGE_VAL,
                           "RESIZE OBSERVER §3.4.5 step 3 returned ∞ for a document §3.4.2 had just said HAS "
                           "ACTIVE RESIZE OBSERVATIONS — the two are one condition read from two ends, so "
                           "this turn of update the rendering step 16.2 broadcast to nobody, rested nowhere "
                           "and is about to gather at the same depth again");
                    s->rodepth = (int32_t)shallowest;
                    s->robegun = 0;                      /* STEP 16.2.6.2: "Continue." */
                }
                continue;
            }

            if (s->ro16 == UR16_SKIPPED) {
                /* STEP 16.3's condition, asked ONCE per document. Nothing between here and the next gather
                   clears [[skippedTargets]] — §3.4.1 is what empties it and this document's loop has already
                   broken — so a condition re-asked after the delivery would answer true for ever and deliver
                   the same error every time the walk came back. */
                if (!resize_observer_has_skipped(docctx)) { s->ro16 = UR16_ENTER; s->i++; continue; }
                resize_observer_loop_error_start(&s->roerr);
                s->ro16 = UR16_DELIVER;
                continue;
            }

            DCHECK(s->ro16 == UR16_DELIVER,
                   "update the rendering step 16 resumed at a position inside the step that it does not have");
            /* STEP 16.3: "deliver resize loop error given doc" — RESIZE OBSERVER §3.4.6, whose step 3 REPORTS
               the event, which runs the page's `error` listeners, which is why it is a request this machine
               parks on rather than a call. */
            r = resize_observer_loop_error_run(docctx, &s->roerr, cb_result, out_cb, out_argc);
            if (r > 0) return r;                         /* parked on the page's `error` listeners */
            cb_result = JS_UNDEFINED;
            s->ro16 = UR16_ENTER;
            s->i++;
        }
    }

    if (s->hdr.stage == UR_FOCUS) {
        /* STEP 17, THE FOCUS FIXUP RULE: "For each doc of docs, if the focused area of doc is not a focusable
           area, then run the focusing steps for doc's viewport, and set doc's relevant global object's
           navigation API's focus changed during ongoing navigation to false."
           THE CONDITION IS ASKED AT EACH DOCUMENT'S TURN and never snapshotted for the walk, because repairing
           docs[0] can move the focus through docs[1]: the focusing steps designate a focused area in every
           document of the new focus chain, so a later document's answer is decided by an earlier one's repair.
           A snapshot taken up front would fix up a document the walk had already fixed.
           IT IS ITS OWN STAGE, AND ONE DOCUMENT PER REST, because the focusing steps fire `blur`, `focusout`,
           `focus` and `focusin` at the page's listeners — a stage that spanned two documents would be a stage
           the scheduler cannot preempt between. */
        for (;;) {
            if (s->i >= s->ndocs) {
                for (s->i = 0; s->i < s->ndocs; s->i++)
                    step_18(doc_realm(ctx, s));
                s->i = 0;
                STEP_GOTO(s->hdr.stage, UR_INTERSECT, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            if (s->cphase == 0) {
                /* The condition's box test is asked on a layout job this machine owns for the activation. */
                LayoutJob *job = layout_job_take();
                bool focusable;

                layout_job_enter(job);
                focusable = focus_focused_area_is_focusable(docctx);
                layout_job_leave(job);
                layout_job_release(job);
                if (focusable) { s->i++; continue; }
                /* THE STEP'S SECOND HALF: "and set doc's relevant global object's NAVIGATION API's `focus
                   changed during ongoing navigation` to false" (HTML §7.2.6.8's flag). It is INSIDE the branch,
                   where the standard puts it — the repair and the clear are one conditional, and §6.6.4's focus
                   update steps step 4.1.1 is what SET the flag in the first place. */
                navigation_set_focus_changed(docctx, false);
            }
            r = focus_viewport_run(docctx, &s->cphase, STEP_CB(s->cb), cb_result, out_cb, out_argc);
            if (r > 0) return r;                     /* parked on the page's focus listeners */
            cb_result = JS_UNDEFINED;
            s->i++;
        }
    }

    if (s->hdr.stage == UR_INTERSECT) {
        /* STEP 19: "For each doc of docs, run the UPDATE INTERSECTION OBSERVATIONS steps for doc, passing in
           the relative high resolution time given now and doc's relevant global object as the timestamp."
           WHAT THE HTML TEXT CALLS `now` IS BOUND NOWHERE IN THIS ALGORITHM — the twenty-three steps bind
           `frameTimestamp` (step 1, the event loop's last render opportunity time) and
           `unsafeStyleAndLayoutStartTime` (step 15) and no `now` at all, which is checkable against the
           standard's own text and is an editorial defect in it rather than a value this engine is failing to
           produce. `frameTimestamp` is the moment passed: it is the one frame moment the algorithm binds and
           the one step 14 passes to the animation frame callbacks, so an entry's `time` and a rAF callback's
           argument name the same frame — which is what a bundle that measures both expects.
           THE CONVERSION IS NOT MADE HERE. §2.3 makes an entry's `time` relative to the time origin of "the
           global object associated with the IntersectionObserver INSTANCE", which is the observer's own realm
           and not `doc`'s — those differ for the ordinary case of an implicit-root observer constructed inside
           an iframe, whose root is the top-level browsing context's document. So the UNSAFE moment is handed
           over and §3.2.6 converts it against the realm that owns the entry.
           The steps run no author code, so the walk rests only inside its own layout. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        for (;;) {
            if (s->i >= s->ndocs) {
                s->i = 0;
                STEP_GOTO(s->hdr.stage, UR_PAINT, &s->cphase, &s->fphase, NULL);
                break;
            }
            docctx = doc_realm(ctx, s);
            r = intersection_observer_update(docctx, &s->hdr, &s->iow, s->frame_ts);
            if (r) return r;
            s->i++;
        }
    }

    DCHECK(s->hdr.stage == UR_PAINT,
           "update the rendering resumed into a stage §8.1.7.3 does not have");
    /* STEPS 20-23 for each doc. Step 22 is "update the rendering or user interface of doc and its node navigable to
       reflect the current state". Where a reader is shown the user interface (rendering_shows_frames) that is a paint,
       kept by core/paint/painted_frame.h as what doc looks like until its next rendering opportunity. It is work of the
       document's size, so it rests between CSS 2.1 §E.2's offers: each activation paints
       rest_unit_items(REST_UNIT_PAINT_OFFERS) of them on the job the step owns, and the next continues at the offer the
       walk stopped before. The sizes of doc's child navigables, which script reads, are written in every agent. */
    JS_FreeValue(ctx, cb_result);
    if (s->i >= s->ndocs) {
        DCHECKF(s->quiet_framed < 0 || engine_framed_coord() == s->quiet_framed,
                "a frame whose documents held nothing that runs the page's code (rendering_frame_runs_page_code) "
                "ran %lld units of it — the frame-vs-arrival race takes such a frame as commuting with an "
                "arrival (clause 2: the frame queues no page code), so the step that ran it belongs in that "
                "predicate", (long long)(engine_framed_coord() - s->quiet_framed));
        event_loop_rendering_turn(ctx);
        return JS_STEP_DONE;
    }
    docctx = doc_realm(ctx, s);
    {
        size_t n = rest_unit_items(REST_UNIT_PAINT_OFFERS);
        bool more = true;
        UrPaint *u = s->paint;

        if (u == NULL) {
            lxb_dom_document_t *doc = document_associated(docctx);

            DCHECK(doc != NULL, "update the rendering step 22 reached a document whose realm has none — step 2's "
                                "list holds fully active documents");
            steps_20_and_21(docctx);
            u = lexbor_calloc(1, sizeof *u);
            CHECK(u != NULL, "update the rendering step 22 could not allocate its paint");
            u->job = layout_job_take();
            s->paint = u;
        }
        g_updated = 1;
        if (g_shows && u->frame == NULL && u->patched == NULL && !u->painted) u->painted = ur_shows_last(docctx);
        if (g_shows && !u->painted) {
            if (u->frame == NULL) {
                int rc = ur_paint_root_style_ask(ctx, s, docctx, u);

                if (rc) return rc;
                layout_job_enter(u->job);
                u->frame = ur_paint_begin(docctx, u);
            } else {
                int rc = layout_job_fork(ctx, &s->hdr, u->job);

                if (rc) return rc;
                layout_job_enter(u->job);
            }
            while (n-- > 0 && document_paint_ready(u->frame) && (more = document_paint_step(u->frame))) {}
            if (!more) document_paint_finish(u->frame);
            layout_job_leave(u->job);
            if (layout_job_declined(u->job)) {
                int rc = layout_job_fork(ctx, &s->hdr, u->job);

                return rc ? rc : JS_STEP_YIELD;
            }
            if (more) {
                layout_job_rested(u->job);
                METRIC_ADD(paint_rests, 1);
                return JS_STEP_YIELD;
            }
            u->painted = ur_publish(docctx, u);
            if (!u->painted) return JS_STEP_YIELD;
        }
        if (g_shows && visual_update_pending(docctx)) ur_title(docctx);
        {
            int rc = ur_size_children(ctx, s, docctx, u);

            if (rc) return rc;
        }
        s->paint = NULL;
        layout_job_release(u->job);
        step_22_close_and_23(docctx);
        free(u);
    }
    s->i++;
    if (s->i < s->ndocs) return JS_STEP_YIELD;
    event_loop_rendering_turn(ctx);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_update_rendering_def = {
    sizeof(JSUpdateRendering), js_update_rendering_step, js_update_rendering_fini, 0,
    .catches_abrupt = 1,   /* §8.12 Animation frames step 3 and §2.9 invoke the page's code with "report": a throw is a VALUE */
    .visit = js_update_rendering_visit,
    .algorithm = "HTML §8.1.7.3 update the rendering — the rendering task source's task",
    .steps = UPDATE_RENDERING_STEPS,
    .host_steps = 1   /* the realm slot's driver is only ever a queued task's callee */
};

/* ---- the in-parallel loop --------------------------------------------------------------------------------- */

/* Its step 1, "wait until at least one navigable ... might have a rendering opportunity", over the same walk
   step 2 makes. It is asked BEFORE the clock moves, so it must not itself move it. */
static bool rendering_any_opportunity(JSContext *ctx, RenderingExclusions *ex)
{
    JSValue docs = rendering_collect_docs(ctx, ex), len;
    uint32_t n = 0;

    len = JS_GetPropertyStr(ctx, docs, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, docs);
    return n > 0;
}

/* Counts one decline under `arm` and returns the 0 the caller answers. Each ask ends in one grant or one
   decline, and a fork in a comparison below can finish one ask twice, so outcomes never fall below asks. */
static int rendering_declined(RenderingDecline arm)
{
    long asks, grants, out = 0;
    int k;

    DCHECK(arm < RENDERING_DECLINE_N, "a rendering decline names no arm of rendering_run_opportunity");
    g_census.declines[arm]++;
    dom_cow_rendering_stats(&asks, &grants, NULL, NULL);
    for (k = 0; k < RENDERING_DECLINE_N; k++) out += g_census.declines[k];
    DCHECKF(asks <= grants + out, "rendering_run_opportunity was asked %ld times and ended %ld times (%ld "
            "grants, %ld declines): an ask left by a return that is neither", asks, grants + out, grants, out);
    return 0;
}

void rendering_census(RenderingCensus *out)
{
    DCHECK(out != NULL, "the rendering decline census was asked into nowhere");
    *out = g_census;
}

/* The next frame's moment, owned by the caller: the last render opportunity time plus one frame, or `now` where
   the clock has already passed it while work was due. That comparison is of two moments on one clock and a
   fork wherever either is unknown, which either can be once a timer with an unknown expiry has fired: on one
   arm the page's animation callbacks see the frame they asked for, on the other the moment the timer left. */
/* The next frame's deadline as the race against an arrival names it: the rendering opportunity it would be on
   this timeline, which its moment (the clock at the last one, plus the frame interval) is not. */
static void rendering_deadline_name(JSContext *ctx, EventLoopDeadlineName *name)
{
    double taken = event_loop_render_opportunities(ctx);

    DCHECK(taken >= 0 && taken == (double)(uint64_t)taken,
           "the rendering opportunities a timeline has taken are not a count — event_loop_set_last_render "
           "adds one to a record field that starts at 0");
    snprintf(name->s, sizeof name->s, "HTML §8.1.7.3 Processing model: rendering opportunity number %llu",
             (unsigned long long)taken + 1);
}

/* Whether an animation of a document of this event loop went on without the frames that would only have moved it. */
static bool rendering_frames_skipped(JSContext *ctx)
{
    JSValue all = navigable_tree_order(ctx), len = JS_GetPropertyStr(ctx, all, "length");
    uint32_t n = 0, i;
    bool skipped = false;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n && !skipped; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);

        skipped = document_animations_skip_frames(window_proxy_realm(ctx, proxy));
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
    return skipped;
}

/* The frame after the last one, or now where that moment is past; where frames were skipped it is the next of them, on the grid
   they would have kept. */
static JSValue rendering_next_frame(JSContext *ctx, JSValueConst now)
{
    JSValue last = event_loop_last_render(ctx), ms = JS_NewFloat64(ctx, RENDERING_FRAME_MS);
    JSValue next = event_loop_moment_plus(ctx, last, ms);

    JS_FreeValue(ctx, ms);
    JS_FreeValue(ctx, last);
    if (event_loop_before(ctx, next, now)) {
        double at, passed;

        if (JS_IsNumber(next) && JS_IsNumber(now) && rendering_frames_skipped(ctx)) {
            JS_ToFloat64(ctx, &at, next);
            JS_ToFloat64(ctx, &passed, now);
            passed = at + ceil((passed - at) / RENDERING_FRAME_MS) * RENDERING_FRAME_MS;
            JS_FreeValue(ctx, next);
            return JS_NewFloat64(ctx, passed);
        }
        JS_FreeValue(ctx, next);
        next = JS_DupValue(ctx, now);
    }
    return next;
}

/* The frame at `next` against the arrivals still to come, the race the in-parallel step's move asks: forked, or,
   where its two orders are one outcome (event_loop_race_commutes), ordered with no fork. This merges nothing:
   where the orders cannot differ there is no fork to merge. */
static int rendering_frame_before_arrival(JSContext *ctx, JSValueConst next, const char *name)
{
    return event_loop_race_commutes(ctx, EVENT_LOOP_DEADLINE_RENDERING)
         ? event_loop_deadline_first_commuting(ctx, next, name)
         : event_loop_deadline_first(ctx, EVENT_LOOP_DEADLINE_RENDERING, next, name);
}

/* HTML §8.1.7.3's in-parallel steps 2 and 3 for a frame that is due: the opportunity is taken at the clock's moment and
   its rendering task queued. */
static void rendering_queue(JSContext *ctx)
{
    JSContext *topctx;
    JSValue driver;

    event_loop_set_last_render(ctx);                 /* step 2 */

    /* STEP 3: "For each navigable that has a rendering opportunity, queue a global task on the rendering task
       source given navigable's active window to update the rendering". The navigables are those "whose active
       document's relevant agent's event loop is eventLoop" (step 1), so the task is given the window of the
       FIRST navigable of this agent's walk (core/frame/navigable.h's navigable_tree_order): the top-level
       traversable when this agent holds it, and otherwise the root this instance holds under a peer's
       navigable. One task covers them all, since the algorithm's own steps iterate every document of the
       event loop in its realm; the spec's note calls the other tasks redundant. */
    {
        JSValue all = navigable_tree_order(ctx);
        JSValue first = JS_GetPropertyUint32(ctx, all, 0);

        DCHECK(window_proxy_is(first) && window_proxy_materialized(first),
               "this agent's navigable walk listed no navigable whose document it holds — the document asking "
               "for a rendering opportunity is one, so the walk and the asking realm have come apart");
        topctx = window_proxy_realm(ctx, first);
        JS_FreeValue(ctx, first);
        JS_FreeValue(ctx, all);
    }
    driver = realm_value_get(topctx, g_driver_slot);
    DCHECK(JS_IsFunction(topctx, driver),
           "the rendering task source has no driver in this realm — rendering_install_driver is what mints "
           "one, and a realm without it would queue a task nothing can run");
    JS_EnqueueCallTask(topctx, driver, 0, NULL, TASK_SOURCE_RENDERING);
    JS_FreeValue(topctx, driver);
    /* AND THE GRANT, WITH THE STANDING FLOW'S SITE SET — the other half of solver/dom_cow.h's pair, and the
       reason it is HERE rather than at the top: this is the moment §8.1.7.3's in-parallel list step 3 defines,
       and the flow standing at it is the one whose document the frame is OF. Last in the function for
       dom_site_note's reason — the census asks the allocator and an ask can SELL A FLOW, so it runs where
       nothing this function still holds is dereferenced again. */
    dom_cow_rendering_granted();
}

int rendering_run_opportunity(JSContext *ctx)
{
    JSValue now, next;
    EventLoopDeadlineName name;

    /* The ask, ahead of the decline arms (rendering.h's RenderingDecline) — solver/dom_cow.h states why
       the census is a pair. Each arm below is the machine working, so a census of grants alone could not tell
       a run whose scheduler never reached this rung from one whose gate always said no. */
    dom_cow_rendering_asked();
    DCHECK(g_ready, "rendering_run_opportunity was asked in an agent whose rendering component is not declared; "
                    "rendering_init sets the hook after the latch and rendering_free clears it before");
    {
        RenderingExclusions ex = { 0, 0, 0, 0 };

        if (!rendering_any_opportunity(ctx, &ex)) {   /* step 1: nothing might have one */
            g_census.step1_no_navigable += ex.none;
            g_census.step1_hidden += ex.hidden;
            g_census.step1_render_blocked += ex.blocked;
            g_census.step1_no_work += ex.idle;
            return rendering_declined(RENDERING_DECLINE_NO_OPPORTUNITY);
        }
    }
    now = event_loop_now(ctx);
    next = rendering_next_frame(ctx, now);
    /* ONE CLOCK, TWO SOURCES. §8.1.7.3 step 2.1 gives the scheduler exactly one freedom — which task queue to
       take a task from — and it is not a freedom to run a task before the moment it becomes due. A timer that
       expires before the next frame is ahead of it on the same clock, so this yields and the timer source
       runs; the frame is still there to be taken on the next pass, at its own moment.
       THE COMPARISON IS ASKED OF THE TIMER SOURCE RATHER THAN COMPUTED FROM A MOMENT IT HANDS OVER. An expiry
       is not always a number — §8.7's `timeout` can be unknown external input — and where it is not, the order
       between the two sources is a FORK with two real arms rather than a value to read. Asked there, this
       caller gets the answer either way; asked here, it would have had a `double` that could not represent one
       of them. */
    if (timer_due_before(ctx, next)) {
        JS_FreeValue(ctx, next);
        JS_FreeValue(ctx, now);
        return rendering_declined(RENDERING_DECLINE_TIMER_FIRST);
    }
    /* A frame strictly ahead of the clock is reached by moving it, which stands in for §8.1.7.3 Processing
       model's wait ("Wait until at least one navigable ... might have a rendering opportunity"). A reply in
       flight arrives at a moment the network decides, and the section determines a rendering opportunity from
       the display and the page, never from the network, so whether the frame or the arrival comes first is
       the race a timer's deadline has: event_loop_deadline_first asks it, and a 1 licenses the move below.
       The strictly-ahead order is asked, not inferred: over an unknown moment `next == now` manufactures no
       time, and the answer is what event_loop_advance_to's premise invariant reads.
       On the arm where the arrival is first nothing is dropped: the frame is not consumed, the last render
       opportunity time is not moved, and the flow parks host-owed until the reply is paid. */
    rendering_deadline_name(ctx, &name);
    if (event_loop_before(ctx, now, next) && !rendering_frame_before_arrival(ctx, next, name.s)) {
        JS_FreeValue(ctx, next);
        JS_FreeValue(ctx, now);
        return rendering_declined(RENDERING_DECLINE_REPLY_OWED);
    }
    /* The timer source is the other thing due on this clock and it is NOT due before `next` — which is what
       the question above established, so nothing is already due to move past and the assert is told so
       (JS_UNDEFINED is "no other source is due", which the `-1` sentinel used to say). The asks above are path
       work and can carry the clock to `next` themselves (event_loop_reach). */
    event_loop_reach(ctx, next, JS_UNDEFINED);
    JS_FreeValue(ctx, next);
    JS_FreeValue(ctx, now);
    rendering_queue(ctx);
    return 1;
}

bool rendering_starved(JSContext *ctx)
{
    double ms = event_loop_render_opportunities(ctx) == 0 ? RENDERING_FRAME_MS : RENDERING_STARVED_MS;

    return (double)event_loop_since_rendering(ctx) >= ms * EVENT_LOOP_WORK_PER_MS && rendering_any_opportunity(ctx, NULL);
}

void rendering_queue_starved(JSContext *ctx)
{
    dom_cow_rendering_asked();
    DCHECK(rendering_starved(ctx), "a rendering task was put ahead of the ready tasks while rendering was not starved");
    engine_task_arrival(FLOW_WORK_SEQ_AHEAD);
    rendering_queue(ctx);
    engine_task_arrival(0);
}

/* The rendering task source as the event loop's deadline race reads it (event_loop.h's EventLoopDeadlineOps):
   the frame rendering_run_opportunity would take, which that step re-derives on the deadline-first arm. */
static int rendering_deadline_pending(JSContext *ctx) { return rendering_any_opportunity(ctx, NULL); }

static int rendering_deadline(JSContext *ctx, JSValue *when, EventLoopDeadlineName *name)
{
    JSValue now;

    if (!rendering_any_opportunity(ctx, NULL)) return 0;
    now = event_loop_now(ctx);
    *when = rendering_next_frame(ctx, now);
    JS_FreeValue(ctx, now);
    rendering_deadline_name(ctx, name);
    return 1;
}

static int rendering_deadline_runs_page_code(JSContext *ctx) { return rendering_frame_runs_page_code(ctx); }

static const EventLoopDeadlineOps rendering_deadline_ops = { rendering_deadline_pending, rendering_deadline,
                                                             rendering_run_opportunity, rendering_deadline_runs_page_code };

void rendering_init(JSContext *ctx)
{
    DCHECK(!g_ready, "rendering_init ran twice — one event loop per agent");
    g_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_update_rendering_def);
    CHECK(g_stepid >= 0, "no step id for update-the-rendering");
    g_driver_slot = realm_value_declare(ctx, "§8.1.7.3 updateTheRendering");
    g_ready = 1;
    realm_declare_intrinsic(rendering_install_driver);
    /* THE DRIVER MUST ASK, so it is told where to — registered exactly as the timer step is, and for the same
       reason: the scheduler may not depend on the browser half by name. A host that drives its own pump asks
       rendering_run_opportunity directly. */
    engine_set_rendering_hooks(rendering_run_opportunity, rendering_starved, rendering_queue_starved);
    event_loop_deadline_source_set(EVENT_LOOP_DEADLINE_RENDERING, &rendering_deadline_ops);
    agent_state_flag("rendering", &g_ready, "the declaration latch");
    agent_state_flag("rendering", &g_shows, "whether this agent's frames are read");
    agent_state_flag("rendering", &g_updated, "whether an update the rendering has asked that");
    agent_state_id("rendering", &g_stepid, "§8.1.7.3's update-the-rendering machine");
    agent_state_realm_slot("rendering", &g_driver_slot, "the per-realm slot the task source's driver is held in");
}

void rendering_shows_frames(void)
{
    DCHECK(g_ready, "an agent was said to show its frames before its rendering was declared");
    DCHECK(!g_updated, "an agent was said to show its frames after an update the rendering that painted none: whether it "
                       "paints is its role for its whole life, since the work of a paint is on each path's clock");
    g_shows = 1;
}

bool rendering_frames_shown(void) { return g_shows != 0; }

void rendering_install_driver(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_ready, "a realm asked for the rendering task source's driver before it was declared");
    /* Running twice in one realm is asserted by realm_value_set, which is where the first value is standing. */
    /* A step function nobody installs on any object: a page can neither see it nor replace it, and it carries
       THIS realm, which is what makes the task a GLOBAL task on this navigable's window. */
    fn = JS_NewCFunction2(ctx, NULL, "updateTheRendering", 0, JS_CFUNC_step, g_stepid);
    CHECK(!JS_IsException(fn), "the rendering task source's driver could not be allocated");
    realm_value_set(ctx, g_driver_slot, fn);
}

void rendering_free(JSRuntime *rt)
{
    (void)rt;
    /* NOT `if (!g_ready) return;`. The release is the inverse of the DECLARATION and rides the same row of
       core/platform.c's one list, whose declare pass is unconditional. */
    DCHECK(g_ready, "§8.1.7.3's rendering machinery was released in an agent that never declared it");
    g_ready = 0;
    g_shows = g_updated = 0;
    /* §8.1.7.3'S IN-PARALLEL HALF IS GIVEN BACK BY THE COMPONENT THAT CLAIMED IT. The slot lives on the ONE
       frontier (solver/engine.c) and names `rendering_run_opportunity` in this file — the defect
       core/agent_state.h found in idb_transaction. solver_agent_free asserts it. */
    engine_set_rendering_hooks(NULL, NULL, NULL);
    event_loop_deadline_source_set(EVENT_LOOP_DEADLINE_RENDERING, NULL);
    /* AND THE STEP ID, which this release used to keep. It names a registration in the runtime that is going
       away with it, and a second agent's declaration would have re-registered over the top of a number issued
       by a dead one — core/agent_state.h's fetch defect, asserted by the registry. */
    g_stepid = -1;
    g_driver_slot = JS_INVALID_CLASS_ID;   /* the drivers are the REALMS' — each goes with its context */
}
