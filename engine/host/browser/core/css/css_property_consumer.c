/* Who applies each supported CSS property. See css_property_consumer.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_logical.h"
#include "core/css/css_pending_substitution.h"
#include "core/css/css_property_consumer.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"

typedef struct {
    const char *name;
    CssPropertyConsumer consumer;
    CssPropertyReach reach;
    const char *reader;   /* the function the consumer reads the value through; NULL where it names the property itself */
    bool supports;        /* css_property_consumer_supports */
} CssPropertyConsumerRow;

/* Sorted by byte, which bsearch relies on. */
static const CssPropertyConsumerRow ROWS[] = {
    { "-webkit-box-align", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-box-direction", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-box-flex", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-box-ordinal-group", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-box-orient", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-box-pack", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-line-clamp", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "-webkit-text-fill-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "align-content", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "align-items", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "align-self", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "alignment-baseline", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "animation-composition", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-delay", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-direction", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-duration", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-fill-mode", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-iteration-count", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-name", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-play-state", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "animation-timing-function", CSS_CONSUMER_ANIMATION, CSS_REACH_LAYOUT, NULL, true },
    { "appearance", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "aspect-ratio", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "backdrop-filter", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "backface-visibility", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "background-attachment", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-clip", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-image", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-origin", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-position", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-repeat", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "background-size", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "baseline-shift", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "baseline-source", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "border-bottom-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "border-bottom-left-radius", CSS_CONSUMER_PAINT, CSS_REACH_INK, "used_value_border_radii_px", true },
    { "border-bottom-right-radius", CSS_CONSUMER_PAINT, CSS_REACH_INK, "used_value_border_radii_px", true },
    { "border-bottom-style", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "border-bottom-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "border-collapse", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "border-left-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "border-left-style", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "border-left-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "border-right-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "border-right-style", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "border-right-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "border-spacing", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_border_spacing", true },
    { "border-top-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "border-top-left-radius", CSS_CONSUMER_PAINT, CSS_REACH_INK, "used_value_border_radii_px", true },
    { "border-top-right-radius", CSS_CONSUMER_PAINT, CSS_REACH_INK, "used_value_border_radii_px", true },
    { "border-top-style", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "border-top-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "bottom", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "box-shadow", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "box-sizing", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "caption-side", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "clear", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "clip", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "clip-path", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "color-scheme", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, "css_element_color_scheme", true },
    { "column-count", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "column-fill", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "column-gap", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_gap", true },
    { "column-height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "column-span", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "column-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "column-wrap", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "contain", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "contain-intrinsic-height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_contain_intrinsic", true },
    { "contain-intrinsic-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_contain_intrinsic", true },
    { "container-name", CSS_CONSUMER_STYLE, CSS_REACH_LAYOUT, NULL, true },
    { "container-type", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_container_type", true },
    { "content", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "content-visibility", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "counter-increment", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "counter-reset", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "counter-set", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "cursor", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "direction", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "display", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_display", true },
    { "dominant-baseline", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "fill", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "fill-opacity", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "fill-rule", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "filter", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "flex-basis", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "flex-direction", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "flex-grow", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "flex-shrink", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "flex-wrap", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "float", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "font-family", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "font-feature-settings", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-kerning", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-language-override", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "font-optical-sizing", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-size", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_font_size_px", true },
    { "font-size-adjust", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "font-stretch", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-style", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-synthesis-small-caps", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "font-synthesis-style", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-synthesis-weight", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-alternates", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-caps", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-east-asian", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-emoji", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-ligatures", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-numeric", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variant-position", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-variation-settings", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "font-weight", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-auto-columns", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-auto-flow", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_grid_auto_flow", true },
    { "grid-auto-rows", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-column-end", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-column-start", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-row-end", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-row-start", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-template-areas", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_grid_template_areas", true },
    { "grid-template-columns", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "grid-template-rows", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "hyphens", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "image-orientation", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "image-rendering", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "isolation", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "justify-content", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "justify-items", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "justify-self", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "left", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "letter-spacing", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_letter_spacing_px", true },
    { "line-break", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "line-height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_used_line_height_px", true },
    { "list-style-image", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "list-style-position", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_marker_is_outside", true },
    { "list-style-type", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "margin-bottom", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "margin-left", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "margin-right", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "margin-top", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "mask-clip", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-composite", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-image", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-mode", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-origin", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-position", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-repeat", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "mask-size", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "max-height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "max-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "min-height", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "min-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "mix-blend-mode", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "object-fit", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "object-position", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_object_position", true },
    { "opacity", CSS_CONSUMER_LAYOUT, CSS_REACH_INK, NULL, true },
    { "order", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "outline-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "outline-offset", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "outline-style", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "outline-width", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "overflow-wrap", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "overflow-x", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "overflow-y", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "overscroll-behavior-x", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "overscroll-behavior-y", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "padding-bottom", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "padding-left", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "padding-right", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "padding-top", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "perspective", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "perspective-origin", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_transform_matrix_shown", true },
    { "pointer-events", CSS_CONSUMER_HIT_TEST, CSS_REACH_NOTHING, NULL, true },
    { "position", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "quotes", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "resize", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "right", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "rotate", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "row-gap", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_gap", true },
    { "scale", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "scroll-margin-bottom", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-margin-left", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-margin-right", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-margin-top", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-padding-bottom", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-padding-left", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-padding-right", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scroll-padding-top", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "scrollbar-color", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "scrollbar-gutter", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "scrollbar-width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "stop-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "stop-opacity", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "stroke", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "stroke-dasharray", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "stroke-dashoffset", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "stroke-linecap", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "stroke-linejoin", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "stroke-miterlimit", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "stroke-opacity", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "stroke-width", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "tab-size", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_tab_size", true },
    { "table-layout", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-align", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-align-last", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-anchor", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-combine-upright", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, false },
    { "text-decoration-color", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-decoration-line", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-decoration-skip-ink", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-decoration-style", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-decoration-thickness", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-indent", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_computed_text_indent", true },
    { "text-justify", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-orientation", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "text-overflow", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-rendering", CSS_CONSUMER_FONT, CSS_REACH_LAYOUT, NULL, true },
    { "text-shadow", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-size-adjust", CSS_CONSUMER_PLATFORM, CSS_REACH_LAYOUT, NULL, true },
    { "text-transform", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-underline-offset", CSS_CONSUMER_PAINT, CSS_REACH_INK, NULL, true },
    { "text-wrap-mode", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "text-wrap-style", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "top", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "touch-action", CSS_CONSUMER_PLATFORM, CSS_REACH_LAYOUT, NULL, true },
    { "transform", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "transform-box", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "transform-origin", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_transform_matrix_shown", true },
    { "transform-style", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "transition-behavior", CSS_CONSUMER_NONE_YET, CSS_REACH_NOTHING, NULL, true },
    { "transition-delay", CSS_CONSUMER_ANIMATION, CSS_REACH_NOTHING, NULL, true },
    { "transition-duration", CSS_CONSUMER_ANIMATION, CSS_REACH_NOTHING, NULL, true },
    { "transition-property", CSS_CONSUMER_ANIMATION, CSS_REACH_NOTHING, NULL, true },
    { "transition-timing-function", CSS_CONSUMER_ANIMATION, CSS_REACH_NOTHING, NULL, true },
    { "translate", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "unicode-bidi", CSS_CONSUMER_NONE_YET, CSS_REACH_LAYOUT, NULL, true },
    { "user-select", CSS_CONSUMER_INPUT, CSS_REACH_NOTHING, NULL, true },
    { "visibility", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "white-space-collapse", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "width", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "will-change", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, "css_computed_will_change_names", true },
    { "word-break", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "word-spacing", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_word_spacing_px", true },
    { "writing-mode", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, NULL, true },
    { "z-index", CSS_CONSUMER_PAINT, CSS_REACH_LAYOUT, NULL, true },
    { "zoom", CSS_CONSUMER_LAYOUT, CSS_REACH_LAYOUT, "css_effective_zoom", true },
};

static int consumer_cmp(const void *key, const void *row)
{
    return strcmp(key, ((const CssPropertyConsumerRow *)row)->name);
}

static const CssPropertyConsumerRow *consumer_row(const char *name)
{
    return bsearch(name, ROWS, COUNTOF(ROWS), sizeof ROWS[0], consumer_cmp);
}

CssPropertyConsumer css_property_consumer(const char *name)
{
    const CssPropertyConsumerRow *row = consumer_row(name);

    return row != NULL ? row->consumer : 0;
}

CssPropertyReach css_property_reach(const char *name)
{
    const CssPropertyConsumerRow *row = consumer_row(name);

    return row != NULL ? row->reach : CSS_REACH_LAYOUT;
}

CssPropertyReach css_property_effect_reach(const char *name, const lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = &el->node;

    if (strcmp(name, "box-shadow") == 0 && n->ns == LXB_NS_HTML &&
        (n->local_name == LXB_TAG_INPUT || n->local_name == LXB_TAG_TEXTAREA || n->local_name == LXB_TAG_SELECT))
        return CSS_REACH_LAYOUT;
    return css_property_reach(name);
}

void css_property_consumer_assert(const char *const *names, unsigned count)
{
#if APICLIENT_DEV
    char missing[512];
    size_t at = 0;
    bool physical;
    unsigned i, n;

    missing[0] = '\0';
    for (i = 0; i < count; i++) {
        if (css_shorthand_longhands(names[i], &n) != NULL || css_property_consumer(names[i]) != 0) continue;
        if (css_logical_group_of(names[i], &physical) != CSS_LOGICAL_GROUP_NONE && !physical) continue;
        if (at < sizeof missing) at += (size_t)snprintf(missing + at, sizeof missing - at, " %s", names[i]);
    }
    DCHECKF(missing[0] == '\0',
            "supported properties state no consumer:%s. Give each a row in core/css/css_property_consumer.c: the component that "
            "reads it, or CSS_CONSUMER_NONE_YET", missing);
#else
    (void)names;
    (void)count;
#endif
}

#if APICLIENT_DEV
static bool g_excused[COUNTOF(ROWS)];

void css_property_consumer_excuse(const char *name, bool on)
{
    const CssPropertyConsumerRow *row = consumer_row(name);

    CHECKF(row != NULL && row->consumer == CSS_CONSUMER_NONE_YET,
           "a test declares `%s` as a property nothing applies yet, and its row says otherwise; take the excuse out", name);
    g_excused[row - ROWS] = on;
}
#endif

/* Whether every item of `value`, a comma separated list as the declaration serializes it, is `initial`: a shorthand over several
   layers or transitions sets each unnamed longhand to its initial value once per item. */
static bool consumer_all_initial(const char *value, const char *initial)
{
    size_t n = strlen(initial);

    for (;;) {
        while (*value == ' ') value++;
        if (strncmp(value, initial, n) != 0) return false;
        value += n;
        if (*value == '\0') return true;
        if (*value++ != ',') return false;
    }
}

/* Whether `name: value` asks for an effect that is not built: any value but the property's initial, the CSS-wide keywords and
   what a shorthand with a var() leaves, whose value for this longhand is not known here. */
static bool consumer_missing(const char *name, const char *value)
{
    char *initial;
    bool effect;

    if (css_property_consumer(name) != CSS_CONSUMER_NONE_YET || value == NULL || css_wide_keyword(value) || css_pending_is(value))
        return false;
    initial = cssom_initial_value(name);
    effect = initial == NULL || !consumer_all_initial(value, initial);
    free(initial);
    return effect;
}

void css_property_consumer_declared(const char *name, const char *value)
{
    if (!consumer_missing(name, value)) return;
#if APICLIENT_DEV
    if (g_excused[consumer_row(name) - ROWS]) return;
#endif
    DFAILF_DETAIL(name, "a page declares `%s`, which this engine accepts and nothing applies, so the declaration has no "
                  "effect. Build the effect in the component that owns it and name that component in "
                  "core/css/css_property_consumer.c", name);
}

bool css_property_consumer_supports(const char *name, const char *value)
{
    return !consumer_missing(name, value) || consumer_row(name)->supports;
}
