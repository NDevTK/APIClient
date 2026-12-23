/* The layout question and its formatter — see layout_question.h. Nothing here may assert: a DFAILF message
   reaches it, and box_subject.h states why such a helper answers with a sentence. */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/box_subject.h"
#include "core/layout/flex_line.h"
#include "core/layout/flex_position.h"
#include "core/layout/grid_track.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_question.h"
#include "core/layout/table_height.h"
#include "core/layout/table_width.h"
#include "core/layout/used_value.h"

static const char *const LAYOUT_QUESTION_LABELS[] = { LAYOUT_QUESTIONS(LAYOUT_QUESTION_LABEL) };

static const char *layout_question_label(LayoutQuestionKind kind)
{
    if ((unsigned) kind >= (unsigned) LAYOUT_Q__COUNT) return "(a layout question of no declared kind)";
    return LAYOUT_QUESTION_LABELS[kind];
}

bool layout_question_same(LayoutQuestion a, LayoutQuestion b)
{
    return a.kind == b.kind && a.element == b.element && a.code == b.code;
}

bool layout_example_same(CssPx a, CssPx b) { return a.px == b.px || (a.px != a.px && b.px != b.px); }

bool layout_node_same(const lxb_dom_node_t *a, const lxb_dom_node_t *b)
{
    while (a != b) {
        const PseudoElement *x, *y;

        if (a == NULL || b == NULL || a->type != LXB_DOM_NODE_TYPE_ELEMENT || b->type != LXB_DOM_NODE_TYPE_ELEMENT)
            return false;
        x = pseudo_element_from(lxb_dom_interface_element((lxb_dom_node_t *)a));
        y = pseudo_element_from(lxb_dom_interface_element((lxb_dom_node_t *)b));
        if (x == NULL || y == NULL || x->id != y->id || x->corresponding != y->corresponding) return false;
        a = lxb_dom_interface_node(x->originating);
        b = lxb_dom_interface_node(y->originating);
    }
    return true;
}

static bool px_all_same(const CssPx *a, const CssPx *b, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (!layout_example_same(a[i], b[i])) return false;
    return true;
}

bool layout_answer_same(LayoutQuestionKind kind, const LayoutAnswer *a, const LayoutAnswer *b)
{
    switch (kind) {
    case LAYOUT_Q_USED_VALUE_PX:
    case LAYOUT_Q_SCROLLING_AREA:  return layout_example_same(a->px, b->px);
    case LAYOUT_Q_OVERFLOW_REACH:  return scrolling_area_reach_same(&a->reach, &b->reach);
    case LAYOUT_Q_OVERFLOWS:       return a->overflows == b->overflows;
    case LAYOUT_Q_SCROLL_BARS:     return a->scroll_bar == b->scroll_bar;
    case LAYOUT_Q_UV_SIZED:
        return layout_example_same(a->sized.used, b->sized.used) && a->sized.substituted == b->sized.substituted &&
               (!a->sized.substituted || layout_example_same(a->sized.len, b->sized.len));
    case LAYOUT_Q_BF_BOX:
    case LAYOUT_Q_BF_WALK:
        return layout_example_same(a->bf.content_h, b->bf.content_h) && layout_example_same(a->bf.border_h, b->bf.border_h) &&
               layout_example_same(a->bf.top_pos, b->bf.top_pos) && layout_example_same(a->bf.top_neg, b->bf.top_neg) &&
               layout_example_same(a->bf.bottom_pos, b->bf.bottom_pos) && layout_example_same(a->bf.bottom_neg, b->bf.bottom_neg) &&
               a->bf.collapse_through == b->bf.collapse_through && a->bf.is_table_wrapper == b->bf.is_table_wrapper &&
               a->bf.has_line_box == b->bf.has_line_box &&
               (!a->bf.has_line_box || layout_example_same(a->bf.baseline, b->bf.baseline));
    case LAYOUT_Q_GRID_AXIS:       return grid_axis_answer_same(a->grid, b->grid);
    case LAYOUT_Q_FLEX_CROSS:      return layout_example_same(a->flex_cross, b->flex_cross);
    case LAYOUT_Q_FLEX_LINES:      return flex_lines_answer_same(a->flex_lines, b->flex_lines);
    case LAYOUT_Q_FLEX_PLACE:      return flex_place_answer_same(a->flex_place, b->flex_place);
    case LAYOUT_Q_INTRINSIC_INLINE:
        return layout_example_same(a->intrinsic.min_content, b->intrinsic.min_content) &&
               layout_example_same(a->intrinsic.max_content, b->intrinsic.max_content);
    case LAYOUT_Q_CONTENT_BOX:     return layout_example_same(a->content, b->content);
    case LAYOUT_Q_OFFSET:
        return layout_node_same(a->offset.from != NULL ? lxb_dom_interface_node(a->offset.from) : NULL,
                                b->offset.from != NULL ? lxb_dom_interface_node(b->offset.from) : NULL) &&
               layout_example_same(a->offset.by.x, b->offset.by.x) && layout_example_same(a->offset.by.y, b->offset.by.y);
    case LAYOUT_Q_ORIGIN:          return layout_example_same(a->origin.x, b->origin.x) && layout_example_same(a->origin.y, b->origin.y);
    case LAYOUT_Q_FLEX_MAIN_BLOCK: return layout_example_same(a->flex_main_block, b->flex_main_block);
    case LAYOUT_Q_TABLE_WIDTHS:
        return a->table_widths->ncols == b->table_widths->ncols &&
               layout_example_same(a->table_widths->content, b->table_widths->content) &&
               px_all_same(a->table_widths->columns, b->table_widths->columns, a->table_widths->ncols);
    case LAYOUT_Q_TABLE_HEIGHTS:
        return a->table_heights->nrows == b->table_heights->nrows &&
               layout_example_same(a->table_heights->content, b->table_heights->content) &&
               px_all_same(a->table_heights->rows, b->table_heights->rows, a->table_heights->nrows);
    case LAYOUT_Q_FLOAT_PLACE:
        return a->float_box.right == b->float_box.right && layout_example_same(a->float_box.left, b->float_box.left) &&
               layout_example_same(a->float_box.top, b->float_box.top) && layout_example_same(a->float_box.width, b->float_box.width) &&
               layout_example_same(a->float_box.height, b->float_box.height);
    case LAYOUT_Q_PERCENTAGE_HEIGHT: return a->percentage_height == b->percentage_height;
    case LAYOUT_Q_CB_EXTENT:
    case LAYOUT_Q_BASELINE:
        return a->maybe.has == b->maybe.has && (!a->maybe.has || layout_example_same(a->maybe.px, b->maybe.px));
    case LAYOUT_Q__COUNT:
        break;
    }
    DFAIL("two answers of no layout question were compared");
    return true;
}

