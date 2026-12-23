/* The style change event's walk. See style_change_event.h. */
#include <stdbool.h>
#include <stdlib.h>

#include "check.h"
#include "core/animation/animation_holder.h"
#include "core/animation/css_animations.h"
#include "core/display_lock/display_lock.h"
#include "core/layout/generated_content.h"
#include "core/animation/document_animations.h"
#include "core/animation/css_transitions.h"
#include "core/animation/style_change_event.h"
#include "core/css/css_cascade_pass.h"   /* css_cascade_pass_element_shed */
#include "core/css/container_selector.h"
#include "core/css/css_computed_value.h"   /* css_parent_element, the chain the read walks */
#include "core/css/css_font_selector.h"
#include "core/css/css_style_declaration.h"
#include "core/css/style_image.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/rendering/visual_update.h"
#include "core/timing/thread_work.h"
#include "solver/flow.h"        /* the running flow's kept layout, which says what its writes reached */
#include "solver/rest_unit.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

struct StyleChangeWalk {
    LayoutJob      *job;      /* owned */
    LayoutJob      *laid;     /* owned: the flow's own layout while it answers a container's extent, NULL else */
    lxb_dom_node_t *root;     /* the Document; the running flow's nodes, shared by address */
    lxb_dom_node_t *cursor;   /* the element updated next; NULL once the walk is done */
    /* What the walk is over, in tree order, owned: the elements the writes since the last event reached (style_write_log.h), none
       above another, each with what is below it, or the Document. The cursor is in `part[part_at]`. */
    lxb_dom_node_t **part;
    size_t          part_n, part_at;
    bool            entered;   /* what is above the part was asked whether it hides it */
    bool            skipped;   /* and whether it is in contents an element skips, whose styles are not updated */
    lxb_dom_node_t *hidden;   /* the cursor or its outermost ancestor that is in no flat tree or displayed as `none`,
                                 or NULL: nothing under it is rendered */
    bool resolves;            /* a cascade input was written: the update of each element's animations is owed */
    bool loads;               /* each element's text starts its font loads */
    CssFontTextPlace text;    /* where those of the cursor's stand */
};

/* Lifetime counts over the process, read by the result document's census and by nothing that decides. */
STATIC_INSTRUMENT static unsigned long long g_elements, g_rests;

unsigned long long style_change_walk_elements_life(void) { return g_elements; }
unsigned long long style_change_walk_rests_life(void) { return g_rests; }

/* The element after `n` in flat_tree_covering_next's order: an element of a shadow tree has a style as any other. Every
   element comes after its css_parent_element, whose updated style it inherits. */
static lxb_dom_node_t *walk_next(lxb_dom_node_t *n, lxb_dom_node_t *root)
{
    do n = flat_tree_covering_next(n, root);
    while (n != NULL && n->type != LXB_DOM_NODE_TYPE_ELEMENT);
    return n;
}

static int walk_part_order(const void *a, const void *b)
{
    lxb_dom_node_t *const x = *(lxb_dom_node_t *const *)a, *const y = *(lxb_dom_node_t *const *)b;

    return x == y ? 0 : flat_tree_covering_precedes(x, y) ? -1 : 1;
}

/* The elements of `reached` that have none of it above them, in tree order. */
static void walk_parts_take(StyleChangeWalk *w, const ElementTable *reached)
{
    w->part = malloc((reached->n ? reached->n : 1) * sizeof *w->part);
    CHECK(w->part != NULL, "a style change event's elements could not be listed");
    for (size_t i = 0; i < reached->cap; i++) {
        lxb_dom_node_t *up = reached->v[i] != NULL ? lxb_dom_interface_node(reached->v[i]) : NULL;

        if (up == NULL) continue;
        do up = flat_tree_covering_parent(up);
        while (up != NULL && (up->type != LXB_DOM_NODE_TYPE_ELEMENT || !element_table_has(reached, lxb_dom_interface_element(up))));
        if (up == NULL) w->part[w->part_n++] = lxb_dom_interface_node(reached->v[i]);
    }
    qsort(w->part, w->part_n, sizeof *w->part, walk_part_order);
}

/* A walk over every element of the Document `root`'s shadow-including tree, or of what is under the `reached` ones where that is
   not NULL. OWNED. */
