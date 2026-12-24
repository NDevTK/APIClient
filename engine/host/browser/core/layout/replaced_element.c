/* HTML §15.4 "Replaced elements" over css-images-3 §4.1 "Object-Sizing Terminology". See replaced_element.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>
#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_aspect_ratio.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/document.h"
#include "core/dom/element.h"       /* §2.6.1's `unsigned long` model — §4.12.5's bitmap reads one */
#include "core/html/html_form.h"
#include "core/html/html_image.h"
#include "core/html/image_input_type.h"
#include "core/layout/box_subject.h"
#include "core/layout/containment.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/list_marker.h"
#include "core/layout/image_fallback.h"
#include "core/layout/replaced_element.h"

/* Not a replaced element: every field zeroed, per replaced_element.h's contract. */
static ReplacedElement rep_not(void)
{
    ReplacedElement r;

    memset(&r, 0, sizeof r);
    r.width = css_px(0.0);
    r.height = css_px(0.0);
    return r;
}

/* A replaced element with no natural dimensions at all: css-images-3 §4.1's iframe example, and §15.4.2's
   second rule for an `img` whose image is not available. CSS 2.1 §10.3.2's last arm sizes the box. */
static ReplacedElement rep_bare(void)
{
    ReplacedElement r = rep_not();

    r.replaced = true;
    return r;
}

/* A replaced element with both natural sizes. css-images-3 §4.1: "if an object has a degenerate natural aspect
   ratio (at least one part being zero or infinity), it is treated as having no natural aspect ratio", so a 0
   by 0 object (§15.4.2's fourth rule) has two sizes and no ratio. The ratio is derived here so no §10.3.2 arm
   multiplies by a degenerate one. */
static ReplacedElement rep_sized(double w, double h)
{
    ReplacedElement r = rep_bare();

    DCHECK(isfinite(w) && isfinite(h) && w >= 0.0 && h >= 0.0,
           "a replaced element was given a natural size that is not a finite non-negative number of CSS "
           "pixels — a natural dimension is a measurement of an object's own preferred size (css-images-3 "
           "§4.1), so an infinity or a negative here is a derivation that lost an operand rather than an "
           "object a page could contain");
    r.has_width = true;
    r.has_height = true;
    r.width = css_px(w);
    r.height = css_px(h);
    r.has_ratio = w > 0.0 && h > 0.0;
    r.ratio = r.has_ratio ? w / h : 0.0;
    DCHECK(!r.has_ratio || (isfinite(r.ratio) && r.ratio > 0.0),
           "a natural aspect ratio survived css-images-3 §4.1's DEGENERATE test and is still not a finite "
           "positive number — the test is over exactly the two operands the division uses, so this is the two "
           "having come apart");
    return r;
}

/* A replaced element whose object has `n`, whose two dimensions make its ratio where it has both. */
static ReplacedElement rep_natural(const ImageNaturalSize *n, double zoom)
{
    ReplacedElement r;

    if (n->has_width && n->has_height) return rep_sized(n->width * zoom, n->height * zoom);
    r = rep_bare();
    r.has_width = n->has_width;
    r.has_height = n->has_height;
    r.has_ratio = n->has_ratio;
    r.width = css_px(n->width * zoom);
    r.height = css_px(n->height * zoom);
    r.ratio = n->ratio;
    return r;
}

static bool rep_attr_present(lxb_dom_element_t *el, const char *name)
{
    return lxb_dom_element_has_attribute(el, (const lxb_char_t *)name, strlen(name));
}

/* ---- HTML §15.4.2 "Images", the `img` half ---------------------------------------------------------------
   "User agents are expected to render img elements and input elements whose type attributes are in the Image
   Button state, according to the first applicable rules from the following list", so the arms are ordered.
   Rules 1 and 2 apply to both elements, rules 3 and 4 open "If the element is an img element", and rule 5 opens
   "If the element is an input element"; so the four arms below are the whole list for an `img`. The `input`
   half is `rep_image_button` below. */
