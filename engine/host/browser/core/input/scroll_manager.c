/* A scroll the person's input makes. CSSOM View §3 leaves what a user's scroll moves to the user agent; this is
 * Chromium's: the scroll chain runs from the node outwards over the scroll containers the person may scroll, then the
 * viewport, then the container's document, and the first box the distance would move takes all of it. The move is
 * §3.1's perform a scroll, so `scroll` and `scrollend` follow as for a script's. Distances as Chrome 159.0.8154.112
 * measured them: a line is 40 pixels, a page 0.875 of the box's optimal viewing region, truncated.
 * A box that does not move ends the chain where its css-overscroll-1 `overscroll-behavior` on an axis of the distance is
 * `contain` or `none`: Chrome ends it for both axes, where §4.3 has each "considered independently".
 * Named residual. Not covered: Chrome's animated scroll, which fires `scroll` in each frame on the way. Next diff builds:
 * the user scroll as an animation of the box's position. Absence shows as: a page counting `scroll` events reading one for
 * a wheel notch. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/perform_scroll.h"
#include "core/frame/session_history.h"
#include "core/frame/window_proxy.h"
#include "core/input/person_scroll.h"
#include "core/input/scroll_manager.h"
#include "core/layout/scroll_container.h"

void scroll_manager_visit(JSContext *ctx, ScrollManagerRun *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
}

void scroll_manager_begin_box(ScrollManagerRun *r, lxb_dom_element_t *box, lxb_dom_node_t *doc, ScrollGranularity granularity,
                              double dx, double dy)
{
    DCHECK(r->job == NULL && doc != NULL && isfinite(dx) && isfinite(dy),
           "a scroll began inside another, in no document, or by a distance that is no number");
    memset(r, 0, sizeof *r);
    r->job = layout_job_take();
    r->doc = doc;
    r->at = box;
    r->alone = true;
    r->granularity = (uint8_t)granularity;
    r->dx = dx;
    r->dy = dy;
}

void scroll_manager_begin(ScrollManagerRun *r, lxb_dom_element_t *from, ScrollGranularity granularity, double dx,
                          double dy)
{
    DCHECK(from != NULL, "a scroll began from no element");
    scroll_manager_begin_box(r, from, lxb_dom_interface_node(lxb_dom_interface_node(from)->owner_document), granularity, dx, dy);
    r->alone = false;
}

/* The distance on one axis of the measured box, in CSS pixels. */
static double scroll_distance(const ScrollManagerRun *r, bool vertical)
{
    const ElementScrollingBox *b = &r->m.box;
    double d = vertical ? r->dy : r->dx;

    if (d == 0.0 || !(b->el ? scroll_container_user_scrolls(b->el, vertical)
                            : scroll_container_viewport_user_scrolls(r->doc, vertical)))
        return 0.0;
    switch ((ScrollGranularity)r->granularity) {
    case SCROLL_BY_PIXEL:    return d;
    case SCROLL_BY_LINE:     return d * 40.0;
    case SCROLL_BY_PAGE:
        return d * fmax(1.0, trunc((b->view_hi[vertical].px - b->view_lo[vertical].px) * 0.875));
    case SCROLL_BY_DOCUMENT: return d * b->area[vertical].px;
    }
    DFAIL("a scroll's granularity is none of ScrollGranularity's");
    return 0.0;
}

/* Scrolls the measured box, when the distance moves it. */
static bool scroll_box(ScrollManagerRun *r)
{
    const ElementScrollingBox *b = &r->m.box;
    double x = element_scrolling_measured_clamp(&r->m, false, b->cur[0] + scroll_distance(r, false));
    double y = element_scrolling_measured_clamp(&r->m, true, b->cur[1] + scroll_distance(r, true));

    if (x == b->cur[0] && y == b->cur[1]) return false;
    if (b->el) element_scrolling_scroll_element(&r->m, x, y, "auto");
    else {
        session_history_drop_kept_scroll(b->dctx);
        perform_scroll(b->dctx, b, x, y, lxb_dom_interface_element(document_root_node(b->dctx)), "auto");
        person_scroll_moved(b->dctx);
    }
    return true;
}

/* The element holding `r->doc`'s navigable in this agent, or NULL: a top-level document, or one whose container
   another instance holds. */
static lxb_dom_element_t *scroll_container_element(const ScrollManagerRun *r)
{
    JSContext *dctx = document_active_realm_of(r->doc);
    JSValue v = window_proxy_container(dctx, document_window_proxy(dctx));
    lxb_dom_element_t *el = element_of_value(v);

    JS_FreeValue(dctx, v);
    return el;
}

/* css-overscroll-1 §4 "Overscroll Behavior Properties": does the measured box, which did not move, let the scroll go on to the next one? The viewport's
   values are the root element's, as Chrome 159.0.8154.112 takes them (a `body`'s apply to its own box). `chain`
   differs from `auto` in overscroll affordances alone, which this user agent does not draw. */
static bool scroll_chains(const ScrollManagerRun *r)
{
    lxb_dom_element_t *el = r->m.box.el;

    if (el == NULL) {
        lxb_dom_node_t *root = document_root_node(r->m.box.dctx);

        if (root == NULL) return true;
        el = lxb_dom_interface_element(root);
        if (css_computed_keyword_is(el, "display", CSS_KEYWORD_NONE)) return true;
    }
    for (int a = 0; a < 2; a++) {
        CssKeyword k;

        if ((a == 0 ? r->dx : r->dy) == 0.0) continue;
        k = css_computed_keyword(el, a == 0 ? "overscroll-behavior-x" : "overscroll-behavior-y");
        if (k == CSS_KEYWORD_CONTAIN || k == CSS_KEYWORD_NONE) return false;
    }
    return true;
}

/* One rest unit of the walk; false once a box scrolled or the chain ended. */
static bool scroll_next(ScrollManagerRun *r)
{
    lxb_dom_element_t *box;

    if (r->open) {
        if (r->m.axis < 2 && element_scrolling_measure_next(&r->m)) return true;
        r->open = false;
        if (scroll_box(r) || r->alone) return false;
        if (scroll_box(r) || !scroll_chains(r)) return false;
        if (r->m.box.el) {
            r->at = css_parent_element(r->m.box.el);
            return true;
        }
        /* Named residual. Not covered: a chain that leaves this instance, where the container's document is another
           one's. Next diff builds: the rest of the distance handed to the embedder's instance by the zone. Absence
           shows as: a wheel over a cross-site frame that is at its end leaving the page still. */
        if ((r->at = scroll_container_element(r)) == NULL) return false;
        r->doc = lxb_dom_interface_node(lxb_dom_interface_node(r->at)->owner_document);
        return true;
    }
    for (box = r->at; box != NULL && !scroll_container_is(box);) box = css_parent_element(box);
    r->at = box;
    r->open = element_scrolling_measure_open(&r->m, box, r->doc);
    return true;
}

int scroll_manager_run(JSContext *ctx, JSStepHdr *hdr, ScrollManagerRun *r)
{
    bool more;
    int rc;

    DCHECK(r->job != NULL, "a scroll was run that scroll_manager_begin did not begin");
    /* An entry the job's fork delivers to: its arm is recorded before the walk runs again. */
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    layout_job_enter(r->job);
    more = scroll_next(r);
    layout_job_leave(r->job);
    if (layout_job_declined(r->job)) {
        rc = layout_job_fork(ctx, hdr, r->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (more) {
        layout_job_rested(r->job);
        return JS_STEP_YIELD;
    }
    layout_job_release(r->job);
    r->job = NULL;
    return 0;
}
