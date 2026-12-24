/* CSS Cascade §Computed Value — the C entry — and CSSOM §9's RESOLVED VALUE, which is a different thing.
 *
 * TWO ANSWERS, AND CONFLATING THEM IS A FIDELITY BUG WITH NO SYMPTOM. The cascade in css_style_declaration.c
 * produces the SPECIFIED value: the declaration that won, as text. Two different consumers want two different
 * things from it and neither wants that:
 *
 *   A C COMPONENT asking a spec question wants the COMPUTED VALUE. Every one of CSSOM VIEW §6's algorithms
 *   reads computed values and nothing else — "potentially scrollable" reads the computed `overflow-x`/
 *   `overflow-y` of the body and of its parent, `clientTop` reads the computed `border-top-width`,
 *   `getClientRects`' constraints read the computed `display` and `transform`. `css_computed_value` is that
 *   entry, and it is EXACT: it names the properties whose computed value it derives, it asserts that the
 *   shorthands which can set them are all expanded (css_shorthand.h), and it CRASHES for a property it does
 *   not model rather than handing back a specified value wearing the word "computed".
 *
 *   getComputedStyle() wants the RESOLVED VALUE, which CSSOM §9 defines as the computed value for MOST
 *   properties and the USED value for a named set — the box-model lengths (`width`, `height`, the margins and
 *   paddings), the insets of a positioned box, the colors, `line-height`, and the special cases other specs
 *   declare (`transform` resolves to a matrix). A used value is what a LAYOUT produced, and CSS 2.1 §10 is
 *   that layout: core/layout/used_value.h owns it and computes every arm of §10 that needs no INTRINSIC SIZE —
 *   §10.1's containing block and §10.3.3's constraint equation included — crashing by SECTION for the arms
 *   that need the box's own content measured with a real font. What is NOT a layout question is §9's OTHER conjunct — whether
 *   the property APPLIES to the element at all — and core/css/css_property_applies.h answers it from the
 *   property's own `Applies to:` line, which is why `getComputedStyle(span).width` reports the computed `auto`
 *   that every user agent reports rather than reaching for a box.
 *   §9's escapes are real branches and are taken: a `display: none` element's box-model lengths resolve to
 *   their COMPUTED values, a statically positioned element's insets do too, and so does every property that
 *   does not apply to the element.
 *
 * A COMPUTED VALUE IS NOT TEXT, AND WHICH OF THE TWO ENTRIES ANSWERS IS THE PROPERTY'S OWN `Computed value:`
 * LINE. Half the properties this file models have a line that says "specified keyword" — `display`, `float`,
 * `position`, `box-sizing`, `border-*-style`, and css-overflow's one computed-value rule — and a keyword IS its
 * text, so `css_computed_value` answers a `char *` for those and asserts it was not asked for a length. The
 * other half's line is "the percentage as specified or THE ABSOLUTE LENGTH", and an absolute length is where
 * CSS 2.1 §4.3.2's absolutization happens: `50vw` becomes a number here, out of the INITIAL CONTAINING BLOCK
 * (css-values §6.1.2), and a `border-*-width` becomes a whole number of DEVICE PIXELS here (css-backgrounds-3
 * §3.3's "snapped as a border width"). Both of those rectangles are PICKED environment facts core/frame/
 * viewport.h models, so the answer is a `CssLength` whose absolute arm is a `CssPx` — the example plus the fact
 * it derives from — and `css_computed_length` is that entry. Serializing it to text first is what the `char *`
 * path did, and it dropped the fact on the floor: `getComputedStyle(el).width` compared against 768 is the same
 * responsive gate as `innerWidth < 768`, and `devicePixelRatio > 1` is the same retina gate whether a page
 * asks the member or measures a border.
 *
 * WHAT IS STILL SPECIFIED-VALUE-SHAPED, AND THE MECHANISM THAT ENDS IT. A property this file does not model
 * takes its computed value to BE its specified value, which is what the majority of CSS properties' "Computed
 * value:" line says and what the length-valued ones' does not. The gap is not a judgement call to be made per
 * property by hand — every property definition in every CSS spec carries that line, `@webref/css` publishes it
 * as a `computedValue` field, and engine/idlgen.mjs already reads that package's IDL sibling. Wiring the CSS
 * half in the same way turns this file's default arm from an assumption into an assertion.
 *
 * BOTH ENTRIES RUN CSS Cascade §7's DEFAULTING FIRST, and that step is core/css/css_defaulting.h's. What the
 * cascade answers is the value of the declaration that WON, which for almost every property on almost every
 * element is no declaration at all; §7 is what turns that into the property's initial value or into the value
 * the PARENT computed, and §7.3's CSS-wide keywords are what let a declaration ask for either by name. The
 * fetch is performed HERE rather than there because the inherited value is the parent's COMPUTED value and
 * this file is what computes one — and because it comes in two shapes: `char *` for a keyword-valued property,
 * `CssLength` for a length-valued one, whose absolute arm carries the environment fact it derives from and
 * would lose it if it were handed down the tree as text.
 *
 * A computed value's subject is an element or a pseudo-element, and every entry here takes either as an
 * `lxb_dom_element_t *`: a pseudo-element is core/dom/pseudo_element.h's record, which the layout job's cascade
 * record makes per (originating element, pseudo-element id). css-pseudo-4 §4 "Tree-Abiding Pseudo-elements"
 * ("They inherit any inheritable properties from their originating element; non-inheritable properties take
 * their initial values as usual") is CSS Cascade 5 §7's defaulting with the parent retargeted, so the only
 * arm it needs is `css_parent_element`'s, which answers the originating element; the cascade matches the
 * pseudo-element's rules on its originating element (core/css/css_style_declaration.c).
 */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COMPUTED_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COMPUTED_VALUE_H
