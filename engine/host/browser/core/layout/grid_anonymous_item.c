/* css-grid-1 §6's anonymous block container grid item. See grid_anonymous_item.h. */
#include "check.h"
#include "core/layout/block_flow.h"
#include "core/layout/flex_item.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_item_alignment.h"
#include "core/layout/grid_track.h"
#include "core/layout/layout_job.h"
#include "core/layout/line_box.h"

bool grid_anonymous_item_inline_sizes_ask(lxb_dom_element_t *container, lxb_dom_node_t *item,
                                          IntrinsicInlineSizes *out)
{
    BlockFlowRun run = flex_item_text_sequence_run(container, item);

    if (!intrinsic_inline_run_sizes_ask(container, run)) return false;
    *out = intrinsic_inline_run_sizes(container, run);
    return true;
}

/* css-grid-1 §6.2 "Grid Item Sizing" for a box with no natural size and `auto` sizes: `normal` and `stretch` fill the
   grid area, and any other self-alignment takes the fit-content size in it. */
static bool gai_width_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out)
{
    IntrinsicInlineSizes s;
    CssPx area;

    if (!grid_track_columns_ask(container)) return false;
    area = grid_item_area_inline_size(container, item);
    if (!grid_anonymous_item_stretches(container, false)) {
        if (!grid_anonymous_item_inline_sizes_ask(container, item, &s)) return false;
        area = css_px_min(s.max_content, css_px_max(s.min_content, area));
    }
    *out = area;
    return true;
}

static bool gai_lines_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *height, CssPx *baseline)
{
    BlockFlowRun run = flex_item_text_sequence_run(container, item);
    LineBoxAvailableWidth avail;
    CssPx width, last;
    bool any;

    if (!gai_width_ask(container, item, &width)) return false;
    avail = line_box_available_width_stated(width);
    if (!line_box_atomics_ask(container, run, avail) || !line_box_extents_ask(container, run, avail)) return false;
    *height = line_box_content_height(container, run, avail, &any, baseline, &last);
    DCHECK(any, "css-grid-1 §6's anonymous item holds no line box, where a sequence of white space alone makes no item");
    return true;
}

bool grid_anonymous_item_height_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out)
{
    CssPx baseline;

    return gai_lines_ask(container, item, out, &baseline);
}

bool grid_anonymous_item_first_baseline_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out)
{
    CssPx height;

    return gai_lines_ask(container, item, &height, out);
}

bool grid_anonymous_item_box_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *x, CssPx *y, CssPx *w,
                                 CssPx *h)
{
    CssPx ax, ay, aw, ah, width, height;

    if (!grid_item_area_origin_ask(container, item, &ax, &ay) || !grid_item_area_extents_ask(container, item, &aw, &ah) ||
        !gai_width_ask(container, item, &width))
        return false;
    if (grid_anonymous_item_stretches(container, true)) height = ah;
    else if (!grid_anonymous_item_height_ask(container, item, &height)) return false;
    *x = css_px_add(ax, grid_anonymous_item_alignment_offset(container, aw, width, false));
    *y = css_px_add(ay, grid_anonymous_item_alignment_offset(container, ah, height, true));
    *w = width;
    *h = height;
    return true;
}
