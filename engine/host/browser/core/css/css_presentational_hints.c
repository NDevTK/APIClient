/* The author presentational hint origin — see css_presentational_hints.h for why it is an origin. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_presentational_hints.h"
#include "core/css/css_transform_attribute.h"
#include "core/css/css_length.h"     /* CSSOM §6.7.2's number, for an SVG presentation attribute's user units */
#include "core/css/css_shorthand.h"   /* a hint declares the property HTML writes, which may be a shorthand */
#include "core/css/css_style_declaration.h"   /* a property's grammar and initial value */
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/window_proxy.h"
#include "core/html/global_attributes.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/enumerated_attribute.h"   /* the ASCII match HTML §15.3.8's rules are stated over */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/syntax/tokenizer.h>

/* THE DECLARATION `property: value`, handed to `sink` as the longhands it sets. The property is the one
   HTML's rendering section writes, which is routinely a shorthand, and the cascade is over longhands only, so
   the expansion is derived from the component that owns each shorthand's grammar (core/css/css_shorthand.h)
   rather than restated here as longhand names: one fact, one source. Every value reaching here is one this
   file typed out of a standard, so a longhand the grammar answers nothing for is a wrong row, and crashes. */
static void hint_declaration(const char *property, const char *value, CssHintSink sink, void *ud)
{
    const char *const *longhands;
    unsigned n = 0, i;

    longhands = css_shorthand_longhands(property, &n);
    if (longhands == NULL) {
        sink(ud, property, value);
        return;
    }
    for (i = 0; i < n; i++) {
        char *out = css_shorthand_component(property, value, longhands[i], LXB_CSS_NUMBER_FORM_EXACT);

        DCHECKF(out != NULL,
                "a presentational hint row declares `%s: %s`, which is a shorthand of `%s`, and the shorthand's "
                "own grammar rejects that value — so this origin declares NOTHING for a property HTML's "
                "rendering section says it declares. The ROW is what is wrong: fix its value to one the "
                "property's grammar admits",
                property, value, longhands[i]);
        if (out == NULL) continue;
        sink(ud, longhands[i], out);
        free(out);
    }
}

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

/* HTML §2.3.4.4 "Percentages and lengths"' RULES FOR PARSING DIMENSION VALUES, which §15.2's "maps to the
   dimension property" is stated over. It is a DIFFERENT algorithm from the integer rules above and not a
   looser spelling of them: it takes NO SIGN (a `-` is simply not an ASCII digit, so `width="-5"` is failure
   where `marginwidth="-5"` reaches the integer rules' own negative test), it accepts a FRACTIONAL part, and
   it returns one of two CATEGORIES rather than a number — the current dimension value being "If the code
   point at position within input is U+0025 (%), then return value as a percentage. Return value as a length."
   WHAT COMES BACK IS THE CSS TEXT AND NOT A DOUBLE, for the reason the integer rules' digit run gives:
   "interpret the resulting sequence as a base-ten integer" has no upper bound, so accumulating into a C
   number would need a range check and a range check that rejects is a CAP on what a page may write. Writing
   the DIGITS through also keeps the value exactly — CSS's own `<number>` admits the same digit syntax — so
   there is no rounding here and none in the reader either.
   NULL IS FAILURE AND FAILURE IS THE ABSENCE OF THE HINT, never a default. §15.2 conditions the whole mapping
   on the parse: "if element has an attribute attribute set, and parsing that attribute's value using the
   rules for parsing dimension values doesn't generate an error, THEN the user agent is expected to use the
   parsed dimension". §15.3.2's 8px is that section's own sentence and belongs to no other row.
   THE THREE RETURNING ARMS COLLAPSE TO ONE PASS, which is a rewriting rather than a shortcut: step 7.2's
   "return the current dimension value" with no fraction digits consumed, step 7.4.4's "return value as a
   length" at end of input, and step 8's "return the current dimension value" all end at the same two
   questions — how many fraction digits were taken, and whether the code point at the final position is
   U+0025. So `1.` is 1px, `1.%` is 1%, `18px` is 18px (TRAILING CONTENT IS NOT AN ERROR) and `50 %` is 50px
   (the space ends the number and is not U+0025). */
