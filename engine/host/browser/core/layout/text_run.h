/* The inline-axis measurement of a text run: css-text-3 §4.1 "The White Space Processing Rules" for which
 * characters remain, css-text-3 §5 "Line Breaking and Word Boundaries" (over core/layout/line_break.h's
 * [UAX14]) for where it may break, and HarfBuzz's shaping (core/fonts/harfbuzz_shaper.h) for its width.
 *
 * It answers css-sizing-3 §2.1 "Auto Box Sizes"' two sizes from one walk: max-content "if none of the soft wrap
 * opportunities within the box were taken" ("the 'preferred width' in CSS2.1§10.3.5") and min-content "if all
 * soft wrap opportunities within the box were taken" ("the 'preferred minimum width'").
 *
 * It is an accumulator over a formatting context, not one text node: §4.1.1 "Phase I: Collapsing and
 * Transformation" collapses spaces "even one outside the boundary of the inline containing that space, provided
 * both spaces are within the same inline formatting context", and `foo`/`bar` in adjacent nodes are one word.
 * It collects, then measures from `text_run_measure_finish_begin`, because [UAX14] reads forward past the boundary it
 * decides (see line_break.h); Blink likewise collects an inline formatting context's text. The collection and
 * the one [UAX14] pass live until `text_run_measure_release`; nothing is cached across that (per-flow state
 * solver/dom_cow.h does not swap). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TEXT_RUN_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TEXT_RUN_H

/* Three partitions over one [UAX14] pass: §2.1's two sizes (no opportunities taken, all taken) and CSS 2.2
   §9.4.2 "Inline formatting contexts"' greedy fill against an available width ("when several inline-level boxes
   cannot fit horizontally within a single line box, they are distributed among two or more vertically-stacked
   line boxes", `text_run_fill_step`). The fill is not a generalisation of the other two, which need no width
   comparisons; all three read one `actions` array, so they cannot disagree about where the run may break.
   §9.4.2's overflow sentence ("If an inline box cannot be split … then the inline box overflows the line box")
   means a segment always goes on the current line, so the fill never invents a break, and a run with no break
   inside it is one line box at every width. `text_run_measure_splits` exports that, so a caller can skip
   deriving an available width; the fill asserts it. */

/* What Phase I leaves under `normal` or `nowrap` (every space, tab and segment break collapsible): one U+0020
   per maximal white-space run. §4.1.1 step 1 removes "any sequence of collapsible spaces and tabs immediately
   preceding or following a segment break"; §4.1.3 "Segment Break Transformation Rules" removes "any collapsible
   segment break immediately following another collapsible segment break" and turns the rest "into a space
   (U+0020) or removed depending on the context before and after the break"; step 3 makes tabs spaces; step 4
   gives "any collapsible space immediately following another collapsible space" zero advance.
   Phase II is per line: §4.1.2 "Phase II: Trimming and Positioning" removes collapsible spaces "at the beginning
   of a line" and "at the end of a line", so a line's inline size is its advances less its leading and trailing
   collapsible spaces. Max-content lines end at forced breaks only (CSS 2.2 §10.3.5: "without breaking lines
   other than where explicit line breaks occur"); min-content lines end at every break.
   Forced breaks are measured: "preserved segment breaks, and—regardless of the white-space value—any Unicode
   character with the BK and NL line breaking class, must be treated as forced line breaks" (§5.5); U+000C,
   U+000B (BK) and U+0085 (NL) are not collapsible under `normal`. Under `pre`, `pre-wrap` and `break-spaces`
   every space and tab is measured and every segment break is a forced break (`TextRunSpace` says how each
   value's spaces end a line); `pre-line` collapses as `normal` does and keeps its segment breaks. */

/* §4.1.3's UA-defined choice takes the space branch ("in languages that use word separators, such as English
   and Korean, 'unbreaking' a line requires joining the two lines with a space"), as Chrome does in every language.
   The characters are core/layout/text_transform.h's, css-text-3 §2.1 "Case Transforms: the text-transform property"
   applied ahead of the white space processing. */

/* css-text-4 §8.1 "Word Spacing: the word-spacing property" and §8.2 "Tracking: the letter-spacing property" are
   added after each typographic character unit, in the advance of the cluster it is, as Blink's
   ShapeResult::ApplySpacing adds them (Chromium 159.0.8154.112). §8.2 applies letter spacing at neither end of a
   line; Chrome 159.0.8154.112 keeps it after a line's last unit (`a` under `letter-spacing: 2px` is 2px wider).
   Named residual. Not covered: Blink's rule that a space which is the first character of a formatting context whose
   container collapses white space takes no word spacing, met by a preserved space of an inline box alone. Next diff
   builds: the container's `white-space` as an operand of the measurement. Absence shows as such a box one
   `word-spacing` wider than Chrome's. */

/* Shaping is Blink's: the collected code points are segmented into runs of one element, script and bidi level
   (Blink's InlineItem, snapped as one width) and, within those, of one face (core/fonts/run_segmenter.h, ICU's
   ubidi), each shaped once by HarfBuzz into clusters; a character's advance is its cluster's, carried by the
   cluster's first character. A line that ends inside a shape run where HarfBuzz marks the boundary unsafe to
   break is reshaped from the last safe boundary to its end, as Blink's ShapingLineBreaker does, so kerning and
   contextual forms across a break do not count on either line.
   Named residual. Not covered: the same reshape at a line's start, where ShapingLineBreaker reshapes from the
   break to the next safe boundary; paint draws the whole run's glyphs where the line end was reshaped. Next
   diff builds: a head override beside the tail one in TextRunLineEnd. Absence shows as: a wrapped line in a
   joining script whose first cluster measures, or any reshaped line end that draws, unlike Chrome's. */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/run_segmenter.h"
