/* THE INK — what a mark IS, and the ordered sequence of them that a painted stacking context comes to.
 * core/paint/paint_order.h states WHICH box's marks go down WHEN; this states WHAT a mark is and holds them
 * in the order that walk offered them.
 *
 * WHY A LIST AND NOT A SORTED SET, WHICH IS THE ONE THING A READER ARRIVING FROM core/paint/stacking_order.h
 * WILL REACH FOR. That component answers a total order over BOXES and is the answer for hit-testing and
 * occlusion; it cannot be the frame of a display list, and paint_order.h proves it out of CSS 2.1 §E.2
 * "Painting order"'s own text — step 4 walks the in-flow non-positioned block-level descendants laying each
 * box's background and border, and step 7 walks THE SAME SET laying each box's content, so for two such boxes
 * A and B with A first in tree order CSS 2.1 §E.2 lays A's border, then B's border, and only then A's text. No
 * comparator over boxes can say that. So the order is not a KEY this component could sort on; it is the
 * SEQUENCE the walk produced, and holding it is this component's whole statement. There is deliberately no
 * entry here that reorders, sorts or compares two marks: a second answer to the order question is a second
 * answer that is free to disagree with CSS 2.1 §E.2's.
 *
 * A rectangle is a `DisplayPx` and not a `double`, and that is the field that makes a list ink for a world rather
 * than ink for a moment. core/frame/viewport.h makes the initial containing block's dimensions a PICKED
 * environment fact, and core/css/css_length.h carries the set of such facts a length is a joint function of on
 * the length itself. Every used value in a layout inherits that set, so a rectangle handed to a painter is very
 * often a function of the viewport — and a display list built out of flattened `double`s would be ink whose
 * provenance had been dropped between the layout that derived it and the surface that composites it.
 * core/paint/paint_order.h already names the consumer of that fact in its own words: a replaced element's
 * content is placed "atomically", which is a SURFACE, and "what such an item must additionally carry is the
 * WORLD it was built under, because a surface belongs to a world and not to a moment — two arms of one fork
 * produce two parent surfaces, and composing one against a child surface from a contradicting world fabricates
 * a timeline neither document was in". `display_list_env` is where that world is read off a finished list.
 * NOTHING HERE FORKS AND NOTHING HERE MINTS A CONCOLIC. What rides a mark is the EXAMPLE — the modelled number
 * the rasterizer draws with — and the SET OF FACTS it is a function of, which is exactly the split
 * css_length.h states: the C side computes on the example, and the domain is minted only at a boundary a PAGE
 * reads. A display list is not such a boundary: no page can read one, so there is nothing here to fork on.
 *
 * A COLOUR IS A `CssColor` AND IS NOT QUANTIZED HERE, for core/css/css_color.h's own reason. That component
 * keeps a colour's components unclamped and says why: a colour "can legitimately lie outside the destination's
 * gamut", and CSS Color 4 §11 "Converting Colors" gamut maps only when the destination "is a physical output
 * color space, such as a display". A display list is not a display. The clip and the 8-bit quantization belong
 * to whichever surface finally rasterizes, and doing either here would decide it once for every destination at
 * once — which is the same defect as answering one fact from one place for many agents. What this component
 * DOES require is that the colour has already been through CSS Color 4 §11's conversion to sRGB, because a
 * mark whose space were free to vary would make every consumer ask the cascade a question the painter already
 * asked. That is asserted on append.
 *
 * THE CANVAS IS A SECOND KIND AND NOT A RECTANGLE WITH A FLAG ON IT, BECAUSE ITS FOUR NUMBERS ARE A FACT ABOUT
 * A DIFFERENT THING. A `DISPLAY_MARK_FILL_RECT`'s rectangle IS the area: it came off a box, so a surface that
 * rasterizes somewhere larger leaves it exactly where it is. A `DISPLAY_MARK_FILL_CANVAS`'s rectangle is not
 * the area at all. CSS 2.1 §2.3.1 "The canvas" says "the canvas is infinite for each dimension of the space,
 * but rendering generally occurs within a finite region of the canvas, established by the user agent according
 * to the target medium", and CSS 2.1 §E.2 "Painting order" asks step 1 for the colour "over the entire canvas"
 * — so the AREA is unbounded and what the mark carries is the finite region THIS user agent established for
 * THIS medium. A rasterizer whose own region is larger must EXTEND a canvas fill and must NOT extend a
 * rectangle fill, and one kind carrying a rectangle could not tell it which of the two it was holding.
 *
 * SO WHY CARRY A RECTANGLE AT ALL, rather than leaving the extent off and letting whoever rasterizes supply
 * its own region — which is the design a reader will reach for, since a region is the SURFACE's and a list is
 * not a surface. The first reason is measurable rather than a preference: `display_list_env` is the union over
 * every coordinate of every mark, and `CSS_ENV_NONE` is a POSITIVE statement that this ink is a function of no
 * picked fact. A canvas mark with no coordinates contributes nothing to that union, so a list whose only ink
 * is a page background would report that its ink is determined outright — while the region is CSS 2.1 §10.1's
 * initial containing block, which core/frame/viewport.h makes a PICKED environment fact. The absence would not
 * read as an absence; it would read as the positive statement, and the arm under which this ink is different
 * ink would be gone with nothing to say so. The second is this header's own second paragraph: a list is ink
 * for a WORLD and not for a MOMENT, and a rasterizer that asked a realm for the viewport at raster time would
 * read whichever world it happened to be standing in, when two arms of one fork have two viewports.
 *
 * THE BORDER IS A THIRD KIND AND IT IS ONE MARK FOR THE BOX, NEVER ONE PER SIDE — WHICH IS THE DESIGN A
 * READER WILL REACH FOR, SINCE THE FOUR SIDES HAVE FOUR WIDTHS, FOUR STYLES AND FOUR COLOURS AND NOTHING
 * OBVIOUSLY TIES THEM TOGETHER. What ties them together is that CSS 2.1 §E.2 "Painting order" lists ONE item.
 * Its step 2 block arm is "background color of element unless it is the root element", "background image of
 * element unless it is the root element", "border of element"; its step 4 block arm is the same three without
 * the root clause; and its step 7.2.1 sub-list reaches "border of element" the same way. Three sub-lists, and
 * in each of them the border is a SINGLE item of the sequence. This header's opening paragraph is why that
 * settles it: the order a list holds is its whole statement and there is deliberately no entry that sorts or
 * compares two marks, so FOUR marks where CSS 2.1 §E.2 has one would not be four ways of saying the same
 * thing — they would BE an order over the four sides, stated by whichever loop appended them, and CSS 2.1
 * states none. CSS 2.1 §8.5 "Border properties" agrees from the other side in its own first sentence: the
 * properties "specify the width, color, and style of the border area of a box", which is ONE area belonging
 * to a box rather than four areas belonging to four sides.
 *
 * AND A PER-SIDE RECTANGLE WOULD NOT BE AN AREA CSS 2.1 DEFINES. Two adjacent sides meet in a region that is
 * not a rectangle and belongs to neither of them, and CSS 2.1 says nothing whatever about it — the string
 * "corner" does not occur anywhere in CSS 2.1 §8 "Box model". So a mark carrying one side's rectangle would
 * have to state an area no sentence of CSS 2.1 states, which is the same refusal core/paint/paint_order.h
 * makes about the collapsing model's painting order: where CSS 2.1 states no answer this engine may not
 * invent one. One mark carrying all four sides hands a rasterizer BOTH sides of every corner, which is what
 * resolving one needs, and leaves the resolution where the destination is — exactly as the quantization of a
 * colour is left there.
 *
 * A ZERO-WIDTH SIDE IS AN ANSWER AND A ZERO-WIDTH BOX IS NO MARK, AND THOSE ARE NOT THE SAME DECISION.
 * CSS 2.1 §8.5.3 "Border style: 'border-top-style', 'border-right-style', 'border-bottom-style',
 * 'border-left-style', and 'border-style'" says of `none` that it is "No border; the computed border width
 * is zero", so a zero width is something the cascade COMPUTED and not something nobody derived. Because the
 * mark is per BOX there is no arm here that omits a side: the zero is stated positively beside its three
 * siblings, and that is one more thing the per-side design could not do — under it a zero side would have to
 * be left out, and a consumer could not tell a side that was omitted from a side nobody asked about. A box
 * whose four widths are ALL zero gets NO MARK AT ALL, by the same rule core/paint/box_paint.c already
 * applies to an alpha of zero: ink that changes no pixel is a mark nothing downstream could distinguish from
 * its absence.
 *
 * `none` AND `hidden` ARE BOTH IN THE VOCABULARY THOUGH NEITHER EVER PAINTS, because CSS 2.1 §8.5.3 keeps
 * them apart and says exactly why: `hidden` is "Same as 'none', except in terms of border conflict resolution
 * for table elements". A mark states the style the cascade computed; collapsing two values CSS 2.1
 * distinguishes would be this component answering CSS 2.1 §17.6.2 "The collapsing border model"'s question in
 * advance and getting it wrong for the one case that separates them.
 *
 * THE FOUR WIDTHS ARE UNION-VISIBLE IN `display_list_env` AND THAT IS NOT A DETAIL — it is the same property
 * the canvas kind's rectangle exists for, one field over. core/layout/used_value.h states that a
 * `border: 1px solid` "arrives carrying the DEVICE PIXEL RATIO's" fact, because css-values §6 snaps a border
 * width to a whole number of device pixels. So a border width is very often a function of a PICKED
 * environment fact, and a union taken over `rect` alone would report `CSS_ENV_NONE` for a list whose only ink
 * is a bordered box at determined coordinates — a POSITIVE statement that this ink is the same ink under
 * every arm, made about ink that moves. The widths are therefore `DisplayPx` and not `double`, exactly as the
 * rectangle is, and the union reads them.
 *
 * WHICH FINITE REGION, AND WHY IT SITS AT THE CLIENT ORIGIN WHATEVER THE SCROLL POSITION. CSS 2.1 §E.2 says of
 * the canvas that "It is infinite in extent and contains the root element. Initially, the viewport is anchored
 * with its top left corner at the canvas origin", and CSS 2.1 §10.1 "Definition of "containing block"" says
 * the initial containing block "has the dimensions of the viewport and is anchored at the canvas origin" for
 * continuous media. §2.3.1's own example of a user agent establishing a region is the screen one — such agents
 * "generally impose a minimum width and choose an initial width based on the dimensions of the viewport". So
 * for continuous media the region established is the initial containing block's rectangle, and in the CLIENT
 * coordinates every rectangle here is stated in — whose origin IS the viewport's top left corner — it sits at
 * (0, 0) wherever the viewport has been scrolled to, because the fill covers an infinite area and whatever
 * part of it the viewport shows is inside. The scroll position is not a missing operand here; it is MOOT,
 * which is a different thing, and is why nothing that builds one of these marks reads it.
 *
 * WHAT THE KIND DOES NOT DECIDE IS WHOSE COLOUR IT IS. CSS 2.1 §14.2 "The background" moves the background
 * properties of a root element onto the canvas, and moves a `body` child's onto it instead under a condition
 * §14.2 states; that is a question about a DOCUMENT and it is answered where documents are read, which is
 * core/paint/box_paint.h. This component is handed a colour and never asks where it came from.
 *
 * THE TEXT IS A FOURTH KIND AND IT IS ONE MARK PER CHARACTER, NEVER ONE PER RUN — WHICH IS THE OPPOSITE OF
 * THE CHOICE THE BORDER PARAGRAPH ABOVE MAKES, AND THE TWO ARE DECIDED BY ONE RULE RATHER THAN BY TASTE. That
 * paragraph refuses four marks for one border because CSS 2.1 §E.2 "Painting order" lists ONE item and states
 * NO ORDER over the four sides, so four marks would BE an order the standard does not give. A run of text is
 * the other case of the same rule: §E.2's step 7.2.1 reaches "the text" inside a sub-list that is explicitly
 * ordered — "in tree order" over the element's inline-level children and its runs of text — and the order
 * WITHIN a run is the one core/layout/text_run.h's [UAX14] pass and css-text-3 §4.1.2's trimming already
 * computed and core/layout/line_box.h already states as a position per character. So splitting a run invents
 * nothing: the sequence is read off a derivation this engine performed, where splitting a border would have to
 * invent one. The precedent is about not inventing ORDER and never about cardinality.
 * AND IT IS WHAT KEEPS THE PARAGRAPH BELOW TRUE. A run's advances are VARIABLE-LENGTH — one per character —
 * so a per-run mark could only carry them behind a POINTER, and the next paragraph's rule is that there is no
 * pointer on a mark and nothing here holds a borrowed one. The two could not both hold. A per-character mark
 * carries the ADVANCES AS POSITIONS, which discharges the same contract more strongly than a list of widths
 * would: a consumer handed a pen position per character has no pen to advance and therefore nothing it could
 * re-measure with, so "a rasterizer that re-measures is comparing two engines rather than painting one" is
 * not merely required of it but unreachable by it.
 * WHAT WOULD REFUTE THIS is a paint operation defined over a RUN rather than over a character — a filter, a
 * shadow, or one of the three decoration lines §E.2's step 7.2.1 lists over and under the text, whose geometry
 * spans the run and which a per-character mark cannot state. This vocabulary has none of them and neither does
 * anything upstream of it. WHEN ONE ARRIVES THE ANSWER IS A SECOND KIND carrying that run-level geometry
 * beside these marks, and never a pointer on this one: §E.2 lists each decoration line as its own item of the
 * same sub-list, so a second kind is what the standard's own enumeration already says they are.
 *
 * A MARK IS A VALUE AND THE LIST OWNS ITS ARRAY — there is no pointer on a mark and nothing here holds a
 * borrowed one, so a caller may build a mark on its stack and append it, and freeing the list frees everything
 * the list is. That is not a convenience: core/layout/used_value.h's rule and paint_order.h's are that NOTHING
 * about a painting order is stored, because the order is a function of the running flow's own tree and its own
 * cascade and a cached one would be shared state the COW delta does not swap. A list is therefore built per
 * call and freed by its builder, and a mark that pointed at anything would be a lifetime for someone to get
 * wrong at exactly the moment a flow parks.
 *
 * ALLOCATION IS A `CHECK` AND NOT A `DCHECK`, which is CLAUDE.md's rule for allocation and is also the right
 * one on the merits here: a dropped mark is ink that is silently absent from a sequence whose whole statement
 * is that it is complete and in order, and nothing downstream could tell that list from a shorter document.
 *
 * NAMED RESIDUAL — THE KINDS CSS 2.1 §E.2's SUB-LISTS NAME AND THIS VOCABULARY STILL HAS NO WORD FOR.
 * Not covered: every remaining item is an image or a decoration line. CSS 2.1 §E.2's step
 * 1 is TWO items and only the first has a kind here, the second being "background image of element, over the
 * entire canvas, anchored at the origin that would be used if it was painted for the root element"; its step
 * 2 block arm is three marks in a fixed sequence — "background color of element", "background image of
 * element", "border of element" — of which this vocabulary has the first and the LAST and not the middle
 * one; its step 7.2.1 sub-list reaches "the text", which HAS a kind now, and the three decoration lines over
 * and under it, which do not.
 * THIS CLAUSE USED TO END BY NAMING §E.2's step 7.1 — "the replaced content, atomically" — as a SURFACE
 * rather than a mark. It is this kind for the elements whose contents are PIXELS: core/paint/box_paint.c's
 * `bp_replaced_content` is ONE producer under both of §E.2's two replaced-content items, so step 7.1 and step
 * 7.2.1's item 4 third arm append the same mark and the word this vocabulary was said to lack is
 * `DISPLAY_MARK_IMAGE`; an `iframe`'s replaced content, its child navigable's own rendering, is
 * `DISPLAY_MARK_SURFACE`.
 * WHAT THE NEXT DIFF BUILDS: the remaining items' PRODUCERS. The image MARK now exists and so does the
 * operand it wanted — an `<image>` that has become PIXELS — but only §E.2's REPLACED-CONTENT items produce
 * one, and they do it because HTML §4.8.4.3.5 "Updating the image data" already fetched an `img`'s bytes or
 * because HTML §4.12.5 "The canvas element" already holds a `canvas`'s own bitmap. The rest are a
 * `background-image`, a `list-style-image` and step 1's root-element background image, and every one of them
 * is blocked on the SAME missing step rather than on this vocabulary: this engine's `<image>` road ends at a
 * validity test — core/css/css_image.h answers whether a component value matches css-images-3 §2 "Image
 * Values: the <image> type" and deliberately keeps the author's own bytes — so a `<url>` in a CSS declaration
 * is never fetched at all, and the diff that lands those three is the one that gives a computed `<image>` a
 * fetch. The DECORATION LINES are a second and unrelated gap and want a mark this vocabulary still has no
 * word for.
 * HOW ITS ABSENCE WOULD SHOW: a painted document has its text and its replaced content but no CSS pictures —
 * every background image and every `list-style-image` missing, with the area CSS 2.1 §E.2 puts each one in
 * drawn in whatever colour sits under it, and no underline or strikethrough on any text that declares one.
 * RETIREMENT: this record loses a clause as each kind lands, and goes when every mark CSS 2.1 §E.2's
 * sub-lists name has a kind here.
 *
 * RETIRED CLAUSE — THE TEXT MARK, KEPT BECAUSE ITS NEXT-DIFF HALF NAMED A MECHANISM THIS HEADER'S OWN
 * OWNERSHIP RULE FORBIDS, AND A READER WHO RE-DERIVES IT WILL REACH FOR THE SAME ONE. It read, in one run:
 * `WHAT THE NEXT DIFF BUILDS: the TEXT mark, and it is the one with a contract: core/layout/text_run.h and core/fonts/open_type_metrics.h produced the advances that core/dom/element_view.h reports as geometry, so a text mark carries THOSE advances and a rasterizer that re-measures is comparing two engines rather than painting one.`
 * Its SPEC half is exact and is why the kind exists at all. Its MECHANISM half is not buildable as written and
 * was never buildable: a run's advances are ONE PER CHARACTER and therefore VARIABLE-LENGTH, so "a text mark
 * carries THOSE advances" can only mean a mark holding a pointer to an array — and this header's own
 * paragraph three above the type says there is no pointer on a mark and nothing here holds a borrowed one. The
 * two sentences were in one file, several paragraphs apart, and could not both hold. THE CLAUSE WAS FALSE AT
 * BIRTH RATHER THAN STALE: the ownership rule predates it and is unchanged, so nothing about the tree moving
 * made it wrong. What it teaches is the check it skipped — a clause naming a MECHANISM is read against the
 * invariants of the component it is written in, and a per-run mark was refused by an invariant on the same
 * page. The three ways out were `one mark per glyph, fixed size, no pointer`, `one mark per run with an owned
 * pointer, changing display_list_append's copy semantics and display_list_free` and `a fixed-capacity inline
 * array`. The THIRD is a bound and CLAUDE.md's §NO BOUNDS forbids it outright — a run longer than the capacity
 * would be text this engine decided not to draw. The SECOND is the one the clause named, and it rewrites this
 * component's ownership contract for every kind rather than adding one: a mark that owned an allocation would
 * make the per-flow COW delta capture a GRAPH where it captures an array, which is what
 * core/paint/paint_order.h's rule about nothing being stored is protecting. The FIRST is what landed, and the
 * paragraph above states the argument for it in its own right rather than by elimination. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_H

#include <stddef.h>
#include <stdint.h>

#include "core/css/css_color.h"
#include "core/css/css_length.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/plane_map.h"
#include "core/css/css_gradient.h"
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"
#include "core/image/image_orientation.h"
#include "core/layout/sticky_position.h"
#include "core/paint/scrollbar_theme.h"
#include "core/paint/svg_paint_server.h"

/* A length as a mark holds it: its example and the set of facts it is a function of, which is everything a list's
   consumers read (the rasterizer the example, display_list_env the set). A CssPx also borrows its realm and its
   interned form, and a mark outlives the paint that read them and is written by value (a published frame's
   record), so a mark holds no pointer. */