static ReplacedElement rep_img(JSContext *ctx, lxb_dom_element_t *el)
{
    bool complete = false;
    HtmlImageState state = html_image_current_request_state(ctx, el, &complete);
    ReplacedElement icon;

    /* Rule 1: "If the element represents an image — the user agent is expected to treat the element as a
       replaced element and render the image according to the rules for doing so defined in CSS."
       The natural dimensions are read from the image header, not its pixels: §4.8.4.3.5's supported-format arm
       needs only to "determine image request's image's width and height" (core/image/image_decoder.h). They are
       asked of core/html/html_image.h, which applies §4.8.4.3's pixel-density correction; not re-derived here. */
    if ((state == HTML_IMAGE_PARTIALLY_AVAILABLE || state == HTML_IMAGE_COMPLETELY_AVAILABLE) && rep_attr_present(el, "src")) {
        ImageNaturalSize natural;
        bool have = html_image_natural_size(ctx, el, &natural);

        /* Rule 1 is reached in an available state, and the dimensions exist when
           html_image.c saw one: two reads of one record, asserted to agree. */
        DCHECK(have,
               "HTML §15.4.2's first rule reached an `img` that REPRESENTS AN IMAGE and whose current request "
               "reports NO density-corrected natural width and height — §4.8.4.3 defines the two available "
               "states as having obtained \"at least the image dimensions\", so representing an image and "
               "having them are the same fact read through two components, and this is those two disagreeing");
        return rep_natural(&natural, css_effective_zoom(el));
    }

    /* The rules for an image that did not come, as Chrome follows them (core/layout/image_fallback.h). One that may come yet has
       "no natural dimensions" by rule 2 and is 0 by 0 in Chrome 159.0.8154.112. */
    switch (image_fallback_of(el)) {
    case IMAGE_FALLBACK_NONE:
    case IMAGE_FALLBACK_EMPTY: return rep_sized(0.0, 0.0);
    case IMAGE_FALLBACK_SIZED:
    case IMAGE_FALLBACK_ICON:
        icon = rep_sized(IMAGE_FALLBACK_ICON_PX, IMAGE_FALLBACK_ICON_PX);
        icon.has_ratio = false;
        icon.ratio = 0.0;
        return icon;
    case IMAGE_FALLBACK_TEXT:  return rep_not();
    }
    DFAIL("an `img` without its image is shown in none of the ways image_fallback.h lists");
    return rep_not();
}

/* ---- HTML §15.4.2 "Images", the Image Button half ---------------------------------------------------------
   HTML §4.10.5.1.19 "Image Button state (type=image)" says what the element represents: "If the src attribute
   is set, and the image is available and the user agent is configured to display that image, then the element
   represents a control for selecting a coordinate from the image"; "Otherwise, the element represents a submit
   button whose label is given by the value of the alt attribute." Rules 3 and 4 open "If the element is an img
   element", so rules 1, 2 and 5 are the list for an `input`. */
typedef enum { REP_BUTTON_IMAGE, REP_BUTTON_BARE, REP_BUTTON_LABEL } RepButtonRule;

static JSContext *rep_scripting_realm(lxb_dom_node_t *n);

static RepButtonRule rep_image_button_rule(JSContext *ctx, lxb_dom_element_t *el, ImageNaturalSize *natural)
{
    ImageInputImage image = image_input_image(ctx, el, natural);

    /* Rule 1: the element represents an image; its natural dimensions are the image header's. */
    if (image == IMAGE_INPUT_AVAILABLE && rep_attr_present(el, "src")) return REP_BUTTON_IMAGE;
    /* Rule 2: "the user agent has reason to believe that the image will become available and be rendered in
       due course" (a fetch outstanding), or "the element has no alt attribute". A replaced element with no
       natural dimensions, which CSS 2.1 §10.3.2's last arm sizes 300 by 150. */
    if (image == IMAGE_INPUT_FETCHING || !rep_attr_present(el, "alt")) return REP_BUTTON_BARE;
    DCHECK(lxb_dom_interface_node(el)->owner_document->compat_mode != LXB_DOM_DOCUMENT_CMODE_QUIRKS,
           "HTML §15.4.2's second rule reached a quirks-mode Image Button and its third disjunct (\"the Document "
           "is in quirks mode, and the element already has natural dimensions\") is not asked; an Image Button "
           "supports dimension attributes. Build it with the `img` arm's");
    return REP_BUTTON_LABEL;
}

