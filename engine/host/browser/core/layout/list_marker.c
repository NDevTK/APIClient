/* css-lists-3 §3.2 "Generating Marker Contents", read for which arm an element is on. See list_marker.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"   /* the style ask of the ::marker the generation test reads */
#include "core/css/css_value_parse.h"
#include "core/css/counter_style.h"
#include "core/css/style_image.h"
#include "core/dom/document.h"
#include "core/dom/pseudo_element.h"
#include "core/image/image_resource.h"
#include "core/image/image_orientation.h"
#include "core/layout/box_subject.h"
#include "core/layout/counters_attachment_context.h"
#include "core/layout/list_marker.h"

/* A computed value; every property read here has an initial value, so NULL is a cascade failure, asserted.
   The caller frees the result. */
static char *lm_computed(lxb_dom_element_t *el, const char *name)
{
    char *v = css_computed_value(el, name);

    DCHECKF(v != NULL, "`%s`: the cascade produced no computed value for a property css-lists-3 §3.2 "
                       "\"Generating Marker Contents\" reads off the originating element, and every property "
                       "this entry asks for has an `Initial:` line css-cascade-5 §7.1 \"Initial Values\" can "
                       "fall to", name);
    return v;
}

/* The address of `el`'s `list-style-image` where it defines a marker image: OWNED, NULL for `none` and for an image that
   failed to load, which css-images-3 §2 Image Values: the <image> type calls invalid ("allowing the list-style-type to
   render in its place"). One that is still loading is an image of no size, as Chrome 159 has it.
   Named residual. Not covered: a gradient, which Blink sizes half the marker's ascent each way. Next diff: that size and
   the gradient's mark. Absence shows as the item's `list-style-type` in a gradient's place. */
static char *lm_image(lxb_dom_element_t *el, double *dppx)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    char *v = lm_computed(el, "list-style-image"), *url;

    url = ctx != NULL && strcmp(v, "none") != 0 ? style_image_url(ctx, v, dppx) : NULL;
    free(v);
    if (url != NULL && style_image_state(ctx, url) == STYLE_IMAGE_FAILED) {
        free(url);
        return NULL;
    }
    return url;
}

/* Refuses a `list-style-type` lexbor's css-lists-3 §3.4 "Text-based Markers: the list-style-type property" row
   does not type as `<counter-style> | <string> | none`: a consumer-side check, since every producer of the
   cascaded value (a declaration, core/css/css_shorthand.c's `list-style`) writes that row's serialization. It
   makes the entry below sound: "defines a marker string" is read as "is not `none`", true only while every
   other value of the line defines one. */
static void lm_require_type_is_in_the_grammar(lxb_dom_element_t *el, const char *type)
{
#if APICLIENT_DEV
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    char bbuf[160];
    bool typed;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, type, strlen(type));
    typed = d != NULL && (d->u.list_style_type->type == LXB_CSS_VALUE_NONE ||
                          d->u.list_style_type->type == LXB_CSS_VALUE__COUNTER_STYLE ||
                          d->u.list_style_type->type == LXB_CSS_VALUE__STRING);
    css_value_parse_end(&vp);
    if (typed) return;
    DFAILF("%s has `list-style-type: %s`: a cascaded value reached css-lists-3 §3.2 \"Generating Marker "
           "Contents\"' third arm that lexbor's §3.4 row does not type as `<counter-style> | <string> | none`. "
           "Every producer writes that row's serialization, so find what put this value in the cascade; §3.2's "
           "condition is not the defect",
           box_subject(el, bbuf, sizeof bbuf), type);
#else
    (void) el;
    (void) type;
#endif
}

lxb_dom_element_t *list_marker_pseudo_element(lxb_dom_element_t *el)
{
    return css_cascade_pass_pseudo_element(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER);
}

bool list_marker_box_generated_ask(lxb_dom_element_t *el)
{
    CssDisplay d;

    if (!cssom_style_ask(el)) return false;
    d = css_computed_display(el);
    return !(d.kind == CSS_DISPLAY_PAIR && d.list_item) || pseudo_element_from(el) != NULL ||
           !css_cascade_pass_pseudo_styled(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER) ||
           cssom_style_ask(list_marker_pseudo_element(el));
}

