/* css-position-3 §3.4 "Sticky positioning"; see sticky_position.h. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/document.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"
#include "core/layout/flow_position.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/sticky_position.h"
#include "core/layout/table_box.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/used_value.h"

/* A box on the way up from the one asked about that a shift is worked out for, or against. */
typedef struct {
    lxb_dom_element_t *el;
    bool sticky, scrolls[2];
} StickyLink;

typedef struct {
    StickyLink *link;           /* innermost first */
    size_t      n, cap;
    bool        fixed;          /* the way up ends at the viewport, which a scroll of the window does not move it against */
} StickyChain;

/* The two edges of a box on one axis, in the layout's coordinates. */
typedef struct { CssPx lo, hi; } StickySpan;

bool sticky_position_is(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_STICKY) && element_view_has_box(lxb_dom_interface_node(el));
}

/* The box that moves `el` with it: its containing block where it is out of flow, and otherwise the box it is in, which may be
   an inline box or a table's row that is no containing block of it. */
static lxb_dom_element_t *st_mover(lxb_dom_element_t *el)
{
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
        return used_value_containing_block_link(el).element;
    return css_parent_element(el);
}

/* Whether `el` is sticky or is moved by a box that is, held for it and for every box up to one that holds it. */
static bool st_moves(lxb_dom_element_t *el)
{
    lxb_dom_element_t *top;
    bool moves = false;

    for (top = el; top != NULL && !css_cascade_pass_sticky_held(top, &moves); top = st_mover(top)) {
        moves = sticky_position_is(top);
        if (moves || used_value_fixed_to_viewport(top)) {
            css_cascade_pass_sticky_hold(top, moves);
            break;
        }
    }
    for (; el != top; el = st_mover(el)) css_cascade_pass_sticky_hold(el, moves);
    return moves;
}

static void st_chain(lxb_dom_element_t *el, StickyChain *c)
{
    memset(c, 0, sizeof *c);
    for (; el != NULL; el = st_mover(el)) {
        StickyLink l = { el, sticky_position_is(el), { false, false } };

        if (element_view_has_box(lxb_dom_interface_node(el)))
            for (int a = 0; a < 2; a++) l.scrolls[a] = scroll_container_scrolls_axis(el, a == 1);
        if (l.sticky || l.scrolls[0] || l.scrolls[1]) {
            if (c->n == c->cap) {
                c->cap = c->cap ? c->cap * 2 : 8;
                c->link = layout_job_scratch_realloc(c->link, c->cap * sizeof *c->link);
            }
            c->link[c->n++] = l;
        }
        if (used_value_fixed_to_viewport(el)) {
            c->fixed = true;
            return;
        }
    }
}

/* The border box of sticky `el`: of all its fragments, where it is an inline box, and of the wrapper, where it is a table. */
static bool st_box_ask(lxb_dom_element_t *el, bool vertical, StickySpan *out)
{
    ElementViewFragments kind = element_view_fragment_kind(el);
    FlowPoint o;
    CssPx size;

    if (kind == ELEMENT_VIEW_FRAGMENTS_LINE_BOXES) {
        FlowRect *r = NULL;
        size_t n = 0;

        if (!flow_inline_box_rects_ask(el, &r, &n)) return false;
        for (size_t i = 0; i < n; i++) {
            CssPx lo = vertical ? r[i].y : r[i].x, hi = css_px_add(lo, vertical ? r[i].height : r[i].width);

            out->lo = i == 0 ? lo : css_px_min(out->lo, lo);
            out->hi = i == 0 ? hi : css_px_max(out->hi, hi);
        }
        layout_job_scratch_free(r);
        return true;
    }
    if (!flow_border_box_origin_ask(el, &o)) return false;
    if (vertical && kind == ELEMENT_VIEW_FRAGMENTS_TABLE ? !block_flow_table_wrapper_height_ask(el, &size)
                                                         : !used_value_border_edge_ask(el, vertical, &size))
        return false;
    out->lo = vertical ? o.y : o.x;
    out->hi = css_px_add(out->lo, size);
    return true;
}