/* Rule 5's button content, "the element's alternative text": the `alt` value, whose bytes the current job
   borrows (no attribute is written while one holds the thread). */
static const lxb_char_t *rep_alt(lxb_dom_element_t *el, size_t *len)
{
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"alt", 3, len);

    DCHECK(v != NULL || *len == 0, "an `alt` attribute answered a length with no bytes");
    return v;
}

static ReplacedElement rep_image_button(JSContext *ctx, lxb_dom_element_t *el)
{
    ImageNaturalSize natural;
    const lxb_char_t *alt;
    size_t len = 0;

    switch (rep_image_button_rule(ctx, el, &natural)) {
    case REP_BUTTON_IMAGE: return rep_natural(&natural, css_effective_zoom(el));
    case REP_BUTTON_BARE:  return rep_bare();
    case REP_BUTTON_LABEL: break;
    }
    /* Rule 5: "If the element is an input element that does not represent an image and the user agent does
       not expect this to change: … a replaced element consisting of a button whose content is the element's
       alternative text. The natural dimensions of the button are expected to be about one line in height and
       whatever width is necessary to render the text on one line." The width is the text's max-content inline
       size in the element's own font, the height its used `line-height`, CSS 2.2 §10.8's one line box. */
    alt = rep_alt(el, &len);
    return rep_sized(intrinsic_label_width(el, alt, len).px, css_used_line_height_px(el).px);
}

bool replaced_element_label_ask(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n;
    JSContext *dctx;
    ImageNaturalSize natural;
    const lxb_char_t *alt;
    size_t len = 0;
    CssPx px;

    DCHECK(el != NULL, "HTML §15.4.2's button label was asked about no element");
    n = lxb_dom_interface_node(el);
    if (n->ns != LXB_NS_HTML || !lxb_html_tree_node_is(n, LXB_TAG_INPUT) ||
        html_form_input_state(n) != INPUT_STATE_IMAGE)
        return true;
    dctx = rep_scripting_realm(n);
    if (dctx == NULL || rep_image_button_rule(dctx, el, &natural) != REP_BUTTON_LABEL) return true;
    alt = rep_alt(el, &len);
    return intrinsic_label_width_ask(el, alt, len, &px);
}

/* ---- HTML §4.12.5 "The canvas element": one dimension of the element's bitmap ------------------------------
   A canvas whose context mode is none has a bitmap "with a natural width equal to the numeric value of the
   element's width attribute and a natural height equal to the numeric value of the element's height
   attribute", parsed by the rules for non-negative integers, "If an attribute is missing, or if parsing its
   value returns an error, then the default value must be used instead. The width attribute defaults to 300,
   and the height attribute defaults to 150."
   The range is the IDL's (`[CEReactions] attribute unsigned long width`), so the value is asked of
   core/dom/element.h's HTML §2.6.1 "Reflecting content attributes in IDL attributes" implementation; that keeps
   `canvas.width` and the box's natural width one number. Lexbor answering NULL for absent and empty is fine
   here: §4.12.5 sends both to the default. */
static double rep_canvas_dimension(lxb_dom_element_t *el, const char *name, long long dflt)
{
    size_t n = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &n);

    return (double)element_reflect_ulong_value((const char *)v, n, dflt, true, 0, 0, false);
}