#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_align.h"
#include "core/css/css_color.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_display.h"
#include "core/css/css_grid_placement.h"
#include "core/css/css_grid_template_areas.h"
#include "core/css/css_grid_track_list.h"
#include "core/css/css_keyword.h"
#include "core/css/css_gradient.h"
#include "core/css/css_length.h"
#include "core/graphics/filter_effect.h"
#include "core/css/css_property_id.h"
#include "core/css/css_transform_function.h"
#include "core/css/css_transform_origin.h"
#include "core/css/font_metrics.h"
#include "core/fonts/font_matching.h"
#include "quickjs.h"

/* THE COMPUTED VALUE of a KEYWORD-VALUED property on `el`, as text. OWNED: the caller frees. `name` must be one
   of the properties this component models and must NOT be one whose computed value is a length — the two
   entries are split by the property's own `Computed value:` line (see the header above), and each crashes when
   asked the other's question rather than answering it in a shape that cannot carry the answer. */
char *css_computed_value_by(lxb_dom_element_t *el, CssPropertyId id);
#define css_computed_value(el, name) css_computed_value_by((el), CSS_PROPERTY_ID_OF(name))

/* css-contain-2 §2's computed `contain` of `el` as core/css/css_contain.h's set of containment types: `strict`
   and `content` are their expansions and `none` is the empty set. */
unsigned css_computed_contain(lxb_dom_element_t *el);

/* Which element's fonts a font-relative unit means (css-values-4 §6.1.1), a parse's storage for
   css_computed_font_metrics. */
typedef struct {
    lxb_dom_element_t *el;
    bool affecting;      /* the property is font-affecting: `em` and its like are the parent's */
    bool lh_affecting;   /* or `line-height`, whose `lh` is the parent's too */
    double zoom;   /* the effective zoom the lengths are derived at (CssFontMetrics) */
} CssComputedFont;
/* The metrics of `el` for a value of its property `name`; `slot` outlives them. */
CssFontMetrics css_computed_font_metrics(CssComputedFont *slot, lxb_dom_element_t *el, const char *name);

/* The computed value of the `<url>` `item` of `el`'s `property` (css-values-4 §4.5.1). OWNED. */
char *css_computed_image_url(lxb_dom_element_t *el, const char *property, const char *item, size_t len);

/* `n` of `unit` absolutized on `el`'s computed values, as in a property that affects no font: CSS Conditional 5
   §6.1's "relative length units ... in container query conditions are evaluated based on the computed values
   of the query container". False for a unit that is not a `<length>` unit. */
bool css_computed_length_on(lxb_dom_element_t *el, double n, const char *unit, CssPx *out);

/* A computed `<length-percentage>` text (`10px`, `20%`, `calc(20% + 10px)`) read back on `el`, as a painter
   reads a background longhand's computed list. False for text that is not one. */
bool css_computed_length_text_on(lxb_dom_element_t *el, const char *text, CssLength *out);
/* The same of a `<position>` text: its offsets from the top left corner, horizontal then vertical. */
bool css_computed_position_text_on(lxb_dom_element_t *el, const char *text, size_t len, CssLength out[2]);

/* The computed value of the gradient `item` (one `<image>` of `el`'s `property`), its currentcolor resolved
   to `el`'s used `color` and its lengths on `el`'s font. False for an item that is not a gradient or whose
   values do not resolve. `out` owns its stops: css_gradient_free. */
bool css_computed_gradient(lxb_dom_element_t *el, const char *property, const char *item, size_t len,
                           CssGradient *out);

/* CSS Conditional 5 §5.1's computed `container-type` of `el` as core/css/css_container.h's set; `normal` is the
   empty set. */
unsigned css_computed_container_type(lxb_dom_element_t *el);

/* Whether `el`'s computed css-will-change-1 §2 `will-change` names `property` (a lowercase property name), so
   that "the author expects to animate or change the property with the given name on the element". */
bool css_computed_will_change_names(lxb_dom_element_t *el, const char *property);
/* Whether it names none, being the initial `auto`: asked before a loop over names. */
bool css_computed_will_change_is_auto(lxb_dom_element_t *el);

/* Whether the used css-transforms-1 §5 `transform-box` of `el`, an element with a CSS layout box, is its content
   box (`content-box` or `fill-box`) rather than its border box (`border-box`, `stroke-box` or `view-box`). */
bool css_computed_transform_box_is_content(lxb_dom_element_t *el);

/* css-transforms-1 §4 "The transform-origin Property"'s computed value of `el`: two offsets from §5's reference
   box corner, percentages left unresolved, and a Z offset. Borrowed from `el`'s computed style. */
const CssTransformOrigin *css_computed_transform_origin(lxb_dom_element_t *el);

/* css-color-4 §3.3 "Transparency: the opacity property"'s computed value of `el`, a number in [0,1]. */
double css_computed_opacity(lxb_dom_element_t *el);

/* Whether the computed `filter` or `backdrop-filter` (`name`) of `el` is `none` (filter-effects-1 §5). */
bool css_computed_filter_is_none(lxb_dom_element_t *el, const char *name);
/* The effects of `el`'s computed `name`, `filter` or `backdrop-filter`, in CSS pixels: `*n` of them, lexbor_free'd by the caller,
   and NULL for `none`. */
FilterEffect *css_computed_filter_effects(lxb_dom_element_t *el, const char *name, uint32_t *n);

/* Whether css-masking-1 §5.1 "Clipping Shape: the clip-path property"'s computed value of `el` is `none`. */
bool css_computed_clip_path_is_none(lxb_dom_element_t *el);