static StyleChangeWalk *style_change_walk_new(lxb_dom_node_t *root, const ElementTable *reached, bool resolves, bool loads)
{
    StyleChangeWalk *w = calloc(1, sizeof *w);

    CHECK(w != NULL, "a style change event's walk could not be allocated");
    DCHECK(root != NULL && root->type == LXB_DOM_NODE_TYPE_DOCUMENT, "a style change event was asked over no Document");
    /* Level 1 §3 compares each property's before-change style with its after-change style, which excludes the
       transitions this walk starts, completes and cancels. */
    w->job = layout_job_take_after_change();
    w->root = root;
    w->resolves = resolves;
    w->loads = loads;
    if (reached != NULL) {
        walk_parts_take(w, reached);
        w->cursor = w->part_n ? w->part[0] : NULL;
    } else {
        w->part = malloc(sizeof *w->part);
        CHECK(w->part != NULL, "a style change event's elements could not be listed");
        w->part[w->part_n++] = root;
        w->cursor = walk_next(root, root);
    }
    return w;
}

void style_change_walk_destroy(JSContext *ctx, void *walk)
{
    StyleChangeWalk *w = walk;

    (void)ctx;
    layout_job_release(w->job);
    if (w->laid != NULL) layout_job_release(w->laid);
    free(w->part);
    free(w);
}

/* Is `el`'s style readable now: its author match and those of the ancestors its `display: none` test reads,
   which are CSS Cascade §7.2's parent elements on the flattened tree (a slotted element's slot, a shadow root's
   host), the chain core/css/css_computed_value.h's css_parent_element walks for the read itself. */
static bool walk_style_ask(lxb_dom_node_t *el)
{
    lxb_dom_element_t *e;

    DCHECK(el->type == LXB_DOM_NODE_TYPE_ELEMENT, "a style change walk asked the style of a node that is no element");
    for (e = lxb_dom_interface_element(el); e != NULL; e = css_parent_element(e))
        if (!cssom_style_ask(e)) return false;
    return true;
}

/* Asks what is above the part the walk came to whether it hides it: an ancestor in no flat tree or displayed as `none`. False
   where a style it reads is not answered. */
static bool walk_enter(StyleChangeWalk *w)
{
    lxb_dom_node_t *up;

    if (w->entered) return true;
    for (up = flat_tree_covering_parent(w->cursor); w->hidden == NULL && up != NULL; up = flat_tree_covering_parent(up))
        if (up->type == LXB_DOM_NODE_TYPE_ELEMENT && flat_tree_parent(up) == NULL) w->hidden = up;
    if (w->hidden == NULL && flat_tree_parent(w->cursor) != NULL) {
        if (!walk_style_ask(w->cursor)) return false;
        for (up = flat_tree_parent(w->cursor); w->hidden == NULL && up != NULL; up = flat_tree_parent(up))
            if (up->type == LXB_DOM_NODE_TYPE_ELEMENT && css_computed_display_is(lxb_dom_interface_element(up), CSS_KEYWORD_NONE))
                w->hidden = up;
        w->skipped = w->hidden == NULL && display_lock_over(w->cursor, false) != NULL;
    }
    w->entered = true;
    return true;
}

/* Whether `n` is `at` or above it. */
static bool walk_holds(const lxb_dom_node_t *n, const lxb_dom_node_t *at)
{
    while (at != NULL && at != n) at = flat_tree_covering_parent(at);
    return at == n;
}

/* Moves the walk to the next element, past what is below the cursor where `past`, and releases the cascade's answers for each
   element whose subtree it has left: an element's style is computed from its own rules and its ancestors' styles, so no later element asks for them. A world
   that rests in its walk then holds the styles of one path and not of the document. */
static void walk_advance(StyleChangeWalk *w, bool past)
{
    lxb_dom_node_t *const part = w->part[w->part_at], *n = w->cursor, *kept;
    lxb_dom_node_t *next = past ? flat_tree_covering_next_past(n, part) : walk_next(n, part);

    if (next != NULL && next->type != LXB_DOM_NODE_TYPE_ELEMENT) next = walk_next(next, part);

    if (next != NULL) {
        kept = flat_tree_covering_parent(next);
    } else if (++w->part_at < w->part_n) {
        next = w->part[w->part_at];
        w->entered = w->skipped = false;
        for (kept = n; !walk_holds(kept, next); kept = flat_tree_covering_parent(kept)) {}
    } else {
        kept = w->root;
    }
    for (; n != kept; n = flat_tree_covering_parent(n)) {
        DCHECK(n != NULL, "a style change walk's next element is under no inclusive ancestor of the one before it");
        if (n == w->hidden) w->hidden = NULL;
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) css_cascade_pass_element_shed(lxb_dom_interface_element(n));
    }
    w->cursor = next;
}