static char *html_parse_dimension_value(const lxb_char_t *s, size_t n)
{
    size_t i = 0, istart, iend, fstart, fend, o = 0, ulen;
    const char *unit;
    char *out;

    while (i < n && (s[i] == ' ' || s[i] == '\t' || s[i] == '\n' || s[i] == '\f' || s[i] == '\r')) i++;
    if (i == n || s[i] < '0' || s[i] > '9') return NULL;   /* step 4: "return failure" */
    istart = i;
    while (i < n && s[i] >= '0' && s[i] <= '9') i++;
    iend = i;
    fstart = fend = i;
    if (i < n && s[i] == '.') {
        i++;
        fstart = i;
        while (i < n && s[i] >= '0' && s[i] <= '9') i++;
        fend = i;
    }
    unit = (i < n && s[i] == '%') ? "%" : "px";
    ulen = strlen(unit);
    /* Leading zeros are dropped so the specified value serializes canonically, keeping at least one digit —
       `0.5` keeps its `0` rather than becoming a `.5px` whose leading dot a reader would have to admit
       separately, and `0` stays `0`. */
    while (istart + 1 < iend && s[istart] == '0') istart++;
    out = lexbor_malloc((iend - istart) + (fend > fstart ? 1 + (fend - fstart) : 0) + ulen + 1);
    CHECK(out != NULL, "cssom: OOM building HTML §15.4.3's dimension hint — a dropped one reads as `width` "
                       "being undeclared by this origin, which is the `auto` that sends a replaced box to "
                       "CSS 2.1 §10.3.2's 300px default instead of to the number the attribute states");
    memcpy(out + o, s + istart, iend - istart);
    o += iend - istart;
    if (fend > fstart) {
        out[o++] = '.';
        memcpy(out + o, s + fstart, fend - fstart);
        o += fend - fstart;
    }
    memcpy(out + o, unit, ulen + 1);
    return out;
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

/* ---- HTML §15.3.8 Tables' `align` ATTRIBUTE ---------------------------------------------------------------
 *
 * HTML §15.3.8 Tables STATES THIS ONE MAPPING TWICE AND DIFFERENTLY, AND NEITHER HALF IS THE WHOLE OF IT.
 * Its hint block — "The following rules are also expected to apply, as presentational hints" — carries
 * `thead[align=absmiddle i], tbody[align=absmiddle i], … { text-align: center; }`, and `absmiddle` is the ONLY
 * value that block spells for a table part. The four prose paragraphs beneath it carry the other five, each in
 * the same shape: the six elements "are expected to center text within themselves, as if they had their
 * 'text-align' property set to 'center' in a presentational hint, and to align descendants to the center",
 * that paragraph being reached by "an align attribute whose value is an ASCII case-insensitive match for
 * either the string "center" or the string "middle"", and likewise "are expected to right-align text within
 * themselves, as if they had their 'text-align' property set to 'right' in a presentational hint" for `right`,
 * and the matching sentences for `left` and `justify`. Transcribing either half alone gives a page an answer
 * for some of the values it writes and the initial value for the rest, which is the same silent wrongness a
 * missing row is: `start`, with a real number to show for it.
 *
 * THE `p` AND `h1`–`h6` RULES ARE IN THIS SECTION AND NOT IN HTML §15.3.3 Flow content. That is surprising
 * and it is where the standard puts them — the same hint block states `p[align=left i], h1[align=left i], …`
 * beside the table ones, one rule per value — so they are transcribed here, from there. THEIR VALUE SET IS NOT THE
 * TABLE PARTS' and that is why there are two keyword tables rather than one list of tags: the block gives the
 * block-level elements `left`, `right`, `center` and `justify` and gives them no `middle` and no `absmiddle`,
 * while the table parts reach `center` by three spellings.
 *
 * THE NAMESPACE IS THE BLOCK'S OWN `@namespace "http://www.w3.org/1999/xhtml";`, so an element named `td` in
 * any other namespace takes no hint from here. It is asked because these rules are ATTRIBUTE-gated and a
 * foreign-namespace element can carry an `align` attribute — unlike the type-name rules of the UA sheet, where
 * a foreign element with a matching local name is the only way in.
 *
 * WHAT THIS DOES NOT COVER — a NAMED RESIDUAL, because the `text-align` half is right rather than unfinished:
 * each of those four paragraphs asks for a SECOND thing beside the hint, the centering one ending
 * "and to align descendants to the center" and the other three ending the same way naming their own side (the
 * `justify` paragraph's side is the left, not the justification). HTML §15.2 The CSS user agent style sheet and
 * presentational hints defines that second thing over USED VALUES, not as a declaration:
 * "When a user agent is to align descendants of a node, the user agent is expected
 * to align only those descendants that have both their 'margin-inline-start' and 'margin-inline-end'
 * properties computing to a value other than 'auto', that are over-constrained and that have one of those two
 * margins with a used value forced to a greater value, and that do not themselves have an applicable align
 * attribute", and "Aligned elements are expected to be aligned by having the used values of their margins on
 * the line-left and line-right sides be set accordingly". No cascade declaration can express that — the
 * condition is on a margin's USED value and the effect is on two other used values — so there is nothing here
 * to be wrong, only a rule that lives one layer down. AFTER THE NEXT DIFF the used-value margin resolution
 * must, for a block-level box whose two inline margins both compute to non-`auto` and whose over-constraint
 * was resolved by forcing one of them larger, take that pair from the nearest ancestor carrying an applicable
 * `align` attribute (the most deeply nested such ancestor winning) instead of from CSS 2.1 §10.3.3's own
 * over-constraint rule. ITS ABSENCE SHOWS as a fixed-width `<div>` with two zero margins inside a
 * `<td align=center>`: this hint centres the TEXT in that div and the div itself stays at the line-left edge,
 * where a browser centres the box too — so the cell renders with centred prose in a left-hung box.
 */
typedef struct { const char *keyword; const char *value; } HintKeyword;

/* HTML §15.3.8 Tables' SIX TABLE-PART ELEMENTS, which are the selector list of its `[align=absmiddle i]`
   rule and the element list its four prose paragraphs repeat verbatim. `table`, `caption`, `col` and
   `colgroup` are NOT among them — `table[align=…]` is a different rule in the same block, mapping to
   `float` and `margin-inline` rather than to `text-align`, and no row here may answer for it. */
static const char *const ALIGN_TABLE_PART_TAGS[] = { "thead", "tbody", "tfoot", "tr", "td", "th", NULL };

/* HTML §15.3.8 Tables' BLOCK-LEVEL `align` ELEMENTS, the selector list its four `p[align=…], h1[align=…], …`
   rules share. */
static const char *const ALIGN_BLOCK_TAGS[] = { "p", "h1", "h2", "h3", "h4", "h5", "h6", NULL };

/* THREE SPELLINGS REACH `center` FOR A TABLE PART and they come from two places, which is the whole reason
   this table exists rather than a transcription of the CSS block: `absmiddle` is the block's, and `center` and
   `middle` are the prose's "either the string "center" or the string "middle"". */
static const HintKeyword ALIGN_TABLE_PART_VALUES[] = {
    { "center", "center" }, { "middle", "center" }, { "absmiddle", "center" },
    { "left", "left" }, { "right", "right" }, { "justify", "justify" },
    { NULL, NULL }
};

static const HintKeyword ALIGN_BLOCK_VALUES[] = {
    { "left", "left" }, { "right", "right" }, { "center", "center" }, { "justify", "justify" },
    { NULL, NULL }
};

/* The two rule sets, each an element list crossed with a keyword table. `property` is the one HTML §15.3.8
   writes, `text-align`. */
static const struct {
    const char *const *tags;
    const HintKeyword *values;
    const char *property;
} ALIGN_HINT[] = {
    { ALIGN_TABLE_PART_TAGS, ALIGN_TABLE_PART_VALUES, "text-align" },
    { ALIGN_BLOCK_TAGS,      ALIGN_BLOCK_VALUES,      "text-align" },
};

/* ---- HTML §15.4.3 "Attributes for embedded content and images" MAPS `width` AND `height` -----------------
 *
 * TWO PARAGRAPHS, differing in WHICH ELEMENT'S ATTRIBUTES ARE READ rather than in what they declare. "The
 * width and height attributes on an img element's dimension attribute source map to the dimension properties
 * 'width' and 'height' on the img element respectively", and "The width and height attributes on embed,
 * iframe, object, and video elements, and input elements with a type attribute in the Image Button state and
 * that either represents an image or that the user expects will eventually represent an image, map to the
 * dimension properties 'width' and 'height' on the element respectively."
 *
 * `canvas` IS IN NEITHER LIST, which is the thing about this section most easily got wrong, because a
 * `<canvas width=300 height=150>` really is 300 by 150 in every browser — from §4.12.5's BITMAP, which is a
 * NATURAL dimension, and not from a hint. §15.4.3 gives `canvas` the aspect-ratio mapping alone. A row that
 * included it would make CSS 2.1 §10.4's "both 'width' and 'height' specified as 'auto'" false for every
 * sized canvas and take that section's constraint-violation table back out of reach; core/layout/used_value.c
 * predicts exactly that of this diff, and the element list above is what refutes it.
 *
 * `input` IS ABSENT — NAMED RESIDUAL. Its clause is conditioned on what the element REPRESENTS, which is
 * §4.10.5.1.19 "Image Button state (type=image)"'s two-case sentence over an IMAGE REQUEST this engine never
 * creates for an `input`. NOT COVERED: an `input` in the Image Button state carrying a `width` or `height`
 * attribute. THE NEXT DIFF builds §4.10.5.1.19's fetch and its request state — core/layout/replaced_element.c
 * already names that same gap at an always-fatal `CHECK_FAIL` — and this list then gains `input` gated on it.
 * ITS ABSENCE SHOWS as such an element laying out at CSS 2.1 §10.3.2's 300px rather than at its attribute's
 * number; it cannot be observed until that `CHECK_FAIL` retires, because that abort is reached first by any
 * read of the element's width.
 *
 * THE ASPECT-RATIO HALF IS A SEPARATE LANDING AND ITS ORDER IS FORCED. §15.4.3's other width/height paragraphs
 * map the pair to `aspect-ratio` (using dimension rules) on `img` and `video`, and to `aspect-ratio` on
 * `canvas`. NOT COVERED: any `aspect-ratio` hint. THE NEXT DIFF IS NOT THAT ROW BUT THE PROPERTY — `grep -ril
 * aspect engine/lexbor/source/lexbor/css/` answers nothing, so a row spelling it would be a declaration no
 * cascade read can reach, which is the write-with-no-reader shape this file's own header warns about. ITS
 * ABSENCE SHOWS as `<img width=800 height=600>` under a stylesheet's `img { height: auto }`: the author
 * declaration outranks this origin on the block axis, and with no ratio to reserve the box the height falls
 * to CSS 2.1 §10.6.2's 150px instead of scaling with the used width.
 */
static const char *const DIM_ATTR_TAGS[] = { "embed", "iframe", "object", "video", NULL };

/* HTML §4.8.3's DIMENSION ATTRIBUTE SOURCE — "An img element has a dimension attribute source, INITIALLY SET
   TO THE ELEMENT ITSELF" — and the one step that moves it, §4.8.4.3.9 "Updating the source set" step 5.9: "If
   child has width or height attributes, set el's dimension attribute source to child. Otherwise, set el's
   dimension attribute source to el."
   IT IS READ AS A PURE FUNCTION OF THE CURRENT TREE, which is what it is in this engine: core/html/
   image_source_set.h records that step 5.9's assignment is not stored anywhere, so there is no slot holding a
   value an earlier walk left behind and no state for this read to disagree with.
   TWO SHAPES ANSWER `el` WITH CERTAINTY AND NEITHER NEEDS THE WALK. §4.8.4.3.9 step 3 replaces the walked list
   only when "el is an img element whose PARENT NODE is a picture element", so an `img` anywhere else is the
   first child considered, step 5.1 returns, and the slot keeps its initial value. And inside a `picture`,
   step 5.9 can only name a `source` the walk REACHED, which the section's own note limits to the img's
   previous siblings — "Each img element independently considers its previous sibling source elements plus the
   img element itself" — so where no preceding `source` sibling carries either attribute, every child that
   could win takes 5.9's "Otherwise" arm and the answer is `el` whichever one wins.
   ANYTHING ELSE IS THE WALK, AND REFUSING IS THE POINT: reading the img's own attributes there would be a REAL
   NUMBER for a page whose selected `<source>` states a different one, with nothing to say the wrong element
   had been read.
   THE RELEASE ARM IS `el` AND IS NAMED RATHER THAN LEFT TO FALL OUT, because a `DFAIL` is `((void)0)` at
   `-DAPICLIENT_DEV=0` and this one returns rather than throwing. It is §4.8.4.3.9 step 5.9's own "Otherwise"
   answer, so it is CORRECT for every walk the sized `source` does not win and wrong only for the ones it
   does; the alternative — declaring nothing — is wrong for all of them, since it sends an `<img>` that
   states its own size to §10.3.2's 300px. A hint is a pure read that leaves no state behind, so no sibling
   component composes with this arm and the choice is local. */
static lxb_dom_element_t *img_dimension_attribute_source(lxb_dom_element_t *el)
{
    /* The DOM parent: HTML states the source over "an img element whose parent node is a picture element", a
       DOM relation and not a CSS tree. */
    lxb_dom_node_t *n = lxb_dom_interface_node(el), *p = n->parent, *c;
    const lxb_char_t *tag;
    size_t taglen = 0;

    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT || p->ns != LXB_NS_HTML) return el;
    tag = lxb_dom_element_local_name(lxb_dom_interface_element(p), &taglen);
    if (tag == NULL || taglen != 7 || memcmp(tag, "picture", 7) != 0) return el;
    for (c = p->first_child; c != NULL && c != n; c = c->next) {
        if (c->type != LXB_DOM_NODE_TYPE_ELEMENT || c->ns != LXB_NS_HTML) continue;
        tag = lxb_dom_element_local_name(lxb_dom_interface_element(c), &taglen);
        if (tag == NULL || taglen != 6 || memcmp(tag, "source", 6) != 0) continue;
        /* "If child has width or height ATTRIBUTES" is presence and not value, so `has_attribute` rather than
           the value read below — a `<source width>` with no value still moves the slot. */
        if (!lxb_dom_element_has_attribute(lxb_dom_interface_element(c), (const lxb_char_t *)"width", 5) &&
            !lxb_dom_element_has_attribute(lxb_dom_interface_element(c), (const lxb_char_t *)"height", 6))
            continue;
        DFAIL("HTML §15.4.3 \"Attributes for embedded content and images\" reads an `img`'s dimension "
              "attributes off its DIMENSION ATTRIBUTE SOURCE, this `img` is a child of a `picture` one of "
              "whose PRECEDING `source` siblings carries `width` or `height`, and §4.8.4.3.9 \"Updating the "
              "source set\" step 5.9 makes that `source` the answer WHEN IT WINS THE WALK — so which element "
              "is read cannot be decided from the tag alone. WHICH CHILD WINS IS DECIDED BY STEPS 5.2-5.6 AND "
              "5.8 ALONE: is it a `source`, does it have a `srcset`, does that `srcset` parse to at least one "
              "image source, does its `media` match the environment, is its `type` supported. Step 5.7 parses "
              "`sizes` and has NO `continue`, so it cannot reject a child — which is why this answer needs no "
              "source-size resolution and therefore none of the computed-style re-entrancy that would make it "
              "unaskable from inside the cascade. BUILD a dimension-attribute-source query over those five "
              "steps in core/html/image_source_set.h, beside `image_source_set_select`, which already "
              "implements every one of them, and call it here");
        return el;
    }
    return el;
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
   px (§8.3 "The initial viewport": "assumed to be equivalent to the same number of "px" units"), and a value
   that fails to parse "assumed to have been specified as the given initial value". OWNED. */
static char *svg_presentation_value(const char *name, const char *value)
{
    char *v = cssom_parse_a_css_value(name, value);
    double n;

    if (v != NULL) return v;
    if (svg_lone_number(value, &n) && n == n && !isinf(n)) {
        char *px = css_length_serialize_number(n, "px");

        /* The property's own range ("[0,∞]" for a size) applies to the number as to the length it stands for. */
        v = cssom_parse_a_css_value(name, px);
        free(px);
        if (v != NULL) return v;
    }
    v = cssom_initial_value(name);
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

/* SVG 2 §6.6 "Presentation attributes"' rows for the paint properties of §13.4 and §13.5 this engine types, for
   §14.2.4.2's stop properties, for `color` and `visibility`, and for `opacity` (css-color-4 §3.3, the group core/paint/svg_paint.c composites),
   on "Any element in the SVG namespace"; `fill` excepts the animation elements, "which have a different ‘fill’
   attribute". */
static void hint_svg_paint(lxb_dom_element_t *el, const char *tag, size_t taglen, CssHintSink sink, void *ud)
{
    static const char *const NAMES[] = { "fill", "fill-rule", "fill-opacity", "stroke", "stroke-width",
                                         "stroke-linecap", "stroke-linejoin", "stroke-miterlimit",
                                         "stroke-dasharray", "stroke-dashoffset", "stroke-opacity", "opacity",
                                         "stop-color", "stop-opacity", "color", "visibility" };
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
        value = svg_presentation_value(NAMES[i], text);
        sink(ud, NAMES[i], value);
        free(value);
        free(text);
    }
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
    static const HintKeyword NUMBER[] = {
        { "1", "decimal" }, { "a", "lower-alpha" }, { "A", "upper-alpha" }, { "i", "lower-roman" }, { "I", "upper-roman" },
        { NULL, NULL }
    };
    static const HintKeyword BULLET[] = {
        { "none", "none" }, { "disc", "disc" }, { "circle", "circle" }, { "square", "square" }, { NULL, NULL }
    };
    bool ol = taglen == 2 && memcmp(tag, "ol", 2) == 0, ul = taglen == 2 && memcmp(tag, "ul", 2) == 0;
    bool li = taglen == 2 && memcmp(tag, "li", 2) == 0;
    size_t vlen = 0;
    const lxb_char_t *v;

    if (!ol && !ul && !li) return;
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"type", 4, &vlen);
    if (v == NULL) return;
    for (const HintKeyword *k = NUMBER; !ul && k->keyword != NULL; k++)
        if (strlen(k->keyword) == vlen && memcmp(k->keyword, v, vlen) == 0) sink(ud, "list-style-type", k->value);
    for (const HintKeyword *k = BULLET; !ol && k->keyword != NULL; k++)
        if (enumerated_attribute_keyword_match(k->keyword, (const char *)v, vlen)) sink(ud, "list-style-type", k->value);
}