typedef struct {
    double    px;
    CssEnvSet env;
} DisplayPx;
static inline DisplayPx display_px(CssPx l)
{
    return (DisplayPx){ l.px, l.env };
}

/* The same of `a + b`, which no reader asks of as a length again, so its sum takes no form (core/css/css_length.h). */
static inline DisplayPx display_px_sum(CssPx a, CssPx b)
{
    return (DisplayPx){ a.px + b.px, a.env | b.env };
}

/* How a group's image meets the one it is painted into. A mask is a group of its layers inside the group it masks, painted last:
   MASK leaves of that group's image what the mask covers. Its layers join by css-masking-1 §7.8's operators, each a group. */
typedef enum {
    DISPLAY_GROUP_OVER = 0,   /* css-color-4 §3.3: over it, at the group's opacity */
    DISPLAY_GROUP_MASK,
    DISPLAY_GROUP_MASK_ADD,
    DISPLAY_GROUP_MASK_SUBTRACT,
    DISPLAY_GROUP_MASK_INTERSECT,
    DISPLAY_GROUP_MASK_EXCLUDE
} DisplayGroupOp;

/* WHAT A MARK SAYS. The enum is a VOCABULARY and its order carries no meaning whatever — CSS 2.1 §E.2's order
   is the LIST's, and a reader who takes a kind's ordinal for a paint order has read the wrong component. */
