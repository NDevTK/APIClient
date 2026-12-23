/* The author presentational hint origin — see css_presentational_hints.h for why it is an origin. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_presentational_hints.h"
#include "core/css/css_table_hints.h"
#include "core/css/css_transform_attribute.h"
#include "core/css/css_length.h"     /* CSSOM §6.7.2's number, for an SVG presentation attribute's user units */
#include "core/css/css_embedded_hints.h"
#include "core/css/css_flow_hints.h"
#include "core/css/css_hint_value.h"
#include "core/css/css_style_declaration.h"   /* a property's grammar and initial value */
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/window_proxy.h"
#include "core/html/global_attributes.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/enumerated_attribute.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/syntax/tokenizer.h>

/* HTML §2.3.4.2 "Non-negative integers"' rules, which §15.2's "maps to the pixel length property" is stated over, as the
   digit run: the property is a `<length>`, so the digits are written into it whatever their magnitude. */
static bool hint_integer_digits(const lxb_char_t *s, size_t n, const lxb_char_t **pd, size_t *plen)
{
    HtmlInteger v;

    if (!html_parse_non_negative_integer((const char *)s, n, &v)) return false;
    *pd = (const lxb_char_t *)v.digits;
    *plen = v.digits_len;
    return true;
}

/* §15.3.2's TABLE, entire. Its two rows each name a pair of properties and the attributes that source them, IN
   THE ORDER "the first attribute that exists" reads them. The table's THIRD source is the same ATTRIBUTE NAME
   as the first — `marginheight` for the margins of the block axis, `marginwidth` for the inline one — read off
   a different ELEMENT, the body's container frame element, which is why there is no third column here and why
   the third source is a question about a NAVIGABLE rather than about a name. */
static const struct {
    const char *properties[2];
    const char *own;       /* the body element's own attribute, and the container frame element's */
    const char *legacy;    /* the body element's legacy alias for it */
} PAGE_MARGIN[] = {
    { { "margin-top",  "margin-bottom" }, "marginheight", "topmargin"  },
    { { "margin-left", "margin-right"  }, "marginwidth",  "leftmargin" },
};

/* "If none of the attributes for a property are found, or if the value of the attribute that was found cannot
   be parsed successfully, then a default value of 8px is expected to be used for that property instead." It is
   the DEFAULT OF THE HINT and not a UA rule, and the difference is visible in both directions: an author
   `body { margin: 0 }` overrides it because the author origin outranks this one, and `<body marginheight=20>`
   replaces it because it is the same origin's own first source. A UA-origin row would lose the first and ignore
   the second. IT IS ALSO THE 16px that makes `document.body`'s used width 1264 in a 1280 viewport. */
static const char PAGE_MARGIN_DEFAULT[] = "8px";

/* IS THIS DOCUMENT'S NODE NAVIGABLE A CHILD NAVIGABLE — §15.3.2's own condition for there being a container
   frame element at all ("if the body element's node document's node navigable is a child navigable, and the
   container of that navigable is a frame or iframe element"). It is asked of the realm whose ACTIVE document
   this is, which is NULL for a document that has no navigable (a `createHTMLDocument`, a DOMParser parse, an
   XHR `responseXML`), and those have no container by definition. */
static bool document_is_child_navigable(const lxb_dom_node_t *doc)
{
    JSContext *ctx = document_active_realm_of(doc);
    JSValue parent;
    bool child;

    if (!ctx) return false;
    /* A realm whose navigable has no WindowProxy yet is one nothing has asked a navigable question of, and a
       navigable with no proxy has no parent to be a child of. */
    if (!JS_IsObject(document_window_proxy(ctx))) return false;
    parent = window_proxy_parent_navigable(ctx, document_window_proxy(ctx));
    child = !JS_IsUndefined(parent);
    JS_FreeValue(ctx, parent);
    return child;
}

/* Whether `el` is a `frame` or `iframe` element, the two navigable containers §15.3.2 names. §7.3.1.3's
   containers also include `object`, `embed` and `fencedframe`, and a document inside one of those has no
   container frame element and takes the 8px default. */