/* HTML §8.1.3.4 "Enabling and disabling scripting"'s question asked of a node: "The object implements Node,
   and object's node document's browsing context is null." `document_active_realm_of` answers NULL for exactly
   those documents (a `DOMParser` parse, `createHTMLDocument`, an XHR `responseXML`, a `<template>`'s contents
   owner, a destroyed navigable's document). The canvas and img arms both need it. It is the element's own
   document's realm, never the running one: a classification is a fact about the element's document. */
static JSContext *rep_scripting_realm(lxb_dom_node_t *n)
{
    DCHECK(n != NULL && n->owner_document != NULL,
           "HTML §8.1.3.4's scripting question was asked about a node with no owner document — every node this "
           "engine mints belongs to the document that created it");
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document));
}

/* HTML §15.4's classification and css-images-3 §4.1's natural dimensions, before css-contain-2 §3.1. */
/* SVG 2 §8.6 "The ‘viewBox’ attribute"'s value, `[<min-x>,? <min-y>,? <width>,? <height>]` over `<number>`, as
   §4.2 "Attribute syntax" parses it; false for an absent or unparsable one, and for "a negative value for
   <width> or <height>", which "invalidates the ‘viewBox’ attribute". */
static bool rep_svg_viewbox(lxb_dom_element_t *el, double *w, double *h)
{
    const lxb_char_t *v;
    size_t vlen = 0;
    lxb_css_syntax_tokenizer_t *tkz;
    lxb_css_syntax_token_t *t;
    double num[4];
    unsigned n = 0;
    bool ok = true, comma = false;

    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"viewBox", 7, &vlen);
    if (v == NULL) return false;
    tkz = lxb_css_syntax_tokenizer_create();
    CHECK(tkz != NULL, "layout: OOM tokenizing an svg's viewBox");
    if (lxb_css_syntax_tokenizer_init(tkz) != LXB_STATUS_OK) {
        lxb_css_syntax_tokenizer_destroy(tkz);
        return false;
    }
    lxb_css_syntax_tokenizer_buffer_set(tkz, v, vlen);
    for (;;) {
        t = lxb_css_syntax_token(tkz);
        if (t == NULL) { ok = false; break; }
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER && n < 4) {
            num[n++] = lxb_css_syntax_token_number(t)->num;
            comma = false;
        } else if (t->type == LXB_CSS_SYNTAX_TOKEN_COMMA && n > 0 && n < 4 && !comma) {
            comma = true;
        } else if (t->type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            ok = false;
        }
        lxb_css_syntax_token_consume(tkz);
        if (!ok) break;
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    if (!ok || n != 4 || comma || !(num[2] >= 0.0) || !(num[3] >= 0.0)) return false;
    *w = num[2];
    *h = num[3];
    return true;
}

/* SVG 2 §8.12 "Intrinsic sizing properties of SVG content": an outermost `svg` laid out by CSS is sized by
   css-images-3's Default Sizing Algorithm, so it is a replaced element. "The intrinsic dimensions must also be
   determined from the width and height sizing properties ... 'auto' and percentage lengths must not be used",
   so a natural dimension is a computed `width` or `height` that is a length alone. Its intrinsic aspect ratio
   is "width / height" when both "are absolute values", otherwise the viewBox's; an SVG View is active only in
   an SVG document reached through a fragment, which an inline `svg` is not. */
static ReplacedElement rep_svg(lxb_dom_element_t *el)
{
    CssLength w = css_computed_length(el, "width"), h = css_computed_length(el, "height");
    ReplacedElement r = rep_bare();
    double vw = 0.0, vh = 0.0;

    if (w.kind == CSS_LENGTH_ABSOLUTE) { r.has_width = true; r.width = w.px; }
    if (h.kind == CSS_LENGTH_ABSOLUTE) { r.has_height = true; r.height = h.px; }
    if (r.has_width && r.has_height) {
        r.has_ratio = r.width.px > 0.0 && r.height.px > 0.0;
        r.ratio = r.has_ratio ? r.width.px / r.height.px : 0.0;
    } else if (rep_svg_viewbox(el, &vw, &vh)) {
        /* css-images-3 §4.1: a degenerate ratio, "at least one part being zero or infinity", is no ratio. */
        r.has_ratio = vw > 0.0 && vh > 0.0 && isfinite(vw) && isfinite(vh);
        r.ratio = r.has_ratio ? vw / vh : 0.0;
    }
    DCHECK(!r.has_width || r.width.px >= 0.0, "an svg's natural width is negative; css-sizing-3 §3.2's `width` "
                                              "grammar is non-negative");
    DCHECK(!r.has_height || r.height.px >= 0.0, "an svg's natural height is negative; css-sizing-3 §3.2's "
                                                "`height` grammar is non-negative");
    return r;
}