bool list_marker_box_generated(lxb_dom_element_t *el)
{
    double dppx;
    char *v;
    bool yes;

    DCHECK(el != NULL, "css-lists-3 §3.2 \"Generating Marker Contents\" was asked of no element — §3.2 states "
                       "every one of its arms over \"the originating element\", so there is no answer without "
                       "one");

    /* css-lists-3 §3.1 "The ::marker Pseudo-Element"'s last sentence: "Marker boxes only exist for list items: on
       any other element, the ::marker pseudo-element’s content property must compute to none, which suppresses
       its creation." A list item is a box whose computed `display` carries css-display-3 §2.3 "Generating Marker
       Boxes: the list-item keyword"'s flag, whatever its outer and inner types. */
    {
        CssDisplay d = css_computed_display(el);

        if (!(d.kind == CSS_DISPLAY_PAIR && d.list_item)) return false;
    }

    /* §3.2 is ordered ("the first of these conditions that is true"), so each arm is reached only after the
       ones above it are false. Its first arm is "content on the ::marker itself is not normal", whose contents
       are `content`'s "exactly as for ::before"; css-content-3 §1's `none` "inhibits the creation of the
       pseudo-element", so on that arm the box exists exactly when the value is not `none`. */
    if (css_cascade_pass_pseudo_styled(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER)) {
        v = lm_computed(list_marker_pseudo_element(el), "content");
        if (strcmp(v, "normal") != 0) {
            yes = strcmp(v, "none") != 0;
            free(v);
            return yes;
        }
        free(v);
    }

    v = lm_image(el, &dppx);
    free(v);
    if (v != NULL) return true;

    v = lm_computed(el, "list-style-type");
    lm_require_type_is_in_the_grammar(el, v);
    /* §3.2's third arm, then its last: every value but `none` defines a marker string (css-counter-styles-3 §5;
       see list_marker.h), so false is "The marker box has no contents and ::marker does not generate a box". */
    yes = strcmp(v, "none") != 0;
    free(v);
    return yes;
}

ListMarkerPosition list_marker_position(lxb_dom_element_t *list_item)
{
    DCHECK(list_item != NULL && list_marker_box_generated(list_item),
           "css-lists-3 §3.5 \"Positioning Markers: The list-style-position property\" was asked where the "
           "marker box of an element that has none is placed — §3.1 generates one only for a list item, and "
           "§3.2's last arm gives some list items none");
    return css_marker_is_outside(list_item) ? LIST_MARKER_POSITION_OUTSIDE : LIST_MARKER_POSITION_INSIDE;
}

bool list_marker_is_outside(lxb_dom_element_t *el)
{
    return pseudo_element_from(el) == NULL && list_marker_box_generated(el) &&
           list_marker_position(el) == LIST_MARKER_POSITION_OUTSIDE;
}

lxb_dom_element_t *list_marker_inside(lxb_dom_element_t *el)
{
    if (pseudo_element_from(el) != NULL || !list_marker_box_generated(el) ||
        list_marker_position(el) == LIST_MARKER_POSITION_OUTSIDE)
        return NULL;
    return list_marker_pseudo_element(el);
}

bool list_marker_ask(lxb_dom_element_t *el)
{
    if (!list_marker_box_generated_ask(el)) return false;
    return pseudo_element_from(el) != NULL || !list_marker_box_generated(el) ||
           cssom_style_ask(list_marker_pseudo_element(el));
}

bool list_marker_content_is_normal(lxb_dom_element_t *marker)
{
    char *v = lm_computed(marker, "content");
    bool yes = strcmp(v, "normal") == 0;

    free(v);
    return yes;
}

static lxb_dom_element_t *lm_item(lxb_dom_element_t *marker)
{
    const PseudoElement *pe = pseudo_element_from(marker);

    DCHECK(pe != NULL && pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, "a marker's measure was asked of no ::marker");
    return pe->originating;
}