#include "core/layout/justification_opportunity.h"
#include "core/layout/line_break.h"
#include "core/layout/line_break_tailoring.h"
#include "core/layout/shaped_string.h"
#include "core/layout/text_transform.h"
#include "core/layout/white_space.h"

/* The run is a sequence of items, four kinds of which only one is text.
 *
 * An edge is an inline box's horizontal margin, border and padding at one boundary (css-sizing-3 §2.2
 * "Intrinsic Size Contributions": "based on the outer size of the box"), a width at a position, since
 * "inline box boundaries do not introduce a forced line break or soft wrap opportunity in the flow" (css-text-3
 * §5.5 "Line Breaking Details"). It has no code point, so [UAX14] never sees it, and it is not a run total,
 * since a box spanning three lines puts its edges on the first and third. The per-line sum walks items, the
 * break pass code points; text_run.c's `tr_item_boundary_of_cp` reconciles the two index spaces once.
 *
 * A forced break is HTML §15.3.4 "Phrasing content"'s `br { display-outside: newline; }`
 * (core/layout/phrasing_break.h): a break and no size, not an edge or a character (CSS 2.2 §9.4.2's zero-height
 * rule asks "line boxes that contain no text" separately from "and do not end with a preserved newline"). Its
 * code point is U+000A, since "in the case of HTML, newlines are normalized to line feed characters (U+000A)"
 * (css-text-3 §4 "White Space Processing & Control Characters") and §5.5 makes a preserved segment break forced;
 * [UAX14] LB6 `× ( BK | CR | LF | NL )` and LB5 `LF !` then decide its boundaries in the one pass. */
/* An atomic inline has a width and a code point: "for Web-compatibility there is a soft wrap opportunity before
   and after each replaced element or other atomic inline, even when adjacent to a character that would normally
   suppress them, including U+00A0 NO-BREAK SPACE" (§5.5), and CSS 2.2 §9.4.2 puts its margin box on the line.
   One item is the whole box ("a single opaque box", CSS 2.2 §9.2.2), for a replaced element or an
   `inline-block` alike; the caller derives the width (CSS 2.2 §10.3.2 or §10.3.9).
   Its code point is U+FFFC (class CB): LB20 `÷ CB`, `CB ÷` gives the two opportunities, and earlier rules (LB8a
   `ZWJ ×`, LB11 `× WJ`, `WJ ×`, LB12 `GL ×`, LB12a `[^SP BA HY] × GL`) already forbid what §5.5 forbids ("with
   the exception of U+00A0 NO-BREAK SPACE, there must be no soft wrap opportunity between atomic inlines and
   adjacent characters belonging to the Unicode GL, WJ, or ZWJ line breaking classes"). U+00A0 is GL, so that
   exception is a stated tailoring of the one pass (text_run.c's `tr_atomic_nbsp_tailoring`). */
typedef enum {
    TEXT_RUN_ITEM_CHAR = 0,   /* one code point surviving css-text-3 §4.1.1's Phase I */
    TEXT_RUN_ITEM_EDGE,       /* an inline box boundary: an inline size, and no code point at all */
    TEXT_RUN_ITEM_FORCED_BREAK, /* HTML §15.3.4's `display-outside: newline`: a code point, and no size */
    TEXT_RUN_ITEM_ATOMIC,     /* css-text-3 §5.5's replaced element or other atomic inline: a size and a code
                                 point — CSS 2.2 §8.1 "Box dimensions"' margin box, put on the line by CSS 2.2
                                 §9.4.2 "Inline formatting contexts", and the U+FFFC whose [UAX14] class CB
                                 puts an opportunity on each side of it */
    TEXT_RUN_ITEM_BREAK_OPPORTUNITY, /* HTML §15.3.4's `display-outside: break-opportunity`: U+200B, whose
                                 [UAX14] class ZW puts an opportunity after it, and no size */
    TEXT_RUN_ITEM_FLOAT,      /* CSS 2.2 §9.5's float at its place in the content: out of flow, so no size and
                                 no code point (css-text-3 §5.5: "out-of-flow boxes ... do not introduce a
                                 forced line break or soft wrap opportunity in the flow") */
    TEXT_RUN_ITEM_PLACEHOLDER /* an absolutely positioned box whose CSS 2.1 §10.3.7 hypothetical box is
                                 inline-level, at its place in the content: out of flow as a float is, and
                                 kept so the fill can state css-position-3 §3.5.3's static position */
} TextRunItemKind;

/* Which of css-sizing-3 §2.1 "Auto Box Sizes"' two constraints a per-line sum is taken under. Only an atomic
   inline differs: its own content wraps, so css-sizing-3 §5.2 "Intrinsic Contributions" gives it two
   contributions. An edge's lengths resolve identically for both ("For the min size properties, as well as for
   margins and paddings (and gutters), a cyclic percentage is resolved against zero for determining intrinsic
   size contributions", §5.2.1), so `text_run_measure_add_box_edge` takes one number and writes both.
   CSS 2.2 §9.4.2's fill is under neither: at a determined width every box has one used width, stated twice by
   its producer, and `text_run_fill_step` asserts the two agree rather than picking one. */
typedef enum {
    TEXT_RUN_SIZE_MIN_CONTENT = 0,
    TEXT_RUN_SIZE_MAX_CONTENT = 1,
} TextRunSizeBasis;

/* One item of the collected run. Its element travels with it because the run crosses elements and both
   properties read are per-element: css-values-4 §6.1.1's advance measure is over "the element on which it is
   used", and §5.5 says whose `white-space` governs a break ("properties on the box directly containing that
   character control the line breaking at that opportunity" for a disappearing character, otherwise "the
   white-space property on the nearest common ancestor of the two characters").
   Fields of another kind are never read: text_run.c reaches `cp`, `wraps` and `space` only through
   accessors that DCHECK the kind. */