typedef enum {
    DISPLAY_MARK_FILL_RECT = 0,  /* one rectangle, filled with one sRGB colour */
    DISPLAY_MARK_FILL_CANVAS,    /* the CANVAS, filled with one sRGB colour — the rectangle is the finite
                                    region this user agent established for it, never the extent of the fill */
    DISPLAY_MARK_BORDER,         /* ONE box's border, all four sides — the rectangle is its BORDER BOX and the
                                    four sides are drawn INWARD from its four edges. See the header's own
                                    paragraph for why this is one mark and not four */
    DISPLAY_MARK_GLYPH,          /* ONE placed character of CSS 2.1 §E.2's step 7.2.1 "the text" — a code
                                    point, an em and a PEN POSITION. It carries no rectangle at all. See the
                                    header's own paragraph for why this is one mark per CHARACTER and not one
                                    per run */
    DISPLAY_MARK_GROUP_BEGIN,    /* the marks up to the matching GROUP_END are painted into an offscreen image
                                    that is composited at `opacity` (css-color-4 §3.3 "Transparency: the opacity
                                    property"); groups nest and every one is closed. `rect` is the union of the
                                    visual rects of the marks it holds, which the list computes on append */
    DISPLAY_MARK_GROUP_END,
    DISPLAY_MARK_PATH,           /* one SVG shape's fill or stroke (SVG 2 §13 "Painting"): the list's path
                                    `path` names, painted in `color` and clipped to `rect` */
    DISPLAY_MARK_BACKDROP,       /* a `backdrop-filter`'s image (filter-effects-2 §2): the pixels under the open group, through
                                    the mark's effects, inside `rect` and its `radii`. A group's first mark */
    DISPLAY_MARK_GRADIENT,       /* a css-images-4 §3 gradient's tiles, painted inside `rect` and its `radii`:
                                    the list's gradient `gradient` names */
    DISPLAY_MARK_IMAGE,          /* ONE image, composited into `rect`. CSS 2.1 §E.2 "Painting order" reaches an
                                    image at four separate items and this is the ONE kind all four want — see
                                    the header's own paragraph for why the pixels are the LIST's and the mark
                                    carries an INDEX */
    DISPLAY_MARK_SHADOW,         /* one `<shadow>` of a box-shadow (css-backgrounds-3 §6.1): `rect` and `radii` are the
                                    shape that casts an outer one, or the padding box an inset one is seen through */
    DISPLAY_MARK_SURFACE         /* an embedded surface: the child navigable `surface` names presents its
                                    active document's own rendering in `rect` (its container's content box), clipped
                                    to `rect` and its inner `radii` (HTML §15.4.1 "Embedded content"'s iframe) */
} DisplayMarkKind;