/* Updates the animations and transitions of `el`'s pseudo-element `id`, `el` being rendered or not. One that generates no box runs
   none. */
static void walk_pseudo_update(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id, bool rendered)
{
    lxb_dom_element_t *pe = rendered ? generated_content_box(el, id) : NULL;

    if (pe != NULL) {
        css_animations_update(pe);
        css_transitions_update(pe);
    } else if (animation_holder_any_pseudo(el)) {
        pe = css_cascade_pass_pseudo_element(el, id);
        css_animations_update_unrendered(pe);
        css_transitions_update_unrendered(pe);
    }
}

/* The extent of the query container the walk's styles wait for, by the flow's own layout, which the frame after the walk paints:
   0 when they have it, otherwise a step code as below. */
static int walk_extent_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk *w)
{
    CssCascadeRecord *styles = layout_job_cascade_of(w->job);
    lxb_dom_element_t *c = styles->extent_wanted;
    const unsigned axes = styles->axes_wanted;
    LayoutJobDrive d;
    CssPx px[2];
    bool ready;
    int rc;

    if (w->laid == NULL) w->laid = layout_job_take_for_picture();
    if ((rc = layout_job_fork(ctx, hdr, w->laid))) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(w->laid);
    ready = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(lxb_dom_interface_node(c)) &&
            (!(axes & CONTAINER_AXIS_HORIZONTAL) || used_value_queried_extent_ask(c, false, &px[0])) &&
            (!(axes & CONTAINER_AXIS_VERTICAL) || used_value_queried_extent_ask(c, true, &px[1]));
    layout_job_drive_end(&d);
    layout_job_leave(w->laid);
    rest_unit_end();
    if (layout_job_declined(w->laid)) {
        rc = layout_job_fork(ctx, hdr, w->laid);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!ready) {
        layout_job_rested(w->laid);
        g_rests++;
        return JS_STEP_YIELD;
    }
    if (axes & CONTAINER_AXIS_HORIZONTAL) css_cascade_record_extent_give(styles, false, px[0]);
    if (axes & CONTAINER_AXIS_VERTICAL) css_cascade_record_extent_give(styles, true, px[1]);
    layout_job_release(w->laid);
    w->laid = NULL;
    return 0;
}

/* One activation for the machine `hdr`: 0 when every element is updated or a container's extent is awaited, otherwise the step
   code the machine returns (a rest, or a fork's). */