typedef struct {
    TextRunItemKind kind;
    lxb_dom_element_t *style;
    /* The code point [UAX14] decides this item's boundaries from: the character itself, a forced break's
       U+000A, or an atomic inline's U+FFFC (class CB). An edge has none and its slot is never read. */
    uint32_t cp;
    /* The installed face css-fonts-4 §5.2 renders a character with, chosen once at collection so the advance
       summed and the glyph painted are one face's, and how Chrome draws it with that face
       (core/fonts/font_matching.h). Only a character has one. */
    FontId face;
    FontSynthesis synthesis;
    /* A character's shaped advance at its element's `font-size`: its cluster's whole advance when it begins one,
       zero inside one. Written by the shape phase; a tab's is unused, since §4.2's tab stop is positioned where
       it lands. */
    CssPx advance;
    /* The character's item run (`seg`), its shape run in `shapes` (TEXT_RUN_NO_SHAPE for a tab, which no run
       holds), its cluster's glyphs `[glyph_lo, glyph_lo + glyph_n)` in `glyphs` (none inside a cluster), and
       whether its shape run may be cut before it without reshaping. Written by the shape phases. */
    uint32_t seg, shape, glyph_lo, glyph_n;
    bool safe_before;
    /* A code-point-bearing item's UAX #9 resolved embedding level (ubidi's), written by the runs phase; the other
       kinds have none and take one only where a line is reordered (`text_run_visual_line_begin`). */
    uint8_t level;
    /* css-text-3 §3's `nowrap` "suppresses line breaks (text wrapping) within the source" while leaving white
       space collapsible, so whether an opportunity exists is a second per-element fact (§5.5). */
    bool wraps;
    /* css-text-4 §6's properties of its box, for the break after it (core/layout/line_break_tailoring.h). */
    LineBreakStyle breaks;
    /* Which white space this character is, or NONE: the same U+0020 meets a line's ends four ways. */
    TextRunSpace space;
    /* The inline size this item occupies on its line, one per `TextRunSizeBasis`. An edge holds §2.2's outer
       contribution at one boundary of an inline box; an atomic inline holds its whole margin box (CSS 2 §8.1).
       They share a slot because the per-line sum adds either at the item's position; the kind tells them apart.
       A character's advance is `advance`, not this; a forced break has none. Indexed so `tr_line_prefix` adds
       `size[basis]` for every sized kind without an arm per kind; which members differ is recorded on the
       measurement (`atomic_sizes_differ`). */
    CssPx size[2];
    /* A character's source: the Text node it was decoded from (NULL for supplied characters) and the DOM §4.10
       code unit offset of its first code unit there, with its length in code units (2 for a code point a
       surrogate pair spells). A collapsible space's run survives as its first character's. A character a case
       mapping made has the source core/intl/case_map.h gives it, which several characters may share. */
    const lxb_dom_node_t *src;
    uint32_t src_off;
    uint8_t src_len;
} TextRunItem;

/* One reading of a line sum: the sized items and closed item runs, and the run still open. An item run's
   advances are snapped once where it ends. The advances of `[pend_lo, end)` depend on where the line cuts their
   shape run, so they are read when the sum is. Held as sums (core/css/css_length.h), so a partial sum's form is
   interned only where it is read. */
#define TEXT_RUN_NO_SEG UINT32_MAX
#define TEXT_RUN_NO_SHAPE UINT32_MAX
typedef struct {
    CssPxSum closed;
    CssPxSum run;
    uint32_t run_seg;               /* the open run's `seg`; TEXT_RUN_NO_SEG when none is open */
    size_t pend_lo, end;            /* `end` is one past the last item this reading holds */
} TextRunLineEnd;

/* One shape run: the characters `[lo, hi)`, consecutive items of one item run and one face, shaped together. */
typedef struct {
    size_t lo, hi;
    FontId face;
    UScriptCode script;
    bool rtl;
    SmallCapsRun caps;              /* css-fonts-4 §6.6's `font-variant-caps` over these characters */
    bool has_upper;                 /* the last character's small_caps_has_upper */
} TextRunShapeRun;

/* css-text-4 §6.3.1 "Hyphenation Control: the hyphens property"'s hyphen a line shows that ends after the U+00AD of
   `item`. The first of the items of one box that follow each other owns `text`. */
typedef struct {
    size_t item;
    ShapedString text;
    bool owns;
} TextRunHyphen;

/* css-text-3 §4.1.2's per-line sum over `[lo, at)`, taken forward one item at a time so a walk that is still
   deciding where a line ends pays for each item once. It is the one summation of a line's items: the line
   breaking, the intrinsic sizes and every position on a line (`tr_line_prefix`) read it. Written and read only
   by text_run.c. */
typedef struct {
    size_t lo, at;
    bool   content;        /* an item that ends §4.1.2's removal at the line's beginning is in `[lo, at)` */
    TextRunLineEnd sum;    /* the sized items, and the characters from the first kept one on */
    TextRunLineEnd hung;   /* `sum` less the collapsible spaces after the last kept character: hanging spaces in */
    TextRunLineEnd size;   /* the line `[lo, at)`'s inline size: `hung` less the spaces that hang at its end */
} TextRunLineSum;

/* css-text-4 §9.1 "First Line Indentation: the text-indent property" over one run: its used size, whether the run's
   first line is "the first formatted line of a block container", and the two keywords. */
typedef struct {
    CssPx size;
    bool  first, hanging, each_line;
} TextRunIndent;

/* The running state of one inline formatting context's measurement, written and read only through the entries
   below. */