/* Whether a layer of `el`'s computed `mask-image` (css-masking-1 §7.1) is not `none`. */
bool css_computed_has_mask(lxb_dom_element_t *el);

/* css-masking-1 Appendix A's clipping region of `el` whose border box is `box` (client coordinates): false where
   `clip` does not clip it, which is a computed `auto` and any box that is not absolutely positioned ("The clip
   property applies only to absolutely positioned elements"). */
bool css_computed_clip_region(lxb_dom_element_t *el, const CssPx box[4], CssPx out[4]);

/* Whether css-transforms-2 §7 "The transform-style Property"'s computed value of `el` is `preserve-3d`. */
bool css_computed_transform_style_is_preserve_3d(lxb_dom_element_t *el);

/* css-transforms-2 §8 "The perspective Property"'s computed value: `none`, or an absolute length. */
typedef struct {
    bool  none;
    CssPx depth;   /* zero under `none` */
} CssPerspective;
CssPerspective css_computed_perspective(lxb_dom_element_t *el);

/* css-viewport-1 §4 "The zoom property"'s computed value `own`, and the effective zoom, "the product of its computed value of
   zoom and all flat tree ancestors' computed values of zoom", in two parts: `current` is that product, and `effective` is what
   scales the element's lengths, 1 inside an outermost svg, whose content is scaled as a whole. All above 0. */
typedef struct {
    double own;
    double current;
    double effective;
} CssZoom;
/* The zoom every length core/layout and core/paint read of `el`'s style is scaled by, and §4.1's currentCSSZoom. */
double css_effective_zoom(lxb_dom_element_t *el);
double css_current_zoom(lxb_dom_element_t *el);
/* css-viewport-1 §4's unscaled value of `px`, "the scaled value divided by the element's effective zoom": what a member
   of CSSOM or CSSOM View other than a client rectangle gives a page. */
CssPx css_unscaled_px(lxb_dom_element_t *el, CssPx px);

/* css-transforms-2 §9 "The perspective-origin Property"'s computed value of `el`: two offsets from the reference box
   corner, percentages left unresolved, and a Z of 0. Borrowed from `el`'s computed style. */
const CssTransformOrigin *css_computed_perspective_origin(lxb_dom_element_t *el);

/* css-images-3 §4.6 "Positioning Objects: the object-position property"'s computed value of `el`, the same way: offsets
   whose percentages are of the content box less the object. */
const CssTransformOrigin *css_computed_object_position(lxb_dom_element_t *el);

/* css-transforms-2 §5's computed `translate`, `rotate` or `scale` (`id`) of `el` as the one function §5 makes it
   equivalent to, borrowed from its computed style; NULL for `none`, which a value outside the grammar computes to. */
const CssTransformFunction *css_computed_individual_transform(lxb_dom_element_t *el, CssPropertyId id);

/* css-transforms-1 §3 "The transform Property"'s computed value on `el`, "as specified, but with lengths made absolute",
   borrowed from its computed style; NULL for `none`, which a value outside §7's grammar also computes to. */
const CssTransformList *css_computed_transform_list(lxb_dom_element_t *el);

/* css-grid-1 §7.2's computed track list of `name` — `grid-template-columns` or `grid-template-rows` — on `el`:
   lengths absolutized, percentages kept (§7.2.5 "Computed Value of a Track Listing"). False for `none`, its
   initial value, which an invalid declaration also computes to (core/css/css_grid_track_list.h). The caller
   releases `*out` with `css_grid_track_list_free`. The `grid-template` and `grid` shorthands are not expanded
   here; the caller refuses them. */
bool css_computed_grid_track_list(lxb_dom_element_t *el, const char *name, CssGridTrackList *out);
/* Whether `grid-template-rows`, or with `rows` false `grid-template-columns`, computes to css-grid-2 §7.2's `subgrid`. */
bool css_computed_grid_is_subgrid(lxb_dom_element_t *el, bool rows);

/* css-grid-1 §7.6's computed `<track-size>+` of `name` — `grid-auto-columns` or `grid-auto-rows` — on `el`, with
   lengths absolutized and percentages kept, as §7.2.5 computes a track listing. At least one track: the initial
   value `auto`, which an invalid declaration also computes to, is one `auto` track. The caller releases `*out`
   with `css_grid_track_list_free`. */
void css_computed_grid_auto_tracks(lxb_dom_element_t *el, const char *name, CssGridTrackList *out);

/* css-grid-1 §7.3's computed `grid-template-areas` on `el`, "the keyword none or a list of string values", as
   the named areas those strings define. False for `none`, which an invalid declaration also computes to. The
   caller releases `*out` with `css_grid_template_areas_free`. */
bool css_computed_grid_template_areas(lxb_dom_element_t *el, CssGridTemplateAreas *out);

/* css-grid-1 §7.7 "Automatic Placement: the grid-auto-flow property"' computed value on `el`, its "specified
   keyword(s)": whether items flow by column rather than by row, and whether §8.5 packs them densely. The
   initial `row`, which an invalid declaration also computes to, is neither. */
typedef struct {
    bool column, dense;
} CssGridAutoFlow;
CssGridAutoFlow css_computed_grid_auto_flow(lxb_dom_element_t *el);

/* css-grid-1 §8.3's computed `id` — one of its four line-based placement properties — on `el`: "specified
   keyword, identifier, and/or integer", an `<integer>` math function resolved. The initial `auto`, which an
   invalid declaration also computes to, is CSS_GRID_LINE_AUTO. Its name is borrowed from `el`'s computed style. */
