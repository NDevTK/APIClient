/* See image_fallback.h. */
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/document.h"
#include "core/html/html_image.h"
#include "core/layout/image_fallback.h"

static const lxb_char_t *if_attr(lxb_dom_element_t *el, const char *name, size_t *len)
{
    *len = 0;
    return lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), len);
}

/* HTMLImageElement::AltText. */
const lxb_char_t *image_fallback_text(lxb_dom_element_t *el, size_t *len)
{
    return if_attr(el, lxb_dom_element_has_attribute(el, (const lxb_char_t *)"alt", 3) ? "alt" : "title", len);
}

/* TreatImageAsReplaced: the box has its size without the image, and no alt text or a document that shows it inside. */
static bool if_is_sized(lxb_dom_element_t *el)
{
    const bool w = !css_length_is_keyword(css_computed_own_length(el, CSS_PROPERTY_WIDTH), CSS_KEYWORD_AUTO);
    const bool h = !css_length_is_keyword(css_computed_own_length(el, CSS_PROPERTY_HEIGHT), CSS_KEYWORD_AUTO);
    const bool quirks = lxb_dom_interface_node(el)->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS;
    size_t alt;
    char *ratio;
    bool sized;

    (void)if_attr(el, "alt", &alt);
    if ((!w && !h) || (alt != 0 && !quirks)) return false;
    if ((w && h) || quirks) return true;
    ratio = css_computed_value(el, "aspect-ratio");
    sized = strcmp(ratio, "auto") != 0;
    free(ratio);
    return sized;
}

ImageFallback image_fallback_of(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    const lxb_char_t *text;
    HtmlImageState state;
    bool complete = false;
    size_t len, src;
    JSContext *ctx;

    if (n->ns != LXB_NS_HTML || !lxb_html_tree_node_is(n, LXB_TAG_IMG)) return IMAGE_FALLBACK_NONE;
    if ((ctx = document_active_realm_of(lxb_dom_interface_node(n->owner_document))) == NULL) return IMAGE_FALLBACK_NONE;
    state = html_image_current_request_state(ctx, el, &complete);
    if (!complete || state == HTML_IMAGE_PARTIALLY_AVAILABLE || state == HTML_IMAGE_COMPLETELY_AVAILABLE)
        return IMAGE_FALLBACK_NONE;
    text = image_fallback_text(el, &len);
    (void)if_attr(el, "src", &src);
    if (src == 0 && len == 0) return IMAGE_FALLBACK_NONE;
    if (if_is_sized(el)) return IMAGE_FALLBACK_SIZED;
    if (len == 0) return lxb_dom_element_has_attribute(el, (const lxb_char_t *)"alt", 3) ? IMAGE_FALLBACK_EMPTY : IMAGE_FALLBACK_ICON;
    while (len > 0 && strchr(" \t\n\f\r", text[len - 1]) != NULL) len--;
    return len > 0 ? IMAGE_FALLBACK_TEXT : IMAGE_FALLBACK_ICON;
}

CssTextIndent image_fallback_text_indent(lxb_dom_element_t *el)
{
    CssTextIndent indent = css_computed_text_indent(el);

    if (image_fallback_of(el) == IMAGE_FALLBACK_TEXT && indent.length.kind == CSS_LENGTH_ABSOLUTE)
        indent.length.px.px += IMAGE_FALLBACK_ICON_PX;
    return indent;
}