typedef struct {
    /* §4.1.1's Phase I output interleaved with box edges, forced breaks and atomics, in document order.
       Owned; released by `text_run_measure_release`. */
    TextRunItem *items;
    size_t count, capacity;
    /* Whether the last character added was in a collapsible white-space run, so the next does not open a second
       surviving space (§4.1.1 step 4). It survives between nodes, so a run split across nodes collapses once. */
    bool in_white_space_run;
    bool has_tab;   /* a preserved tab was collected */
    /* The last code point of the context's last text, or TEXT_TRANSFORM_NO_CHARACTER: whether `capitalize` finds the
       next text in the middle of a word.
       Named residual. Not covered: Blink's PreviousCharacter reads it from the text inside a float or an atomic
       inline between the two texts. Next diff builds: that box's last text as the character it leaves. Absence shows
       as: `foo<input value=x>bar` under `capitalize` reading `Bar` where Chrome reads `bar`. */
    uint32_t last_cp;
    TextRunIndent indent;   /* none until `text_run_measure_set_indent` */
    /* [UAX14]'s action at every position of the run's code points (characters, forced breaks, atomics):
       `actions[k]` is the boundary before code point `k`, and `item_of_cp[k]` its item. Written by `finish`,
       which also applies §5.5's U+00A0 tailoring beside an atomic inline (`tr_atomic_nbsp_tailoring`), and
       retained until `release` so all three partitions read this one pass. Owned; NULL exactly while `ncps` is
       zero. */
    LineBreakAction *actions;
    size_t *item_of_cp;
    size_t ncps;
    /* css-sizing-3 §2.1's two answers, written by `finish` and undefined before it. A CssPx's double holds every
       multiple of 1/64 px exactly, so Blink's LayoutUnit answer is representable. */
    CssPx max_content;
    CssPx min_content;
    /* CSS 2.2 §9.4.2's theorem, written by `finish`: is there a forced break or enabled soft wrap opportunity
       strictly inside the run. LB3's end-of-text break closes the run and does not count, so this is false for a
       run that "overflows the line box". */
    bool splits;
    /* Whether any atomic inline carries two different sizes, set by `text_run_measure_add_atomic`. Such a run is
       an intrinsic measurement with no used widths, which `text_run_fill_step` and
       `text_run_measure_line_offset` refuse. Recorded at the append because the offset entry is called per box,
       and a scan there would be quadratic. */
    bool atomic_sizes_differ;
    /* The fallback list of the last character's inline box, so a run of characters in one box resolves its
       `font-family` once. Scoped to this measurement, during which no computed value moves. */
    lxb_dom_element_t *faces_of;
    FontFallbackList faces;
    /* css-fonts-4 §5.2's walk over the same box's `@font-face` families (core/css/css_font_selector.h), NULL
       where its list names none. Owned; freed when the box changes and by `text_run_measure_release`. */
    struct CssFontSelectorWalk *web_faces;
    /* The collection is closed (`text_run_measure_finish_begin`). */
    bool finished;
    /* Where the steps after the collection stand: counting the code points, copying them out, the shape phases,
       [UAX14]'s pass, §5.5's tailoring, then §2.1's walk. `cursor` is the phase's next item or position, `copied`
       the code points copied so far; text_run.c's `TrPrep` names the phases. */
    int prep;
    size_t cursor, copied;
    /* The shape phases: each code point's resolved script and bidi level (freed once the runs are formed), the
       shape runs, every shaped glyph, and the last line-end reshape (text_run.c's TrCut, a cache over the
       items, which are fixed once collected). Owned. */
    RunSegmenter segmenter;
    UScriptCode *scripts;
    uint8_t *levels;
    /* An ImageHostEmoji of each code point up to `told`, NULL for a run with no character of an emoji's. */
    uint8_t *emoji;
    size_t told;
    uint8_t para_level;   /* UAX #9's paragraph embedding level, written by the bidi phase */
    TextRunShapeRun *shapes;
    size_t nshapes, shapes_cap, shaped;
    uint32_t nsegs;
    HarfBuzzGlyph *glyphs;
    size_t nglyphs, glyphs_cap;
    TextRunHyphen *hyphens;   /* one per U+00AD a line may end after, in item order; owned */
    size_t nhyphens, hyphens_cap;
    struct TrCut *cut;
    LineBreakPass breaks;
    /* §2.1's walk over the code point positions: the next one (from 1), the code points it classifies, and the
       open line of each of the two partitions. `cps` is owned and freed when the walk completes. */
    size_t walk;
    uint32_t *cps;
    uint8_t *classes;         /* each code point's tailored class, freed with [UAX14]'s pass; owned */
    TextRunLineSum max_line, min_line;
    /* The walk is complete, so the two answers and `splits` are written. */
    bool answered;
    /* `release` has run: the answers derive from freed memory, so reads assert this is false. */
    bool released;
} TextRunMeasure;

/* Begin a formatting context's measurement. Every field is written. */
void text_run_measure_init(TextRunMeasure *m);

/* Add one text node's characters, in tree order, one code point per `step` or, under a `text-transform`, one piece
   (core/layout/text_transform.h) of them, held between them so a caller
   that rests can stop inside a node. Nothing else may be added to `m` until `done`. The characters' element is
   the text node's flat-tree parent, whose computed values they have. Nodes of one formatting context must be added in document order (§4.1.1
   and [UAX14] are stated over adjacent characters). The caller has established that the run generates a box
   (CSS 2.2 §9.2.2.1 "Anonymous inline boxes", answered by core/layout/block_flow.h). */