CssGridLine css_computed_grid_line(lxb_dom_element_t *el, CssPropertyId id);

/* The used letter and word spacing of `el`'s text: css-text-4 §8.2 "Tracking: the letter-spacing property" and §8.1
   "Word Spacing: the word-spacing property", zero for `normal`. */
CssPx css_letter_spacing_px(lxb_dom_element_t *el);
CssPx css_word_spacing_px(lxb_dom_element_t *el);

/* CSS Gaps 1 §2.1 "Row and Column Gutters: the row-gap and column-gap properties"' computed `row-gap` (`rows`)
   or `column-gap` on `el`: "specified keyword, else a computed <length-percentage> value". False for `normal`,
   the initial value. The §2.2 `gap` shorthand and §2.4's legacy names reach the cascade as these longhands. */
bool css_computed_gap(lxb_dom_element_t *el, bool rows, CssLength *out);

/* css-backgrounds-3 §4.1 "Curve Radii: the border-radius properties"' computed `border-*-radius` of `el`: a
   "pair of computed <length-percentage> values", the horizontal radius in out[0] and the vertical in out[1].
   `corner` is 0 to 3 in the shorthand's order: top-left, top-right, bottom-right, bottom-left. */
void css_computed_border_radius(lxb_dom_element_t *el, int corner, CssLength out[2]);

/* The computed value of any row's property as the text CSSOM §6.7.2 writes, from the typed value. A length is its
   example, so the facts it derives from are the caller's to carry (CSSOM §9's resolved value does). OWNED. */
char *css_computed_serialize(lxb_dom_element_t *el, CssPropertyId id);
/* The computed value of any longhand or custom property as text: css_computed_serialize's where this engine models it, and
   otherwise its specified value. OWNED; NULL for a custom property with css-variables-1 §2.2's guaranteed-invalid value. */
char *css_computed_text(lxb_dom_element_t *el, const char *name);

/* THE COMPUTED VALUE of a LENGTH-VALUED property on `el` — CSS 2.1 §8.3, §8.4, §10.2 and §10.5's one line,
   "the percentage as specified or the absolute length", plus css-backgrounds-3 §3.3's snapped border widths.
   Every relative unit is ABSOLUTIZED here (that is what makes this the computed value rather than the specified
   one), against the realm the ELEMENT'S OWN DOCUMENT is the active document of — never the running realm, since
   an iframe's initial containing block is 300 CSS pixels wide and its parent's is 1280. The absolute arm is a
   `CssPx` and carries the environment fact it derives from; the percentage and keyword arms carry the number
   and the core/css/css_keyword.h ID, as specified. Nothing is owned. The answer is the element's
   computed style record's (core/css/css_computed_style.h), as `css_computed_line_height`'s and
   `css_computed_border_spacing`'s are. */
CssLength css_computed_length_by(lxb_dom_element_t *el, CssPropertyId id);
/* The same of an `img` whose image did not come, whose `width` and `height` the entry above answers `auto` for where the box they are for
   is the fallback's (core/layout/image_fallback.h, its one caller). */
CssLength css_computed_own_length(lxb_dom_element_t *el, CssPropertyId id);
#define css_computed_length(el, name) css_computed_length_by((el), CSS_PROPERTY_ID_OF(name))

/* IS THAT COMPUTED LENGTH THE KEYWORD `keyword` — the question CSS 2.1 §10 "Visual formatting model details"'s
   rules ask of a length-valued property far oftener than they ask for its number. CSS 2.1 §10.3.3
   "Block-level, non-replaced elements in normal flow" branches on `auto` for `width` and either horizontal
   margin, CSS 2.1 §10.4 "Minimum and maximum widths: 'min-width' and 'max-width'" on `none` for `max-width`,
   and css-flexbox-1 §8.3 "Cross-axis Alignment: the align-items and align-self properties"' stretched test on
   `auto` for a cross size and both cross-axis margins. FALSE FOR EVERY OTHER ARM: an absolute length, a
   percentage and a math function are each not `auto` and not `none`. `keyword` must be in `name`'s keyword
   set, which is asserted: a keyword the grammar does not admit is a question false for every element.
   IT IS EXPORTED SO NO LAYOUT FILE SPELLS ITS OWN: the text entry, `css_computed_value`, aborts for a
   length-valued property rather than drop its environment fact, and a per-file copy of this test is one more
   place the keyword arm can be read as the whole of a computed length. */
bool css_computed_length_is_by(lxb_dom_element_t *el, CssPropertyId id, CssKeyword keyword);
#define css_computed_length_is(el, name, keyword) css_computed_length_is_by((el), CSS_PROPERTY_ID_OF(name), (keyword))

/* THE COMPUTED VALUE of a KEYWORD-shaped property on `el` — a row whose `Computed value:` line is "specified
   keyword" (core/css/css_property_id.h) — as its core/css/css_keyword.h ID, with CSS Cascade §7's defaulting
   applied. A declaration whose keyword is outside the row's set is invalid at computed-value time. */
CssKeyword css_computed_keyword_by(lxb_dom_element_t *el, CssPropertyId id);
#define css_computed_keyword(el, name) css_computed_keyword_by((el), CSS_PROPERTY_ID_OF(name))

/* Is it `keyword`? `keyword` must be in `name`'s set, which is asserted, for `css_computed_length_is`'s reason. */
bool css_computed_keyword_is_by(lxb_dom_element_t *el, CssPropertyId id, CssKeyword keyword);
#define css_computed_keyword_is(el, name, keyword) css_computed_keyword_is_by((el), CSS_PROPERTY_ID_OF(name), (keyword))

/* Does this component DERIVE `name`'s computed value from the cascade's specified value? */
bool css_computed_models(const char *name);

