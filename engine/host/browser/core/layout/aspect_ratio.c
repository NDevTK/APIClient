/* css-sizing-4 §4's intrinsic sizes of a box with a preferred aspect ratio. See aspect_ratio.h. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/aspect_ratio.h"
#include "core/layout/flex_cross_size.h"
#include "core/layout/item_edges.h"
#include "core/layout/layout_job.h"
#include "core/layout/table_wrapper.h"
#include "core/layout/used_value.h"

/* `el`'s border and padding on one axis as `pass` reads them. */
static CssPx ar_surround(lxb_dom_element_t *el, AspectRatioPass pass, bool vertical)
{
    return pass == ASPECT_RATIO_USED ? item_edges_border_padding(el, vertical)
                                     : intrinsic_border_padding(el, vertical ? INTRINSIC_AXIS_VERTICAL
                                                                             : INTRINSIC_AXIS_HORIZONTAL);
}

/* §4.2's transfer between content boxes, over the box §4.1 names for the ratio: the border box where `r` says so,
   else the content box. */
static CssPx ar_transfer(lxb_dom_element_t *el, const UsedAspectRatio *r, AspectRatioPass pass, CssPx from,
                         bool to_block)
{
    CssPx x = from;

    if (r->border_box) x = css_px_add(x, ar_surround(el, pass, !to_block));
    x = css_px_scale(x, to_block ? 1.0 / r->ratio : r->ratio);
    if (r->border_box) x = css_px_max(css_px_sub(x, ar_surround(el, pass, to_block)), css_px(0.0));
    return x;
}

static bool ar_is_percentage(CssLength len)
{
    return len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED;
}

/* Sizing property `name` of `el` as a content-box extent on `vertical`'s axis, a percentage over `basis` (NULL for an
   indefinite one). False for a keyword and for a percentage with no basis. */
static bool ar_length_over(lxb_dom_element_t *el, const char *name, AspectRatioPass pass, bool vertical,
                           const CssPx *basis, CssPx *out)
{
    CssLength len = css_computed_length(el, name);
    CssPx v;

    if (len.kind == CSS_LENGTH_KEYWORD || (ar_is_percentage(len) && basis == NULL)) return false;
    v = len.kind == CSS_LENGTH_ABSOLUTE ? len.px : css_length_resolve_pct(len, *basis);
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property". */
    if (css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX))
        v = css_px_sub(v, ar_surround(el, pass, vertical));
    *out = css_px_max(v, css_px(0.0));
    return true;
}

/* One box on the chain a contribution's definite height is resolved along: `stretched` where its height is its
   container's cross size, else its own declaration, over the box one entry further up. */
typedef struct {
    lxb_dom_element_t *el;
    bool               stretched;
} ArLink;

/* `el`'s definite content height in ASPECT_RATIO_CONTRIBUTION: over computed values alone, since every width on the
   chain may be what the pass is sizing. The chain is climbed to the initial containing block or to a box whose height
   is a length, whose own percentage limits climb on, and resolved back down, each box's height under its limits.
   False where no box on it states a height that depends on neither content, a width through a ratio, nor a grid
   area. */
static bool ar_chain_height(lxb_dom_element_t *el, CssPx *out)
{
    ArLink *links = NULL;
    size_t n = 0, cap = 0, anchor = 0;
    CssPx basis = css_px(0.0), h = css_px(0.0), v;
    bool have_basis = false;

    for (;;) {
        CssLength len = css_computed_length(el, "height");
        lxb_dom_element_t *up = flex_cross_size_stretching_container(el);

        if (len.kind == CSS_LENGTH_KEYWORD && up == NULL) break;
        if (n == cap) {
            cap = cap ? cap * 2 : 8;
            links = layout_job_scratch_realloc(links, cap * sizeof *links);
        }
        links[n].el = el;
        links[n++].stretched = up != NULL;
        if (len.kind == CSS_LENGTH_ABSOLUTE) {
            anchor = n;
            if (!ar_is_percentage(css_computed_length(el, "min-height")) &&
                !ar_is_percentage(css_computed_length(el, "max-height")))
                break;
        }
        if (up == NULL && !used_value_height_basis_is_flow(el, &up)) break;
        if (up == NULL) {
            basis = used_value_initial_containing_block_px(el, true);
            have_basis = true;
            anchor = n;
            break;
        }
        el = up;
    }
    for (n = anchor; n > 0; n--) {
        const ArLink *l = &links[n - 1];
        const CssPx *b = have_basis ? &basis : NULL;

        if (l->stretched) {
            h = css_px_max(css_px_sub(basis, intrinsic_outer_block_contribution(l->el, css_px(0.0))), css_px(0.0));
        } else {
            bool stated = ar_length_over(l->el, "height", ASPECT_RATIO_CONTRIBUTION, true, b, &h);

            DCHECK(stated, "a definite height's chain resolved a box whose height states no length over its basis");
        }
        if (ar_length_over(l->el, "max-height", ASPECT_RATIO_CONTRIBUTION, true, b, &v)) h = css_px_min(h, v);
        if (ar_length_over(l->el, "min-height", ASPECT_RATIO_CONTRIBUTION, true, b, &v)) h = css_px_max(h, v);
        basis = h;
        have_basis = true;
    }
    layout_job_scratch_free(links);
    if (anchor > 0) *out = h;
    return anchor > 0;
}