/* CSS 2.1 §8.5.3 "Border style: 'border-top-style', 'border-right-style', 'border-bottom-style',
   'border-left-style', and 'border-style'"' `<border-style>` VALUE TYPE, entire and in that section's own
   order, which is also the order core/css/css_shorthand.c's grammar lists it in.
   IT IS A VOCABULARY AND NOT A SECOND GRAMMAR, which is the line between this enum and that list. That one
   decides what the PARSER admits, so that a `border-style: nope` is dropped by CSS Syntax instead of reaching
   a computed value; this one is what a MARK SAYS, which is this component's to define exactly as
   `DisplayMarkKind` is. They are two jobs over one set of ten names and they are kept from drifting by the
   assert at the mapping in core/paint/box_paint.c: a computed style outside these ten has come THROUGH that
   grammar, so it is this engine's two lists disagreeing rather than anything a document declared.
   `none` AND `hidden` BOTH PAINT NOTHING AND ARE BOTH HERE — CSS 2.1 §8.5.3 gives `none` as "No border; the
   computed border width is zero" and `hidden` as "Same as 'none', except in terms of border conflict
   resolution for table elements", so the two differ in exactly one place and this vocabulary is not where
   that difference is decided. */
typedef enum {
    DISPLAY_BORDER_STYLE_NONE = 0,
    DISPLAY_BORDER_STYLE_HIDDEN,
    DISPLAY_BORDER_STYLE_DOTTED,
    DISPLAY_BORDER_STYLE_DASHED,
    DISPLAY_BORDER_STYLE_SOLID,
    DISPLAY_BORDER_STYLE_DOUBLE,
    DISPLAY_BORDER_STYLE_GROOVE,
    DISPLAY_BORDER_STYLE_RIDGE,
    DISPLAY_BORDER_STYLE_INSET,
    DISPLAY_BORDER_STYLE_OUTSET
} DisplayBorderStyle;

/* ONE SIDE OF ONE BORDER — the three things CSS 2.1 §8.5 "Border properties" says a border has, in its own
   words: the properties "specify the width, color, and style of the border area of a box".
   `width` is the used width and is a `DisplayPx` for the header's own reason — core/layout/used_value.h states
   that a `border: 1px solid` carries the DEVICE PIXEL RATIO's fact, so a `double` here would drop a picked
   fact between the layout that derived it and `display_list_env`. Zero is a legitimate answer and means CSS
   2.1 §8.5.3's `none` or `hidden`, or a width the cascade computed to zero; which of those it was is the
   `style` beside it and is never inferred from the number. */
typedef struct {
    DisplayPx          width;
    DisplayBorderStyle style;
    CssColor           color;
} DisplayBorderSide;

/* ONE PLACED CHARACTER — the three things a consumer needs to draw it and no fourth. `origin` is the PEN
   POSITION in the same CLIENT COORDINATES every rectangle here is stated in, and `origin_y` is the BASELINE
   rather than a top edge, which is the field a reader is most likely to take for the other thing: CSS 2.2
   §10.8's step 3 makes a line box "the distance between the uppermost box top and the lowermost box bottom"
   and its baseline the line's own maximum `A'` below that top, so the baseline is the one coordinate every
   box on the line hangs from and core/layout/line_box.h reports exactly it.
   `em` is the used `font-size` and is a `DisplayPx` for the header's own reason — css-values-4 §6.1.1
   "Font-relative Lengths: the em, rem, ex, rex, cap, rcap, ch, rch, ic, ric, lh, rlh units" defines the `em`
   as the element's computed `font-size`, which css-fonts-4 §2.5's percentage and its keywords make a function
   of the ROOT element's and therefore of whatever picked facts that one is a function of. A `double` here
   would drop that between the cascade that derived it and `display_list_env`, exactly as it would on a
   rectangle, and the union reads all three of these lengths.
   The face and the glyph id ride. css-fonts-4 §5.2 "Matching font styles" chooses a face per character and
   HarfBuzz shaped the run in that face (core/layout/text_run.h), so the mark names the face — as an
   installed-font id, not a pointer, which the header forbids — and the glyph the shaper chose, so the glyph
   drawn is the one measured. */