/* The two margins the box keeps inside its containing block, as its style has them; an inline box's on the block axis too, as
   Chrome 159.0.8154.112 counts them. A table's inner boxes have none. */
static bool st_margins_ask(lxb_dom_element_t *el, bool vertical, StickySpan *out)
{
    CssPx m[2] = { css_px(0.0), css_px(0.0) };

    if (!table_box_kind_is_internal(table_box_kind(css_computed_display(el))) && !used_value_declared_margins_ask(el, vertical, m))
        return false;
    out->lo = m[0];
    out->hi = m[1];
    return true;
}

/* The content box of `el`; with `scrolled` its scrolling area less its padding. A table's is its wrapper box, captions
   included, less the table box's border and padding, as the same Chrome takes it. */
static bool st_content_ask(lxb_dom_element_t *el, bool vertical, bool scrolled, StickySpan *out)
{
    FlowPoint o;
    CssPx size, area, pad, wrapper;

    if (!flow_border_box_origin_ask(el, &o) || !used_value_surround_ask(el, vertical) ||
        !used_value_content_ask(el, vertical, &size))
        return false;
    if (vertical && element_view_fragment_kind(el) == ELEMENT_VIEW_FRAGMENTS_TABLE) {
        if (!block_flow_table_wrapper_height_ask(el, &wrapper) || !used_value_border_edge_ask(el, true, &pad)) return false;
        size = css_px_add(size, css_px_sub(wrapper, pad));
    }
    out->lo = css_px_add(vertical ? o.y : o.x, used_value_leading_edge_px(el, vertical));
    out->hi = css_px_add(out->lo, size);
    if (!scrolled) return true;
    if (!scrolling_area_element_ask(el, vertical, &area) || !used_value_padding_edge_ask(el, vertical, &pad)) return false;
    if (scrolling_area_ending_edge_at_higher_coordinate(el, vertical)) out->hi = css_px_add(out->hi, css_px_sub(area, pad));
    else out->lo = css_px_sub(out->lo, css_px_sub(area, pad));
    return true;
}

/* The rectangle the insets are measured from, where nothing is scrolled: `scroller`'s content box, or the viewport. */
static bool st_view_ask(lxb_dom_element_t *el, lxb_dom_element_t *scroller, bool vertical, StickySpan *out)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document);

    if (scroller != NULL) return st_content_ask(scroller, vertical, false, out);
    if (!scroll_bars_window_extent_ask(doc, vertical, &out->hi)) return false;
    out->lo = scroll_bars_window_leading_px(doc, vertical);
    out->hi = css_px_add(out->hi, out->lo);
    return true;
}

/* The scroll position of that container, or of the window, which moves a box of a `fixed` chain against nothing. */
static double st_scroll(lxb_dom_element_t *el, lxb_dom_element_t *scroller, bool vertical, bool fixed)
{
    if (scroller != NULL) return element_scroll_position(scroller, vertical);
    return fixed ? 0.0 : viewport_window_scroll(document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)),
                                                vertical);
}

/* An inset of `el`: false, and zero, for one that is `auto`. */
static bool st_inset(lxb_dom_element_t *el, const char *name, bool vertical, CssPx *out)
{
    CssLength len = css_computed_length(el, name);

    *out = css_px(0.0);
    if (used_value_inset_behaves_as_auto(el, len, vertical)) return false;
    *out = used_value_inset_length_px(el, len, vertical);
    return true;
}

double sticky_axis_shift(const StickyAxis *a, double scroll, double base)
{
    double shift = fmax(fmin(0.0, a->end + scroll - base), -a->back);

    return shift + fmin(fmax(0.0, a->start + scroll - base - shift), fmax(0.0, a->on - shift));
}