uint64_t layout_answer_digest(LayoutQuestionKind kind, const LayoutAnswer *a)
{
    uint64_t h = (uint64_t)kind + 1;

    switch (kind) {
    case LAYOUT_Q_USED_VALUE_PX:
    case LAYOUT_Q_SCROLLING_AREA:  return layout_digest_px(h, a->px);
    case LAYOUT_Q_OVERFLOW_REACH:  return scrolling_area_reach_digest(h, &a->reach);
    case LAYOUT_Q_OVERFLOWS:       return layout_digest_u64(h, a->overflows);
    case LAYOUT_Q_SCROLL_BARS:     return layout_digest_u64(h, a->scroll_bar);
    case LAYOUT_Q_UV_SIZED:
        h = layout_digest_u64(layout_digest_px(h, a->sized.used), a->sized.substituted);
        return a->sized.substituted ? layout_digest_px(h, a->sized.len) : h;
    case LAYOUT_Q_BF_BOX:
    case LAYOUT_Q_BF_WALK:
        h = layout_digest_px(layout_digest_px(h, a->bf.content_h), a->bf.border_h);
        h = layout_digest_px(layout_digest_px(h, a->bf.top_pos), a->bf.top_neg);
        h = layout_digest_px(layout_digest_px(h, a->bf.bottom_pos), a->bf.bottom_neg);
        h = layout_digest_u64(h, (uint64_t)a->bf.collapse_through | (uint64_t)a->bf.is_table_wrapper << 1 |
                                     (uint64_t)a->bf.has_line_box << 2);
        return a->bf.has_line_box ? layout_digest_px(h, a->bf.baseline) : h;
    case LAYOUT_Q_GRID_AXIS:       return grid_axis_answer_digest(h, a->grid);
    case LAYOUT_Q_FLEX_CROSS:      return layout_digest_px(h, a->flex_cross);
    case LAYOUT_Q_FLEX_LINES:      return flex_lines_answer_digest(h, a->flex_lines);
    case LAYOUT_Q_FLEX_PLACE:      return flex_place_answer_digest(h, a->flex_place);
    case LAYOUT_Q_INTRINSIC_INLINE:
        return layout_digest_px(layout_digest_px(h, a->intrinsic.min_content), a->intrinsic.max_content);
    case LAYOUT_Q_CONTENT_BOX:     return layout_digest_px(h, a->content);
    case LAYOUT_Q_OFFSET:
        h = layout_digest_u64(h, (uint64_t)(uintptr_t)a->offset.from);
        return layout_digest_px(layout_digest_px(h, a->offset.by.x), a->offset.by.y);
    case LAYOUT_Q_ORIGIN:          return layout_digest_px(layout_digest_px(h, a->origin.x), a->origin.y);
    case LAYOUT_Q_FLEX_MAIN_BLOCK: return layout_digest_px(h, a->flex_main_block);
    case LAYOUT_Q_TABLE_WIDTHS:    return table_widths_digest(h, a->table_widths);
    case LAYOUT_Q_TABLE_HEIGHTS:   return table_heights_digest(h, a->table_heights);
    case LAYOUT_Q_FLOAT_PLACE:
        h = layout_digest_px(layout_digest_px(layout_digest_u64(h, a->float_box.right), a->float_box.left), a->float_box.top);
        return layout_digest_px(layout_digest_px(h, a->float_box.width), a->float_box.height);
    case LAYOUT_Q_PERCENTAGE_HEIGHT: return layout_digest_u64(h, a->percentage_height);
    case LAYOUT_Q_CB_EXTENT:
    case LAYOUT_Q_BASELINE:
        h = layout_digest_u64(h, a->maybe.has);
        return a->maybe.has ? layout_digest_px(h, a->maybe.px) : h;
    case LAYOUT_Q__COUNT:
        break;
    }
    DFAIL("an answer of no layout question was digested");
    return 0;
}

const char *layout_question_ask(LayoutQuestion q, char *buf, size_t cap)
{
    char sbuf[160];
    char pbuf[96];
    int n;

    if (buf == NULL || cap == 0) return "(nowhere to compose a layout question)";
    if (q.kind == LAYOUT_Q_USED_VALUE_PX && used_value_px_property(q.code) != NULL)
        n = snprintf(pbuf, sizeof pbuf, " `%s`", used_value_px_property(q.code));
    else
        n = snprintf(pbuf, sizeof pbuf, " #%u", q.code);
    if (n < 0) pbuf[0] = '\0';
    n = snprintf(buf, cap, "%s%s of %s", layout_question_label(q.kind), pbuf,
                 box_subject(q.element, sbuf, sizeof sbuf));
    return n < 0 ? "(a layout question that could not be composed)" : buf;
}