typedef struct {
    uint16_t glyph;              /* the glyph id in `face` HarfBuzz shaped the run to */
    FontId face;          /* the face css-fonts-4 §5.2 renders it with */
    FontSynthesis synthesis;
    DisplayPx origin_x, origin_y; /* the PEN POSITION; `origin_y` is the BASELINE */
    DisplayPx em;                 /* css-values-4 §6.1.1's em — the used `font-size` this glyph is scaled to */
} DisplayGlyph;

/* ONE IMAGE'S PIXELS, OWNED BY THE LIST. `rgba` is non-premultiplied 8-bit RGBA in row-major order with no
   padding between rows, which is what core/image/image_decoder.h's `image_decoder_take_rgba` produces and the
   one spelling this component accepts — a second layout would make every consumer ask which one it had.
   `w * h * 4` IS `n` AND IS ASSERTED, so a consumer's loop bound and the allocation it walks are one number
   rather than two that are free to disagree. */
typedef struct {
    uint8_t *rgba;
    uint32_t w, h;
    size_t   n;
} DisplayBitmap;

/* How an image drawn at another size than its own is sampled, as measured from Chrome 159.0.8154.112. */
typedef enum {
    DISPLAY_IMAGE_FILTER_MIPMAP = 1,   /* linear, from the smallest halving of the image no smaller than the drawing */
    DISPLAY_IMAGE_FILTER_LINEAR,       /* linear between the image's own pixels */
    DISPLAY_IMAGE_FILTER_NEAREST       /* the image's pixel at the point */
} DisplayImageFilter;

/* What a `DISPLAY_MARK_IMAGE` says beside its rectangle: an INDEX into the list's own bitmap array, and the
   orientation the bitmap, which is in its encoded orientation, is drawn into the rectangle with.
 *
 * WHY AN INDEX, WHICH IS THE ONE FIELD A READER ARRIVING FROM THE OWNERSHIP PARAGRAPH ABOVE WILL CHALLENGE.
 * That paragraph says there is no pointer on a mark and nothing here holds a borrowed one, and a bitmap is
 * not a value — so an image kind has to answer it rather than work around it. The retired text clause above
 * enumerates the three ways out it considered for a run of glyphs and all three fail here for reasons that
 * are not arguable: ONE MARK PER PIXEL is the per-character answer taken to its conclusion and is absurd; AN
 * OWNED POINTER ON THE MARK is the one that clause names and is refused for the same reason it was refused
 * there, that it changes `display_list_append`'s copy semantics for EVERY kind and makes the per-flow COW
 * delta capture a graph where it captures an array; and A FIXED-CAPACITY INLINE ARRAY is a bound, which
 * CLAUDE.md's §NO BOUNDS forbids outright — an image wider than the capacity would be pixels this engine
 * decided not to draw.
 * THE FOURTH WAY IS THE GLYPH KIND'S OWN, READ FOR WHAT IT ACTUALLY DOES: a `DISPLAY_MARK_GLYPH` carries a
 * CODE POINT and the pixels are resolved where their OWNER is, which is core/css/font_metrics.h's one face.
 * An image has no such owner — a decoded image is a stranger's bytes, per document and per flow, and there is
 * no "the one face" for it — so this kind names the LIST as the owner instead, and the identity it carries is
 * an index into what the list owns. Every clause of the ownership paragraph then holds LITERALLY rather than
 * by analogy: the mark is a value, it holds no pointer, it borrows nothing, a caller may still build one on
 * its stack and append it, and "freeing the list frees everything the list is" covers the pixels exactly
 * because the pixels ARE part of what the list is. `display_list_append` is unchanged and still copies a flat
 * struct, which is the property the retired clause's second option would have destroyed.
 * THE PRICE IS A COPY AND IT IS STATED RATHER THAN HIDDEN: `display_list_add_bitmap` copies the caller's
 * pixels, so a list of ink is self-contained and has no lifetime anyone can get wrong at the moment a flow
 * parks — which is exactly what that paragraph is protecting. A list is built per call and freed by its
 * builder, so the copy is per paint and is bounded by the image, never accumulated.
 * NAMED RESIDUAL — THE SAME IMAGE PAINTED TWICE IS DECODED AND COPIED TWICE. WHAT IS NOT COVERED: two marks
 * naming one resource — a `background-image` repeated over a tiled area, one `src` on two elements, or one
 * element painted into two worlds — each add their own bitmap, so the list holds N copies of one decoded
 * image. WHAT THE NEXT DIFF BUILDS: HTML §4.8.4.3.3 "The list of available images" as an agent-wide map, which
 * core/html/html_image.c's own residual already names for the FETCH half and which is the same key — its
 * (URL, mode, origin) triple — so the decode and the copy are shared through one entry rather than two
 * mechanisms. HOW ITS ABSENCE WOULD SHOW: a list's bitmap count rises with the number of image MARKS rather
 * than with the number of distinct resources, which `display_list_bitmap_count` reports beside
 * `DisplayListRasterCount`'s marks.
 * RETIREMENT: this record goes when two marks naming one resource share one bitmap entry. */
typedef struct {
    uint32_t bitmap;             /* an index into the list's own bitmap array — see the paragraph above */
    ImageOrientation orientation;   /* core/image/image_orientation.h's TransformFromDefault into `rect` */
    DisplayImageFilter filter;
} DisplayImage;

/* One path, owned by the list: an SVG shape's equivalent path (SVG 2 §9.3 "Path data") in its user units and
   the matrix to client CSS pixels, with what to do with it. `v` holds `ops` doubles of core/canvas/canvas_path.h's
   op stream (no ARC: an SVG arc is converted to cubics when the path is built) and then `dash_n` dash lengths. A
   fill is SVG 2 §13.4's, under `fill_rule`; a stroke is §13.5.7's stroke shape under the stroke fields, which
   are user units, and is computed at raster time so its flattening matches the device scale. It is painted with
   `server`, an SVG 2 §14 gradient in the path's user space, where that holds stops, and with its mark's colour
   otherwise. */
typedef struct {
    double  *v;
    uint32_t ops;
    uint32_t dash_n;
    double   m[6];        /* a, b, c, d, e, f: x' = a·x + c·y + e, y' = b·x + d·y + f */
    uint8_t  stroke;      /* 0 fill, 1 stroke */
    uint8_t  fill_rule;   /* RasterFillRule */
    uint8_t  cap;         /* RasterLineCap */
    uint8_t  join;        /* RasterLineJoin */
    double   width, miter_limit, dash_offset;
    SvgGradient server;
} DisplayPath;