/* Is it KEYWORD-shaped — so `css_computed_keyword` is the entry? */
bool css_computed_models_keyword(const char *name);

/* Is it ALIGN-shaped — so `css_computed_align` is the entry? */
bool css_computed_models_align(const char *name);

/* Is it a LENGTH — so `css_computed_length` is the entry and `css_computed_value` is not? */
bool css_computed_models_length(const char *name);

/* CSS Cascade §7.2 "Inheritance"'s PARENT ELEMENT, "on the flattened element tree": the parent node when
   it is an element, and the HOST when it is a SHADOW ROOT — a shadow tree's children inherit across the
   boundary, which is why §7.2 states the flat tree rather than the node tree. NULL is the case §7.2 answers
   itself ("for the root element, which has no parent element, the inherited value is the initial value"), and
   an element whose parent is a Document or a plain DocumentFragment, or which has no parent at all, has no
   parent element in exactly that sense.
   IT IS EXPORTED BECAUSE INHERITANCE IS NOT THE ONLY THING THAT NESTS. A property whose EFFECT nests asks the
   same chain and must get the same answer — css-transforms-1's "the element and its ancestors" is the flat
   tree for the same reason §7.2 is, since a shadow host's transform moves the boxes its shadow tree generates
   — and a second walk written beside this one is one flat-tree answer with two implementations, free to
   disagree about a shadow boundary that only one of them was written to cross. */
lxb_dom_element_t *css_parent_element(lxb_dom_element_t *el);

/* css-lists-3 §3.5 Positioning Markers: The list-style-position property: whether `list_item`'s marker is `outside`. */
bool css_marker_is_outside(lxb_dom_element_t *list_item);

/* The element's BOX PARENT's `display` — the nearest ancestor element that GENERATES a box, which is not the
   parent element when a `display: contents` ancestor sits between them, read as its computed value. FALSE at the
   root, with `*out` unwritten. Exported
   because it is the question "is this box a flex or grid ITEM", and TWO algorithms ask it: CSS Display §2.7's
   blockification here, and CSS 2.1 §10.3's box-type split in core/layout/used_value.c — a flex item's size is
   its container's algorithm and not §10's, so a used value derived from §10 for one would be an answer from
   the wrong section. `n` must be an element's node. */
bool css_box_parent_display(const lxb_dom_node_t *n, CssDisplay *out);

/* CSS 2.1 §10.3.7 "Absolutely positioned, non-replaced elements"' HYPOTHETICAL BOX's computed `display` — what
   CSS Display §2.7's blockification would have produced "if its specified `position` value had been `static`
   and its specified `float` had been `none`".
   IT IS HERE AND NOT AT THE LAYOUT CALLER BECAUSE §10.3.7's OWN NOTE MAKES IT A CASCADE QUESTION: "note that
   due to the rules in section 9.7, this hypothetical calculation might require also assuming a different
   computed value for `display`". §9.7's rule is §2.7's blockification, which this file implements once; a
   caller re-deriving it from a SPECIFIED value would hold a second copy of the map — the one that says
   `inline-table` blockifies to `table` and not to `block`, and that a layout-internal box additionally
   converts its inner type — and would fall behind it the day a keyword is added.
   THE TWO BLOCKIFIERS THAT SURVIVE THE HYPOTHESIS ARE THE ONES §10.3.7 DOES NOT HYPOTHESISE, and they are the
   whole difference between this entry and `css_computed_display(el)`: §2.8's root rule and §2.7's
   "a parent with a grid or flex display value blockifies the box's display type" are facts about the ROOT and
   about the PARENT, and §10.3.7 changes only this element's own two properties. So an absolutely positioned
   `<span>` in a block container answers `inline` here and `block` there, which is exactly the difference that
   decides whether its hypothetical box is on CSS 2 §9.4.1's stack or on §9.4.2's line.
   IT IS NOT A PREDICATE AND MUST NOT BECOME ONE: the caller that wants "is the hypothetical box block-level"
   asks §9.2.1's own classification of this value, which core/layout/block_flow.h owns for every box on that
   stack — a boolean here would be §9.2.1's list written a second time, keyed on a value only this file can
   produce. */
CssDisplay css_hypothetical_static_display(lxb_dom_element_t *el);

/* css-display-3 §2's COMPUTED `display` on `el`: §7's defaulting, then §2.5's Appendix B rule, §2.8's root rule
   and §2.7's blockification over the pair. A declaration outside §2's grammar is invalid at computed-value
   time. It is the `display` `el`'s box is generated with, so an input that is no checkbox or radio button,
   a select and a textarea never answer `flex` or `grid`: Chrome 159.0.8154.112 lays each out as under `flow-root` or
   `inline-block` whatever getComputedStyle says, where a button element is the container its `display` names. */
CssDisplay css_computed_display(lxb_dom_element_t *el);

/* Is it the value the one keyword `k` spells (core/css/css_display.h's `css_display_spells`)? */
bool css_computed_display_is(lxb_dom_element_t *el, CssKeyword k);

/* One of css-align-3's six alignment properties' COMPUTED value on `el` (core/css/css_align.h): §7's defaulting
   and the property's grammar, with `justify-items`' `legacy` rule. A declaration outside the grammar is invalid
   at computed-value time. `name` must be one of the six rows. */
CssAlign css_computed_align_by(lxb_dom_element_t *el, CssPropertyId id);
#define css_computed_align(el, name) css_computed_align_by((el), CSS_PROPERTY_ID_OF(name))