static bool hint_is_frame_owner(lxb_dom_element_t *el)
{
    const lxb_char_t *tag;
    size_t taglen = 0;

    tag = lxb_dom_element_local_name(el, &taglen);
    DCHECK(tag != NULL, "a navigable container element has no local name");
    return (taglen == 6 && memcmp(tag, "iframe", 6) == 0) || (taglen == 5 && memcmp(tag, "frame", 5) == 0);
}

/* HTML §15.3.2 "The page"'s CONTAINER FRAME ELEMENT, in the section's own two conjuncts: "if the body
   element's node document's node navigable is a child navigable, and the container of that navigable is a
   frame or iframe element, then the container frame element of the body element is that frame or iframe
   element. Otherwise, there is no container frame element." Asked only for a container in this heap: one in
   another instance is answered by its stated margins (hint_remote_frame_owner). */
static lxb_dom_element_t *hint_container_frame_element(const lxb_dom_node_t *doc)
{
    JSContext *ctx;
    JSValue container;
    lxb_dom_node_t *n;

    if (!document_is_child_navigable(doc)) return NULL;
    ctx = document_active_realm_of(doc);
    DCHECK(ctx != NULL && JS_IsObject(document_window_proxy(ctx)),
           "§15.3.2's container-frame walk found a document that IS a child navigable and has no realm or no "
           "WindowProxy — the predicate above establishes both before answering true, so the two tests have "
           "come apart");
    DCHECK(window_proxy_remote_frame_owner(document_window_proxy(ctx)) == NULL,
           "§15.3.2's container frame element was looked for in this heap for a navigable whose container is in "
           "another instance — its stated margins answer the third source, and the caller asks them first");
    container = window_proxy_container(ctx, document_window_proxy(ctx));
    if (JS_IsNull(container)) {
        /* §7.3.1.3's container is "null if there is no such element", which for a child navigable of this heap
           follows §7.3.1.6's destroy clearing the element's content navigable: there is no container frame
           element. */
        JS_FreeValue(ctx, container);
        return NULL;
    }
    n = node_of(container);
    JS_FreeValue(ctx, container);
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "§7.3.1.3's container of a navigable is a NAVIGABLE CONTAINER ELEMENT, and the wrapper this "
           "navigable holds is not an element — the create that recorded it is handed the element itself, so "
           "anything else is a slot written by something that is not that algorithm");
    /* The node is owned by the parent document's tree, not by the wrapper, so it outlives the reference freed
       above — an element that is a navigable's container is by definition still in that tree. */
    return hint_is_frame_owner(lxb_dom_interface_element(n)) ? lxb_dom_interface_element(n) : NULL;
}

/* The margins a container frame element in another instance stated for this document's navigable
   (css_frame_owner_margins_serialize), or NULL when the container is in this heap or there is none. */
static const char *hint_remote_frame_owner(const lxb_dom_node_t *doc)
{
    if (!document_is_child_navigable(doc)) return NULL;
    return window_proxy_remote_frame_owner(document_window_proxy(document_active_realm_of(doc)));
}

/* Part `i` of stated margins, in PAGE_MARGIN's order: its first byte, with its length in `*len`. */
static const char *frame_owner_margin_part(const char *serialized, unsigned i, size_t *len)
{
    const char *part = serialized;

    for (; i > 0; i--) {
        part = strchr(part, ',');
        DCHECK(part != NULL, "stated container margins have fewer parts than PAGE_MARGIN has rows — "
                             "navigable_root_frame_owner checks the grammar when they are stated");
        part++;
    }
    *len = strcspn(part, ",");
    return part;
}

char *css_frame_owner_margins_serialize(lxb_dom_element_t *container)
{
    const lxb_char_t *digits[2] = { NULL, NULL };
    size_t dlen[2] = { 0, 0 }, total = 0;
    char *out, *w;
    unsigned i;

    _Static_assert(sizeof(PAGE_MARGIN) / sizeof(PAGE_MARGIN[0]) == 2, "the stated margins have one part per row");
    for (i = 0; container != NULL && hint_is_frame_owner(container) && i < 2; i++) {
        size_t vlen = 0;
        const lxb_char_t *v = lxb_dom_element_get_attribute(container, (const lxb_char_t *)PAGE_MARGIN[i].own,
                                                            strlen(PAGE_MARGIN[i].own), &vlen);

        if (v && !hint_integer_digits(v, vlen, &digits[i], &dlen[i])) digits[i] = NULL;
    }
    for (i = 0; i < 2; i++) total += digits[i] ? dlen[i] : 1;
    out = malloc(total + 2);
    CHECK(out != NULL, "cssom: OOM stating a container frame element's margins to another instance");
    w = out;
    for (i = 0; i < 2; i++) {
        if (i) *w++ = ',';
        if (digits[i]) { memcpy(w, digits[i], dlen[i]); w += dlen[i]; }
        else *w++ = '-';
    }
    *w = '\0';
    return out;
}