typedef struct {
    lxb_dom_element_t *style;
    const lxb_char_t *data, *p, *end;       /* the node's bytes, and those still to decode */
    TextTransform transform;                /* read once per node */
    WhiteSpaceRules rules;                  /* css-text-3 §3's `white-space`, read once per node */
    LineBreakStyle breaks;                  /* css-text-4 §6's properties, likewise */
    bool language_known;                    /* `breaks.language` is resolved, at the first character that reads it */
    const lxb_dom_node_t *src;              /* the Text node, or NULL for supplied characters */
    uint32_t units;                         /* DOM code units of `src` decoded before `p` */
} TextRunText;

void text_run_measure_text_begin(TextRunMeasure *m, const lxb_dom_node_t *text, TextRunText *t);
/* The same over supplied characters that are no text node: content a box generates for an element out of its
   attributes (HTML §15.4.2's Image Button alternative text). `style` is the box the characters are in; the
   `len` UTF-8 bytes at `data` are borrowed until the run is done, and the caller states how they stay valid. */
void text_run_measure_chars_begin(TextRunMeasure *m, lxb_dom_element_t *style, const lxb_char_t *data,
                                  size_t len, TextRunText *t);
bool text_run_measure_text_done(const TextRunText *t);
void text_run_measure_text_step(TextRunMeasure *m, TextRunText *t);

/* Add one inline box boundary at the current position: css-sizing-3 §2.2's outer-size contribution for one
   side of `style`'s box, in CSS pixels. Called only at the box's two boundaries (§5.5). There is no side
   argument: the caller emits the opening edge before the content and the closing edge after, and the run's
   break mapping puts each on its line. `size` may be zero; a zero edge still has a position, which decides the
   line an otherwise-empty inline box is on. It may be negative (a declared negative margin, CSS 2.2 §8.3
   "Margin properties"); the measurement floors the two answers, so no sum is asked to be positive. */
void text_run_measure_add_box_edge(TextRunMeasure *m, lxb_dom_element_t *style, CssPx size);

/* Add HTML §15.3.4 "Phrasing content"'s forced break, a `br`, or its break opportunity, a `wbr`
   (core/layout/phrasing_break.h). The item is text of the element's box-tree parent, whose `line-height`, font and
   baseline it takes, and the element's own style reaches nothing: Chrome 159.0.8154.112 keeps a 20px line around
   `<br style="font-size:32px;line-height:40px">` and ignores its `vertical-align`, margins, padding and border. The
   code point is fixed by the declaration, and neither has an advance. A `wbr`'s opportunity is enabled whatever
   `white-space` says: that Chrome wraps `abc<wbr>def` in a 30px `white-space: nowrap` box. */
void text_run_measure_add_forced_break(TextRunMeasure *m, lxb_dom_element_t *br);
void text_run_measure_add_break_opportunity(TextRunMeasure *m, lxb_dom_element_t *wbr);

/* Add one atomic inline at the current position: css-text-3 §5.5's "each replaced element or other atomic
   inline", sized by its margin box (CSS 2 §8.1 "Box dimensions": "the four margin edges define the box's margin
   box"), which CSS 2.2 §9.4.2 puts on the line. One item, not two edges: such boxes "participate in their inline
   formatting context as a single opaque box" (CSS 2.2 §9.2.2), and edges would place boundaries that introduce
   no break around a box that introduces two.
   The caller derives the sizes (CSS 2.2 §10.3.2 for a replaced element, §10.3.9 "'Inline-block', non-replaced
   elements in normal flow", or the box's module). Two numbers because its content wraps under §2.1's two
   constraints; a replaced box's are equal (css-sizing-3 §5.1), but that is a property of replaced elements. A
   caller with a used width (core/layout/line_box.c) states it twice, which `text_run_fill_step` asserts.
   No code point argument, as for a forced break. Either size may be zero (HTML §15.4.2's empty `img`) or
   negative (negative margins, CSS 2.2 §8.3 "Margin properties"); an inverted pair is refused, since
   css-sizing-3 §2.2 repairs it one level up ("the effective max-content contribution is floored by the
   min-content contribution"). */
void text_run_measure_add_atomic(TextRunMeasure *m, lxb_dom_element_t *style, CssPx min_content,
                                 CssPx max_content);

/* Add one float at the current position, `style` being the floated element: the fill places it at the line it
   falls on (core/layout/line_box.c). `max_content` is what it adds to its line's max-content size, zero for the
   fill and for a float below the line's top (core/layout/intrinsic_size.c); it adds nothing to a min-content
   segment, having no break opportunity around it. */
void text_run_measure_add_float(TextRunMeasure *m, lxb_dom_element_t *style, CssPx max_content);

/* Add the placeholder of `style`, an absolutely positioned element whose hypothetical box is inline-level, at the
   current position: no size, no break, nothing on a min-content or max-content segment, and it closes no
   collapsible white-space run, as a float does not. */
void text_run_measure_add_placeholder(TextRunMeasure *m, lxb_dom_element_t *style);

/* The block container's text-indent, a percentage of `basis`: its content width for a fill (css-text-4 §9.1: "refers to
   block container's own inline-axis inner size"), and zero for an intrinsic size ("percentages must
   be treated as 0 for the purpose of calculating intrinsic size contributions"). `first` as in TextRunIndent. Set at
   most once, before `finish_begin` where the two intrinsic answers are read and before `text_run_fill_begin` where
   the lines are. A run measured without it, such as a label's, has none. */
void text_run_measure_set_indent(TextRunMeasure *m, CssTextIndent indent, bool first, CssPx basis);

/* Close the collection; nothing may be added afterwards. Each `step` then takes one item or position: the code
   points copied out, [UAX14]'s pass, §5.5's tailoring, and css-sizing-3 §2.1's walk, which sums one item toward
   the next position or takes that position; `done` says the two answers are readable. The pass is kept for the fill; each caller owes
   `text_run_measure_release` exactly once, complete or not. */