static ReplacedElement rep_classify(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n;
    JSContext *dctx;

    DCHECK(el != NULL, "HTML §15.4's replaced-element question was asked about no element");
    n = lxb_dom_interface_node(el);
    /* An inside marker drawn as an image or a symbol is a box on the baseline, its margins in its width
       (core/layout/list_marker.h). */
    if (n->local_name == LXB_TAG__UNDEF) {
        ListMarkerImage image;

        if (pseudo_element_from(el)->id != LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER) return rep_not();
        if (list_marker_image(el, &image)) {
            free(image.url);
            return rep_sized(image.width.px + LIST_MARKER_IMAGE_PADDING, image.height.px);
        }
        if (list_marker_symbol(el) != LIST_MARKER_SYMBOL_NONE) {
            CssPx width = list_marker_symbol_inside_width(el);
            ReplacedElement r = rep_sized(width.px, 0.0);

            r.width = width;
            return r;
        }
        return rep_not();
    }
    /* The outermost `svg` — one whose parent is not itself an SVG element — has CSS box layout (css-display-3
       Appendix B's "svg whose parent is an HTML element, as well as document root elements"); every other SVG
       element is laid out by SVG, not by CSS. */
    if (n->ns == LXB_NS_SVG) {
        size_t len = 0;
        const lxb_char_t *name = lxb_dom_element_local_name(el, &len);
        const lxb_dom_node_t *p = flat_tree_parent(n);

        if (len == 3 && memcmp(name, "svg", 3) == 0 &&
            !(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT && p->ns == LXB_NS_SVG))
            return rep_svg(el);
        return rep_not();
    }
    /* HTML §15.4 "Replaced elements", first sentence: "The following elements can be replaced elements: audio,
       canvas, embed, iframe, img, input, object, and video." Every other element is not one; a `<select>` is a
       §15.5 "Widgets" box with its own sizing rule. */
    if (!lxb_html_tree_node_is(n, LXB_TAG_IMG) && !lxb_html_tree_node_is(n, LXB_TAG_IFRAME) &&
        !lxb_html_tree_node_is(n, LXB_TAG_EMBED) && !lxb_html_tree_node_is(n, LXB_TAG_VIDEO) &&
        !lxb_html_tree_node_is(n, LXB_TAG_AUDIO) && !lxb_html_tree_node_is(n, LXB_TAG_CANVAS) &&
        !lxb_html_tree_node_is(n, LXB_TAG_OBJECT) && !lxb_html_tree_node_is(n, LXB_TAG_INPUT))
        return rep_not();

    /* §15.4.1 "Embedded content", first sentence: "The embed, iframe, and video elements are expected to be
       treated as replaced elements." An embedded document, "such as the iframe element in HTML", is "an example
       of an object with no natural dimensions at all" (css-images-3 §4.1), so its box is CSS 2.1 §10.3.2's 300 x
       150, the number core/frame/viewport.c derives a child navigable's viewport from. */
    if (lxb_html_tree_node_is(n, LXB_TAG_IFRAME)) return rep_bare();
    /* An `embed` is a replaced element with no natural dimensions, on every route through HTML §4.8.6 "The
       embed element" in an agent without plugins. Not potentially active: "the embed element represents
       nothing" (its third condition, an ancestor `object` "not showing its fallback content", is always false
       because the `object` arm below always shows fallback). Potentially active: every non-null arm of
       "determining the type of the content" needs a plugin, HTML §2.1.6 "Plugins" lets an agent have none, and
       "Display no plugin for element" ends "element now represents nothing".
       Representing nothing, it has no object to have natural dimensions, and §15.4.2's zero-size rule governs
       only `img` and Image Button `input`; so CSS 2.1 §10.3.2's last arm gives 300px and §10.6.2's 150. The box
       holds "an indication that no plugin could be found", so 0 by 0 would also be wrong.
       Named residual: §4.8.6's embed element setup steps are not built. Their outcome here is the answer above
       either way, but their request (destination "embed", mode "navigate") is an endpoint. Next: build them on
       the embed task source with their `load` event and load-event delay. Absence shows as an `<embed src=…>`'s
       address never reaching the @H endpoint surface. */
    if (lxb_html_tree_node_is(n, LXB_TAG_EMBED)) return rep_bare();

    /* A `video` is a replaced element with no natural dimensions. HTML §4.8.8 "The video element": the natural
       width is the poster frame's, "otherwise, it is the natural width of the video resource, if that is
       available; otherwise the natural width is missing", and likewise the height. No poster frame exists
       (`poster` is a reflection and nothing fetches it), and `videoWidth`/`videoHeight` ("0 if the dimensions
       are not known") are unknown at every ready state: the mock device in core/html/media_element.h states a
       duration and ranges but no frame size. §4.8.8's own default object size is 300 by 150.
       Named residual: a video whose natural dimensions are known is not covered. Next: `videoWidth` and
       `videoHeight` over a frame size the mock device states, making this arm a `rep_sized`. Absence shows as
       a `<video>` with a set width laying out 150 CSS pixels tall with no ratio. */
    if (lxb_html_tree_node_is(n, LXB_TAG_VIDEO)) return rep_bare();

    /* A `canvas`. §15.4.1: "A canvas element that represents embedded content is expected to be treated as a
       replaced element … Other canvas elements are expected to be treated as ordinary elements in the
       rendering model." Per §4.12.5 "The canvas element", it represents embedded content "if scripting is
       enabled for the canvas element, and if support for canvas elements has been enabled"; support is enabled
       in this agent, so scripting (§8.1.3.4, per node) is the conjunct that varies.
       "The natural dimensions of the canvas element when it represents embedded content are equal to the
       dimensions of the element's bitmap". In context mode none that bitmap's size is the two attributes; in
       context mode 2d (core/html/html_canvas_element.c's `getContext`), §4.12.5's set bitmap dimensions writes
       the attributes back to match, so the attributes remain the natural dimensions. A zero is a real natural
       dimension, and `rep_sized` drops the degenerate ratio.
       Named residual: context mode placeholder is not covered; only `transferControlToOffscreen`, which this
       agent lacks with `OffscreenCanvas`, enters it. Next: build those, and read the OffscreenCanvas's bitmap
       here. Absence would show as such a canvas reporting its content attributes as natural dimensions. */
    if (lxb_html_tree_node_is(n, LXB_TAG_CANVAS)) {
        if (rep_scripting_realm(n) == NULL) return rep_not();
        return rep_sized(rep_canvas_dimension(el, "width", 300) * css_effective_zoom(el),
                         rep_canvas_dimension(el, "height", 150) * css_effective_zoom(el));
    }

    /* An `object` represents its fallback content here, one of HTML §4.8.7 "The object element"'s own
       outcomes. §15.4.1: "An object element that represents an image, plugin, or its content navigable is
       expected to be treated as a replaced element. Other object elements are expected to be treated as
       ordinary elements in the rendering model." §4.8.7 jumps to fallback when the element is not rendered or
       its document has no browsing context, and when "the resource is not yet available"; nothing here queues
       that fetch, so it never restarts. An `object` without `data` reaches the same label: "Fallback: The
       object element represents the element's children."
       Named residual: §4.8.7's fetch is not built; an agent that has not fetched takes this jump, so the arm
       is right. Its request (destination "object", mode "navigate") is an endpoint. Next: build §4.8.7's steps
       on the DOM manipulation task source with `error`/`load` tasks and the load-event delay. Absence shows as
       an `<object data=…>`'s address never reaching the @H endpoint surface. */
    if (lxb_html_tree_node_is(n, LXB_TAG_OBJECT)) return rep_not();

    /* No `audio` is a replaced element here. HTML §15.4.1 "Embedded content": "The audio element, when it is
       exposing a user interface, is expected to be treated as a replaced element about one line high … When an
       audio element is not exposing a user interface, the user agent is expected to force its display property
       to compute to none, irrespective of CSS rules." This agent exposes no media user interface (HTML
       §4.8.11.13 "User interface" leaves that to the agent), with or without `controls`, so `controls` is not
       read.
       Named residual: §15.4.1's forced `display: none` is not covered; a classification is not a computed
       value. Next: core/css/css_computed_value.c forces it, overriding the cascade. Absence shows as
       `getComputedStyle(audio).display` answering `inline` and the `<audio>` taking part in a line box. */
    if (lxb_html_tree_node_is(n, LXB_TAG_AUDIO)) return rep_not();
    /* An `input` is governed by one of §15's two rendering mechanisms, chosen by its `type`. §15.4.2's list
       covers only "input elements whose type attributes are in the Image Button state" (`INPUT_STATE_IMAGE`
       from core/html/html_form.h's `html_form_input_state`). Every other state is a §15.5 "Widgets" box (e.g.
       §15.5.10's checkbox "inline-block" box, §15.5.12's buttons via §15.5.3 "Button layout"), not replaced.
       Named residual: §15.5.3's as-if clauses ("If the element is absolutely-positioned, then for the purpose
       of the CSS visual formatting model, act as if the element is a replaced element.", and the same for
       `align-self: normal`) are per purpose, not a classification. Next: a per-purpose replaced question in
       core/layout/used_value.c where CSS 2.1 §10.3.7 versus §10.3.8 is chosen. Absence shows as an absolutely
       positioned `<input type=submit>` with `auto` left, width and right taking §10.3.7's shrink-to-fit width. */
    if (lxb_html_tree_node_is(n, LXB_TAG_INPUT)) {
        HtmlInputState state = html_form_input_state(n);

        /* `INPUT_STATE_NONE` answers "not an `input`", which the tag dispatch already excluded; asserted rather
           than folded into the state test, where it would silently take the widget arm. */
        DCHECK(state != INPUT_STATE_NONE,
               "§4.10.5.1 \"States of the type attribute\"'s state was read as NONE for an element HTML §15.4's "
               "own list matched as an `input` — NONE is not one of that section's states but the answer to "
               "whether the element is an `input`, so this is the tag dispatch here and the tag test in "
               "core/html/html_form.c disagreeing about one element");
        if (state != INPUT_STATE_IMAGE) return rep_not();
        dctx = rep_scripting_realm(n);
        if (dctx == NULL)
            /* Always fatal, as for an `img` below: the image is a record on the element's wrapper, and a
               document no navigable presents has no realm to read it from. */
            CHECK_FAIL("HTML §15.4.2 \"Images\"' rules were asked about an Image Button in a document no "
                       "navigable presents, so no realm holds its image. Build CSSOM §9's missing conjunct over "
                       "core/dom/element_view.h's `element_view_has_box`, as for an `img`");
        return rep_image_button(dctx, el);
    }

    /* Every other tag on §15.4's list has returned or failed fatally by now in both builds, so this is a
       `DCHECK` about the dispatch's own logic. */
    DCHECK(lxb_html_tree_node_is(n, LXB_TAG_IMG),
           "the element dispatch above admitted an element §15.4's list does not name — the guard and this "
           "chain are one list and they have come apart");
    /* §15.4.2's rules read the image request, which lives on the element's wrapper and is per flow; the realm
       is the element's own document's, from the function the canvas arm uses. */
    dctx = rep_scripting_realm(n);
    if (dctx == NULL)
        /* Always fatal: release would otherwise pass a NULL realm to core/html/html_image.c. Unlike the
           canvas arm, §15.4.2 states no outcome for an `img` nothing renders, so no classification is made. */
        CHECK_FAIL("HTML §15.4.2 \"Images\"' rules were asked about an `img` in a document NO NAVIGABLE PRESENTS — "
              "a DOMParser document, an XHR `responseXML`, a `<template>`'s contents owner, or the document of "
              "a destroyed navigable. The rules are stated over the element's IMAGE REQUEST, which §4.8.4.3 "
              "keeps on the element's own wrapper so that it is per flow, and there is no realm to read that "
              "wrapper out of. The answer is NOT a classification: §15.4.2's own opening is \"user agents are "
              "expected to RENDER img elements … according to the first applicable rules\", and this element "
              "is not being rendered by anything. BUILD CSSOM §9's missing conjunct over "
              "core/dom/element_view.h's `element_view_has_box` — the same escape core/layout/used_value.c's "
              "`uv_icb` names in full — so the resolved value takes §9's computed-value arm before any "
              "rendering rule is asked");
    return rep_img(dctx, el);
}