bool css_frame_owner_margins_valid(const char *serialized)
{
    unsigned i;

    for (i = 0; i < sizeof(PAGE_MARGIN) / sizeof(PAGE_MARGIN[0]); i++) {
        size_t n = strspn(serialized, "0123456789");

        if (n == 0 && *serialized == '-') n = 1;
        else if (n == 0 || (n > 1 && *serialized == '0')) return false;   /* the parse strips leading zeros */
        serialized += n;
        if (i + 1 < sizeof(PAGE_MARGIN) / sizeof(PAGE_MARGIN[0]) && *serialized++ != ',') return false;
    }
    return *serialized == '\0';
}

/* HTML §15.3.2's page margins for `el`, when it is its document's body element: each row's value to both of
   its properties. */
/* §15.2's "maps to the pixel length property" for a parsed digit run: both `properties` take it as a pixel
   length. */
static void hint_pixel_length(const char *const properties[2], const lxb_char_t *digits, size_t dlen,
                              CssHintSink sink, void *ud)
{
    char *out = lexbor_malloc(dlen + 3);

    CHECK(out != NULL, "cssom: OOM building a presentational hint's pixel length");
    memcpy(out, digits, dlen);
    memcpy(out + dlen, "px", 3);
    sink(ud, properties[0], out);
    sink(ud, properties[1], out);
    free(out);
}

static void hint_page_margins(lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(el), *doc;
    const lxb_char_t *tag;
    size_t taglen = 0;
    unsigned i, k;

    /* "given a body element" — §4.3.1's body element OF ITS DOCUMENT, which is what a page means by one: a
       `<body>` left detached, a second one an author wrote, and the `<frameset>` document_body_of also
       answers for are none of them that element. */
    tag = lxb_dom_element_local_name(el, &taglen);
    if (!tag || taglen != 4 || memcmp(tag, "body", 4) != 0) return;
    if (!node->owner_document) return;
    doc = lxb_dom_interface_node(node->owner_document);
    if (document_body_of(doc) != node) return;
    for (i = 0; i < sizeof(PAGE_MARGIN) / sizeof(PAGE_MARGIN[0]); i++) {
        bool found = false;

        /* §15.3.2's THREE SOURCES PER PROPERTY, in the table's own order: the body element's own attribute,
           its legacy spelling, and the body element's CONTAINER FRAME ELEMENT's attribute — which carries the
           first spelling again, on a different element. One loop, because "the FIRST attribute that exists
           maps to the pixel length property" is one rule over all three and a third source tested outside the
           loop would be that rule written twice.
           THE THIRD SOURCE IS RESOLVED ONLY WHEN IT IS REACHED, which is what keeps its cross-origin crash
           where the spec puts the read: a page inside a cross-origin frame that writes `<body marginheight=0>`
           has its answer from the first source and must never pay for a container it does not consult. */
        for (k = 0; k < 3; k++) {
            const char *attr = k == 1 ? PAGE_MARGIN[i].legacy : PAGE_MARGIN[i].own;
            lxb_dom_element_t *src = el;
            const lxb_char_t *v, *digits;
            size_t vlen = 0, dlen = 0;

            if (k == 2) {
                const char *stated = hint_remote_frame_owner(doc);

                if (stated != NULL) {
                    /* The container is in another instance, which parsed its attribute where it is. */
                    digits = (const lxb_char_t *)frame_owner_margin_part(stated, i, &dlen);
                    if (*digits != '-') {
                        hint_pixel_length(PAGE_MARGIN[i].properties, digits, dlen, sink, ud);
                        found = true;
                    }
                    break;
                }
                src = hint_container_frame_element(doc);
                /* "Otherwise, there is no container frame element" — so there is no third attribute to be the
                   first that exists, and §15.3.2's default is the answer. */
                if (src == NULL) break;
            }
            v = lxb_dom_element_get_attribute(src, (const lxb_char_t *)attr, strlen(attr), &vlen);
            if (!v) continue;
            /* "The FIRST attribute that exists maps to the pixel length property", so the search stops at the
               one that is PRESENT whether or not it parses, and an unparseable one falls to the default rather
               than on to the next source. */
            if (hint_integer_digits(v, vlen, &digits, &dlen)) {
                hint_pixel_length(PAGE_MARGIN[i].properties, digits, dlen, sink, ud);
                found = true;
            }
            break;
        }
        /* "If none of the attributes for a property are found, or if the value of the attribute that was
           found cannot be parsed successfully, then a default value of 8px is expected to be used." */
        if (!found) {
            sink(ud, PAGE_MARGIN[i].properties[0], PAGE_MARGIN_DEFAULT);
            sink(ud, PAGE_MARGIN[i].properties[1], PAGE_MARGIN_DEFAULT);
        }
    }
}