void text_run_measure_finish_begin(TextRunMeasure *m);
bool text_run_measure_finish_done(const TextRunMeasure *m);
void text_run_measure_finish_step(TextRunMeasure *m);

/* End the measurement and free the collection and the [UAX14] pass. Nothing may be read afterwards; the
   accessors crash rather than answer from freed memory. */
void text_run_measure_release(TextRunMeasure *m);

/* One line box of CSS 2.2 §9.4.2's distribution: the half-open range `[from, to)` of collected items on it and
   their inline size after css-text-3 §4.1.2 "Phase II: Trimming and Positioning" trims its ends. The range is
   over items because CSS 2.2 §10.8's step 3 is over the boxes on the line, and a box is on a line exactly when
   one of its items is. A `hyphenated` line ends after its last item's U+00AD and shows its hyphen, which `size`
   holds; a `forced` one ends at a forced break, and an `emergency` one at a break only `overflow-wrap` allows. A line
   css-text-4 §7.1 justifies is expanded by `room` beyond `size` over so many `opportunities`; none has any until
   `text_run_justify_step` counted them. */
typedef struct {
    size_t from, to;
    CssPx size;
    bool hyphenated, forced, emergency;
    size_t opportunities;
    CssPx room;
} TextRunLine;

/* `line.size` without the line's indent: zero where the line holds nothing that takes room. */
CssPx text_run_measure_line_content(const TextRunMeasure *m, TextRunLine line);

/* CSS 2.2 §9.4.2's distribution of an answered run across line boxes at one available width ("the width of a
   line box is determined by a containing block and the presence of floats"), as a walk over the run's code point
   positions held between steps. `available` is the open line's width, the establishing box's used content width
   unless the caller narrows it beside floats between steps. It is ignored, provably and asserted, when
   `text_run_measure_splits` is false. Greedy, as §9.4.2 is: the widest prefix that fits, or one segment when
   nothing fits. css-text-4 §6.4 lets an `overflow-wrap` break end a line only "if there are no otherwise-acceptable
   break points in the line", so one is passed over once the line has another, and a line that ends before a passed
   position walks from its end again. The lines partition the items in order (a trailing box edge included), so every box has a line,
   as CSSOM View §6's `getClientRects()` step 3 needs. The run must outlive the fill. */
typedef struct {
    CssPx available;
    size_t walk;                  /* the next code point position, from 1 */
    size_t n, start, prev;        /* lines emitted; the open line's start; the last position taken */
    size_t prev_walk;             /* `prev`'s code point position */
    bool prev_emergency;          /* `prev` is an `overflow-wrap` break */
    bool passed;                  /* a position after `prev` was passed over */
    TextRunLineSum line;          /* `[start, at)` */
    TextRunLineSum at_prev;       /* `[start, prev)`, the open line as it stood at `prev` */
    TextRunLineSum seg;           /* `[prev, at)`, the line that opens at `prev` if this one overflows */
    TextRunLine *out;             /* owned until `text_run_fill_end` hands it over */
    bool complete;
} TextRunFill;

/* `begin` starts the walk; `step` sums one item toward the next position or takes that position; `done` says
   every position is taken. `end` answers the line count and hands the newly allocated array to `*lines`, which the
   caller owns and frees. A fill abandoned before its end is released with `text_run_fill_release`. */
void text_run_fill_begin(TextRunFill *f, const TextRunMeasure *m, CssPx available);
/* Whether a line `size` wide fits a line box `available` wide. CSS 2.2 §9.4.2's "cannot fit horizontally within
   a single line box" states no tolerance; Chrome's has one layout unit: the available width is rounded down to
   1/64 px and a line up to 1/64 px wider still fits. Measured in Chrome 153.0.8010.12: text S wide is one line
   in a box S - 1/64 wide and two in a box S - 2/64 wide, under `normal` and `pre-wrap` alike. The fill and every
   check of a filled line against its width ask this. */
bool text_run_fits(CssPx size, CssPx available);
bool text_run_fill_done(const TextRunFill *f);
void text_run_fill_step(TextRunFill *f, const TextRunMeasure *m);
size_t text_run_fill_end(TextRunFill *f, const TextRunMeasure *m, TextRunLine **lines);
void text_run_fill_release(TextRunFill *f);

/* The positions a line may end at among the items [from, to) of an answered run, which start a line and end one, for a reader
   that chooses between them (core/layout/line_break_strategy.h). A `step` sums one item or answers whether the position it
   takes is one: its item boundary, where the ink of a line from `from` would end there (its hyphen included, no indent) and
   where the next line's would begin. The last one is `to`. */
typedef struct {
    TextRunLineSum line;
    size_t walk, to;
    bool complete;
    bool uneven;       /* an item of negative size, whose positions do not ascend, or a `break-spaces` space, was summed */
} TextRunBreakWalk;
typedef struct {
    size_t at;
    double end, next;
    bool hyphenated;
} TextRunBreak;
void text_run_breaks_begin(TextRunBreakWalk *w, const TextRunMeasure *m, size_t from, size_t to);
bool text_run_breaks_step(TextRunBreakWalk *w, const TextRunMeasure *m, TextRunBreak *out);

/* The line of items [line->from, line->to) measured: `begin` opens it, and `step` sums one item, true once `line`'s size and
   hyphen are written. */
void text_run_line_begin(TextRunLineSum *s, const TextRunMeasure *m, const TextRunLine *line);
bool text_run_line_step(TextRunLineSum *s, const TextRunMeasure *m, TextRunLine *line);

/* The places css-text-4 §7.5 "Justification Method: the text-justify property" lets line `line` be expanded at, one item per
   step, true once every one is counted: the line then holds them, and the `room` its line box has over its size, unless it
   has no place or no room, where it stays as it is. */
