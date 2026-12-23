/* See selection_reveal.h. */
#include "check.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/editing/selection_reveal.h"
#include "solver/rest_unit.h"

void selection_reveal_visit(JSContext *ctx, SelectionReveal *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
}

/* Begins the walk over the boxes around the selection's moving end; `*none` where that is in no box. */
static bool reveal_begin_ask(SelectionReveal *r, const SelectionPoints *p, bool *none)
{
    lxb_dom_node_t *n = p->backward ? p->start_node : p->end_node, *c;
    uint32_t offset = p->backward ? p->start : p->end, i;
    lxb_dom_node_t *el = n->type == LXB_DOM_NODE_TYPE_ELEMENT ? n : flat_tree_parent(n);

    *none = true;
    if (el == NULL || el->type != LXB_DOM_NODE_TYPE_ELEMENT) return true;
    if (!element_view_box_tests_ask(el)) return false;
    if (!element_view_has_box(el)) return true;
    *none = false;
    r->walks = true;
    if (n == el) {
        /* A place before a break is on the break's line. */
        for (c = n->first_child, i = 0; c != NULL && i < offset; c = c->next) i++;
        if (c != NULL && c->type == LXB_DOM_NODE_TYPE_ELEMENT && c->ns == LXB_NS_HTML && c->local_name == LXB_TAG_BR) {
            element_scrolling_into_view_begin_character(&r->walk, lxb_dom_interface_element(el), c, 0);
        } else {
            element_scrolling_into_view_begin(&r->walk, lxb_dom_interface_element(el), SCROLL_LOGICAL_NEAREST,
                                              SCROLL_LOGICAL_NEAREST, NULL);
        }
        return true;
    }
    element_scrolling_into_view_begin_character(&r->walk, lxb_dom_interface_element(el), n, offset);
    return true;
}

int selection_reveal_run(JSContext *ctx, JSStepHdr *hdr, SelectionReveal *r)
{
    SelectionPoints p;
    LayoutJobDrive d;
    bool more = true, none = false;
    int rc;

    if (r->job == NULL) {
        r->job = layout_job_take();
        r->walks = false;
    }
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    layout_job_enter(r->job);
    if (r->walks) {
        more = element_scrolling_into_view_next(&r->walk, "auto");
    } else if (!document_fully_active(ctx) || !selection_points(ctx, node_of(document_object(ctx)), &p)) {
        more = false;
    } else {
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        if (layout_job_drive_begin_resting(&d) && reveal_begin_ask(r, &p, &none)) more = !none;
        layout_job_drive_end(&d);
        rest_unit_end();
    }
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