/* Whether `value` is one CSS `<number>` token, with whitespace and comments around it, and that number. */
static bool svg_lone_number(const char *value, double *n)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    lxb_css_syntax_token_t *t;
    bool seen = false, ok = true;

    CHECK(tkz != NULL, "css: OOM tokenizing an SVG presentation attribute");
    if (lxb_css_syntax_tokenizer_init(tkz) != LXB_STATUS_OK) {
        lxb_css_syntax_tokenizer_destroy(tkz);
        return false;
    }
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)value, strlen(value));
    for (;;) {
        t = lxb_css_syntax_token(tkz);
        if (t == NULL) { ok = false; break; }
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER && !seen) {
            *n = lxb_css_syntax_token_number(t)->num;
            seen = true;
        } else if (t->type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            ok = false;
        }
        lxb_css_syntax_token_consume(tkz);
        if (!ok) break;
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    return ok && seen;
}

/* SVG 2 §4.2 "Attribute syntax"'s parse of a presentation attribute for property `name`: the property's grammar
   with `[<length-percentage> | <number>]` in place of `<length-percentage>`, a unitless number being that many
   px (§8.3 "The initial viewport": "assumed to be equivalent to the same number of "px" units"). NULL for a value that
   fails to parse. OWNED. */
static char *svg_presentation_parse(const char *name, const char *value)
{
    char *v = cssom_parse_a_css_value(name, value);
    double n;

    if (v == NULL && svg_lone_number(value, &n) && n == n && !isinf(n)) {
        char *px = css_length_serialize_number(n, "px");

        /* The property's own range ("[0,∞]" for a size) applies to the number as to the length it stands for. */
        v = cssom_parse_a_css_value(name, px);
        free(px);
    }
    return v;
}

/* The same for a size, whose value in error is "assumed to have been specified as the given initial value". OWNED. */
static char *svg_presentation_value(const char *name, const char *value)
{
    char *v = svg_presentation_parse(name, value);

    if (v == NULL) v = cssom_initial_value(name);
    DCHECKF(v != NULL, "SVG 2 §4.2 takes an unparsable `%s` presentation attribute as the property's initial "
                       "value, and the registry has none for it", name);
    return v;
}

/* SVG 2 §6.6 "Presentation attributes"' rows for `width` and `height`, which "only have equivalent
   presentation attributes on designated elements": ‘foreignObject’, ‘image’, ‘rect’, ‘svg’, ‘symbol’ and
   ‘use’. A presentation attribute is one that will "contribute to the author level of the cascade ... and have
   specificity 0", which is this origin.
   Named residual: SVG 2 §6.6's other rows (`x`, `y`, `cx`, `cy`, `r`, `rx`, `ry`, `d` and the rest of its
   property table but `transform`, the paint properties and `opacity`, mapped below) are not mapped. The next diff maps
   them through svg_presentation_value once a consumer reads the property. Their absence shows as
   getComputedStyle of an SVG element answering a property's initial value where a browser answers the
   attribute's. */