typedef struct {
    JustificationContext context;
    size_t i, end, count;
    bool content;            /* an item the line keeps was reached */
    lxb_dom_element_t *of;   /* the box `method` was read for */
    CssKeyword method;
} TextRunJustifyWalk;
void text_run_justify_begin(TextRunJustifyWalk *w, const TextRunMeasure *m, const TextRunLine *line);
bool text_run_justify_step(TextRunJustifyWalk *w, const TextRunMeasure *m, TextRunLine *line, CssPx room);
/* A line's inline size with its expansion. */
CssPx text_run_line_extent(TextRunLine line);

/* css-text-4 §9.1's indent of the line that starts at item `from`. */
CssPx text_run_measure_indent(const TextRunMeasure *m, size_t from);
/* Whether the run holds a preserved tab, whose width is the line's it lands on. */
bool text_run_measure_has_tab(const TextRunMeasure *m);
/* Between steps: the lines emitted so far (`*lines`, borrowed until the next step or `end`), and the available
   width of the line now open, which §9.4.2 lets vary line by line ("they may vary in width if available
   horizontal space is reduced due to floats"). */
size_t text_run_fill_lines(const TextRunFill *f, const TextRunLine **lines);
void text_run_fill_set_available(TextRunFill *f, CssPx available);
/* The items the fill has taken so far: every item before this index is on an emitted or the open line. */
size_t text_run_fill_items_taken(const TextRunFill *f, const TextRunMeasure *m);
/* Whether the open line's content up to its last break position, `*size` wide, does not fit the available width.
   Only the line's first piece can overflow, since a later one closes the line before it. */
bool text_run_fill_open_overflows(const TextRunFill *f, const TextRunMeasure *m, CssPx *size);

/* CSS 2.2 §9.4.2's theorem: is there anywhere inside this run for the fill to break. False means one line box
   at every available width, so a caller need not derive one. */
bool text_run_measure_splits(const TextRunMeasure *m);

/* Where item `i` begins along line box `line`: the inline distance from the line box's start edge to the item's
 * start, in CSS pixels, with §4.1.2's trimming applied over the whole line as in `TextRunLine.size`. It is a
 * distance, not a coordinate: where the line box's content starts is `text-align`'s, a property of the
 * establishing box this component is not given (CSS 2.2
 * §9.4.2: "in general, the left edge of a line box touches the left edge of its containing block and the right
 * edge touches the right edge of its containing block").
 * `i == line.to` is admitted and answers the line's size, so a fragment's two edges are this entry at its two
 * bounds. It shares one walk with `TextRunLine.size`, so offsets reach exactly the line's end. */
CssPx text_run_measure_line_offset(const TextRunMeasure *m, TextRunLine line, size_t i);

/* UAX #9 §3.4 "Reordering Resolved Levels" over one line box, for display: where each item of the line lies
   once the line is in visual order. As Blink's LogicalLineBuilder::BidiReorder does, the line's items are
   grouped into pieces (the characters of one item run, or one other item), L1's fourth clause resets the
   line's trailing white space to the paragraph level, an item with no code point (an inline box's opening edge,
   a float, a placeholder) takes the level of the next piece that has one (the paragraph level at the line's
   end) and a closing edge the level of the piece before it, as Blink's close tag ends its box, and
   L2 reverses the pieces by ICU's ubidi_reorderVisual; a piece at an odd level lays its clusters right to left.
   The pieces are then placed left to right from the line box's start at their logical widths, so the line's
   size is `TextRunLine.size` whichever order it is in.
   Named residual. Not covered: an inline box's edges are placed where its edge items reorder to, where Blink
   puts them at the box fragment's start and end in the box's own direction. Next diff builds: Blink's
   BoxData edges over the fragments a reordered box splits into. Absence shows as: a box with a nonzero
   margin, border or padding on a mixed-direction line whose content sits one edge away from Chrome's. */
typedef struct {
    TextRunLine line;
    CssPx *left, *right;   /* per item of the line: its extent's visual left and right edges; owned, `right` being
                              `left` one item on where neither `reordered` nor `lead` */
    bool *rtl;             /* per item: laid right to left (an odd level); owned, NULL where not `reordered` */
    CssPx *lead;           /* per item of a justified line, how much of it is expansion before its ink, or NULL; owned */
    bool reordered;        /* some piece moved or is right to left; when false each item lies at its logical
                              offsets, `text_run_measure_line_offset`'s values themselves */
} TextRunVisualLine;

/* `begin` places line `line` of an answered run (one of the fill's), which must outlive it; `release` frees
   the placement. The accessors take an item of the line, and answer distances from the line box's start edge
   as `text_run_measure_line_offset` does. */
void text_run_visual_line_begin(TextRunVisualLine *v, const TextRunMeasure *m, TextRunLine line);
CssPx text_run_visual_line_left(const TextRunVisualLine *v, size_t i);
CssPx text_run_visual_line_right(const TextRunVisualLine *v, size_t i);
bool text_run_visual_line_rtl(const TextRunVisualLine *v, size_t i);
CssPx text_run_visual_line_lead(const TextRunVisualLine *v, size_t i);
void text_run_visual_line_release(TextRunVisualLine *v);

/* The element whose computed properties item `i` has: a character's inline box, or an edge's box. Every kind
   carries it (css-values-4 §6.1.1's advance is over "the element on which it is used"). The raw item is not
   exposed: every other field belongs to one kind, and the kind-checking accessors are what catch a walk that
   lost track of which kind it holds. */
lxb_dom_element_t *text_run_measure_item_style(const TextRunMeasure *m, size_t i);
/* States the style of every item as one the answer being computed is computed from (core/layout/layout_cost.h). */
void text_run_measure_cost_styles(const TextRunMeasure *m);