void css_presentational_hints_collect(lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    const lxb_char_t *tag;
    size_t taglen = 0;
    unsigned i;

    DCHECK(el != NULL && sink != NULL, "the presentational hint origin was collected for no element or into "
                                       "no sink");
    hint_page_margins(el, sink, ud);
    /* THE `@namespace "http://www.w3.org/1999/xhtml"` LINE THE ROWS BELOW SHARE, asked once because every one
       of them is ATTRIBUTE-GATED: a `td` or an `img` in another namespace can carry an `align` or a `width`
       attribute, where a foreign element only ever meets a type-name UA rule by its own local name. §15.4.3's
       two dimension paragraphs name HTML elements outright ("an img element", "embed, iframe, object, and
       video elements"), so the same line governs them. */
    if (node->ns == LXB_NS_SVG) {
        tag = lxb_dom_element_local_name(el, &taglen);
        DCHECK(tag != NULL, "an SVG element has no local name");
        hint_svg_size(el, (const char *)tag, taglen, sink, ud);
        hint_svg_transform(el, (const char *)tag, taglen, sink, ud);
        hint_svg_paint(el, (const char *)tag, taglen, sink, ud);
        return;
    }
    if (node->ns != LXB_NS_HTML) return;
    /* What Chrome 159.0.8154.112 gives an editing host, whose typed text has to stay in it and on its lines. */
    if (html_element_is_editing_host(el)) {
        sink(ud, "overflow-wrap", "break-word");
        if (html_editing_host_is_plain(el)) hint_declaration("white-space", "pre-wrap", sink, ud);
    }
    tag = lxb_dom_element_local_name(el, &taglen);
    if (tag == NULL) return;
    /* HTML §15.4.3 "Attributes for embedded content and images": an iframe's `frameborder` that is zero or no integer "when
       parsed using the rules for parsing integers" sets its four border widths to zero. */
    if (taglen == 6 && memcmp(tag, "iframe", 6) == 0) {
        static const char *const WIDTHS[] = { "border-top-width", "border-right-width", "border-bottom-width",
                                              "border-left-width" };
        size_t vlen = 0;
        const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"frameborder", 11, &vlen);
        HtmlInteger n = { 0 };

        if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"frameborder", 11) &&
            (!html_parse_integer(v != NULL ? (const char *)v : "", vlen, &n) || (!n.overflow && n.value == 0)))
            for (i = 0; i < 4; i++) sink(ud, WIDTHS[i], "0");
    }
    /* HTML §15.4.3's MAPPING OF THE TWO ATTRIBUTES HTML §4.8.17 "Dimension attributes" DEFINES. The CSS
       property and the content attribute share a spelling, so `name` is read for both — a coincidence of this
       one row rather than a rule, and a row whose two names differed would have to carry them separately. */
    {
        static const char *const DIMENSIONS[] = { "width", "height" };
        lxb_dom_element_t *src = NULL;
        const char *const *t;

        if (taglen == 3 && memcmp(tag, "img", 3) == 0) src = img_dimension_attribute_source(el);
        for (t = DIM_ATTR_TAGS; src == NULL && *t != NULL; t++)
            if (strlen(*t) == taglen && memcmp(*t, tag, taglen) == 0) src = el;
        for (i = 0; src != NULL && i < 2; i++) {
            const char *name = DIMENSIONS[i];
            const lxb_char_t *v;
            size_t vlen = 0;
            char *dim;

            v = lxb_dom_element_get_attribute(src, (const lxb_char_t *)name, strlen(name), &vlen);
            if (v == NULL) continue;   /* §15.2: "if element has an attribute attribute set" */
            /* NULL is §15.2's own answer for a value that does not parse: the hint is simply not declared by
               this origin, and the property keeps what the UA sheet or its initial value gives it. */
            dim = html_parse_dimension_value(v, vlen);
            if (dim != NULL) sink(ud, name, dim);
            free(dim);
        }
    }
    hint_list_type(el, tag, taglen, sink, ud);
    /* HTML §15.3.8 Tables' `align` HINT. */
    {
        const lxb_char_t *v;
        size_t vlen = 0;

        /* No keyword HTML §15.3.8 names is the empty string, so `align=""` takes no hint, as an absent `align`
           does. */
        v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"align", 5, &vlen);
        if (v == NULL) return;
        for (i = 0; i < sizeof(ALIGN_HINT) / sizeof(ALIGN_HINT[0]); i++) {
            const char *const *t;
            const HintKeyword *kw;

            for (t = ALIGN_HINT[i].tags; *t != NULL; t++)
                if (strlen(*t) == taglen && memcmp(*t, tag, taglen) == 0) break;
            if (*t == NULL) continue;
            for (kw = ALIGN_HINT[i].values; kw->keyword != NULL; kw++)
                /* Infra's ASCII CASE-INSENSITIVE MATCH, which is what both halves of HTML §15.3.8 are stated
                   over — the CSS block by Selectors' `i` flag and the prose by naming it outright. It is
                   HTML §2.3.3 Keywords and enumerated attributes' comparison because that is where this engine
                   writes it ONCE; a fold spelled out again here would be the hand-rolled `strcasecmp`-shaped
                   loop that component's own header records itself as having replaced in four places. */
                if (enumerated_attribute_keyword_match(kw->keyword, (const char *)v, vlen)) {
                    hint_declaration(ALIGN_HINT[i].property, kw->value, sink, ud);
                    return;
                }
            /* HTML §15.3.8 states one rule per value and no fallback, so an `align` whose value it does not
               name is an element with no hint rather than one with a defaulted hint. The element cannot be
               in the other rule set — the two tag lists are disjoint — so the search is over. */
            return;
        }
    }
    /* Every other hint HTML defines is a row this file does not have yet, and a property no row names is not
       declared by this origin — which is a different statement from being declared with a default. */
}