static void hint_svg_size(lxb_dom_element_t *el, const char *tag, size_t taglen, CssHintSink sink, void *ud)
{
    static const char *const TAGS[] = { "foreignObject", "image", "rect", "svg", "symbol", "use", NULL };
    static const char *const NAMES[] = { "width", "height" };
    const char *const *t;
    unsigned i;

    for (t = TAGS; *t != NULL; t++)
        if (strlen(*t) == taglen && memcmp(*t, tag, taglen) == 0) break;
    if (*t == NULL) return;
    for (i = 0; i < 2; i++) {
        lxb_dom_attr_t *a = lxb_dom_element_attr_by_name(el, (const lxb_char_t *)NAMES[i], strlen(NAMES[i]));
        const lxb_char_t *v;
        size_t vlen = 0;
        char *text, *value;

        if (a == NULL) continue;
        v = lxb_dom_attr_value(a, &vlen);
        text = lexbor_malloc(vlen + 1);
        CHECK(text != NULL, "css: OOM copying an SVG presentation attribute");
        if (vlen != 0) memcpy(text, v, vlen);
        text[vlen] = '\0';
        value = svg_presentation_value(NAMES[i], text);
        sink(ud, NAMES[i], value);
        free(value);
        free(text);
    }
}

/* SVG 2 §6.6 "Presentation attributes"' rows for the properties this engine computes of those on "Any element in the SVG
   namespace"; `fill` excepts the animation elements, "which have a different ‘fill’ attribute". A value in error is no
   declaration, where §4.2 says the initial value: Chrome 159.0.8154.112 leaves `fill=foo` its parent's fill. */
static void hint_svg_any(lxb_dom_element_t *el, const char *tag, size_t taglen, CssHintSink sink, void *ud)
{
    static const char *const NAMES[] = { "fill", "fill-rule", "fill-opacity", "stroke", "stroke-width",
                                         "stroke-linecap", "stroke-linejoin", "stroke-miterlimit",
                                         "stroke-dasharray", "stroke-dashoffset", "stroke-opacity", "opacity",
                                         "stop-color", "stop-opacity", "color", "visibility", "display", "cursor",
                                         "pointer-events", "text-anchor", "dominant-baseline", "alignment-baseline",
                                         "baseline-shift", "font-family", "font-size", "font-stretch", "font-style",
                                         "font-weight", "letter-spacing", "word-spacing", "direction", "unicode-bidi",
                                         "text-rendering", "image-rendering" };
    static const char *const ANIMATION[] = { "animate", "animateMotion", "animateTransform", "set", NULL };
    bool animation = false;

    for (const char *const *t = ANIMATION; *t != NULL; t++)
        if (strlen(*t) == taglen && memcmp(*t, tag, taglen) == 0) animation = true;
    for (unsigned i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++) {
        lxb_dom_attr_t *a;
        const lxb_char_t *v;
        size_t vlen = 0;
        char *text, *value;

        if (animation && i == 0) continue;
        a = lxb_dom_element_attr_by_name(el, (const lxb_char_t *)NAMES[i], strlen(NAMES[i]));
        if (a == NULL) continue;
        v = lxb_dom_attr_value(a, &vlen);
        text = lexbor_malloc(vlen + 1);
        CHECK(text != NULL, "css: OOM copying an SVG presentation attribute");
        if (vlen != 0) memcpy(text, v, vlen);
        text[vlen] = '\0';
        value = svg_presentation_parse(NAMES[i], text);
        if (value != NULL) sink(ud, NAMES[i], value);
        free(value);
        free(text);
    }
}

/* SVG 2 §11.10.3.2 "Legacy white-space handling, the ‘xml:space’ property" as Chrome 159.0.8154.112 computes it: `preserve` is
   `white-space: pre`, and any other value `nowrap`. */
static void hint_svg_space(lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const char NAME[] = "xml:space";
    size_t n = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)NAME, sizeof NAME - 1, &n);

    if (v == NULL) return;
    sink(ud, "white-space-collapse", n == 8 && memcmp(v, "preserve", 8) == 0 ? "preserve" : "collapse");
    sink(ud, "text-wrap-mode", "nowrap");
}

/* SVG 2 §6.6 "Presentation attributes"' `transform` row: "the transform property gets represented by different
   presentation attributes depending on the SVG element it applies to": `transform` on "Any element in the SVG
   namespace with the exception of the ‘pattern’, ‘linearGradient’ and ‘radialGradient’ elements",
   `patternTransform` on `pattern` and `gradientTransform` on the two gradients. css-transforms-1 §6.2 is the
   grammar and §6.3 the mapping; a value outside the grammar is SVG 2 §4.2 "Attribute syntax"'s "assumed to
   have been specified as the given initial value", `none`. */
