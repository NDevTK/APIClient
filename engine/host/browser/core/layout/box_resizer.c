/* See core/layout/box_resizer.h. */
#include <math.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_view.h"
#include "core/layout/box_resizer.h"
#include "core/layout/scroll_container.h"

BoxResizerAxes box_resizer_axes(lxb_dom_element_t *el)
{
    const CssKeyword k = css_computed_keyword(el, "resize");
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    const bool sideways = !css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB);
    BoxResizerAxes a = { false, false };

    if (k == CSS_KEYWORD_NONE) return a;
    if (!scroll_container_is(el) &&
        !(n->ns == LXB_NS_HTML && n->local_name == LXB_TAG_IFRAME && element_view_has_box(n)))
        return a;
    a.horizontal = k == CSS_KEYWORD_BOTH || k == CSS_KEYWORD_HORIZONTAL || k == (sideways ? CSS_KEYWORD_BLOCK : CSS_KEYWORD_INLINE);
    a.vertical = k == CSS_KEYWORD_BOTH || k == CSS_KEYWORD_VERTICAL || k == (sideways ? CSS_KEYWORD_INLINE : CSS_KEYWORD_BLOCK);
    DCHECK(a.horizontal || a.vertical, "a computed `resize` is none of the six values css-ui-4 §4.1 gives it");
    return a;
}

bool box_resizer_on_left(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL) &&
           css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB);
}

static double br_border(lxb_dom_element_t *el, const char *side)
{
    CssLength b = css_computed_length(el, side);

    DCHECK(b.kind == CSS_LENGTH_ABSOLUTE, "a border's width computed to other than an absolute length");
    return b.px.px;
}

void box_resizer_corner(lxb_dom_element_t *el, const CssPx rect[4], double *left, double *top)
{
    *left = box_resizer_on_left(el)
                ? floor(rect[0].px + 0.5) + br_border(el, "border-left-width")
                : floor(rect[0].px + rect[2].px + 0.5) - br_border(el, "border-right-width") - BOX_RESIZER_SIZE;
    *top = floor(rect[1].px + rect[3].px + 0.5) - br_border(el, "border-bottom-width") - BOX_RESIZER_SIZE;
}