/* `ar_length_over` with the property's own basis on the axis, read only where it carries a percentage. */
static bool ar_length_px(lxb_dom_element_t *el, const char *name, AspectRatioPass pass, bool vertical, CssPx *out)
{
    CssPx basis;
    bool definite = true;
    lxb_dom_element_t *cb;

    if (!ar_is_percentage(css_computed_length(el, name))) return ar_length_over(el, name, pass, vertical, NULL, out);
    if (!vertical) {
        if (pass == ASPECT_RATIO_CONTRIBUTION) return false;
        basis = used_value_containing_block_width(el);
    } else if (pass == ASPECT_RATIO_USED) {
        definite = used_value_containing_block_height(el, &basis);
    } else if (!used_value_height_basis_is_flow(el, &cb)) {
        definite = false;
    } else if (cb == NULL) {
        basis = used_value_initial_containing_block_px(el, true);
    } else {
        definite = ar_chain_height(cb, &basis);
    }
    return ar_length_over(el, name, pass, vertical, definite ? &basis : NULL, out);
}

/* `el`'s height as §4.2's input to its inline size, a content box: definite before layout reads its content. */
static bool ar_source_height(lxb_dom_element_t *el, AspectRatioPass pass, CssPx *out)
{
    if (pass == ASPECT_RATIO_CONTRIBUTION) return ar_chain_height(el, out);
    if (!used_value_height_is_definite_for_ratio(el)) return false;
    *out = used_value_ratio_source_height_px(el);
    return true;
}

/* The pass `el`'s inline sizes are read in: a table's used height is its rows' over its columns (CSS 2.1 §17.5.3), so a
   ratio takes its declared height, as a contribution does. */
static AspectRatioPass ar_pass_of(lxb_dom_element_t *el, AspectRatioPass pass)
{
    return table_wrapper_generates(css_computed_display(el)) ? ASPECT_RATIO_CONTRIBUTION : pass;
}

IntrinsicInlineSizes aspect_ratio_inline_sizes(lxb_dom_element_t *el, AspectRatioPass pass,
                                               IntrinsicInlineSizes measured, bool *through)
{
    IntrinsicInlineSizes out = measured;
    UsedAspectRatio r;
    CssPx h, v;

    DCHECK(el != NULL && through != NULL, "an inline size through an aspect ratio was asked of no element");
    *through = false;
    if (!used_value_aspect_ratio(el, &r)) return measured;
    pass = ar_pass_of(el, pass);
    if (ar_source_height(el, pass, &h)) {
        *through = true;
        out.min_content = out.max_content = ar_transfer(el, &r, pass, h, false);
        return out;
    }
    /* §4.4: the maximum is "floored by ... the transferred minimum", so it applies first. */
    if (ar_length_px(el, "max-height", pass, true, &v)) {
        v = ar_transfer(el, &r, pass, v, false);
        out.min_content = css_px_min(out.min_content, v);
        out.max_content = css_px_min(out.max_content, v);
    }
    if (ar_length_px(el, "min-height", pass, true, &v) && v.px > 0.0) {
        v = ar_transfer(el, &r, pass, v, false);
        out.min_content = css_px_max(out.min_content, v);
        out.max_content = css_px_max(out.max_content, v);
    }
    return out;
}

CssPx aspect_ratio_block_size(lxb_dom_element_t *el, CssPx inline_size)
{
    UsedAspectRatio r;
    bool has = used_value_aspect_ratio(el, &r);

    DCHECK(has, "a block size was asked through the ratio of a box without one");
    return ar_transfer(el, &r, ASPECT_RATIO_USED, inline_size, true);
}

bool aspect_ratio_item_block_sizes(lxb_dom_element_t *item, AspectRatioPass pass, CssPx inline_size, CssPx content,
                                   CssPx *base, CssPx *floor)
{
    CssPx v;
    UsedAspectRatio r;

    DCHECK(base != NULL && floor != NULL, "an item's block sizes through its ratio were asked with nowhere to put them");
    if (!used_value_aspect_ratio(item, &r)) return false;
    *base = ar_transfer(item, &r, pass, inline_size, true);
    if (ar_length_px(item, "max-width", pass, false, &v))
        content = css_px_min(content, ar_transfer(item, &r, pass, v, true));
    if (ar_length_px(item, "min-width", pass, false, &v) && v.px > 0.0)
        content = css_px_max(content, ar_transfer(item, &r, pass, v, true));
    *floor = css_px_max(*base, content);
    return true;
}