/* Whether item `i` is a character. CSS 2.2 §9.4.2's zero-height rule opens "line boxes that contain no text";
   a forced break is not text for it (it is the next entry's conjunct). */
bool text_run_measure_item_is_text(const TextRunMeasure *m, size_t i);

/* Whether item `i` is a character css-text-3 §4.1.2 "Phase II: Trimming and Positioning" keeps at either end of a
   line: every character but §4.1.1's surviving collapsible space. A collapsible space left on a line lies between
   two kept items, so it never decides alone whether §9.4.2's line box exists. */
bool text_run_measure_item_is_kept_text(const TextRunMeasure *m, size_t i);

/* Whether item `i` is a forced line break: §9.4.2's "and do not end with a preserved newline", asked of a
   line's last rendering item. Separate from the text question because the section states them separately;
   folding them would make `<div><br></div>` contain no line box, which CSS 2.2 §8.3.1's collapse-through note
   would read as a box its margins collapse through. */
bool text_run_measure_item_is_forced_break(const TextRunMeasure *m, size_t i);

/* Whether item `i` is a `wbr`'s break opportunity, which makes its line exist as a character does (Chrome
   159.0.8154.112 gives `<div><wbr></div>` a line), and whether it is the `br` or `wbr` `el`'s own item. */
bool text_run_measure_item_is_break_opportunity(const TextRunMeasure *m, size_t i);
bool text_run_measure_item_is_break_of(const TextRunMeasure *m, size_t i, const lxb_dom_element_t *el);

/* Whether item `i` is an atomic inline: §9.4.2's "and no other in-flow content", so a line holding an `<img>`
   exists. It also chooses CSS 2.2 §10.8's step 1 height: "for replaced elements, inline-block elements, and
   inline-table elements, this is the height of their margin box; for inline boxes, this is their
   'line-height'." */
bool text_run_measure_item_is_atomic(const TextRunMeasure *m, size_t i);
bool text_run_measure_item_is_float(const TextRunMeasure *m, size_t i);
bool text_run_measure_item_is_placeholder(const TextRunMeasure *m, size_t i);

/* What item `i` takes of its line's width: nothing, something wherever on the line it is, or what the line decides: a space, which
   its end trims, a tab, and what has a negative size or is a box's edge. */
typedef enum { TEXT_RUN_ROOM_NONE, TEXT_RUN_ROOM_SOME, TEXT_RUN_ROOM_BY_LINE } TextRunRoom;
TextRunRoom text_run_measure_item_room(const TextRunMeasure *m, size_t i);

/* Item `i`'s code point, for the character kind only: what css-values-4 §6.1.1 "Font-relative Lengths…"
   measured an advance for, for a painter (CSS 2.1 §E.2 "Painting order"'s step 7.2.1, "the text", at
   `text_run_measure_line_offset`'s positions) that must not redo Phase I from the DOM.
   It refuses forced breaks (U+000A, which exists "to be given to [UAX14] and to nothing else") and atomics
   (U+FFFC, css-text-3 §5.5's "soft wrap opportunity before and after each replaced element or other atomic
   inline"): neither is a character the document contains, and drawing them would render .notdef for a `br`.
   A character the face lacks is still its code point; its glyph is .notdef. */
uint32_t text_run_measure_item_cp(const TextRunMeasure *m, size_t i);

/* The node of forced break `i`: its `br`, or the Text node whose code unit `*off` is the preserved newline, NULL in a
   supplied text. */
const lxb_dom_node_t *text_run_measure_item_break_source(const TextRunMeasure *m, size_t i, uint32_t *off);
/* Widens the characters `[*lo, *hi)` of a text to whole typographic character units (css-text-4 §1.3 Terminology): a
   character that extends a grapheme cluster ([UAX29] GB9) goes with the one before it. */
void text_run_measure_item_unit(const TextRunMeasure *m, size_t *lo, size_t *hi);
/* Item `i`'s source, for the character kind only: false for supplied characters; true with the Text node and
   the half-open code unit range `[*off, *off + *len)` it spells there (TextRunItem's `src`). */
bool text_run_measure_item_source(const TextRunMeasure *m, size_t i, const lxb_dom_node_t **node, uint32_t *off,
                                  uint32_t *len);

/* Item `i`'s face, for the character kind only: the one it was shaped in and its glyphs are drawn from
   (core/fonts/font_matching.h). */
FontId text_run_measure_item_face(const TextRunMeasure *m, size_t i);
/* …and what its glyphs are drawn with that the face lacks. */
FontSynthesis text_run_measure_item_synthesis(const TextRunMeasure *m, size_t i);
/* The size in CSS pixels its glyphs are set at: its element's `font-size`, or core/fonts/small_caps.h's for a
   synthesized small capital. */
CssPx text_run_measure_item_font_size(const TextRunMeasure *m, size_t i);

/* The hyphen a hyphenated line of the fill ends with, drawn at its last item. Borrowed until the release. */
const ShapedString *text_run_measure_line_hyphen(const TextRunMeasure *m, TextRunLine line);

/* Item `i`'s glyphs, for the character kind only: the cluster it begins, in logical order, stored at `*glyphs`
   (borrowed until the release); zero glyphs for a character inside a cluster or a tab. */
size_t text_run_measure_item_glyphs(const TextRunMeasure *m, size_t i, const HarfBuzzGlyph **glyphs);

/* css-sizing-3 §2.1's max-content and min-content inline sizes, in CSS pixels, read through entries that assert
   the relation between them. */
CssPx text_run_measure_max_content(const TextRunMeasure *m);
CssPx text_run_measure_min_content(const TextRunMeasure *m);

#endif
