/* css-grid-1 §10.6 "Grid Container Baselines". See grid_baseline.h. */
#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_baseline.h"
#include "core/layout/box_subject.h"
#include "core/layout/containment.h"
#include "core/layout/flex_item.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_baseline.h"
#include "core/layout/grid_placement.h"
#include "core/layout/grid_track.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"

/* §10.6's steps 1 and 2 ask whether any item in the track participates in baseline alignment. */
static void gb_require_no_baseline_alignment(lxb_dom_element_t *container, lxb_dom_element_t *item)
{
    CssAlign self;
    char buf[160];

    if (item != NULL) self = css_computed_align(item, "align-self");
    if (item == NULL || self.value == CSS_KEYWORD_AUTO) self = css_computed_align(container, "align-items");
    if (self.value == CSS_KEYWORD_BASELINE)
        DFAILF("%s is a grid item in baseline alignment, whose shared alignment baseline css-grid-1 §10.6 "
               "\"Grid Container Baselines\"' first two steps take. BUILD baseline self-alignment of grid items",
               box_subject(item != NULL ? item : container, buf, sizeof buf));
}

bool grid_container_first_baseline_run(lxb_dom_element_t *container, bool *has, CssPx *out)
{
    GridPlacement p;
    lxb_dom_node_t *c;
    lxb_dom_node_t *first = NULL, *item;
    lxb_dom_element_t *el;
    size_t k = 0, row = 0, col = 0;
    CssPx x, y, top, inner, w, h;
    bool inner_has;

    DCHECK(container != NULL && has != NULL && out != NULL,
           "a grid container's baseline was asked for with no container or nowhere to put it");
    /* css-contain-2 §3.3 "Layout Containment": "For the purpose of the vertical-align property, or any other
       property whose effects need to relate the position of the layout containment box's baseline to
       something other than its descendants, the containment box is treated as having no baseline." Every
       caller of this entry is such a reader. */
    if (containment_layout(container)) {
        *has = false;
        return true;
    }
    if (!box_tree_children_style_ask(container)) return false;
    grid_track_placement(container, &p);
    /* The first (block-start-most) non-empty row, and its first item in grid order: the traversal of the grid's
       cells, which with one item per cell is the smallest column. */
    c = flex_container_first_child(container);
    while ((item = grid_item_next(container, &c)) != NULL) {
        DCHECK(k < p.n, "a grid container's baseline walk met more items than its placement placed");
        if (first == NULL || p.cells[k].row < row || (p.cells[k].row == row && p.cells[k].col < col)) {
            first = item;
            row = p.cells[k].row;
            col = p.cells[k].col;
        }
        k++;
    }
    c = flex_container_first_child(container);
    for (k = 0; (item = grid_item_next(container, &c)) != NULL; k++)
        if (p.cells[k].row == row) gb_require_no_baseline_alignment(container, grid_item_element(container, item));
    grid_placement_free(&p);
    *has = first != NULL;
    if (first == NULL) return true;
    el = grid_item_element(container, first);
    if (el == NULL) {
        if (!grid_anonymous_item_box_ask(container, first, &x, &y, &w, &h) ||
            !grid_anonymous_item_first_baseline_ask(container, first, &inner))
            return false;
        *out = css_px_add(y, inner);
        return true;
    }
    /* The item's border-box top, in the container's content box. */
    if (!grid_item_area_origin_ask(container, first, &x, &y) || !used_value_px_ask(el, "margin-top", &top))
        return false;
    top = css_px_add(y, top);
    /* §10.6's third step takes "the baseline set from the first such grid item in grid order" among the items
       that have one, and its fourth synthesizes from the first item. Chrome 155 takes the first item in grid
       order whether or not it has a baseline set, synthesizing from it when it has none, and is followed here:
       a first row of an empty item then an item with text puts the container's baseline at the empty item's
       border-box bottom in that browser. Grid items synthesize from their border edges (css-align-3 §9.1
       "Determining the Baselines of a Box"), the alphabetic baseline from the line-under edge. */
    if (!box_first_baseline_ask(el, &inner_has, &inner)) return false;
    if (!inner_has && !used_value_border_edge_ask(el, true, &inner)) return false;
    *out = css_px_add(top, inner);
    return true;
}

bool grid_container_first_baseline_ask(lxb_dom_element_t *container, bool *has, CssPx *out)
{
    return box_baseline_container_ask(container, has, out);
}

bool grid_container_first_baseline(lxb_dom_element_t *container, CssPx *out)
{
    bool has = false;

    LAYOUT_READ(grid_container_first_baseline_ask(container, &has, out));
    return has;
}