static void hint_svg_transform(lxb_dom_element_t *el, const char *tag, size_t taglen, CssHintSink sink, void *ud)
{
    const char *attr = "transform";
    lxb_dom_attr_t *a;
    const lxb_char_t *v;
    size_t vlen = 0;
    char *value;

    if (taglen == 7 && memcmp(tag, "pattern", 7) == 0) attr = "patternTransform";
    else if ((taglen == 14 && memcmp(tag, "linearGradient", 14) == 0) ||
             (taglen == 14 && memcmp(tag, "radialGradient", 14) == 0))
        attr = "gradientTransform";
    a = lxb_dom_element_attr_by_name(el, (const lxb_char_t *)attr, strlen(attr));
    if (a == NULL) return;
    v = lxb_dom_attr_value(a, &vlen);
    value = css_transform_attribute_to_css((const char *)v, v != NULL ? vlen : 0);
    sink(ud, "transform", value != NULL ? value : "none");
    free(value);
}

/* HTML §15.3.7 Lists' rules over the `type` attribute of an ol, a ul and an li: a numbering keyword is matched with its case
   (`s`) and names nothing on a ul, a bullet's without it (`i`) and names nothing on an ol. */
static void hint_list_type(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen, CssHintSink sink, void *ud)
{
    static const CssHintKeyword NUMBER[] = {
        { "1", "decimal" }, { "a", "lower-alpha" }, { "A", "upper-alpha" }, { "i", "lower-roman" }, { "I", "upper-roman" },
        { NULL, NULL }
    };
    static const CssHintKeyword BULLET[] = {
        { "none", "none" }, { "disc", "disc" }, { "circle", "circle" }, { "square", "square" }, { NULL, NULL }
    };
    bool ol = taglen == 2 && memcmp(tag, "ol", 2) == 0, ul = taglen == 2 && memcmp(tag, "ul", 2) == 0;
    bool li = taglen == 2 && memcmp(tag, "li", 2) == 0;
    size_t vlen = 0;
    const lxb_char_t *v;

    if (!ol && !ul && !li) return;
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"type", 4, &vlen);
    if (v == NULL) return;
    for (const CssHintKeyword *k = NUMBER; !ul && k->keyword != NULL; k++)
        if (strlen(k->keyword) == vlen && memcmp(k->keyword, v, vlen) == 0) sink(ud, "list-style-type", k->value);
    for (const CssHintKeyword *k = BULLET; !ol && k->keyword != NULL; k++)
        if (enumerated_attribute_keyword_match(k->keyword, (const char *)v, vlen)) sink(ud, "list-style-type", k->value);
}

void css_presentational_hints_collect(lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    const lxb_char_t *tag;
    size_t taglen = 0;

    DCHECK(el != NULL && sink != NULL, "the presentational hint origin was collected for no element or into "
                                       "no sink");
    hint_page_margins(el, sink, ud);
    /* HTML's rules are in its own namespace: a `td` of another one can carry an `align` too. */
    if (node->ns == LXB_NS_SVG) {
        tag = lxb_dom_element_local_name(el, &taglen);
        DCHECK(tag != NULL, "an SVG element has no local name");
        hint_svg_size(el, (const char *)tag, taglen, sink, ud);
        hint_svg_transform(el, (const char *)tag, taglen, sink, ud);
        hint_svg_any(el, (const char *)tag, taglen, sink, ud);
        hint_svg_space(el, sink, ud);
        return;
    }
    if (node->ns != LXB_NS_HTML) return;
    /* What Chrome 159.0.8154.112 gives an editing host, whose typed text has to stay in it and on its lines. */
    if (html_element_is_editing_host(el)) {
        sink(ud, "overflow-wrap", "break-word");
    }
    tag = lxb_dom_element_local_name(el, &taglen);
    if (tag == NULL) return;
    hint_list_type(el, tag, taglen, sink, ud);
    css_flow_hints_collect(el, sink, ud);
    css_table_hints_collect(el, sink, ud);
    css_embedded_hints_collect(el, sink, ud);
}