/* sticky_position_axis's answer, and a zero with the facts its lengths came from. False is "not yet". */
static bool st_axis_ask(lxb_dom_element_t *el, lxb_dom_element_t *scroller, bool vertical, StickyAxis *out, CssPx *facts)
{
    lxb_dom_element_t *cb = used_value_containing_block_link(el).element;
    StickySpan box, margin, in, view;
    CssPx start, end, size, a[4];
    bool has_start, has_end;

    *out = (StickyAxis){ -INFINITY, INFINITY, 0.0, 0.0 };
    *facts = css_px(0.0);
    if (cb == NULL) return true;    /* the root element's box fills what it would move in */
    if (!st_view_ask(el, scroller, vertical, &view)) return false;
    has_start = st_inset(el, vertical ? "top" : "left", vertical, &start);
    has_end = st_inset(el, vertical ? "bottom" : "right", vertical, &end);
    if (!has_start && !has_end) return true;
    if (!st_box_ask(el, vertical, &box) || !st_margins_ask(el, vertical, &margin) ||
        !st_content_ask(cb, vertical, cb == scroller, &in))
        return false;
    size = css_px_sub(box.hi, box.lo);
    view.lo = css_px_add(view.lo, start);
    view.hi = css_px_sub(view.hi, end);
    /* A view smaller than the box gives way at the end inset. With one inset there is no edge to give way to, in Chrome
       159.0.8154.112, where §3.4 takes the `auto` one as zero: a tall box with `bottom: 0` alone keeps its end edge in view. */
    if (has_start && has_end) {
        if (!vertical && used_value_containing_block_is_rtl(el)) view.lo = css_px_min(view.lo, css_px_sub(view.hi, size));
        else view.hi = css_px_max(view.hi, css_px_add(view.lo, size));
    }
    a[0] = css_px_sub(view.lo, box.lo);
    a[1] = css_px_sub(view.hi, box.hi);
    a[2] = css_px_max(css_px(0.0), css_px_sub(css_px_sub(box.lo, margin.lo), in.lo));
    a[3] = css_px_max(css_px(0.0), css_px_sub(css_px_sub(in.hi, margin.hi), box.hi));
    if (has_start) out->start = a[0].px;
    if (has_end) out->end = a[1].px;
    out->back = a[2].px;
    out->on = a[3].px;
    for (int i = 0; i < 4; i++) *facts = css_px_add(*facts, css_px_sub(a[i], a[i]));
    return true;
}

void sticky_position_axis(lxb_dom_element_t *el, lxb_dom_element_t *scroller, bool vertical, StickyAxis *out)
{
    CssPx facts;

    LAYOUT_READ(st_axis_ask(el, scroller, vertical, out, &facts));
}

bool sticky_position_shift_ask(lxb_dom_element_t *el, CssPx out[2])
{
    StickyChain c;
    CssPx sum[2] = { css_px(0.0), css_px(0.0) };
    bool ok = true;

    DCHECK(el != NULL && out != NULL, "the shift of a sticky box was asked of no element or into nowhere");
    if (!st_moves(el)) {
        out[0] = out[1] = css_px(0.0);
        return true;
    }
    st_chain(el, &c);
    for (int a = 0; ok && a < 2; a++) {
        lxb_dom_element_t *scroller = NULL;
        double base = 0.0;

        for (size_t i = c.n; ok && i-- > 0;) {
            const StickyLink *l = &c.link[i];
            StickyAxis rule;
            CssPx facts;

            if (l->sticky) {
                double own;

                ok = st_axis_ask(l->el, scroller, a == 1, &rule, &facts);
                if (!ok) break;
                own = sticky_axis_shift(&rule, st_scroll(l->el, scroller, a == 1, c.fixed), base);
                base += own;
                sum[a] = css_px_add(sum[a], css_px_add(css_px(own), facts));
            }
            if (l->scrolls[a]) {
                scroller = l->el;
                base = 0.0;
            }
        }
    }
    layout_job_scratch_free(c.link);
    if (!ok) return false;
    out[0] = sum[0];
    out[1] = sum[1];
    return true;
}

void sticky_position_shift(lxb_dom_element_t *el, CssPx out[2]) { LAYOUT_READ(sticky_position_shift_ask(el, out)); }