/* One gradient image, owned by the list: its used gradient line for one gradient box (core/css/css_gradient.h),
   the first tile's gradient box in client CSS pixels, and the distance from one tile to the next along each
   axis, zero on an axis the image does not repeat along (css-backgrounds-3 §2.4). */
typedef struct {
    CssGradientUsed g;
    DisplayPx tile[4];
    DisplayPx step[2];
} DisplayGradient;

/* How a background layer's image covers its mark's area (css-backgrounds-3 §2.4 "Tiling Images: the background-repeat
   property"): the first tile, as a gradient's, and the step between tiles on each axis, 0 where it does not repeat. */
typedef struct {
    DisplayPx tile[4];
    DisplayPx step[2];
} DisplayTile;

/* A rectangle with rounded corners: x, y, width and height, and each corner's horizontal and vertical radius from the
   top left clockwise. */
typedef struct {
    DisplayPx rect[4];
    DisplayPx radii[4][2];
} DisplayRRect;

/* A map from a transformed box's plane to the coordinates the plane is laid in, in CSS pixels, and the facts it was read from: its
   3x3 matrix `map.m` row by row (core/graphics/raster_warp.h) with the depth's row and column (core/graphics/plane_map.h). */
typedef struct {
    PlaneMap  map;
    CssEnvSet env;
} DisplayMatrix;

/* A place ink stands in, Blink's TransformPaintPropertyNode: what it moves with, or the plane a transform lays it on. A place's
   number is its index + 1, 0 for the window, which nothing moves.
     - A scroll translation, where `matrix`, `sticky` and `thumb` are 0. Its ink's coordinates are `parent`'s as the list was
       painted, and at another scroll position of `scroller` it stands elsewhere by the difference, and by what `parent` moves.
     - A sticky translation, where `sticky` names the box's rule: the same, by the difference its shift takes.
     - A thumb, where `thumb` names what moves it: the same, by the difference in how far it is along its track.
     - A plane, where `matrix` names the map from its own coordinates to `parent`'s. Its ink is drawn into the image of the
       GROUP_BEGIN whose `plane` it is, and the image moves with `parent`. With `in_3d` that group and the one around it, whose
       plane `parent` is, are in one 3D rendering context (css-transforms-2 §4.1.2): they are shown by their depths. */
typedef struct {
    uint32_t parent;
    uint32_t matrix;     /* a plane's index + 1 into the list's matrices */
    uint32_t scroller;   /* 0 for the window's scroll position, else the scroll container display_list_add_scroller numbered */
    uint32_t bound;      /* display_list_bind_scroll */
    uint32_t sticky;     /* a sticky translation's index + 1 into the list's rules */
    uint32_t thumb;      /* a scroll bar's thumb's index + 1 into the list's thumbs */
    uint32_t in_3d;
    double   at[2];      /* the scroll position painted at, the shift painted at, taken off, or where on a plane its box's corner
                            is, in CSS pixels */
} DisplayPlace;

/* The rule of a sticky box (core/layout/sticky_position.h) on each axis, Blink's CompositorStickyConstraint: the scroll container
   it is pushed by, 0 for the window's scroll position or DISPLAY_STICKY_UNMOVED for a box the window holds, and the number of the
   nearest place around it that is a sticky translation inside the same container, 0 for none. */
#define DISPLAY_STICKY_UNMOVED UINT32_MAX
typedef struct {
    StickyAxis axis[2];
    uint32_t   scroller[2];
    uint32_t   outer[2];
} DisplaySticky;

/* A scroll bar's thumb (core/paint/scrollbar_theme.h), which stands along its track by the scroll position of `scroller` on one
   axis, so a scroll moves it with no paint. */
typedef struct {
    ScrollbarThumb rule;
    uint32_t       scroller;
    uint32_t       vertical;
} DisplayThumb;

/* A clip: Blink's ClipPaintPropertyNode. Ink under it is cut to `edge` and to every clip above it, each standing in a place
   of its own. A clip's number is its index + 1, 0 for none. */
typedef struct {
    uint32_t     parent;
    uint32_t     place;
    DisplayRRect edge;
} DisplayClip;

/* ONE MARK. `rect` is x, y, width and height in CSSOM VIEW §6 "Extensions to the Element Interface"'s CLIENT
   COORDINATES, in that order — the same four numbers and the same order `element_view_bounding_box_px`
   answers, because that is where a box's rectangle comes from and two spellings of one rectangle is one
   rectangle too many. `color` is in sRGB and its alpha is in [0, 1]; both are asserted on append.
   WHAT `rect` MEANS IS THE KIND'S, and the two kinds do not mean the same thing by it: for a
   `DISPLAY_MARK_FILL_RECT` it is the area to fill, and for a `DISPLAY_MARK_FILL_CANVAS` it is the RENDERED
   REGION of an area CSS 2.1 §2.3.1 "The canvas" makes infinite. The header's own paragraph on the second kind
   is why a rectangle rides one at all and why it is anchored at the client origin. For a
   `DISPLAY_MARK_BORDER` it is the BORDER BOX — the same four numbers `element_view_bounding_box_px` answers
   for the background, because CSS 2.1 §8.1 "Box dimensions"' border edge is the outer edge of both — and each
   of `side`'s four widths is measured INWARD from the corresponding edge of it.
   `side` IS INDEXED top, right, bottom, left, which is the order every four-side rule in CSS states and the
   order CSS 2.1 §8.5.1 defines its own shorthand over; it is also the order
   `used_value_border_widths_px` writes, so the index cannot come apart from the derivation by a rotation.
   A `DISPLAY_MARK_GLYPH` USES NO `rect` AT ALL, which is the one kind for which that is true and is not an
   omission. Its ink extent is a property of the FACE's own contours — core/css/font_metrics.h answers the
   shape and this component may not — and CSS 2.1 §E.2's step 7.2.1 asks for "the text" rather than for a box
   around it, so a rectangle here would be a second answer to a question the face already owns. The two rect
   invariants below are therefore asked over a SWITCH like every other field's, and not of every mark.
   WHICH FIELDS A MARK USES IS ITS KIND'S, exactly as what `rect` MEANS is: `color` is the two FILL kinds' AND
   THE GLYPH KIND'S — CSS 2.1 §14.1 "Foreground color: the 'color' property" gives it as "the foreground
   color of an element's text content" — `side` is the border kind's, `rect` is every kind's but the
   glyph's, and `glyph` is the
   glyph kind's alone; `display_list_append` asserts over a SWITCH so that each kind is held to the fields it
   actually uses. A field a kind does not use is therefore one no consumer of that kind may
   read — which is why this is a struct rather than a union: a union would make reading the wrong member
   undefined where a plain field leaves it merely unasserted and unread, and `-Wswitch` over the kind is what
   names every consumer the day a third set of fields arrives. */
