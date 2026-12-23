/* See css_flow_hints.h. The values are HTML §15's except where Chrome 159.0.8154.112 computes another, measured on
   fixture/flowhints.h's page:
   - `align` is every HTML element's, as one of `text-align`'s own values or `middle`, but a `div`'s and a `p`'s is one of
     the -webkit- values, which place blocks as well as text.
   - an `hr` with `color` has that background, and its `size` leaves out the two borders whether or not they are solid.
   - `clear` is a `br`'s in the words `left`, `right`, `all` and `both`. */
#include <string.h>

#include "core/css/css_flow_hints.h"
#include "core/css/css_hint_value.h"
#include "core/dom/document.h"
#include "core/html/integer_microsyntax.h"

static const char *const BACKGROUND[] = { "background-color", NULL }, *const COLOR[] = { "color", NULL };
static const char *const WIDTH[] = { "width", NULL }, *const HEIGHT[] = { "height", NULL };

/* HTML §15.3.4's rules for parsing a legacy font size. */
static void font_size_hint(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const char *const SIZES[] = { "x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large" };
    size_t n, i = 0;
    const char *v = css_hint_attribute(el, "size", &n);
    char sign = 0;
    int size = 0;

    if (v == NULL) return;
    while (i < n && strchr(" \t\n\f\r", v[i]) != NULL && v[i] != '\0') i++;
    if (i < n && (v[i] == '+' || v[i] == '-')) sign = v[i++];
    if (i == n || v[i] < '0' || v[i] > '9') return;
    /* Seven steps reach either end from the base, 3. */
    for (; i < n && v[i] >= '0' && v[i] <= '9'; i++) size = size > 7 ? size : size * 10 + (v[i] - '0');
    if (sign == '+') size = 3 + size;
    if (sign == '-') size = 3 - size;
    size = size > 7 ? 7 : size < 1 ? 1 : size;
    sink(ud, "font-size", SIZES[size - 1]);
}

static void hr_hints(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const CssHintKeyword LEFT[] = { { "left", "0px" }, { "right", "auto" }, { NULL, NULL } };
    static const CssHintKeyword RIGHT[] = { { "left", "auto" }, { "right", "0px" }, { NULL, NULL } };
    size_t n;
    const char *v;
    HtmlInteger size;

    (void)css_hint_keyword(el, "align", "margin-left", LEFT, sink, ud);
    (void)css_hint_keyword(el, "align", "margin-right", RIGHT, sink, ud);
    css_hint_dimension(el, "width", CSS_HINT_DIMENSION, WIDTH, sink, ud);
    if (css_hint_attribute(el, "color", &n) != NULL) {
        css_hint_border_style("solid", sink, ud);
        css_hint_color(el, "color", CSS_HINT_BORDER_COLORS, sink, ud);
        css_hint_color(el, "color", BACKGROUND, sink, ud);
    } else if (css_hint_attribute(el, "noshade", &n) != NULL) {
        css_hint_border_style("solid", sink, ud);
        for (int i = 0; i < 4; i++) sink(ud, CSS_HINT_BORDER_COLORS[i], "#808080");
        sink(ud, "background-color", "#808080");
    }
    v = css_hint_attribute(el, "size", &n);
    if (v == NULL) return;
    if (!html_parse_integer(v, n, &size) || (!size.overflow && size.value <= 1))
        sink(ud, "border-bottom-width", "0px");
    else if (!size.overflow)
        css_hint_pixels(size.value - 2, HEIGHT, sink, ud);
}

void css_flow_hints_collect(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const CssHintKeyword BLOCK_ALIGN[] = {
        { "center", "-webkit-center" }, { "middle", "-webkit-center" }, { "left", "-webkit-left" },
        { "right", "-webkit-right" }, { "justify", "justify" }, { NULL, NULL }
    };
    static const CssHintKeyword MIDDLE[] = { { "middle", "center" }, { NULL, NULL } };
    static const CssHintKeyword CLEAR[] = {
        { "left", "left" }, { "right", "right" }, { "all", "both" }, { "both", "both" }, { NULL, NULL }
    };
    static const CssHintKeyword WRAP_OFF[] = { { "off", "nowrap" }, { NULL, NULL } };
    size_t n;

    switch (lxb_dom_interface_node((lxb_dom_element_t *)el)->local_name) {
    case LXB_TAG_BODY:
        css_hint_color(el, "bgcolor", BACKGROUND, sink, ud);
        css_hint_background(el, sink, ud);
        css_hint_color(el, "text", COLOR, sink, ud);
        break;
    case LXB_TAG_DIV:
    case LXB_TAG_P:
        (void)css_hint_keyword(el, "align", "text-align", BLOCK_ALIGN, sink, ud);
        return;
    case LXB_TAG_BR:
        (void)css_hint_keyword(el, "clear", "clear", CLEAR, sink, ud);
        break;
    case LXB_TAG_PRE:
        if (css_hint_attribute(el, "wrap", &n) != NULL) css_hint_declare("text-wrap-mode", "wrap", sink, ud);
        break;
    case LXB_TAG_FONT:
        css_hint_color(el, "color", COLOR, sink, ud);
        css_hint_parsed(el, "face", "font-family", sink, ud);
        font_size_hint(el, sink, ud);
        break;
    case LXB_TAG_HR:
        hr_hints(el, sink, ud);
        return;
    case LXB_TAG_MARQUEE:
        css_hint_color(el, "bgcolor", BACKGROUND, sink, ud);
        css_hint_dimension(el, "width", CSS_HINT_DIMENSION, WIDTH, sink, ud);
        css_hint_dimension(el, "height", CSS_HINT_DIMENSION, HEIGHT, sink, ud);
        css_hint_dimension(el, "hspace", CSS_HINT_DIMENSION, CSS_HINT_MARGINS_INLINE, sink, ud);
        css_hint_dimension(el, "vspace", CSS_HINT_DIMENSION, CSS_HINT_MARGINS_BLOCK, sink, ud);
        return;
    case LXB_TAG_TEXTAREA:
        (void)css_hint_keyword(el, "wrap", "text-wrap-mode", WRAP_OFF, sink, ud);
        return;
    /* `align` is another property's here, or none's. */
    case LXB_TAG_TABLE: case LXB_TAG_CAPTION: case LXB_TAG_COLGROUP: case LXB_TAG_COL: case LXB_TAG_THEAD:
    case LXB_TAG_TBODY: case LXB_TAG_TFOOT: case LXB_TAG_TR: case LXB_TAG_TD: case LXB_TAG_TH: case LXB_TAG_IMG:
    case LXB_TAG_IFRAME: case LXB_TAG_OBJECT: case LXB_TAG_EMBED: case LXB_TAG_INPUT: case LXB_TAG_SELECT:
    case LXB_TAG_BUTTON:
        return;
    default:
        break;
    }
    if (!css_hint_keyword(el, "align", "text-align", MIDDLE, sink, ud))
        css_hint_parsed(el, "align", "text-align", sink, ud);
}

bool css_flow_hints_page_color(const lxb_dom_node_t *document, const char *name, char out[HTML_LEGACY_COLOR_MAX])
{
    const lxb_dom_node_t *body = document_body_of(document);
    size_t n;
    const char *v;

    if (body == NULL || body->local_name != LXB_TAG_BODY) return false;
    v = css_hint_attribute(lxb_dom_interface_element((lxb_dom_node_t *)body), name, &n);
    return v != NULL && html_parse_legacy_color(v, n, out);
}