/* CSSOM §9's own split, per property. */
typedef enum {
    CSS_RESOLVED_COMPUTED = 0,      /* "Any other property": the resolved value is the computed value */
    CSS_RESOLVED_USED,              /* the colors, box-shadow: the resolved value is the used value */
    CSS_RESOLVED_USED_IF_RENDERED,  /* width/height/margin/padding: used, unless display is none or contents */
    CSS_RESOLVED_USED_IF_POSITIONED,/* the insets: used, unless the element is not positioned */
    CSS_RESOLVED_LINE_HEIGHT,       /* `normal` if the computed value is normal, the used value otherwise */
    CSS_RESOLVED_TRANSFORM,         /* css-transforms §3.2: a <transform-list> resolves to one matrix() */
    CSS_RESOLVED_TRACK_LISTING,     /* css-grid-1 §7.2.6: a grid container box's used track sizes; else the computed list */
    CSS_RESOLVED_BORDER_SPACING,    /* CSSOM §9 "Resolved Values"' computed-value arm, over a pair of lengths */
    CSS_RESOLVED_PAINT              /* fill, stroke: the computed <paint> with its <color> at its used value */
} CssResolvedKind;

CssResolvedKind css_resolved_kind(const char *name);

/* CSSOM §9's RESOLVED VALUE of `name` on `el` — what getComputedStyle() answers. Any property name, including
   a custom one; a name no cascade layer answers is the EMPTY STRING, which is §6.6.1's own answer for a
   property that is not set and not a hole where a value would be.
   IT IS A `JSValue` AND NOT A `char *`, AND THAT IS THE POINT OF THE ENTRY RATHER THAN A DETAIL OF IT. §9 makes
   the resolved value of the box-model lengths the USED value, CSS 2.1 §10.1 makes the base case of every used
   width the INITIAL CONTAINING BLOCK, and core/frame/viewport.h makes the ICB's dimensions a PICKED
   environment fact — so the string this returns for `width` may be the example of a CONCOLIC whose domain is
   the viewport's, and `parseInt(getComputedStyle(el).width) < 768` forks the same two worlds `innerWidth < 768`
   does. A `char *` could carry the number and not the domain, and the arm behind that gate would be deleted
   with nothing to say so. `ctx` is the CALLER's realm — the string is created in it — while the realm the ICB
   is answered per is the ELEMENT's document's, which core/layout/used_value.c reads for itself. */
JSValue css_resolved_value(JSContext *ctx, lxb_dom_element_t *el, const char *name);

/* The layout css_resolved_value reads for `name` on `el`, asked under the caller's resting drive on its entered
   layout job: true once the resolved value computes nothing that drive would defer, false ("not yet") with the
   question suspended on the job. The caller holds the job's cascade record. */
bool css_resolved_ask(lxb_dom_element_t *el, const char *name);

/* §9's USED COLOUR of `name` on `el`, as a `CssColor` in sRGB rather than as the string a page reads — the
   second entry over one derivation, for the reason core/dom/element_view.h gives for `element_view_bounding_
   box_px` standing beside `getBoundingClientRect`: a caller inside the engine that must COMPUTE with the value
   has to do it on the components, and a serialized colour has already crossed the boundary a page reads at.
   core/paint/box_paint.h is the first such caller and §16.2's serialization above is the other, so there is
   ONE road from a cascaded declaration to a used colour and the two answers cannot drift.
   This is the PAINTER's entry: `name` must be a property whose whole value is `<color>`
   (css_property_value_is_color), which is a different set from CSSOM §9's used-value list (§9 names no
   `text-decoration-color`); §9's resolved colour is css_resolved_value's, which asserts its own list.
   ANSWERS FALSE where this engine has no used colour for the property at all — the crash at the site says
   which absence it is — and writes `out` only on a true answer. */
bool css_used_color(lxb_dom_element_t *el, const char *name, CssColor *out);

/* CSS Color 4 §15's computed value of a `<color>`-valued property: `currentcolor`, which "computes to itself"
   (§15.5) and is resolved against `color` where it is used, or a colour with every css-color-5 §7 light-dark()
   and §6.2 system colour resolved in the element's used colour scheme, so a descendant inherits the colour and
   not the expression. Blink's StyleColor. `color` is unread when `currentcolor` is set. */
typedef struct {
    bool     currentcolor;
    CssColor color;
} CssStyleColor;

/* The computed colour of the COLOR-shaped (core/css/css_property_id.h) `name` on `el`. */
CssStyleColor css_computed_color_by(lxb_dom_element_t *el, CssPropertyId id);
#define css_computed_color(el, name) css_computed_color_by((el), CSS_PROPERTY_ID_OF(name))

/* css-inline-3 §5.1 "Line Spacing: the line-height property" — THE THIRD SHAPE A COMPUTED VALUE COMES IN, and
 * the reason this property gets an entry of its own rather than a row in either list above. §5.1's
 * `Computed value:` line is "the specified keyword, A NUMBER, or a computed <length> value", which is a UNION:
 * `css_computed_length` answers a `CssLength` and has no number, and `css_computed_value` answers text and
 * would drop the environment fact a length carries. Both refuse this property by name and say so.
 * THE THREE ARMS ARE THREE DIFFERENT ANSWERS AND §5.1 STATES EACH SEPARATELY. `normal` is "determine the
 * preferred line height automatically based on the metrics of the used font" and computes to the keyword. A
 * `<number>` is "the preferred line height … multiplied by the element's font-size" and "the computed value is
 * the same as the specified value" — so it stays a NUMBER, which is what makes it inherit differently: §5.1's
 * own example notes that a number "will lead to different line heights if descendants have different font
 * sizes" while a length or a percentage "inherit as absolute lengths, which will not be influenced by the font
 * size on descendants". A `<percentage>` is "this percentage of the element's computed font-size" and §5.1
 * says outright that the computed value IS that length, which is why there is no percentage arm here.
 * WHICH FONT SIZE THE NUMBER MULTIPLIES IS SETTLED BY ANOTHER MODULE, and the two specs have to be read
 * together. §5.1 says "the element's used font-size"; css-fonts-4 §2.6 "Relative sizing: the font-size-adjust
 * property" says the used and computed font sizes differ only through `font-size-adjust` and then states this
 * case explicitly — "since numeric values of line-height refer to the COMPUTED size of font-size,
 * font-size-adjust does not affect the used value of line-height". So the multiplicand is the computed font
 * size, normatively, and this engine needs no assumption about a property it does not model. */