/* Blink's ListMarker sizes an image that states no size in a square of half the font's ascent. */
bool list_marker_image(lxb_dom_element_t *marker, ListMarkerImage *out)
{
    lxb_dom_element_t *item = lm_item(marker);
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(item)->owner_document));
    double dppx = 1.0;
    JSValue img;

    memset(out, 0, sizeof *out);
    out->width = out->height = css_px(0);
    if (!list_marker_content_is_normal(marker)) return false;
    out->url = lm_image(item, &dppx);
    if (out->url == NULL) return false;
    img = style_image_bitmap(ctx, out->url);
    if (JS_IsObject(img)) {
        const double line = css_font_ascent_px(marker).px / 2.0, dflt[2] = { line, line };
        const bool none[2] = { false, false };
        ImageNaturalSize n =
            image_resource_natural_size(ctx, img, !css_computed_keyword_is(marker, "image-orientation", CSS_KEYWORD_NONE));
        double size[2];

        n.width *= css_effective_zoom(marker) / dppx;
        n.height *= css_effective_zoom(marker) / dppx;
        image_concrete_size(&n, none, dflt, dflt, size);
        out->width = css_px(size[0]);
        out->height = css_px(size[1]);
    }
    JS_FreeValue(ctx, img);
    return true;
}

/* `list_item`'s computed `list-style-type` parsed into `vp`'s session, which the caller ends. */
static const lxb_css_property_list_style_type_t *lm_type(lxb_dom_element_t *list_item, CssValueParse *vp)
{
    char *v = lm_computed(list_item, "list-style-type");
    const lxb_css_rule_declaration_t *d;

    css_value_parse_begin(vp);
    d = css_value_parse(vp, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, v, strlen(v));
    free(v);
    return d != NULL ? d->u.list_style_type : NULL;
}

/* The styles css-counter-styles-3 §6.3 Symbolic: disc, circle, square, disclosure-open, disclosure-closed lets no
   `@counter-style` override. */
static ListMarkerSymbol lm_symbol_of(const lxb_css_property_list_style_type_t *t)
{
    if (t == NULL || t->type != LXB_CSS_VALUE__COUNTER_STYLE) return LIST_MARKER_SYMBOL_NONE;
    switch (t->counter_style.type) {
    case LXB_CSS_VALUE_DISC:              return LIST_MARKER_SYMBOL_DISC;
    case LXB_CSS_VALUE_CIRCLE:            return LIST_MARKER_SYMBOL_CIRCLE;
    case LXB_CSS_VALUE_SQUARE:            return LIST_MARKER_SYMBOL_SQUARE;
    case LXB_CSS_VALUE_DISCLOSURE_OPEN:   return LIST_MARKER_SYMBOL_DISCLOSURE_OPEN;
    case LXB_CSS_VALUE_DISCLOSURE_CLOSED: return LIST_MARKER_SYMBOL_DISCLOSURE_CLOSED;
    default:                              return LIST_MARKER_SYMBOL_NONE;
    }
}


bool list_marker_counts(lxb_dom_element_t *list_item)
{
    double dppx;
    char *image = lm_image(list_item, &dppx);
    CssValueParse vp;
    const lxb_css_property_list_style_type_t *t;
    bool yes;

    free(image);
    if (image != NULL) return false;
    t = lm_type(list_item, &vp);
    yes = t != NULL && t->type == LXB_CSS_VALUE__COUNTER_STYLE && lm_symbol_of(t) == LIST_MARKER_SYMBOL_NONE;

    css_value_parse_end(&vp);
    return yes;
}

char *list_marker_text(lxb_dom_element_t *marker)
{
    lxb_dom_element_t *item = lm_item(marker);
    double dppx;
    char *image = lm_image(item, &dppx), *out;
    CssValueParse vp;
    const lxb_css_property_list_style_type_t *t = lm_type(item, &vp);

    free(image);
    if (image != NULL) out = strdup("");
    else if (t != NULL && t->type == LXB_CSS_VALUE__STRING)
        out = strndup((const char *)t->string.data, t->string.length);
    else if (t != NULL && t->type == LXB_CSS_VALUE__COUNTER_STYLE && lm_symbol_of(t) == LIST_MARKER_SYMBOL_NONE)
        out = counter_style_marker_string(lxb_dom_interface_node(item), &t->counter_style,
                                          counters_attachment_list_item_number(marker));
    else
        out = strdup("");
    CHECK(out != NULL, "list marker: OOM taking a marker's text");
    css_value_parse_end(&vp);
    return out;
}