typedef struct {
    DisplayMarkKind   kind;
    DisplayPx         rect[4];
    CssColor          color;
    DisplayBorderSide side[4];
    DisplayGlyph      glyph;
    DisplayImage      image;
    /* The FILL_RECT and BORDER kinds' outer corner radii (css-backgrounds-3 §4 "Rounded Corners"), used values
       in top-left, top-right, bottom-right, bottom-left order, each horizontal then vertical. All zero is a
       square box. §4.5 "Overlapping Curves" has been applied, so two radii along one side never exceed it. */
    DisplayPx         radii[4][2];
    /* Whether `rect` is a box's, whose edges are drawn at the device pixels nearest them; a shadow's box then is. */
    uint8_t           whole_px;
    /* The GROUP_BEGIN kind's opacity, in [0, 1], and how its image meets the one it is painted into. */
    double            opacity;
    uint8_t           group_op;         /* a DisplayGroupOp */
    uint8_t           group_luminance;  /* a mask layer's luminance is its coverage (css-masking-1 §7.2) */
    uint8_t           blend;            /* a CompositeOperator, source-over but under `mix-blend-mode` */
    /* The GROUP_BEGIN kind's plane, a place's number: its marks, its clip paths and its effects are on it, and its finished
       image is drawn through the plane's matrix. 0 for a group in the coordinates around it. With `one_sided` nothing is drawn
       of it where the plane is seen from behind (css-transforms-2 §4.1.5 "Backface Visibility"). */
    uint32_t          plane;
    uint8_t           one_sided;
    /* The effects applied to a GROUP_BEGIN's finished image or to a BACKDROP's: `effect_n` of the list's from `effect`. */
    uint32_t          effect, effect_n;
    /* The number (index + 1) of the GROUP_BEGIN whose group encloses this one, 0 for none. */
    uint32_t          group_parent;
    /* The SHADOW kind's index + 1 into the list's rounded rectangles, of the border box an outer shadow is cut out of or
       the opening an inset one falls around, and which of the two it is. */
    uint32_t          shadow_box;
    uint8_t           shadow_inset;
    /* The blur radius of a SHADOW, and of a GLYPH or a PATH that is a text's shadow (css-text-decor-4 §4). */
    DisplayPx         blur;
    /* The PATH kind's index into the list's own paths. */
    uint32_t          path;
    /* The IMAGE kind's index + 1 into the list's own tiles, of a background layer whose tiles `rect` and `radii` cut; 0 for
       an image that fills `rect`. */
    uint32_t          tile;
    /* The GRADIENT kind's index into the list's own gradients. */
    uint32_t          gradient;
    /* The SURFACE kind's child navigable, named by the document it was created presenting (solver/world.h's
       document id, never 0; window_proxy_navigable_document). Its active document is resolved when the list is
       composited, not when painted: a navigation of the child replaces its document without the embedder
       painting again. */
    uint32_t          surface;
    /* Where it stands, a place's number, and the innermost clip over it (core/paint/paint_property_tree_builder.h), a clip's:
       it lays ink only inside. Never a clip on the canvas kind, and on
       a group only where it has a `plane`: the clip is then its image's. */
    uint32_t          place, clip;
} DisplayMark;

/* How far a blurred edge reaches on either side of itself, in blur radii: three standard deviations, each half the blur
   radius (css-backgrounds-3 §6.1.2 "Blurring Shadow Edges"). */
#define DISPLAY_SHADOW_REACH 1.5

/* Where ink stands and what cuts it: a place's number and a clip's (Blink's PropertyTreeState). */
typedef struct { uint32_t place, clip; } DisplayState;

/* A SEQUENCE OF MARKS, in the order CSS 2.1 §E.2 "Painting order" offered them. A zeroed struct is a valid
   EMPTY list — `display_list_init` states that rather than arranging it — so a list that has never been
   appended to and a list whose builder found nothing to paint are the same object, which is correct: both are
   a document with no ink and neither is an absence of an answer. */
typedef struct {
    DisplayMark   *v;
    size_t         n;
    size_t         cap;
    /* THE PIXELS EVERY `DISPLAY_MARK_IMAGE` OF THIS LIST NAMES, owned here — see `DisplayImage` for why the
       owner is the list and not the mark. A zeroed struct is a valid EMPTY list in this half exactly as it is
       in the other: a list with no image marks holds no bitmaps, which is not an absence of an answer. */
    DisplayBitmap *img;
    size_t         img_n;
    size_t         img_cap;
    /* The paths every `DISPLAY_MARK_PATH` names, owned here for the bitmaps' reason. */
    DisplayPath   *path;
    size_t         path_n;
    size_t         path_cap;
    /* The gradients every `DISPLAY_MARK_GRADIENT` names, owned here for the bitmaps' reason. */
    DisplayGradient *grad;
    size_t         grad_n;
    size_t         grad_cap;
    /* The tiles the background images of this list name, owned here for the bitmaps' reason. */
    DisplayTile   *tile;
    size_t         tile_n;
    size_t         tile_cap;
    /* The filter effects of this list's groups and backdrops, owned here for the bitmaps' reason. */
    FilterEffect  *effect;
    size_t         effect_n;
    size_t         effect_cap;
    /* The maps of this list's planes, owned here for the bitmaps' reason. */
    DisplayMatrix *matrix;
    size_t         matrix_n;
    size_t         matrix_cap;
    /* The places and the clips the marks of this list name, owned here for the bitmaps' reason. */
    DisplayPlace  *place;
    size_t         place_n;
    size_t         place_cap;
    DisplaySticky *sticky;
    size_t         sticky_n;
    size_t         sticky_cap;
    DisplayThumb  *thumb;
    size_t         thumb_n;
    size_t         thumb_cap;
    DisplayClip   *clip;
    size_t         clip_n;
    size_t         clip_cap;
    /* The index + 1 of the innermost GROUP_BEGIN not yet closed, 0 for none. */
    size_t         open_group;
    /* The rounded rectangles the shadows of this list name, owned here for the bitmaps' reason. */
    DisplayRRect  *rrect;
    size_t         rrect_n;
    size_t         rrect_cap;
    /* Whether later marks are on a transformed box's plane, where its corner is, and the device pixels of a CSS one
       (display_list_set_plane). */
    uint8_t        on_plane;
    double         plane_at[2], plane_ratio;
    /* What display_list_append states of each mark: the place and the clip that stand (display_list_set_state). */
    DisplayState   state;
    uint32_t       scroller_n;    /* the scroll containers its places name */
} DisplayList;

void display_list_init(DisplayList *dl);

/* Releases the array. Leaves an EMPTY list rather than a freed one, so a double free is not reachable and a
   builder that frees on its own failure path and again at its exit is correct. */
void display_list_free(DisplayList *dl);

/* Gives back the spare capacity of both arrays, so each holds exactly its count: what a finished frame's list,
   which nothing appends to again, is held as (core/paint/document_paint.c), and what its record layout counts. */
void display_list_seal(DisplayList *dl);

/* APPENDS A COPY of `mark` to the end — which is the ONLY way ink enters a list, so the sequence a list holds
   is the sequence its builder produced and there is no second road for a mark to arrive out of order. A
   GROUP_BEGIN arrives with a zero `rect`: what a group's image holds depends on where its marks stand, so the rasterizer
   bounds it. */