typedef enum {
    CSS_LINE_HEIGHT_NORMAL = 0,  /* §5.1's `normal`, which computes to the keyword */
    CSS_LINE_HEIGHT_NUMBER,      /* §5.1's `<number [0,∞]>`, whose computed value is the number itself */
    CSS_LINE_HEIGHT_LENGTH       /* §5.1's `<length-percentage [0,∞]>`, which computes to an absolute length */
} CssLineHeightKind;

typedef struct {
    CssLineHeightKind kind;
    double            number;    /* CSS_LINE_HEIGHT_NUMBER only */
    CssPx             px;        /* CSS_LINE_HEIGHT_LENGTH only — a length, so it carries its facts */
} CssLineHeight;

/* §5.1's computed value of `line-height` on `el`, with CSS Cascade §7's defaulting applied. §7.2's inherited
   value is taken WHOLE — the parent's own answer, in this same shape — because serializing it would turn a
   number into text that reads like a length and would drop a length's environment fact, which is the same
   reason `css_computed_length` inherits a `CssLength` rather than a string. */
CssLineHeight css_computed_line_height(lxb_dom_element_t *el);

/* css-text-3 §4.2 "Tab Character Size: the tab-size property"'s computed value: "the specified number or
   absolute length". A `<number>` is "a multiple of the advance width of the space character (U+0020) of the
   nearest block container ancestor", which its consumer forms; a length is absolute and carries its facts. */
typedef struct {
    bool   is_number;
    double number;   /* is_number only */
    CssPx  px;       /* !is_number only */
} CssTabSize;

/* §4.2's computed value on `el`, with CSS Cascade §7's defaulting applied (the property is inherited). */
CssTabSize css_computed_tab_size(lxb_dom_element_t *el);

/* css-text-4 §9.1 "First Line Indentation: the text-indent property"'s `[ <length-percentage> ] && hanging? &&
   each-line?` on `el`, with CSS Cascade §7's defaulting applied (the property is inherited). A percentage "refers
   to block container's own inline-axis inner size", which its consumer knows. */
typedef struct {
    CssLength length;
    bool      hanging, each_line;
} CssTextIndent;
CssTextIndent css_computed_text_indent(lxb_dom_element_t *el);
/* The keywords of a text-indent as they follow its length in a serialization. */
const char *css_text_indent_keywords(CssTextIndent t);

/* THE THREE TERMS CSS 2.2 §10.8 "Line height calculations: the 'line-height' and 'vertical-align' properties"
 * AND §10.8.1 "Leading and half-leading" ARE ARITHMETIC OVER, each for ONE element.
 *
 * §10.8's step 1 takes an inline box's height to be "their 'line-height'", and §10.8.1 splits the leading
 * `L = 'line-height' - AD` in half around `A` and `D` — so a line box needs the USED `line-height` and the two
 * font metrics APART. `css_computed_line_height` above answers the COMPUTED value, which is §5.1's union of a
 * keyword, a number and a length; none of those three is a distance, and turning them into one is what these
 * entries do. The first is also CSSOM §9's `CSS_RESOLVED_LINE_HEIGHT` used value, which is why there is one
 * conversion and not one per reader: a page comparing `getComputedStyle(el).lineHeight` against a measured box
 * must not be able to read two different numbers for one element.
 *
 * THE TWO METRICS ARE ANSWERED PER ELEMENT because §10.8.1 states them that way — "the A and D of the
 * element's first available font", "for a given font AT A GIVEN SIZE" — so each is the ratio of the face
 * `css_first_available_font` names, times THIS element's computed `font-size`, resolved in THIS element's
 * document's realm. Both of those are this file's own derivations, which is why the product is formed here;
 * see the definitions for why font_metrics.c must not form it instead. */
CssPx css_used_line_height_px(lxb_dom_element_t *el);
CssPx css_font_ascent_px(lxb_dom_element_t *el);
CssPx css_font_descent_px(lxb_dom_element_t *el);
/* The A, D and `normal` line height of a face that text of `el` is drawn in at `size`. */
void css_face_line_metrics(lxb_dom_element_t *el, FontId face, CssPx size, CssPx *ascent, CssPx *descent, CssPx *line);

/* css-fonts-4 §5.2 "Matching font styles" over `el`'s computed `font-family` at its computed `font-weight`: the
   installed faces it names, in order (core/fonts/font_matching.h), and its first available font. */
void css_font_fallback_list(lxb_dom_element_t *el, FontFallbackList *out);
/* css-fonts-4 §2.2's computed `font-weight` of `el`: "a number". */
double css_computed_font_weight(lxb_dom_element_t *el);
FontId css_first_available_font(lxb_dom_element_t *el);

/* The same walk over the initial `font-family`, which css-values-4 §6.1.1 sends a font-relative unit to
   "outside the context of an element (such as in media queries)" and on an element with no parent. */
void css_initial_font_fallback_list(FontFallbackList *out);