bool replaced_element_is(lxb_dom_element_t *el)
{
    return rep_classify(el).replaced;
}

ReplacedElement replaced_element_content_of(lxb_dom_element_t *el)
{
    return rep_classify(el);
}

/* css-sizing-4 §4.1's preferred aspect ratio over natural dimensions `r`. */
static void rep_apply_aspect_ratio(lxb_dom_element_t *el, ReplacedElement *r)
{
    char *v = css_computed_value(el, "aspect-ratio");
    bool with_auto = false, has;
    double ratio = 0.0;

    has = css_aspect_ratio_preferred(v, &with_auto, &ratio);
    free(v);
    if (!has || (with_auto && r->has_ratio)) return;
    r->has_ratio = true;
    r->ratio = ratio;
    r->ratio_border_box = !with_auto && css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX);
    if (r->has_width) {
        r->has_height = false;
        r->height = css_px(0.0);
    }
}

ReplacedElement replaced_element_of(lxb_dom_element_t *el)
{
    ReplacedElement r = rep_classify(el);
    char nbuf[160];

    if (!r.replaced) return r;
    /* css-contain-2 §3.1 "Size Containment": "Replaced elements must be treated as having a natural width and
       height of 0 and no natural aspect ratio." */
    if (containment_size(el)) {
        r.has_width = true;
        r.has_height = true;
        r.has_ratio = false;
        r.width = css_px(0.0);
        r.height = css_px(0.0);
        r.ratio = 0.0;
    } else if (containment_inline_size(el)) {
        DFAILF("%s is a replaced element under css-contain-2 §3.2 \"Inline-Size Containment\", which applies size "
               "containment \"to the inline-axis sizing\" and states no natural dimensions for a replaced "
               "element. BUILD the inline-axis half of §3.1's replaced-element sentence, decided against Chrome",
               box_subject(el, nbuf, sizeof nbuf));
    }
    rep_apply_aspect_ratio(el, &r);
    return r;
}

CssPx replaced_element_transfer(const ReplacedElement *rep, CssPx from, CssPx from_surround, CssPx to_surround,
                                bool to_block)
{
    CssPx x = from;

    DCHECK(rep != NULL && rep->has_ratio && rep->ratio > 0.0,
           "a size was transferred through the ratio of a replaced element without one");
    if (rep->ratio_border_box) x = css_px_add(x, from_surround);
    x = css_px_scale(x, to_block ? 1.0 / rep->ratio : rep->ratio);
    if (rep->ratio_border_box) x = css_px_max(css_px_sub(x, to_surround), css_px(0.0));
    return x;
}