ListMarkerSymbol list_marker_symbol(lxb_dom_element_t *marker)
{
    lxb_dom_element_t *item = lm_item(marker);
    CssValueParse vp;
    ListMarkerSymbol symbol;
    double dppx;
    char *image;

    if (!list_marker_content_is_normal(marker)) return LIST_MARKER_SYMBOL_NONE;
    image = lm_image(item, &dppx);
    free(image);
    if (image != NULL) return LIST_MARKER_SYMBOL_NONE;
    symbol = lm_symbol_of(lm_type(item, &vp));
    css_value_parse_end(&vp);
    return symbol;
}

static bool lm_is_disclosure(ListMarkerSymbol s)
{
    return s == LIST_MARKER_SYMBOL_DISCLOSURE_OPEN || s == LIST_MARKER_SYMBOL_DISCLOSURE_CLOSED;
}

/* `em` of `marker`'s font size as a LayoutUnit. */
static CssPx lm_em(lxb_dom_element_t *marker, const char *name, double em)
{
    CssPx size = css_font_size_px(marker);

    return css_px_atom(name, &size, 1, floor(size.px * em * 64.0) / 64.0);
}

/* Blink's ListMarker::RelativeSymbolMarkerRect and DisclosureSymbolSize, whose integer divisions are C's. */
ListMarkerSymbolBox list_marker_symbol_box(lxb_dom_element_t *marker)
{
    ListMarkerSymbol symbol = list_marker_symbol(marker);
    CssPx ascent = css_font_ascent_px(marker);
    int a = (int)ascent.px, third = a * 2 / 3;
    ListMarkerSymbolBox b;

    DCHECK(symbol != LIST_MARKER_SYMBOL_NONE, "a text marker was asked for its symbol's box");
    if (lm_is_disclosure(symbol)) {
        b.size = lm_em(marker, "Blink DisclosureSymbolSize", 0.66);
        b.start = css_px(0);
        b.above = b.size;
        return b;
    }
    b.size = css_px_atom("Blink symbol marker width", &ascent, 1, (third + 1) / 2);
    b.start = css_px(1);
    b.above = css_px_atom("Blink symbol marker rise", &ascent, 1, a - 3 * (a - third) / 2);
    return b;
}

/* Blink's ListMarker::WidthOfSymbol between InlineMarginsForInside's two margins. */
CssPx list_marker_symbol_inside_width(lxb_dom_element_t *marker)
{
    CssPx size = list_marker_symbol_box(marker).size;

    if (lm_is_disclosure(list_marker_symbol(marker)))
        return css_px_add(size, lm_em(marker, "Blink inside disclosure marker margin", 0.4));
    return css_px_add(css_px_add(size, css_px(1)), lm_em(marker, "Blink inside marker margin", 1.0));
}

/* Blink's ListMarker::InlineMarginsForOutside. */
CssPx list_marker_outside_offset(lxb_dom_element_t *marker, CssPx width)
{
    ListMarkerSymbol symbol = list_marker_symbol(marker);
    CssPx ascent = css_font_ascent_px(marker);
    ListMarkerImage image;

    if (list_marker_image(marker, &image)) {
        free(image.url);
        return css_px_add(image.width, css_px(LIST_MARKER_IMAGE_PADDING));
    }
    if (symbol == LIST_MARKER_SYMBOL_NONE) return width;
    if (lm_is_disclosure(symbol))
        return css_px_add(list_marker_symbol_box(marker).size, lm_em(marker, "Blink outside disclosure marker margin", 0.5));
    return css_px_atom("Blink outside marker offset", &ascent, 1, (int)ascent.px * 2 / 3 + 8);
}
