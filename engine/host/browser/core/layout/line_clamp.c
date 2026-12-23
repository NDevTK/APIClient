/* See core/layout/line_clamp.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/box_tree.h"
#include "core/layout/line_box.h"
#include "core/layout/line_clamp.h"

bool line_clamp_is_container(lxb_dom_element_t *el)
{
    return css_computed_display(el).line_clamp;
}

size_t line_clamp_lines(lxb_dom_element_t *el)
{
    char *v;
    long n;

    DCHECK(line_clamp_is_container(el), "a box that counts no lines was asked how many show");
    v = css_computed_value(el, "-webkit-line-clamp");
    n = strtol(v, NULL, 10);
    free(v);
    DCHECKF(n >= 1, "a line clamp container shows %ld lines", n);
    return (size_t)n;
}

/* How many lines the block formatting context `el`'s contents are in shows, with its root; zero where it counts none. */
static size_t lc_limit(lxb_dom_element_t *el, lxb_dom_element_t **root)
{
    *root = block_flow_context_root(el);
    return line_clamp_is_container(*root) ? line_clamp_lines(*root) : 0;
}

/* The block container whose box list `el` is on. */
static lxb_dom_element_t *lc_parent(lxb_dom_element_t *el)
{
    lxb_dom_element_t *p = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));

    while (p != NULL && !block_flow_display_is_block_container(css_computed_display(p)))
        p = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(p)));
    DCHECK(p != NULL, "a block inside a line clamp container has no block container around it");
    return p;
}

/* Whether the lines of block-level box `el` are its context's. */
static bool lc_counts(lxb_dom_element_t *el)
{
    return block_flow_display_is_block_container(css_computed_display(el)) && block_flow_context_root(el) != el;
}

static bool lc_run_lines_ask(lxb_dom_element_t *el, BlockFlowRun run, size_t nth, size_t *n, size_t *line, CssPx *bottom)
{
    return line_box_nth_line_ask(el, run, line_box_available_width_derived(), nth, n, line, bottom);
}

/* The lines of `el`'s content before its block-level box `stop`, or all of them for NULL, counted no further than `most`.
   `*after` is whether a box follows the one that holds line `most`. */
static bool lc_lines_ask(lxb_dom_element_t *el, lxb_dom_node_t *stop, size_t most, size_t *n, bool *after)
{
    lxb_dom_node_t *prev = NULL;
    bool inline_context;

    *n = 0;
    *after = false;
    if (!block_flow_establishes_inline_context_ask(el, &inline_context)) return false;
    for (;;) {
        BlockFlowRun run = { prev, inline_context ? NULL : block_flow_next_block_box(el, prev) };
        size_t some = 0, unused;
        CssPx bottom;

        if (inline_context || block_flow_run_generates_box(el, run)) {
            if (*n >= most) {
                *after = true;
                return true;
            }
            if (!lc_run_lines_ask(el, run, 0, &some, &unused, &bottom)) return false;
            *n += some;
            if (*n > most) {
                *n = most;
                *after = true;
                return true;
            }
        }
        if (run.end == NULL || run.end == stop) return true;
        if (*n >= most) {
            *after = true;
            return true;
        }
        if (run.end->type == LXB_DOM_NODE_TYPE_ELEMENT && lc_counts(lxb_dom_interface_element(run.end))) {
            bool inner;

            if (!lc_lines_ask(lxb_dom_interface_element(run.end), NULL, most - *n, &some, &inner)) return false;
            *n += some;
            if (inner) {
                *after = true;
                return true;
            }
        }
        prev = run.end;
    }
}

/* The lines of the context of `root` before `stop` on `el`'s box list (NULL: before the end of `el`'s content is not
   asked for), counted no further than `most`. */
static bool lc_before_ask(lxb_dom_element_t *root, lxb_dom_element_t *el, lxb_dom_node_t *stop, size_t most, size_t *n)
{
    size_t some;
    bool unused;

    *n = 0;
    for (;;) {
        if (stop != NULL) {
            if (!lc_lines_ask(el, stop, most, &some, &unused)) return false;
            *n += some;
        }
        if (el == root || *n >= most) return true;
        stop = lxb_dom_interface_node(el);
        el = lc_parent(el);
    }
}

/* Whether a box follows `after`, a block-level box on `el`'s list, in the context of `root`. */
static bool lc_followed(lxb_dom_element_t *root, lxb_dom_element_t *el, lxb_dom_node_t *after)
{
    for (;;) {
        BlockFlowRun run = { after, block_flow_next_block_box(el, after) };

        if (run.end != NULL || block_flow_run_generates_box(el, run)) return true;
        if (el == root) return false;
        after = lxb_dom_interface_node(el);
        el = lc_parent(el);
    }
}

bool line_clamp_run_ask(lxb_dom_element_t *el, BlockFlowRun run, bool *cut, size_t *line, CssPx *bottom)
{
    lxb_dom_element_t *root;
    size_t limit = lc_limit(el, &root), before, here = 0, n = 0;

    *cut = false;
    if (limit == 0) return true;
    /* The boxes of `el`'s own list before the run, which starts after `run.after`; then those before `el`. */
    if (run.after != NULL) {
        bool unused;

        if (!lc_lines_ask(el, run.after, limit, &here, &unused)) return false;
        if (here < limit && run.after->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            lc_counts(lxb_dom_interface_element(run.after))) {
            if (!lc_lines_ask(lxb_dom_interface_element(run.after), NULL, limit - here, &n, &unused)) return false;
            here += n;
        }
    }
    if (el == root) before = 0;
    else if (here >= limit) return true;
    else if (!lc_before_ask(root, lc_parent(el), lxb_dom_interface_node(el), limit - here, &before)) return false;
    before += here;
    if (before >= limit) return true;
    if (!lc_run_lines_ask(el, run, limit - before - 1, &n, line, bottom)) return false;
    if (n < limit - before) return true;
    *cut = n > limit - before || run.end != NULL ||
           (el != root && lc_followed(root, lc_parent(el), lxb_dom_interface_node(el)));
    return true;
}

bool line_clamp_child_ask(lxb_dom_element_t *el, lxb_dom_element_t *child, bool *cut)
{
    lxb_dom_element_t *root;
    size_t limit = lc_limit(el, &root), before, n;
    bool after;

    *cut = false;
    if (limit == 0 || !lc_counts(child)) return true;
    if (!lc_before_ask(root, el, lxb_dom_interface_node(child), limit, &before)) return false;
    if (before >= limit) return true;
    if (!lc_lines_ask(child, NULL, limit - before, &n, &after)) return false;
    *cut = n == limit - before && (after || lc_followed(root, el, lxb_dom_interface_node(child)));
    return true;
}