static int walk_styles_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk *w)
{
    LayoutJobDrive d;
    bool ready, rested = false, above = false;   /* `above`: the styles over the cursor are asked in this activation */
    int rc;

    rc = layout_job_fork(ctx, hdr, w->job);
    if (rc) return rc;
    if (w->cursor == NULL) return 0;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(w->job);
    ready = layout_job_drive_begin_resting(&d);
    while (ready && w->cursor != NULL) {
        lxb_dom_element_t *el = lxb_dom_interface_element(w->cursor);
        bool skips;

        if (!walk_enter(w)) break;
        if (w->skipped) {
            walk_advance(w, true);
            continue;
        }
        if (w->hidden == NULL && flat_tree_parent(w->cursor) == NULL) w->hidden = w->cursor;
        if (w->hidden == NULL && !(above ? cssom_style_ask(el) : walk_style_ask(w->cursor))) break;
        above = above || w->hidden == NULL;
        if (w->loads && !css_font_selector_declared(w->root)) w->loads = false;
        if (!w->loads && !w->resolves) {
            w->cursor = NULL;
            break;
        }
        /* An element that is not rendered loads neither an image nor a font. */
        if (w->hidden == NULL && w->resolves && !style_image_load_pending(el)) break;
        if (w->hidden == NULL && w->loads && !css_font_selector_load_text(el, &w->text)) break;
        skips = w->hidden == NULL && display_lock_skips(el);
        if (w->hidden == NULL && !skips && w->resolves && !(generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE) &&
                                                            generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER))) break;
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (w->resolves && w->hidden != NULL) {
            css_animations_update_unrendered(el);
            css_transitions_update_unrendered(el);
        } else if (w->resolves) {
            css_animations_update(el);
            css_transitions_update(el);
            display_lock_styled(el);
        }
        if (w->resolves && !skips) {
            walk_pseudo_update(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, w->hidden == NULL);
            walk_pseudo_update(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER, w->hidden == NULL);
        }
        if (w->hidden == NULL && css_computed_display_is(el, CSS_KEYWORD_NONE)) w->hidden = w->cursor;
        g_elements++;
        walk_advance(w, skips);
        /* A settle the update made (an animation's ready promise) can run page code on a call-root flow; a rest
           it took is this step's, which yields here. */
        rested = JS_FlowStepRested();
        if (rested || layout_job_drive_spent(&d)) break;
    }
    layout_job_drive_end(&d);
    layout_job_leave(w->job);
    rest_unit_end();
    if (layout_job_declined(w->job)) {
        rc = layout_job_fork(ctx, hdr, w->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (rested) return JS_STEP_YIELD;
    if (w->cursor == NULL || layout_job_cascade_of(w->job)->extent_wanted != NULL) return 0;
    layout_job_rested(w->job);
    g_rests++;
    return JS_STEP_YIELD;
}

static int style_change_walk_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk *w)
{
    for (;;) {
        int rc = layout_job_cascade_of(w->job)->extent_wanted != NULL ? walk_extent_run(ctx, hdr, w) : 0;

        if (rc == 0) rc = walk_styles_run(ctx, hdr, w);
        if (rc != 0 || w->cursor == NULL) return rc;
    }
}

/* The elements of `doc` the writes since its last event reached, where the flow's kept layout says. */
static bool walk_reached(JSContext *docctx, const lxb_dom_document_t *doc, ElementTable *out)
{
    LayoutJob **kept = flow_running_layout();
    uint64_t since, now;

    return kept != NULL && *kept != NULL && document_animations_style_generation(docctx, &since) &&
           flow_running_cascade_writes(&now) != NULL &&
           style_write_log_since(layout_job_style_writes(*kept), doc, since, now, out);
}

static int walk_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx, bool loads)
{
    int rc;

    if (*walk == NULL) {
        JSValue record = document_animations_record(docctx);

        /* The time the animated values answer at is this task's before a cascade record holds one. */
        JS_FreeValue(docctx, document_animations_now(docctx, record));
        JS_FreeValue(docctx, record);
    }
    if (*walk == NULL) {
        lxb_dom_document_t *doc = document_associated(docctx);
        bool stale = document_animations_style_stale(docctx);
        ElementTable reached = { 0 };

        if (!stale && !loads) return 0;
        DCHECK(doc != NULL, "a style change event was asked of a realm with no Document");
        /* A text's font loads are asked of every element: no write says which text it moved. */
        *walk = style_change_walk_new(lxb_dom_interface_node(doc), !loads && walk_reached(docctx, doc, &reached) ? &reached : NULL,
                                      stale, loads);
        element_table_release(&reached);
    }
    rc = style_change_walk_run(ctx, hdr, *walk);
    if (rc) return rc;
    if ((*walk)->resolves) {
        LayoutJob **kept = flow_running_layout();
        uint64_t now;

        document_animations_style_resolved(docctx);
        if (kept != NULL && *kept != NULL && document_animations_style_generation(docctx, &now))
            style_write_log_resolved(layout_job_style_writes(*kept), document_associated(docctx), now);
    }
    style_change_walk_destroy(ctx, *walk);
    *walk = NULL;
    return 0;
}

int style_change_event_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx)
{
    return walk_run(ctx, hdr, walk, docctx, false);
}

int style_change_event_run_frame(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx)
{
    return walk_run(ctx, hdr, walk, docctx, visual_update_repaints(docctx));
}

int style_change_event_run_loading(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx)
{
    return walk_run(ctx, hdr, walk, docctx, true);
}

int style_change_event_run_for(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, lxb_dom_node_t *node)
{
    JSContext *docctx;

    DCHECK(node != NULL, "a style change event was asked for no node");
    docctx = document_realm_of(lxb_dom_interface_node(node->owner_document));
    DCHECK(docctx != NULL, "a style change event was asked for a node whose Document has no realm");
    return style_change_event_run(ctx, hdr, walk, docctx);
}
