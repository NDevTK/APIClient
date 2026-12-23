/* See css_embedded_hints.h. The values are HTML §15.4.3's except where Chrome 159.0.8154.112 computes another, measured on
   fixture/embeddedhints.h's page:
   - `align`: `left` and `right` also set `vertical-align: top`.
   - `border` sets its four sides solid whatever its value, and one that is no number is 0 wide.
   - `hspace` and `vspace` are an `input`'s in every state, and no `iframe`'s.
   - an image button has the aspect ratio of its `width` and `height`. */
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "core/css/css_embedded_hints.h"
#include "core/css/css_hint_value.h"
#include "core/dom/document.h"
#include "core/html/html_form.h"
#include "core/html/image_source_set.h"
#include "core/html/integer_microsyntax.h"
#include <lexbor/core/base.h>

static void ratio_hint(const char *width, size_t wn, const char *height, size_t hn, CssHintSink sink, void *ud)
{
    const int n = snprintf(NULL, 0, "auto %.*s / %.*s", (int)wn, width, (int)hn, height);
    char *text = lexbor_malloc((size_t)n + 1);

    CHECK(text != NULL, "css hint: OOM writing an aspect ratio");
    snprintf(text, (size_t)n + 1, "auto %.*s / %.*s", (int)wn, width, (int)hn, height);
    sink(ud, "aspect-ratio", text);
    free(text);
}

/* §15.2's "maps to the aspect-ratio property (using dimension rules)": two lengths and no percentage. */
static void dimension_ratio_hint(const lxb_dom_element_t *source, CssHintSink sink, void *ud)
{
    size_t wn, hn;
    const char *w = css_hint_attribute(source, "width", &wn), *h = css_hint_attribute(source, "height", &hn);
    char *width = w != NULL ? css_hint_parse_dimension(w, wn) : NULL;
    char *height = h != NULL ? css_hint_parse_dimension(h, hn) : NULL;

    if (width != NULL && height != NULL && strchr(width, '%') == NULL && strchr(height, '%') == NULL)
        ratio_hint(width, strlen(width) - strlen("px"), height, strlen(height) - strlen("px"), sink, ud);
    free(width);
    free(height);
}

/* §15.2's "maps to the aspect-ratio property": two non-negative integers. */
static void integer_ratio_hint(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    size_t wn, hn;
    const char *w = css_hint_attribute(el, "width", &wn), *h = css_hint_attribute(el, "height", &hn);
    HtmlInteger width, height;

    if (w != NULL && h != NULL && html_parse_non_negative_integer(w, wn, &width) &&
        html_parse_non_negative_integer(h, hn, &height))
        ratio_hint(width.digits, width.digits_len, height.digits, height.digits_len, sink, ud);
}

/* Named residual. Not covered: `middle` and `center` put the box's middle on the baseline (Chrome's
   -webkit-baseline-middle, half an x-height below `middle`). Next: that alignment in core/layout/line_box.c. Absence shows
   as such an image half an x-height higher than Chrome's. */
static void align_hint(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const CssHintKeyword SIDE[] = { { "left", "left" }, { "right", "right" }, { NULL, NULL } };
    static const CssHintKeyword LINE[] = {
        { "left", "top" }, { "right", "top" }, { "top", "top" }, { "texttop", "text-top" }, { "middle", "middle" },
        { "center", "middle" }, { "absmiddle", "middle" }, { "abscenter", "middle" }, { "bottom", "baseline" },
        { "baseline", "baseline" }, { "absbottom", "bottom" }, { NULL, NULL }
    };

    (void)css_hint_keyword(el, "align", "float", SIDE, sink, ud);
    (void)css_hint_keyword(el, "align", "vertical-align", LINE, sink, ud);
}

static void space_hints(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    css_hint_dimension(el, "hspace", CSS_HINT_DIMENSION, CSS_HINT_MARGINS_INLINE, sink, ud);
    css_hint_dimension(el, "vspace", CSS_HINT_DIMENSION, CSS_HINT_MARGINS_BLOCK, sink, ud);
}

static void border_hint(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, "border", &n);
    HtmlInteger width;

    if (v == NULL) return;
    css_hint_pixels(html_parse_non_negative_integer(v, n, &width) && !width.overflow ? width.value : 0,
                    CSS_HINT_BORDER_WIDTHS, sink, ud);
    css_hint_border_style("solid", sink, ud);
}

/* An iframe's `frameborder` that is zero or no integer. */
static void frameborder_hint(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, "frameborder", &n);
    HtmlInteger border;

    if (v != NULL && (!html_parse_integer(v, n, &border) || (!border.overflow && border.value == 0)))
        css_hint_pixels(0, CSS_HINT_BORDER_WIDTHS, sink, ud);
}

void css_embedded_hints_collect(lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const char *const WIDTH[] = { "width", NULL }, *const HEIGHT[] = { "height", NULL };
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    const lxb_dom_element_t *source = el;

    switch (node->local_name) {
    case LXB_TAG_IMG:
        source = image_source_set_dimension_source(document_active_realm_of(lxb_dom_interface_node(node->owner_document)), el);
        dimension_ratio_hint(source, sink, ud);
        align_hint(el, sink, ud);
        space_hints(el, sink, ud);
        border_hint(el, sink, ud);
        break;
    case LXB_TAG_INPUT:
        space_hints(el, sink, ud);
        if (html_form_input_state(node) != INPUT_STATE_IMAGE) return;
        dimension_ratio_hint(el, sink, ud);
        align_hint(el, sink, ud);
        border_hint(el, sink, ud);
        break;
    case LXB_TAG_OBJECT:
        border_hint(el, sink, ud);
        /* fall through */
    case LXB_TAG_EMBED:
        align_hint(el, sink, ud);
        space_hints(el, sink, ud);
        break;
    case LXB_TAG_IFRAME:
        align_hint(el, sink, ud);
        frameborder_hint(el, sink, ud);
        break;
    case LXB_TAG_VIDEO:
        dimension_ratio_hint(el, sink, ud);
        break;
    case LXB_TAG_CANVAS:
        integer_ratio_hint(el, sink, ud);
        return;
    default:
        return;
    }
    css_hint_dimension(source, "width", CSS_HINT_DIMENSION, WIDTH, sink, ud);
    css_hint_dimension(source, "height", CSS_HINT_DIMENSION, HEIGHT, sink, ud);
}