void display_list_append(DisplayList *dl, const DisplayMark *mark);

/* A new scroll container, a new place and a new clip, each answering its number. */
uint32_t display_list_add_scroller(DisplayList *dl);
uint32_t display_list_add_place(DisplayList *dl, const DisplayPlace *place);
uint32_t display_list_add_clip(DisplayList *dl, const DisplayClip *clip);
/* The rule of a sticky place, answering its number. */
uint32_t display_list_add_sticky(DisplayList *dl, const DisplaySticky *sticky);
uint32_t display_list_add_thumb(DisplayList *dl, const DisplayThumb *thumb);
/* Sets where every later append stands and the clip over it, the way Blink's paint controller gives each chunk its
   property tree state, and answers what stood. A producer's mark arrives with neither. */
DisplayState display_list_set_state(DisplayList *dl, DisplayState state);
/* Narrows the clip that stands to `edge`, in the place that stands. */
void display_list_narrow_clip(DisplayList *dl, const DisplayRRect *edge);
/* A mark of this list is what the scroll position of `place` shows of an area larger than it (an image over the canvas, one
   the window holds behind a box that moves, one that scrolls inside its box), so the list draws that place only where it was
   painted. */
void display_list_bind_scroll(DisplayList *dl, uint32_t place);
/* Lays the tile an IMAGE mark of a background layer names, and answers that name. */
uint32_t display_list_add_tile(DisplayList *dl, const DisplayTile *tile);
/* Lays a rounded rectangle a SHADOW mark names, and answers that name. */
uint32_t display_list_add_shadow_box(DisplayList *dl, const DisplayRRect *box);
/* A mark's visual rect (Blink's DisplayItem::VisualRect): the CSS-pixel box x0, y0, x1, y1 its ink lies in, whatever
   its clip, and the facts its lengths came from. False for a mark that inks nothing measurable; `unbounded` for the
   canvas, whose area is infinite (CSS 2.1 §2.3.1 "The canvas"). The rect kinds draw inside `rect`: a border inward
   from its border box, a path clipped to it. A glyph is bounded by its outline's control points. */
bool display_mark_visual_rect(const DisplayMark *m, double r[4], CssEnvSet *env, bool *unbounded);

/* TAKES A COPY of `w` by `h` non-premultiplied RGBA8 pixels into the list and answers the INDEX a
   `DISPLAY_MARK_IMAGE` names them by. The copy is this component's whole ownership statement and the
   paragraph at `DisplayImage` is why; `n` is the caller's byte count and is asserted to be `w * h * 4`, so a
   producer that hands over a buffer of the wrong size is named here rather than by a surface reading past it.
   A ZERO-AREA BITMAP IS REFUSED rather than stored: css-images-3 §4.1 "Object-Sizing Terminology"' natural dimensions
   are of an image that HAS them, PNG §11.2.1 "IHDR Image header" makes zero an invalid value in its own words,
   and a mark over no pixels is ink that cannot be drawn — so a caller with nothing to composite appends no
   mark at all, which is the positive statement that this element contributed no ink. */
uint32_t display_list_add_bitmap(DisplayList *dl, const uint8_t *rgba, uint32_t w, uint32_t h, size_t n);

/* A slot for `w` by `h` pixels not yet decoded, answering the index a mark names it by, and its filling with a copy
   of `n` bytes, once. A slot never filled holds no pixels (`rgba` NULL, `n` 0): an image whose decoder produced
   no frame, which composites nothing. */
uint32_t display_list_reserve_bitmap(DisplayList *dl, uint32_t w, uint32_t h);
void display_list_fill_bitmap(DisplayList *dl, uint32_t index, const uint8_t *rgba, size_t n);

/* THE PIXELS A `DISPLAY_MARK_IMAGE` NAMES. The index is asserted IN RANGE, which is the invariant that makes
   an index sound where a pointer was refused: a mark naming a bitmap this list does not hold is this engine's
   two halves of one append having come apart, and it is caught at the read rather than by a surface walking
   memory the list never owned. */
const DisplayBitmap *display_list_bitmap(const DisplayList *dl, uint32_t index);

/* Takes a copy of `path`, its `v` included, and answers the index a `DISPLAY_MARK_PATH` names it by. The op
   stream is asserted well formed and arc-free, the matrix and stroke fields finite, the width positive. */
uint32_t display_list_add_path(DisplayList *dl, const DisplayPath *path);
/* The path a `DISPLAY_MARK_PATH` names; the index is asserted in range. */
const DisplayPath *display_list_path(const DisplayList *dl, uint32_t index);

/* Takes a copy of the `n` effects `e`, in CSS pixels, and answers the index a mark names the first by. */
uint32_t display_list_add_effects(DisplayList *dl, const FilterEffect *e, uint32_t n);

/* Sets that every later append is on the plane of a transformed box whose corner is at `at` on it, or on none where `at` is NULL, on
   a display of `ratio` device pixels to the CSS pixel. A box's edges are moved to whole pixels from that corner, before the
   plane's map, which may leave them between two of the display's (Blink's PhysicalRect::ToPixelSnappedRect). */
void display_list_set_plane(DisplayList *dl, const double at[2], double ratio);
/* Lays the map a plane names, whose entries are finite, and answers that name. */
uint32_t display_list_add_matrix(DisplayList *dl, const DisplayMatrix *matrix);

/* Takes ownership of `gradient`, its used value's stops and interpolations included (the caller's copy is
   left empty), and answers the index a `DISPLAY_MARK_GRADIENT` names it by. The tile is asserted finite and
   non-negative in extent, the steps non-negative. */
uint32_t display_list_add_gradient(DisplayList *dl, DisplayGradient *gradient);
/* The gradient a `DISPLAY_MARK_GRADIENT` names; the index is asserted in range. */
const DisplayGradient *display_list_gradient(const DisplayList *dl, uint32_t index);

/* HOW MANY BITMAPS THIS LIST OWNS — the denominator `DisplayImage`'s residual is read against, and the one
   number that tells a list holding N copies of one resource from a list holding N resources. */
size_t display_list_bitmap_count(const DisplayList *dl);

/* THE UNION OF THE ENVIRONMENT FACTS EVERY MARK'S GEOMETRY IS A FUNCTION OF — the WORLD this ink belongs to,
   read off a finished list. `CSS_ENV_NONE` is a POSITIVE statement and not an absence, exactly as it is on a
   single length: the list is ink this cascade and this layout determined outright, so there is no arm of any
   environment fact under which it would be different ink. */
CssEnvSet display_list_env(const DisplayList *dl);

#if APICLIENT_DEV
/* A digest of what the list draws: the marks with their places, colours, glyphs, bitmaps, paths and clips. Two lists of
   different digests draw different pictures or the same one by other marks. A gradient counts by its place alone. */
uint64_t display_list_ink(const DisplayList *dl);
#endif

#endif