/* `el`'s OWN COMPUTED `font-size`, in CSS pixels — css-fonts-4 §2.5 "Font size: the font-size property"'s
   `Computed value:` line, which is "an absolute length" and nothing else, so this is a read and an assert
   rather than a resolution.
   IT IS THE OPERAND THE THREE ENTRIES ABOVE AND `css_font_advance_measure_px` BELOW ARE ALL PRODUCTS OF, and
   it is exported because css-values-4 §6.1.1 "Font-relative Lengths…" defines the `em` AS this number — "equal
   to the computed value of the font-size property of the element on which it is used" — and a consumer that
   needs the em rather than a product of it has no other way to ask. core/paint/display_list.h's glyph mark is
   that consumer: core/css/font_metrics.h's outline entry takes "how many of the destination's own pixels one
   em is", so the em rides the mark and the rasterizer multiplies the device pixel ratio into it.
   IT IS NOT A USED VALUE AND THERE IS NO SECOND ONE. css-fonts-4 gives the property no `Used value:` line, so
   the computed value IS what every consumer reads, and core/layout/used_value.h correctly has no row for it. */
CssPx css_font_size_px(lxb_dom_element_t *el);

/* css-values-4 §6.1.1 "Font-relative Lengths…"'s ADVANCE MEASURE of one Unicode scalar value in `face` on
   `el` — "its advance width or height, whichever is in the inline axis of the element" — at that element's
   own computed `font-size`, in CSS pixels. `face` is the one css-fonts-4 §5.2 renders the character with
   (font_matching_font_for_character over `css_font_fallback_list`), chosen by the caller once per character
   so the glyph drawn is the glyph measured. It is the third product formed out of the same two operands as the two entries
   above, and it exists here for the same reason: the FACE's ratio is core/css/font_metrics.h's and the ELEMENT
   is this file's, so a layout component that took them apart would have to remember to multiply and could take
   the size from one element and the orientation from another.
   IT MEASURES THE GLYPH THAT GETS DRAWN, .notdef included — `font_metrics_advance_measure_em`, NOT
   `font_metrics_typical_advance_measure_em`, which is §6.1.1's `ch`/`ic` answer and a different question. See
   the definition, and font_metrics.h, for what answering either with the other reports.
   A `vertical-rl` or `vertical-lr` writing mode crashes in the direction resolution this shares with `ch` and
   `ic`, which names what reading css-writing-modes-4 §5.1's `text-orientation` there needs. */
CssPx css_font_advance_measure_px(lxb_dom_element_t *el, FontId face, uint32_t codepoint);

/* css-values-4 §6.1.1's `ch` on `el`, in CSS pixels: the typical advance measure of "0" in the face that
   renders it, at `el`'s own computed `font-size`. css-text-3 §4.1.2's 0.5ch tab threshold is its reader. */
CssPx css_font_ch_px(lxb_dom_element_t *el);
/* The same of U+0020. */
CssPx css_font_space_px(lxb_dom_element_t *el);

/* CSS 2.1 §17.6.1 "The separated borders model" — THE FOURTH SHAPE A COMPUTED VALUE COMES IN, and the reason
 * this property gets an entry of its own rather than a row in either list above. §17.6.1's `Computed value:`
 * line is "two absolute lengths", and TWO is the whole of the difficulty: `css_computed_value` answers TEXT,
 * which would carry the numbers and drop the environment facts they derive from, and `css_computed_length`
 * answers ONE `CssLength` and has nowhere to put the second. Both refuse this property by name and say so, for
 * the same reason both refuse `line-height` — a shape that cannot carry an answer must not be handed one.
 *
 * WHICH LENGTH IS WHICH IS §17.6.1'S OWN SENTENCE, AND THE ONE-LENGTH CASE IS A DERIVATION RATHER THAN A COPY:
 * "If one length is specified, it gives both the horizontal and vertical spacing. If two are specified, the
 * first gives the horizontal spacing and the second the vertical spacing." So a single specified length is
 * DOUBLED here, which is a rule the spec states — the computed value has two lengths whatever the declaration
 * had, which is exactly why the `Computed value:` line says "two" and the `Value:` line says `<length>?`.
 *
 * EACH IS A `CssPx` AND CARRIES ITS OWN ENVIRONMENT FACT, for the same reason every other absolute length this
 * file answers does: `border-spacing: 1em 2vw` is one reader's default font size and one viewport width, and a
 * page reading the pair back through getComputedStyle is reading both of those facts — a bare pair of doubles
 * would be the numbers with the domains behind them dropped.
 *
 * THERE IS NO PERCENTAGE ARM AND NO KEYWORD ARM, which is what makes this a PAIR rather than a third union:
 * §17.6.1's `Value:` line is `<length> <length>?` and its `Percentages:` line is `N/A`, so every arm of the
 * derivation ends in an absolute length and there is nothing left unresolved for a used value to finish. */
typedef struct {
    CssPx horizontal;   /* §17.6.1's "the first gives the horizontal spacing" */
    CssPx vertical;     /* §17.6.1's "the second the vertical spacing" */
} CssBorderSpacing;

/* §17.6.1's computed value of `border-spacing` on `el`, with CSS Cascade §7's defaulting applied. §7.2's
   inherited value is taken WHOLE — the parent's own answer, in this same shape — for the same reason
   `css_computed_length` and `css_computed_line_height` take theirs whole: serializing it would drop the two
   environment facts and re-parsing it would resolve `1em` against the WRONG element's font size, since the
   inherited value is the parent's computed value and the parent's `em` was its own. */
CssBorderSpacing css_computed_border_spacing(lxb_dom_element_t *el);

#endif
