/* css-text-3 §4.1's white space processing and §5's line breaking, over core/layout/line_break.h's [UAX14]
   rules and the advances HarfBuzz shapes the run's characters to. See text_run.h for
   the two answers this produces, for why it is an accumulator, for why it collects before it measures, and for
   the one rule §4.1.2's trimming becomes once the lines are known. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/encoding/decode.h>
#include <unicode/ubidi.h>
#include <unicode/uchar.h>
#include <unicode/uscript.h>
#include <unicode/utf16.h>

#include "check.h"
#include "core/dom/element_language.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_font_selector.h"
#include "core/css/css_length.h"
#include "core/fonts/font_features.h"
#include "core/image/image_host.h"
#include "core/layout/layout_cost.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_tree.h"
#include "core/layout/line_break.h"
#include "core/layout/text_run.h"
#include "core/layout/layout_job.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* ---- the collection ----------------------------------------------------------------------------------------- */

void text_run_measure_init(TextRunMeasure *m)
{
    DCHECK(m != NULL, "a text run measurement was begun with nowhere to keep it");
    m->items = NULL;
    m->count = 0;
    m->capacity = 0;
    m->in_white_space_run = false;
    m->has_tab = false;
    m->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
    m->indent = (TextRunIndent){ .size = css_px(0.0) };
    m->actions = NULL;
    m->item_of_cp = NULL;
    m->ncps = 0;
    m->max_content = css_px(0.0);
    m->min_content = css_px(0.0);
    m->splits = false;
    m->atomic_sizes_differ = false;
    m->faces_of = NULL;
    memset(&m->faces, 0, sizeof m->faces);
    m->web_faces = NULL;
    m->finished = false;
    m->emoji = NULL;
    m->told = 0;
    m->scripts = NULL;
    m->levels = NULL;
    m->para_level = 0;
    m->shapes = NULL;
    m->nshapes = m->shapes_cap = m->shaped = 0;
    m->glyphs = NULL;
    m->nglyphs = m->glyphs_cap = 0;
    m->nsegs = 0;
    m->cut = NULL;
    m->prep = 0;
    m->cursor = 0;
    m->copied = 0;
    m->walk = 0;
    m->cps = NULL;
    m->classes = NULL;
    m->hyphens = NULL;
    m->nhyphens = m->hyphens_cap = 0;
    m->answered = false;
    m->released = false;
}

/* One item's storage, with every field of every kind written, so an edge never carries a stale code point a
   walk could measure as text; the accessors below refuse the fields of another kind. */
static TextRunItem *tr_append_item(TextRunMeasure *m, TextRunItemKind kind, lxb_dom_element_t *style)
{
    TextRunItem *it;

    if (m->count == m->capacity) {
        size_t capacity = m->capacity != 0 ? m->capacity * 2 : 32;
        LayoutJobCommit commit;
        TextRunItem *grown;

        layout_job_commit_begin(&commit, NULL, NULL);
        grown = lexbor_realloc(m->items, capacity * sizeof *grown);
        layout_job_commit_end(&commit);
        CHECK(grown != NULL, "out of memory collecting one inline formatting context's items for css-sizing-3 "
                             "§5.1's intrinsic inline sizes. The collection is the run's own text and its "
                             "boxes' edges and nothing more, so a failure here is the physical floor");
        m->items = grown;
        m->capacity = capacity;
    }
    it = &m->items[m->count++];
    it->kind = kind;
    it->style = style;
    it->cp = 0;
    it->face = FONT_ID_NONE;
    it->synthesis = (FontSynthesis){ false, false };
    it->advance = css_px(0.0);
    it->seg = TEXT_RUN_NO_SEG;
    it->level = 0;
    it->shape = TEXT_RUN_NO_SHAPE;
    it->glyph_lo = 0;
    it->glyph_n = 0;
    it->safe_before = false;
    it->wraps = false;
    memset(&it->breaks, 0, sizeof it->breaks);
    it->breaks.soft_hyphens = true;
    it->space = TEXT_RUN_SPACE_NONE;
    it->size[TEXT_RUN_SIZE_MIN_CONTENT] = css_px(0.0);
    it->size[TEXT_RUN_SIZE_MAX_CONTENT] = css_px(0.0);
    it->src = NULL;
    it->src_off = 0;
    it->src_len = 0;
    return it;
}

/* `m->faces`, the faces of `style`. */
static void tr_faces(TextRunMeasure *m, lxb_dom_element_t *style)
{
    if (m->faces_of == style) return;
    font_fallback_list_free(&m->faces);
    css_font_fallback_list(style, &m->faces);
    if (m->web_faces != NULL) css_font_selector_walk_free(m->web_faces);
    m->web_faces = css_font_selector_walk_open(style);
    m->faces_of = style;
}

static void tr_append(TextRunMeasure *m, uint32_t cp, TextRunText *t, uint32_t off, uint32_t len,
                      TextRunSpace space)
{
    lxb_dom_element_t *style = t->style;
    bool wraps = t->rules.wraps;
    TextRunItem *c = tr_append_item(m, TEXT_RUN_ITEM_CHAR, style);

    tr_faces(m, style);
    /* css-fonts-4 §5.2's load step for a character this run renders. A collapsible space is left out: Chrome
       153 requests no font for an element whose text is white space only. */
    if (m->web_faces != NULL && space != TEXT_RUN_SPACE_COLLAPSIBLE)
        css_font_selector_walk_character(m->web_faces, cp);
    c->cp = cp;
    if (cp == 0x0009) m->has_tab = true;
    c->face = font_matching_font_for_character(&m->faces, cp, &c->synthesis);
    if (!t->language_known && line_break_reads_language(cp)) {
        size_t n;
        const char *lang = element_style_locale(style, &n);

        t->breaks.language = (uint8_t)line_break_language(lang, n);
        t->language_known = true;
    }
    c->wraps = wraps;
    c->breaks = t->breaks;
    c->space = space;
    c->src = t->src;
    c->src_off = off;
    c->src_len = (uint8_t)len;
}

/* Whether this kind contributes a code point to [UAX14]: the partition `finish` sizes its arrays by, fills them
   by and asserts agreement over. An inline box edge is outside it (css-text-3 §5.5 "Line Breaking Details":
   "inline box boundaries do not introduce a forced line break or soft wrap opportunity in the flow"); a forced
   break and a break opportunity (HTML §15.3.4) and an atomic inline are inside it (see text_run.h). */
static bool tr_kind_has_code_point(TextRunItemKind kind)
{
    return kind == TEXT_RUN_ITEM_CHAR || kind == TEXT_RUN_ITEM_FORCED_BREAK ||
           kind == TEXT_RUN_ITEM_BREAK_OPPORTUNITY || kind == TEXT_RUN_ITEM_ATOMIC;
}

/* Whether this kind occupies a stored inline size on its line. It is not the complement of the partition above:
   an edge has a size and no code point, a forced break a code point and no size, an atomic inline both, and a
   character's width is css-values-4 §6.1.1's advance measure of its code point, read from the font rather than
   stored. The two questions cross, so they are two functions. */
static bool tr_kind_has_size(TextRunItemKind kind)
{
    return kind == TEXT_RUN_ITEM_EDGE || kind == TEXT_RUN_ITEM_ATOMIC || kind == TEXT_RUN_ITEM_FLOAT ||
           kind == TEXT_RUN_ITEM_PLACEHOLDER;
}

/* Whether this item ends css-text-3 §4.1.2 "Phase II: Trimming and Positioning"'s removal of "a sequence of
   collapsible spaces at the beginning of a line", and is kept where it ends a line: everything a line shows but
   a collapsible space. An atomic inline is and an edge is not: an inline box opened before a line's leading
   space leaves that space at the beginning of the line, while `<div> <img> a</div>` keeps the space between the
   image and the `a` and trims only the one before the image. */
static bool tr_item_is_kept(const TextRunItem *it)
{
    if (it->kind == TEXT_RUN_ITEM_ATOMIC) return true;
    return it->kind == TEXT_RUN_ITEM_CHAR && it->space != TEXT_RUN_SPACE_COLLAPSIBLE;
}

/* Whether this item is in the line's size where it ends the line: a kept item that does not hang (§4.1.2's
   `pre-wrap` sequence "at the end of a line", which "is not considered when measuring the line's contents for
   fit"). */
static bool tr_item_stops_trim(const TextRunItem *it)
{
    return tr_item_is_kept(it) && !(it->kind == TEXT_RUN_ITEM_CHAR && it->space == TEXT_RUN_SPACE_HANGS);
}

/* The fields of one kind, reached through a check of that kind. Every read of `cp`, `wraps`,
   `space` or `size` checks the kind first, through these or at the site (`tr_item_is_kept`,
   `tr_opportunity_enabled`, `text_run_measure_item_cp`), so a walk that lost track of the kind aborts at the
   read. */
static const TextRunItem *tr_char_at(const TextRunMeasure *m, size_t i)
{
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(m->items[i].kind == TEXT_RUN_ITEM_CHAR,
           "a TEXT item's fields were read from an item that is an inline box EDGE or a FORCED LINE BREAK. "
           "css-text-3 §5.5 \"Line Breaking Details\" makes all three different things at the same kind of "
           "position — an edge is a width and carries no code point, a forced break carries HTML §15.3.4's "
           "newline and no width, and only a character is measured by css-values-4 §6.1.1's advance measure — "
           "so this is a walk that stopped distinguishing them, and the value it would have read is a zero this "
           "component wrote or a code point no document contains rather than anything the document has");
    return &m->items[i];
}

static const TextRunItem *tr_sized_at(const TextRunMeasure *m, size_t i)
{
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(tr_kind_has_size(m->items[i].kind),
           "a STORED inline size was read from an item that is a CHARACTER or a FORCED LINE BREAK — a "
           "character's contribution is css-values-4 §6.1.1's advance measure of its own code point and a "
           "forced break's is nothing at all, which are two different quantities read two different ways. The "
           "two kinds that DO carry one are an inline box EDGE (css-sizing-3 §2.2's outer size at one boundary) "
           "and an ATOMIC INLINE (CSS 2 §8.1's whole margin box), and the per-line sum adds either at the "
           "position its item sits at");
    return &m->items[i];
}

/* One sized item's contribution under one of css-sizing-3 §2.1's two constraints. The basis is an operand a
   caller can get wrong silently (both members are a `CssPx` of the same box), so the one read of the array
   asserts it is one of the two the enum names. */
static CssPx tr_sized_px(const TextRunMeasure *m, size_t i, TextRunSizeBasis basis)
{
    DCHECK(basis == TEXT_RUN_SIZE_MIN_CONTENT || basis == TEXT_RUN_SIZE_MAX_CONTENT,
           "a line was summed under a css-sizing-3 §2.1 constraint that is neither of the two the section "
           "names. `TextRunSizeBasis` has exactly two members and indexes an item's two sizes, so a third "
           "value here reads past the pair and reports a line width out of whatever followed it in the "
           "item record");
    return tr_sized_at(m, i)->size[basis];
}

/* The code point [UAX14] is handed for this item. Separate from `tr_char_at` because the answer sets differ: an
   advance is asked only of a character, the break pass of a character, a forced break and an atomic inline. */
static uint32_t tr_code_point_at(const TextRunMeasure *m, size_t i)
{
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(tr_kind_has_code_point(m->items[i].kind),
           "a code point was read from an inline box EDGE, which is the one kind of the four that has none. "
           "css-text-3 §5.5 \"Line Breaking Details\" says an "
           "inline box boundary \"do[es] not introduce a forced line break or soft wrap opportunity in the "
           "flow\", so handing one to [UAX14] would create or forbid a break at exactly the position the "
           "sentence says to leave alone — and the code point it would hand over is the zero `tr_append_item` "
           "wrote, whose Line_Break class is CM");
    return m->items[i].cp;
}

void text_run_measure_add_box_edge(TextRunMeasure *m, lxb_dom_element_t *style, CssPx size)
{
    DCHECK(m != NULL && style != NULL,
           "an inline box edge was added with no accumulator or no element — css-sizing-3 §2.2's outer size is "
           "a fact about one box, so there is no edge without the box it belongs to");
    DCHECK(!m->finished,
           "an inline box edge was added to a measurement that has already produced its answers. "
           "text_run_measure_finish_begin closed the collection those answers are derived from, so this is one "
           "accumulator being used for two runs");
    {
        /* One number under both of css-sizing-3 §2.1's constraints, written here so no caller can state a
           second: css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes" resolves an edge's
           lengths identically for both ("For the min size properties, as well as for margins and paddings (and
           gutters), a cyclic percentage is resolved against zero for determining intrinsic size
           contributions"), and on a real line it is core/layout/intrinsic_size.h's `used_inline_box_edge_px`,
           one used value. */
        TextRunItem *it = tr_append_item(m, TEXT_RUN_ITEM_EDGE, style);

        it->size[TEXT_RUN_SIZE_MIN_CONTENT] = size;
        it->size[TEXT_RUN_SIZE_MAX_CONTENT] = size;
    }
    /* An edge does not close a collapsible white-space run: §4.1.1 collapses over the inline formatting context,
       "even one outside the boundary of the inline containing that space", so spaces either side of a box
       boundary collapse to one U+0020. */
}

void text_run_measure_add_float(TextRunMeasure *m, lxb_dom_element_t *style, CssPx max_content)
{
    TextRunItem *it;

    DCHECK(m != NULL && style != NULL && !m->finished,
           "a float was added with no accumulator, no element, or to a measurement already closed");
    DCHECK(max_content.px >= 0.0, "a float was added with a negative max-content contribution");
    /* The float is beside the line boxes, never on one: nothing in a min-content segment. It closes no
       collapsible white-space run, as an inline box edge does not. */
    it = tr_append_item(m, TEXT_RUN_ITEM_FLOAT, style);
    it->size[TEXT_RUN_SIZE_MIN_CONTENT] = css_px(0.0);
    it->size[TEXT_RUN_SIZE_MAX_CONTENT] = max_content;
    if (max_content.px != 0.0) m->atomic_sizes_differ = true;
    m->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
}

void text_run_measure_add_placeholder(TextRunMeasure *m, lxb_dom_element_t *style)
{
    DCHECK(m != NULL && style != NULL && !m->finished,
           "a placeholder was added with no accumulator, no element, or to a measurement already closed");
    (void)tr_append_item(m, TEXT_RUN_ITEM_PLACEHOLDER, style);
}

/* HTML §15.3.4's newline, as the one code point [UAX14] needs to decide it. css-text-3 §4 "White Space
   Processing & Control Characters": "in the case of HTML, newlines are normalized to line feed characters
   (U+000A) for representation in the DOM, so when an HTML document is represented as a DOM tree each line feed
   (U+000A) is treated as a segment break", and §5.5 "Line Breaking Details" makes a preserved segment break a
   forced line break. `display-outside: newline` declares that the box is one, so the code point comes from the
   declaration. A constant rather than an argument, so callers cannot give two answers to what a `br` is. */
#define TR_HTML_NEWLINE 0x000AU

/* A forced break at the current position, from a `br` or a preserved segment break: one item, one U+000A. */
static void tr_append_forced_break(TextRunMeasure *m, lxb_dom_element_t *style)
{
    TextRunItem *it = tr_append_item(m, TEXT_RUN_ITEM_FORCED_BREAK, style);

    it->cp = TR_HTML_NEWLINE;
    /* A forced break closes a collapsible white-space run: §4.1.1 step 4 collapses "any collapsible space
       immediately following another collapsible space", and a break between two spaces separates them. The
       choice is unobservable in the measurement: a forced break ends its line box, so a space beside it is at a
       line's edge, which §4.1.2 "Phase II: Trimming and Positioning" removes (as does §4.1.1 step 1, "any
       sequence of collapsible spaces and tabs immediately preceding or following a segment break is removed").
       The flag follows step 4's wording. */
    m->in_white_space_run = false;
    m->last_cp = TR_HTML_NEWLINE;
}

/* The element whose text a phrasing break is: its box-tree parent (text_run.h). */
static lxb_dom_element_t *tr_break_parent(const TextRunMeasure *m, lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent;

    DCHECK(m != NULL && el != NULL && !m->finished,
           "a phrasing break was added with no accumulator, no element, or to a measurement already closed");
    parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
    DCHECK(parent != NULL, "a phrasing break on a line has no box-tree parent");
    return parent;
}

void text_run_measure_add_forced_break(TextRunMeasure *m, lxb_dom_element_t *br)
{
    tr_append_forced_break(m, tr_break_parent(m, br));
    m->items[m->count - 1].src = lxb_dom_interface_node(br);
}

/* U+200B ZERO WIDTH SPACE, class ZW: LB7 `× ZW` forbids a break before it and LB8 `ZW SP* ÷` allows one after. It
   leaves css-text-3 §4.1.1's white space run open, so the spaces around a `wbr` collapse together as Chrome's do. */
#define TR_ZERO_WIDTH_SPACE 0x200BU

void text_run_measure_add_break_opportunity(TextRunMeasure *m, lxb_dom_element_t *wbr)
{
    TextRunItem *it = tr_append_item(m, TEXT_RUN_ITEM_BREAK_OPPORTUNITY, tr_break_parent(m, wbr));

    DCHECK(line_break_class_of(TR_ZERO_WIDTH_SPACE) == LB_CLASS_ZW,
           "U+200B's [UAX14] class is not ZW in core/layout/line_break_class.c, so LB8 no longer puts a `wbr`'s "
           "opportunity after it");
    it->cp = TR_ZERO_WIDTH_SPACE;
    it->src = lxb_dom_interface_node(wbr);
}

/* css-text-3 §5.5's atomic inline, as the one code point [UAX14] needs to decide its two boundaries: U+FFFC
   OBJECT REPLACEMENT CHARACTER has Line_Break class CB, and LB20 "Break before and after unresolved CB" is §5.5's
   "there is a soft wrap opportunity before and after each replaced element or other atomic inline" (text_run.h
   says why the rest of that sentence needs no rule and its named exception does). A constant for
   `TR_HTML_NEWLINE`'s reason. */
#define TR_OBJECT_REPLACEMENT 0xFFFCU

void text_run_measure_add_atomic(TextRunMeasure *m, lxb_dom_element_t *style, CssPx min_content,
                                 CssPx max_content)
{
    TextRunItem *it;

    DCHECK(m != NULL && style != NULL,
           "an atomic inline was added with no accumulator or no element. CSS 2.2 §10.8's step 1 takes \"the "
           "height of their margin box\" for exactly this box, and CSS 2.2 §9.4.2 puts that box's horizontal "
           "margins, borders and padding on the line — both are facts about ONE element, so there is no atomic "
           "inline without the box it is");
    DCHECK(!m->finished,
           "an atomic inline was added to a measurement that has already produced its answers. [UAX14] ran over "
           "the code points as they stood, so this is one accumulator being used for two runs");
    DCHECK(line_break_class_of(TR_OBJECT_REPLACEMENT) == LB_CLASS_CB,
           "U+FFFC OBJECT REPLACEMENT CHARACTER's [UAX14] Line_Break class is not CB in "
           "core/layout/line_break_class.c, so LB20 \"Break before and after unresolved CB\" no longer puts "
           "css-text-3 §5.5's soft wrap opportunity before and after this box. That sentence is what this item "
           "kind IS, and the code point is how it is expressed to the annex — a different class here means the "
           "generated table and this constant have come apart, and the run would break around an image "
           "according to whatever rule that other class reaches");
    /* The pair is ordered, which is what makes two adjacent `CssPx` arguments safe to take positionally:
       css-sizing-3 §2.1 "Auto Box Sizes" takes more soft wrap opportunities for min-content, so a transposed
       pair either trips this or is two equal numbers. A DCHECK rather than a refusal because both operands are
       this codebase's (core/layout/intrinsic_size.h's §5.2 contribution or core/layout/used_value.h's used
       width); §2.2's floor repairs a negative margin's inversion before either number arrives. */
    DCHECK(min_content.px <= max_content.px,
           "an atomic inline was added whose MIN-CONTENT contribution is WIDER than its max-content one. "
           "css-sizing-3 §2.1 \"Auto Box Sizes\" states the first over the same content with more soft wrap "
           "opportunities taken, and css-sizing-3 §2.2 \"Intrinsic Size Contributions\" repairs the one case "
           "that can invert them before a contribution leaves its producer — \"if the ideal max-content "
           "contribution would be smaller than the min-content contribution (e.g. due to the use of negative "
           "margins), the effective max-content contribution is floored by the min-content contribution\". So "
           "this is either a producer that skipped §2.2's floor or a caller that passed the pair in the other "
           "order, and the two arguments are the same type, so nothing else would have caught it");
    it = tr_append_item(m, TEXT_RUN_ITEM_ATOMIC, style);
    it->cp = TR_OBJECT_REPLACEMENT;
    it->size[TEXT_RUN_SIZE_MIN_CONTENT] = min_content;
    it->size[TEXT_RUN_SIZE_MAX_CONTENT] = max_content;
    /* A run holding an atomic with two sizes is an intrinsic measurement and cannot be filled (text_run.h's
       `atomic_sizes_differ`); recorded here because the fill asks once per placed box. The whole `CssPx` is
       compared, not only its example: core/css/css_length.h carries the environment facts a length is a joint
       function of, and two contributions derived from different facts are two answers even where this
       viewport makes their examples agree. */
    if (min_content.px != max_content.px || min_content.env != max_content.env ||
        min_content.realm != max_content.realm)
        m->atomic_sizes_differ = true;
    /* An atomic inline closes a collapsible white-space run, observably: it renders, so it separates the spaces
       on its sides under §4.1.1 step 4 ("any collapsible space immediately following another collapsible
       space"), and `<div>a <img> b</div>` keeps a space on each side of the image. */
    m->in_white_space_run = false;
    m->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
}

/* css-text-4 §6's four properties of `el`. `word-break: break-word` "has the same effect as word-break: normal and
   overflow-wrap: anywhere, regardless of the actual value of the overflow-wrap property" (§6.1). */
static LineBreakStyle tr_line_break_style(lxb_dom_element_t *el)
{
    CssKeyword line = css_computed_keyword(el, "line-break"), word = css_computed_keyword(el, "word-break");
    CssKeyword wrap = css_computed_keyword(el, "overflow-wrap");
    LineBreakStyle s;

    s.strictness = line == CSS_KEYWORD_LOOSE      ? LINE_BREAK_LOOSE
                   : line == CSS_KEYWORD_NORMAL   ? LINE_BREAK_NORMAL
                   : line == CSS_KEYWORD_STRICT   ? LINE_BREAK_STRICT
                   : line == CSS_KEYWORD_ANYWHERE ? LINE_BREAK_ANYWHERE
                                                  : LINE_BREAK_AUTO;
    s.word = word == CSS_KEYWORD_BREAK_ALL  ? WORD_BREAK_BREAK_ALL
             : word == CSS_KEYWORD_KEEP_ALL ? WORD_BREAK_KEEP_ALL
                                            : WORD_BREAK_NORMAL;
    s.overflow = wrap == CSS_KEYWORD_ANYWHERE || word == CSS_KEYWORD_BREAK_WORD ? OVERFLOW_WRAP_ANYWHERE
                 : wrap == CSS_KEYWORD_BREAK_WORD                               ? OVERFLOW_WRAP_BREAK_WORD
                                                                                : OVERFLOW_WRAP_NORMAL;
    s.language = LINE_BREAK_LANGUAGE_OTHER;
    s.soft_hyphens = !css_computed_keyword_is(el, "hyphens", CSS_KEYWORD_NONE);
    return s;
}

/* The node and supplied-character entries' shared tail: `white-space` asked once of `style`, and the bytes. */
static void tr_text_begin(TextRunMeasure *m, lxb_dom_element_t *style, const lxb_char_t *data, size_t len,
                          TextRunText *t)
{
    WhiteSpaceRules ws;

    DCHECK(!m->finished, "characters were added to a measurement that has already produced its two answers. "
                         "text_run_measure_finish_begin closed the collection those answers are derived from, "
                         "so this is one accumulator being used for two runs");
    /* `white-space` is asked once per node, not once per white-space character: asking only where a space
       appears would accept a `pre-wrap` run that happens to contain none, a correctness owed to the string
       rather than to this component. The value is a fact about the inline. */
    ws = white_space_rules(style);
    t->style = style;
    t->breaks = tr_line_break_style(style);
    t->language_known = false;
    t->rules = ws;
    t->transform = text_transform_of(style);
    /* An empty run (DOM §4.10's `data` may be the empty string) contributes nothing and leaves the collapsing
       state as it was, so a collapsible run split across it collapses as one run. */
    t->data = t->p = data;
    t->end = data == NULL ? NULL : data + len;
    t->src = NULL;
    t->units = 0;
}

void text_run_measure_text_begin(TextRunMeasure *m, const lxb_dom_node_t *text, TextRunText *t)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)text;

    DCHECK(m != NULL && text != NULL && t != NULL,
           "a text run was measured with no accumulator, no node or nowhere to hold it");
    DCHECK(text->type == LXB_DOM_NODE_TYPE_TEXT,
           "something that is not a TEXT node was handed to css-text-3 §4.1's white space processing. The rules "
           "are stated over character data, and CSS 2.2 §9.2's box generation makes an element a BOX rather "
           "than a run — a caller holding one is at the wrong arm of its own child walk");
    /* css-cascade-5 §1.1 "Module Interactions": "text nodes are treated as element children of their associated
       element"; §7.2 "Inheritance": "For a [DOM] tree with shadows, inheritance operates on the flattened
       element tree". So the run's computed values are its flat-tree parent's: a shadow host for a shadow root's
       child, and a slot or a `contents` element where css-display-3 §2.5 splices that parent out of the box
       tree. */
    tr_text_begin(m, box_tree_text_style(text), cd->data.data, cd->data.data == NULL ? 0 : cd->data.length,
                  t);
    t->src = text;
}

void text_run_measure_chars_begin(TextRunMeasure *m, lxb_dom_element_t *style, const lxb_char_t *data,
                                  size_t len, TextRunText *t)
{
    DCHECK(m != NULL && style != NULL && t != NULL && (data != NULL || len == 0),
           "supplied characters were measured with no accumulator, no style element, nowhere to hold them, or "
           "a length with no bytes");
    tr_text_begin(m, style, data, len, t);
}

bool text_run_measure_text_done(const TextRunText *t)
{
    DCHECK(t != NULL, "a text node's progress was asked about with no node held");
    return t->p == t->end;
}

/* One character of `t`'s text, whose source is the `len` code units at `off`. */
static void tr_text_character(TextRunMeasure *m, TextRunText *t, uint32_t cp, uint32_t off, uint32_t len)
{
    /* A page can put an unpaired surrogate in a Text node (`textContent = '\uD800'`), and fonts map scalar
       values only. The run holds Infra §4.7 "Strings"' conversion into a scalar value string ("replace any
       surrogates with U+FFFD"), as Blink's HarfBuzz path does (hb_buffer_add_utf16's replacement code point);
       Chrome for Testing 155.0.8059.84 measures `a\uDC00\uD800b` as `a\uFFFD\uFFFDb`. It stays one code unit
       of its source. Every code point past this line is a scalar value, which the font components assert. */
    if (cp >= 0xD800 && cp <= 0xDFFF) cp = 0xFFFD;
    switch (white_space_step(&t->rules, cp, &m->in_white_space_run)) {
    case WHITE_SPACE_FORCED_BREAK:
        /* The same item HTML §15.3.4's `br` adds; §4.1.1 step 1's removal of the spaces beside it is §4.1.2's
           trimming at the two line edges the break makes. */
        tr_append_forced_break(m, t->style);
        m->items[m->count - 1].src = t->src;
        m->items[m->count - 1].src_off = off;
        m->items[m->count - 1].src_len = (uint8_t)len;
        return;
    case WHITE_SPACE_SPACE:
        /* U+0020 is what every path through §4.1.1 leaves of a collapsed run; it carries the inline of the run's
           first character, the box css-text-3 §5.5 says controls the break it creates. A preserved tab stays one,
           for §4.1.2 to position. */
        tr_append(m, cp == 0x0009 && t->rules.space != TEXT_RUN_SPACE_COLLAPSIBLE ? 0x0009 : 0x0020, t, off, len,
                  t->rules.space);
        return;
    case WHITE_SPACE_COLLAPSED:
        return;
    case WHITE_SPACE_CHARACTER:
        break;
    }
    tr_append(m, cp, t, off, len, TEXT_RUN_SPACE_NONE);
}

void text_run_measure_text_step(TextRunMeasure *m, TextRunText *t)
{
    DCHECK(!m->finished && !text_run_measure_text_done(t),
           "a text node was stepped past its last character or into a closed measurement");
    if (t->transform.transform == CSS_KEYWORD_NONE) {
        uint32_t cp = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&t->p, t->end), off = t->units;
        /* DOM §4.10's offsets count UTF-16 code units, and a code point above U+FFFF is a surrogate pair. */
        uint32_t len = cp > 0xFFFF ? 2 : 1;

        /* Lexbor's decoder requires well-formed bytes, which a DOM string has: lexbor's parser replaces malformed
           input and quickjs's encoder emits the three-byte form even for an unpaired surrogate, which decodes to
           that code point. */
        DCHECK(cp != (uint32_t)LXB_ENCODING_DECODE_ERROR,
               "a DOM string held bytes that are not well-formed UTF-8. Lexbor's parser replaces malformed "
               "input and every other writer of character data in this engine goes through quickjs's own "
               "encoder, so a tree containing one was built by something that did neither");
        t->units += len;
        tr_text_character(m, t, cp, off, len);
        m->last_cp = cp;
    } else {
        CaseMapChar *c;
        size_t n, i;
        uint32_t units;

        t->p = t->data + text_transform_piece(&t->transform, t->data, (size_t)(t->end - t->data),
                                              (size_t)(t->p - t->data), m->last_cp, &c, &n, &units);
        for (i = 0; i < n; i++) {
            DCHECKF(c[i].len > 0 && c[i].len <= UINT8_MAX, "a case mapping made one character of %u code units",
                    c[i].len);
            tr_text_character(m, t, c[i].cp, t->units + c[i].off, c[i].len);
        }
        if (n > 0) m->last_cp = c[n - 1].cp;
        t->units += units;
        free(c);
    }
}

/* ---- the measurement ---------------------------------------------------------------------------------------- */

/* css-text-3 §4.1.2's preserved tab at `pos` along its line: "each preserved tab is rendered as a horizontal shift
   that lines up the start edge of the next glyph with the next tab stop. If this distance is less than 0.5ch,
   then the subsequent tab stop is used instead. Tab stops occur at points that are multiples of the tab size";
   "if the tab size is zero, preserved tabs are not rendered". §4.2 makes a `<number>` tab size "a multiple of the
   advance width of the space character (U+0020) of the nearest block container ancestor".
   NAMED RESIDUAL. Not covered: §4.1.2 measures stops "from the starting content edge" of that block container,
   and this measures them from the line box's start, which is that edge only for a line no float shortens.
   Next diff builds: the line's offset from the content edge as an operand of the prefix sum. Absence shows as a
   tab on a float-shortened `pre` line landing one stop off Chrome's. */
static CssPx tr_tab_advance(lxb_dom_element_t *style, CssPx pos)
{
    CssTabSize ts = css_computed_tab_size(style);
    lxb_dom_element_t *container = style;
    CssPx size, half_ch, args[3];
    double stop;

    while (container != NULL && !block_flow_display_is_block_container(css_computed_display(container)))
        container = css_parent_element(container);
    DCHECK(container != NULL,
           "a preserved tab has no block container ancestor. Text is laid out in an inline formatting context, "
           "which CSS 2.2 §9.4.2 says a block container establishes, so the walk up from its inline box ends at "
           "one");
    if (ts.is_number) {
        FontFallbackList faces;
        FontId space;

        css_font_fallback_list(container, &faces);
        space = font_matching_font_for_character(&faces, 0x20, NULL);
        font_fallback_list_free(&faces);
        /* §4.2's advance is "including its associated letter-spacing and word-spacing". */
        size = css_px_add(css_font_advance_measure_px(container, space, 0x0020),
                          css_px_add(css_letter_spacing_px(container), css_word_spacing_px(container)));
        size = css_px_scale(size, ts.number);
    } else {
        size = ts.px;
    }
    if (size.px <= 0.0) return css_px(0.0);
    half_ch = css_px_scale(css_font_ch_px(style), 0.5);
    stop = (floor(pos.px / size.px) + 1.0) * size.px;
    if (stop - pos.px < half_ch.px) stop += size.px;
    args[0] = pos;
    args[1] = size;
    args[2] = half_ch;
    return css_px_atom("css-text-3 tab stop", args, 3, stop - pos.px);
}

/* The code points HarfBuzz is handed for the characters `[from, to)`: those, with up to
   HARFBUZZ_SHAPER_CONTEXT code points of the run's other code-point-bearing items on each side as context, as
   Blink hands HarfBuzz the whole inline formatting context's text. `*start` is where `from` lands. The buffer
   is newly allocated and the caller frees it. */
static uint32_t *tr_shape_text(const TextRunMeasure *m, size_t from, size_t to, size_t *start, size_t *n)
{
    uint32_t *t = lexbor_malloc((to - from + 2 * HARFBUZZ_SHAPER_CONTEXT) * sizeof *t);
    size_t i, k = 0, pre = 0;

    CHECK(t != NULL, "out of memory gathering one shape run's text for HarfBuzz");
    for (i = from; i > 0 && pre < HARFBUZZ_SHAPER_CONTEXT; i--)
        if (tr_kind_has_code_point(m->items[i - 1].kind)) pre++;
    for (; i < from; i++)
        if (tr_kind_has_code_point(m->items[i].kind)) t[k++] = tr_code_point_at(m, i);
    *start = k;
    for (i = from; i < to; i++) t[k++] = tr_char_at(m, i)->cp;
    for (i = to; i < m->count && k < *start + (to - from) + HARFBUZZ_SHAPER_CONTEXT; i++)
        if (tr_kind_has_code_point(m->items[i].kind)) t[k++] = tr_code_point_at(m, i);
    *n = k;
    return t;
}

/* The size shape run `r` is set at. */
static CssPx tr_font_size(const TextRunMeasure *m, const TextRunShapeRun *r)
{
    CssPx size = css_font_size_px(m->items[r->lo].style);

    if (!r->caps.synthetic || size.px == 0.0) return size;
    return css_px_scale(size, small_caps_font_size(size.px) / size.px);
}

/* Shape run `r`'s characters `[from, to)`, HarfBuzz's glyphs stored at `*g` (freed by the caller). The run's
   element supplies the size and the features. */
static size_t tr_shape(const TextRunMeasure *m, const TextRunShapeRun *r, size_t from, size_t to,
                       HarfBuzzGlyph **g, size_t *start)
{
    lxb_dom_element_t *style = m->items[r->lo].style;
    HarfBuzzShapeRequest q;
    hb_feature_t *features;
    ThreadWorkSpan span;
    uint32_t *text;
    size_t n, len;

    if (!css_computed_keyword_is(style, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
        DFAIL("a text run was shaped in a vertical `writing-mode`. css-writing-modes-4 §5.1 \"Orienting Text: "
              "the text-orientation property\" decides which characters are typeset upright, and those are "
              "shaped in HarfBuzz's vertical direction with 'vmtx' advances: build that orientation segmentation "
              "(Blink's RunSegmenter orientation dimension) and HB_DIRECTION_TTB runs");
    q.face = r->face;
    q.font_size_px = tr_font_size(m, r).px;
    q.script = r->script;
    q.rtl = r->rtl;
    q.features = features = font_features_of(style, r->caps.feature, &q.feature_count);
    q.map = r->caps.map;
    q.case_locale = "";
    if (q.map != SMALL_CAPS_KEEP_CASE) {
        const char *lang = element_style_locale(style, &len);

        q.case_locale = case_map_locale(lang, len);
    }
    text = tr_shape_text(m, from, to, start, &len);
    thread_work_begin(&span);
    n = harfbuzz_shaper_shape(&q, text, len, *start, to - from, g);
    thread_work_end(&span, THREAD_WORK_TEXT_SHAPE, to - from);
    thread_work_charge(THREAD_WORK_TEXT_SHAPE, to - from);
    free(text);
    lexbor_free(features);
    return n;
}

/* The `n` glyphs at `g` after the measurement's others; answers where they begin. */
static size_t tr_append_glyphs(TextRunMeasure *m, const HarfBuzzGlyph *g, size_t n)
{
    size_t lo = m->nglyphs;

    if (lo + n > m->glyphs_cap) {
        size_t cap = m->glyphs_cap ? m->glyphs_cap : 64;
        HarfBuzzGlyph *grown;

        while (cap < lo + n) cap *= 2;
        grown = lexbor_realloc(m->glyphs, cap * sizeof *grown);
        CHECK(grown != NULL, "out of memory holding one text run's shaped glyphs");
        m->glyphs = grown;
        m->glyphs_cap = cap;
    }
    memcpy(m->glyphs + lo, g, n * sizeof *g);
    m->nglyphs += n;
    return lo;
}

/* The scripts css-text-4 §8.2.1 "Cursive Scripts" keeps letter spacing out of, as Chrome 159 lists them (Chromium
   159.0.8154.112 third_party/blink/renderer/platform/fonts/shaping/shape_result.cc's IsCursiveScript). */
static bool tr_script_is_cursive(UScriptCode script)
{
    return script == USCRIPT_ARABIC || script == USCRIPT_HANIFI_ROHINGYA || script == USCRIPT_MANDAIC ||
           script == USCRIPT_MONGOLIAN || script == USCRIPT_NKO || script == USCRIPT_PHAGS_PA ||
           script == USCRIPT_SYRIAC;
}

/* `advance` with the spacing after the typographic character unit that begins with `c`: css-text-4 §8.1's after a
   word separator, and §8.2's after every unit but a default-ignorable one, "zero-width" to Blink's
   ShapeResultSpacing::ComputeSpacing. */
static CssPx tr_add_spacing(const TextRunItem *c, UScriptCode script, CssPx advance)
{
    CssPx letter = css_letter_spacing_px(c->style), word = css_word_spacing_px(c->style);
    bool separator = c->cp == 0x0020 || c->cp == 0x00A0;

    if ((letter.px != 0.0 || letter.env != CSS_ENV_NONE) && (separator || !tr_script_is_cursive(script)) &&
        !u_hasBinaryProperty((UChar32)c->cp, UCHAR_DEFAULT_IGNORABLE_CODE_POINT))
        advance = css_px_add(advance, letter);
    if (separator && (word.px != 0.0 || word.env != CSS_ENV_NONE)) advance = css_px_add(advance, word);
    return advance;
}

/* The advance of the cluster that begins with `c`: HarfBuzz's 16.16 pixels at its element's size, with the size's own
   form, and its spacing. */
static CssPx tr_cluster_advance(const TextRunItem *c, UScriptCode script, int64_t units)
{
    CssPx size = css_font_size_px(c->style);

    return tr_add_spacing(c, script,
                          size.px == 0.0 ? css_px(0.0) : css_px_scale(size, ((double)units / 65536.0) / size.px));
}

/* The last line-end reshape: shape run `shape`'s characters `[from, cut)` reshaped alone, one advance per
   character. A cache over the items, which do not change once collected, so it lives as long as they do. */
typedef struct TrCut {
    size_t shape, from, cut;
    CssPx *adv;
    size_t cap;
} TrCut;

/* Shape run `r`'s last boundary at or before `cut` that it may be cut at without reshaping. */
static size_t tr_prev_safe(const TextRunMeasure *m, const TextRunShapeRun *r, size_t cut)
{
    size_t q = cut;

    while (q > r->lo && !m->items[q].safe_before) q--;
    return q;
}

/* Character `p`'s advance in `[from, cut)` reshaped alone, through the cache. */
static CssPx tr_cut_advance(const TextRunMeasure *m, uint32_t shape, size_t from, size_t cut, size_t p)
{
    TrCut *c = m->cut;

    DCHECK(c != NULL && from <= p && p < cut, "a line-end reshape was read outside the range it reshapes");
    if (c->adv == NULL || c->shape != shape || c->from != from || c->cut != cut) {
        const TextRunShapeRun *r = &m->shapes[shape];
        HarfBuzzGlyph *g;
        size_t n, start, j, i;

        if (c->cap < cut - from) {
            free(c->adv);
            c->cap = cut - from;
            c->adv = lexbor_malloc(c->cap * sizeof *c->adv);
            CHECK(c->adv != NULL, "out of memory holding one line end's reshaped advances");
        }
        for (i = from; i < cut; i++) c->adv[i - from] = css_px(0.0);
        n = tr_shape(m, r, from, cut, &g, &start);
        for (j = 0; j < n;) {
            size_t at = from + (g[j].cluster - start);
            int64_t units = 0;
            uint32_t cl = g[j].cluster;

            for (; j < n && g[j].cluster == cl; j++) units += g[j].x_advance;
            c->adv[at - from] = tr_cluster_advance(&m->items[at], r->script, units);
        }
        free(g);
        c->shape = shape;
        c->from = from;
        c->cut = cut;
    }
    return c->adv[p - from];
}

/* Character `p`'s advance on a line that cuts its item run before item `cut`: the whole shape run's answer,
   unless `cut` falls inside the shape run past its last safe boundary before `p`, where the run is reshaped
   from that boundary to `cut`. `*settled` is whether the answer stands however far the line grows. */
static CssPx tr_advance(const TextRunMeasure *m, size_t p, size_t cut, bool *settled)
{
    const TextRunItem *c = tr_char_at(m, p);
    const TextRunShapeRun *r;
    size_t ps;

    DCHECKF(c->shape != TEXT_RUN_NO_SHAPE && p < cut,
            "item %zu's shaped advance was read with the line cut before item %zu, or for a tab, which no shape "
            "run holds", p, cut);
    r = &m->shapes[c->shape];
    *settled = true;
    if (cut >= r->hi) return c->advance;
    ps = tr_prev_safe(m, r, cut);
    if (p < ps) return c->advance;
    *settled = false;
    return tr_cut_advance(m, c->shape, ps, cut, p);
}

/* A shaping run's inline size, as real Chrome snaps it: Chromium 0842759f
   third_party/blink/renderer/core/layout/inline/line_breaker.cc sets an item's inline size to its shape
   result's SnappedWidth(), which platform/fonts/shaping/shape_result.h defines as
   `LayoutUnit::FromFloatCeil(width_)`, the advances' sum rounded up to the next 1/64 px. */
static double tr_snapped_px(double width)
{
    return ceil(width * 64.0) / 64.0;
}

static CssPx tr_snapped_width(CssPx width)
{
    /* The snap only rounds up, by less than 1/64 px: `width <= ceil(64 * width) / 64 < width + 1/64`. */
    return css_px_atom_enclosed("Blink ShapeResult::SnappedWidth: ceil(width * 64) / 64", width, 0.0, 1.0 / 64.0,
                                tr_snapped_px(width.px));
}

static void tr_end_open(TextRunLineEnd *e, size_t lo)
{
    css_px_sum_init(&e->closed);
    css_px_sum_init(&e->run);
    e->run_seg = TEXT_RUN_NO_SEG;
    e->pend_lo = e->end = lo;
}

/* The open run's advances that can no longer change, given a cut before `end`, join `run` in order. */
static void tr_end_settle(const TextRunMeasure *m, TextRunLineEnd *e, size_t end)
{
    while (e->pend_lo < e->end) {
        bool settled;
        CssPx a = tr_advance(m, e->pend_lo, end, &settled);

        if (!settled) return;
        css_px_sum_add(&e->run, a);
        e->pend_lo++;
    }
}

/* The open run's unsettled advances, read with the line cut before `end`. */
static CssPx tr_end_pending(const TextRunMeasure *m, const TextRunLineEnd *e, size_t end)
{
    CssPxSum s;
    size_t p;
    bool settled;

    css_px_sum_init(&s);
    for (p = e->pend_lo; p < e->end; p++) css_px_sum_add(&s, tr_advance(m, p, end, &settled));
    return css_px_sum_value(&s);
}

/* The open run ends: its advances are read with the line cut where it stands and its width is snapped once. */
static void tr_end_close(const TextRunMeasure *m, TextRunLineEnd *e)
{
    if (e->run_seg != TEXT_RUN_NO_SEG) {
        css_px_sum_add(&e->run, tr_end_pending(m, e, e->end));
        css_px_sum_add(&e->closed, tr_snapped_width(css_px_sum_value(&e->run)));
        css_px_sum_init(&e->run);
        e->run_seg = TEXT_RUN_NO_SEG;
    }
    e->pend_lo = e->end;
}

/* Character `i` joins the open run, or opens one in another item run. A preserved tab is an item run of its own, whose tab
   stop is measured from where the snapped run before it ends. */
static void tr_end_add_char(const TextRunMeasure *m, TextRunLineEnd *e, size_t i)
{
    const TextRunItem *c = tr_char_at(m, i);

    if (c->cp == 0x0009) {
        tr_end_close(m, e);
        css_px_sum_add(&e->closed, tr_snapped_width(tr_tab_advance(c->style, css_px_sum_value(&e->closed))));
        e->pend_lo = e->end = i + 1;
        return;
    }
    if (e->run_seg != c->seg) {
        tr_end_close(m, e);
        e->run_seg = c->seg;
        e->pend_lo = e->end = i;
    }
    DCHECKF(e->end == i, "item %zu joined a shaping run that ends at item %zu, so a character between them is "
            "on the line and in no run", i, e->end);
    e->end = i + 1;
    tr_end_settle(m, e, i + 1);
}

/* Where the open run stands if it continues past the end of the sum: unsnapped, with its advances read with
   the line cut before `kend`. */
static CssPx tr_end_offset(const TextRunMeasure *m, const TextRunLineEnd *e, size_t kend)
{
    return css_px_add(css_px_add(css_px_sum_value(&e->closed), css_px_sum_value(&e->run)),
                      tr_end_pending(m, e, kend));
}

/* The sum's inline size with its open run ending where the sum does, on a line that ends before item `cut`.
   The cut is the line's end and not the sum's: Blink shapes a line up to its break and then removes the
   trailing spaces' advances, so a character keeps the kerning it forms with a space the line trims. */
static CssPx tr_end_size(const TextRunMeasure *m, const TextRunLineEnd *e, size_t cut)
{
    if (e->run_seg == TEXT_RUN_NO_SEG) return css_px_sum_value(&e->closed);
    return css_px_add(css_px_sum_value(&e->closed),
                      tr_snapped_width(css_px_add(css_px_sum_value(&e->run), tr_end_pending(m, e, cut))));
}

/* `tr_end_offset` as a number alone, which interns no form. */
static double tr_end_offset_px(const TextRunMeasure *m, const TextRunLineEnd *e, size_t kend)
{
    return e->closed.v.px + e->run.v.px + tr_end_pending(m, e, kend).px;
}

/* `tr_end_size` as a number alone, for a comparison that interns no form. */
static double tr_end_size_px(const TextRunMeasure *m, const TextRunLineEnd *e, size_t cut)
{
    if (e->run_seg == TEXT_RUN_NO_SEG) return e->closed.v.px;
    return e->closed.v.px + tr_snapped_px(e->run.v.px + tr_end_pending(m, e, cut).px);
}

/* Whether item boundary `at` stands after a forced line break, the edges, floats and placeholders between them aside. */
static bool tr_after_forced_break(const TextRunMeasure *m, size_t at)
{
    const TextRunItem *last;
    LineBreakClass c;

    while (at > 0 && !tr_kind_has_code_point(m->items[at - 1].kind)) at--;
    if (at == 0) return false;
    last = &m->items[at - 1];
    c = line_break_class_of(last->cp);
    return last->kind == TEXT_RUN_ITEM_FORCED_BREAK ||
           (last->kind == TEXT_RUN_ITEM_CHAR && (c == LB_CLASS_BK || c == LB_CLASS_NL));
}

/* css-text-4 §9.1 "First Line Indentation: the text-indent property"'s space before the line that opens at item `lo`:
   on "the first formatted line of a block container", with `each-line` also on "each line after a forced line break
   (but not lines after a soft wrap break)", and `hanging` "Inverts which lines are affected". */
static CssPx tr_line_indent(const TextRunMeasure *m, size_t lo)
{
    const TextRunIndent *t = &m->indent;
    bool affected = lo == 0 && t->first;

    if (t->size.px == 0.0 && t->size.env == CSS_ENV_NONE) return t->size;
    if (t->each_line && lo > 0) affected = tr_after_forced_break(m, lo);
    return affected != t->hanging ? t->size : css_px(0.0);
}

/* The indent is "a margin applied to the start edge of the line box", so every size and position on the line has it. */
static void tr_line_sum_open_at(TextRunLineSum *s, size_t lo, CssPx indent)
{
    s->lo = lo;
    s->at = lo;
    s->content = false;
    tr_end_open(&s->sum, lo);
    css_px_sum_add(&s->sum.closed, indent);
    s->hung = s->sum;
    s->size = s->sum;
}

static void tr_line_sum_open(const TextRunMeasure *m, TextRunLineSum *s, size_t lo)
{
    tr_line_sum_open_at(s, lo, tr_line_indent(m, lo));
}

/* Add item `s->at` to the line. A sized item closes the open run and is summed wherever it lands; a forced
   break or a break opportunity closes it and adds nothing. A collapsible space before the first kept item is §4.1.2's leading removal.
   A character after the last kept one is summed into `sum` alone, because §4.1.2 removes it from this line and
   keeps it if content follows, where a preserved tab is positioned against everything before it; a hanging
   space after the last item of the line's size is in `sum` and `hung` and not in `size`, for the same reason. */
static void tr_line_sum_add(const TextRunMeasure *m, TextRunLineSum *s, TextRunSizeBasis basis)
{
    size_t i = s->at++;
    const TextRunItem *it;

    DCHECK(i < m->count, "a line was summed past the end of the collected run");
    it = &m->items[i];
    if (tr_kind_has_size(it->kind)) {
        CssPx px = tr_sized_px(m, i, basis);

        tr_end_close(m, &s->sum);
        css_px_sum_add(&s->sum.closed, px);
        if (tr_item_stops_trim(it)) {
            s->hung = s->sum;
            s->size = s->sum;
            s->content = true;
        } else {
            tr_end_close(m, &s->hung);
            css_px_sum_add(&s->hung.closed, px);
            tr_end_close(m, &s->size);
            css_px_sum_add(&s->size.closed, px);
        }
        return;
    }
    if (it->kind == TEXT_RUN_ITEM_FORCED_BREAK || it->kind == TEXT_RUN_ITEM_BREAK_OPPORTUNITY) {
        tr_end_close(m, &s->sum);
        tr_end_close(m, &s->hung);
        tr_end_close(m, &s->size);
        return;
    }
    if (!tr_item_is_kept(it) && !s->content) return;
    tr_end_add_char(m, &s->sum, i);
    if (tr_item_is_kept(it)) {
        s->hung = s->sum;
        s->content = true;
    }
    if (tr_item_stops_trim(it)) s->size = s->sum;
}

/* Sum the line forward to item boundary `at`. */
static void tr_line_sum_to(const TextRunMeasure *m, TextRunLineSum *s, size_t at, TextRunSizeBasis basis)
{
    DCHECK(s->at <= at && at <= m->count, "a line was summed to a boundary behind it or past the run's end");
    while (s->at < at) tr_line_sum_add(m, s, basis);
}

/* The line `[s->lo, s->at)`'s inline size: css-text-3 §4.1.2's trailing removal is applied and its hanging
   spaces are left out, which is the size a line is fitted, aligned and min-content-measured by. */
static CssPx tr_line_sum_size(const TextRunMeasure *m, const TextRunLineSum *s)
{
    return tr_end_size(m, &s->size, s->at);
}

/* The same line with its hanging spaces in: the size of a line a forced break or the end of the text ends,
   where §4.1.2 hangs a `pre-wrap` sequence conditionally and css-text-3 §8.2 "Hanging Punctuation: the
   hanging-punctuation property" says such glyphs "are taken into account for max-content sizes". */
static CssPx tr_line_sum_hung_size(const TextRunMeasure *m, const TextRunLineSum *s)
{
    return tr_end_size(m, &s->hung, s->at);
}

/* How far along line `[lo, hi)` item `upto` begins: the sum of the sizes and advances of `[lo, upto)`, less
   css-text-3 §4.1.2 "Phase II: Trimming and Positioning"'s ends ("a sequence of collapsible spaces at the
   beginning of a line is removed", "a sequence of collapsible spaces at the end of a line is removed"). It is
   the line sum taken to `upto`; past the line's last kept item it is where that item ends. A hanging space is
   kept, so it has a position past the line's size. A position inside a shaping run that continues on the line
   is unsnapped, with its advances read as the line cuts them. `upto == hi` is where the line's last kept item ends
   (a fragment's far edge), which is the line's size unless spaces hang there. */
/* One past the line `[lo, hi)`'s last kept item, or `lo`: where §4.1.2's trailing removal begins. */
static size_t tr_line_keep_hi(const TextRunMeasure *m, size_t lo, size_t hi)
{
    size_t i;

    for (i = hi; i > lo; i--)
        if (tr_item_is_kept(&m->items[i - 1])) return i;
    return lo;
}

/* The prefix `s`, summed over `[lo, s->at)` of the line `[lo, hi)`, as an offset: an item run still open at
   `s->at` is unsnapped, one that ends there snapped. `*raw` is the same prefix with its open run unsnapped
   wherever it ends. */
static CssPx tr_line_prefix_of(const TextRunMeasure *m, const TextRunLineSum *s, size_t keep_hi, size_t hi,
                               CssPx *raw)
{
    size_t upto = s->at;
    bool continues;

    if (upto > keep_hi) return *raw = tr_end_size(m, &s->hung, hi);
    *raw = tr_end_offset(m, &s->sum, hi);
    continues = upto < keep_hi && m->items[upto].kind == TEXT_RUN_ITEM_CHAR && m->items[upto].cp != 0x0009 &&
                m->items[upto].seg == s->sum.run_seg;
    return continues ? *raw : tr_end_size(m, &s->sum, hi);
}

static CssPx tr_line_prefix(const TextRunMeasure *m, size_t lo, size_t hi, size_t upto,
                            TextRunSizeBasis basis)
{
    TextRunLineSum s;
    CssPx raw;

    DCHECK(lo <= hi && hi <= m->count, "a line was measured over a range that is not inside the collected run");
    DCHECK(lo <= upto && upto <= hi,
           "css-text-3 §4.1.2's per-line sum was asked for a prefix that ends outside the line it is a prefix "
           "of. The trim range is the line's, so a bound past `hi` would sum items §4.1.2 never looked at and "
           "a bound before `lo` would sum a negative span");
    tr_line_sum_open(m, &s, lo);
    tr_line_sum_to(m, &s, upto, basis);
    return tr_line_prefix_of(m, &s, tr_line_keep_hi(m, lo, hi), hi, &raw);
}

/* One line's inline size, summed from its start: what CSS 2.2 §9.4.2's distribution compares against an
   available width. */
static CssPx tr_line_size(const TextRunMeasure *m, size_t lo, size_t hi, TextRunSizeBasis basis)
{
    TextRunLineSum s;

    DCHECK(lo <= hi && hi <= m->count, "a line was measured over a range that is not inside the collected run");
    tr_line_sum_open(m, &s, lo);
    tr_line_sum_to(m, &s, hi, basis);
    return tr_line_sum_size(m, &s);
}

/* Whether the soft wrap opportunity at a boundary is enabled. css-text-3 §5.5 "Line Breaking Details" has two
   cases:
     "For soft wrap opportunities created by characters that disappear at the line break (e.g. U+0020 SPACE),
      properties on the box directly containing that character control the line breaking at that opportunity."
      [UAX14] LB18 `SP ÷` puts the opportunity after the space, so the space to the left is that character.
     "For soft wrap opportunities defined by the boundary between two characters …, the white-space property on
      the nearest common ancestor of the two characters controls breaking." The walk below answers this one. */

/* The nearest common ancestor of the two inline boxes a boundary falls between: the element css-text-3 §5.5
   hands the decision to for "soft wrap opportunities defined by the boundary between two characters or atomic
   inlines". It is a walk per boundary, not a field per character, because the question is about a pair.
   The answer is an element by the caller's contract: CSS 2.2 §9.4.2 establishes one inline formatting context
   with "a block container box", one element containing both; a Document, a fragment or no common ancestor
   means two contexts were accumulated through one measurement. */
static lxb_dom_element_t *tr_nearest_common_ancestor(lxb_dom_element_t *a, lxb_dom_element_t *b)
{
    lxb_dom_node_t *x, *y;

    DCHECK(a != NULL && b != NULL,
           "css-text-3 §5.5's nearest common ancestor was asked for with one of the two inline boxes missing. "
           "Every character this accumulator collects carries the element whose computed properties it has, "
           "written by `tr_append`, so a NULL here is a collection entry that was never filled");
    if (a == b) return a;
    for (x = lxb_dom_interface_node(a); x != NULL; x = flat_tree_parent(x))
        for (y = lxb_dom_interface_node(b); y != NULL; y = flat_tree_parent(y))
            if (x == y) {
                DCHECK(x->type == LXB_DOM_NODE_TYPE_ELEMENT,
                       "css-text-3 §5.5's nearest common ancestor of two characters in ONE inline formatting "
                       "context is not an ELEMENT. CSS 2.2 §9.4.2 establishes that context with \"a block "
                       "container box\", which is one element containing both characters — so a Document or a "
                       "fragment here means two formatting contexts were accumulated through one measurement, "
                       "and every boundary between them is a break decided over text that shares no line");
                return lxb_dom_interface_element(x);
            }
    DFAIL("two characters of ONE inline formatting context have NO common ancestor, so they are in different "
          "trees. css-text-3 §5.5 gives a boundary between two characters to \"the white-space property on the "
          "nearest common ancestor\", and there is none to read — which is not a missing capability but the "
          "accumulator's contract broken by its caller: core/layout/text_run.h states that the nodes of ONE "
          "formatting context are added in document order, and a node from a second tree cannot be in that "
          "order. Find the walk that added it");
    return a;
}

/* Neither side of an opportunity is a forced break, by [UAX14]: HTML §15.3.4's newline is U+000A, class LF,
   and LB6 `× ( BK | CR | LF | NL )` prohibits the boundary before it while LB5 `LF !` makes the one after
   mandatory. So a break item's `wraps` and `space` are never read, and
   `text_run_measure_add_forced_break` does not compute them.
   An atomic inline can be on either side, by §5.5's own wording ("the boundary between two characters or
   atomic inlines"), so a `white-space: nowrap` ancestor suppresses an opportunity beside an image as beside a
   letter. It is never §5.5's first case ("characters that disappear at the line break"), since it renders, so
   that arm asks only about a collapsible space. */
static bool tr_opportunity_enabled(const TextRunMeasure *m, size_t left_item, size_t right_item)
{
    const TextRunItem *left, *right;
    lxb_dom_element_t *nca;
    bool wraps;

    DCHECK(left_item < m->count && right_item < m->count,
           "css-text-3 §5.5's soft wrap opportunity was asked about an item past the end of the collected run");
    left = &m->items[left_item];
    right = &m->items[right_item];
    /* A `wbr`'s own, which no `white-space` disables (text_run.h). */
    if (left->kind == TEXT_RUN_ITEM_BREAK_OPPORTUNITY) return true;
    DCHECK((left->kind == TEXT_RUN_ITEM_CHAR || left->kind == TEXT_RUN_ITEM_ATOMIC) &&
               (right->kind == TEXT_RUN_ITEM_CHAR || right->kind == TEXT_RUN_ITEM_ATOMIC),
           "css-text-3 §5.5's soft wrap opportunity was asked about a boundary one of whose sides is an inline "
           "box EDGE or a FORCED LINE BREAK. §5.5 states the question over \"two characters or atomic inlines\" "
           "and neither other kind can be a side of one: an edge contributes no code point at all, so [UAX14] "
           "never decided a boundary at it, and a forced break is a U+000A that LB6 makes PROHIBITED before and "
           "LB5 makes MANDATORY after — so a boundary touching one is never an OPPORTUNITY and this function is "
           "unreachable for it");
    DCHECK(right->kind != TEXT_RUN_ITEM_CHAR || right->space != TEXT_RUN_SPACE_COLLAPSIBLE,
           "[UAX14] LB7 \"do not break before spaces or zero width space\" was asked to allow a break before a "
           "collapsible space. core/layout/line_break.c returns PROHIBITED there unconditionally, so this is "
           "the rule chain and this file disagreeing about which side of a space the opportunity is on");
    /* §5.5's first case, about one character: "properties on the box directly containing that character
       control the line breaking at that opportunity." */
    if (left->kind == TEXT_RUN_ITEM_CHAR && left->space == TEXT_RUN_SPACE_COLLAPSIBLE) return left->wraps;
    /* A `pre-wrap` or `break-spaces` space's opportunity is §3's own, made by that value on that character, so
       the same box controls it. */
    if (left->kind == TEXT_RUN_ITEM_CHAR &&
        (left->space == TEXT_RUN_SPACE_HANGS || left->space == TEXT_RUN_SPACE_BREAKS))
        return left->wraps;
    nca = tr_nearest_common_ancestor(left->style, right->style);
    wraps = white_space_rules(nca).wraps;
    /* Where both characters are in one inline box, that box is the nearest common ancestor, so this fresh read
       of `white-space` must equal the flag `tr_append` recorded at collection; a disagreement is a per-flow
       computed value read outside the flow that collected it, which would silently move a break. It is asked
       only of a character, the one kind `tr_append` records a flag for: an atomic's `wraps` is the false
       `tr_append_item` wrote, and an atomic is never its boundary's nearest common ancestor because
       core/layout/line_box.c does not descend into one. */
    DCHECK(left->kind != TEXT_RUN_ITEM_CHAR || nca != left->style || wraps == left->wraps,
           "css-text-3 §5's `white-space` read for one element answered differently at collection time and at "
           "measurement time. The characters of an inline formatting context are collected and then measured "
           "within one flow, so the cascade cannot have changed between them; this is a computed value being "
           "read against a different flow's DOM than the one the run was collected from");
    return wraps;
}

/* Where the two index spaces meet: a break before code point `k` becomes the item boundary that ends a line.
   [UAX14] sees code points only (css-text-3 §5.5: an inline box boundary must not create or forbid a break),
   while a line is a contiguous run of items whose sizes are summed.
   The boundary is immediately after the item holding code point k-1. Taking the item holding k instead would put
   every edge between the two characters on the earlier line: `<div>aaa <span>bbb</span></div>` breaking at its
   space would leave the span's opening edge on the first line and its text on the second. This mapping puts
   that edge on the second line and keeps the empty span of `<div>aaa<span></span> bbb</div>` on the first,
   from the order the caller emitted items in, which is why `text_run_measure_add_box_edge` takes no side
   argument. `k == 0` is the start of text (LB2 never breaks there) and maps to item boundary 0. */
static size_t tr_item_boundary_of_cp(const size_t *item_of_cp, size_t k)
{
    return k == 0 ? 0 : item_of_cp[k - 1] + 1;
}

/* css-text-3 §5.5's one tailoring of [UAX14]: U+00A0 NO-BREAK SPACE beside an atomic inline, the only boundary
 * where the section and the annex differ. §5.5 states:
 *   "For Web-compatibility there is a soft wrap opportunity before and after each replaced element or other
 *    atomic inline, even when adjacent to a character that would normally suppress them, including U+00A0
 *    NO-BREAK SPACE."
 *   "However, with the exception of U+00A0 NO-BREAK SPACE, there must be no soft wrap opportunity between
 *    atomic inlines and adjacent characters belonging to the Unicode GL, WJ, or ZWJ line breaking classes."
 * LB20 `÷ CB`, `CB ÷` is the first; the second is what LB8a, LB11, LB12 and LB12a already answer, since they
 * precede LB20. U+00A0 is GL, so there the annex suppresses an opportunity §5.5 requires.
 * It is a tailoring UAX14 §8 "Customization" provides for, applied to the one array before any partition reads
 * it, so every boundary still has one answer. A mandatory action is never overwritten (§5.5's forced breaks
 * and LB3's eot are stronger than an opportunity); the loop bounds keep eot out and the assert the rest. */
static void tr_atomic_nbsp_tailor_at(TextRunMeasure *m, size_t i)
{
    bool left_atomic = m->items[m->item_of_cp[i - 1]].kind == TEXT_RUN_ITEM_ATOMIC;
    bool right_atomic = m->items[m->item_of_cp[i]].kind == TEXT_RUN_ITEM_ATOMIC;
    uint32_t other = left_atomic ? m->cps[i] : m->cps[i - 1];

    DCHECK(i >= 1 && i < m->ncps, "css-text-3 §5.5's tailoring was asked at a boundary with no character beside it");
    if (left_atomic == right_atomic) return;   /* neither side, or both — no adjacent character */
    if (other != 0x00A0) return;
    DCHECK(line_break_class_of(0x00A0) == LB_CLASS_GL,
           "U+00A0 NO-BREAK SPACE's [UAX14] Line_Break class is not GL, so LB12 `GL ×` and LB12a "
           "`[^SP BA HY] × GL` are no longer what suppresses the opportunity beside it and this tailoring "
           "is correcting a rule that no longer fires. css-text-3 §5.5's exception names this character by "
           "code point, so the class is the thing that moved and core/layout/line_break_class.c is where");
    DCHECK(m->actions[i] != LINE_BREAK_MANDATORY,
           "css-text-3 §5.5's U+00A0 exception was about to downgrade a MANDATORY break to a soft wrap "
           "opportunity. No rule makes a boundary between U+FFFC (class CB) and U+00A0 (class GL) "
           "mandatory — LB4, LB5 and LB6 are stated over BK, CR, LF and NL and LB3 over eot, which this "
           "loop does not reach — so a mandatory action here is the rule chain and this derivation having "
           "come apart, and taking the opportunity would move a forced line break");
    m->actions[i] = LINE_BREAK_OPPORTUNITY;
}

/* css-text-3 §3's two tailorings of [UAX14] for preserved white space that wraps, at the boundary after such a
   character when another one follows. LB7 `× SP` forbids a break between two spaces, where `break-spaces` has
   an opportunity "after every preserved white space character"; LB18 `SP ÷` allows one between a space and a
   tab, where `pre-wrap` has its opportunity "at the end of a sequence of spaces and/or tabs" (§4.1.1). At the
   end of a sequence [UAX14]'s own answer stands. A mandatory action is never overwritten. */
static void tr_preserved_space_tailor_at(TextRunMeasure *m, size_t i)
{
    const TextRunItem *left = &m->items[m->item_of_cp[i - 1]], *right = &m->items[m->item_of_cp[i]];

    if (left->kind != TEXT_RUN_ITEM_CHAR || right->kind != TEXT_RUN_ITEM_CHAR) return;
    if (m->actions[i] == LINE_BREAK_MANDATORY) return;
    if (left->space == TEXT_RUN_SPACE_BREAKS && right->space == TEXT_RUN_SPACE_BREAKS)
        m->actions[i] = LINE_BREAK_OPPORTUNITY;
    else if (left->space == TEXT_RUN_SPACE_HANGS && right->space == TEXT_RUN_SPACE_HANGS)
        m->actions[i] = LINE_BREAK_PROHIBITED;
}

/* Whether a line may be cut before item `i`: css-text-4 §6.5 "never allows soft wrap opportunities within typographic
   character units", and a character inside a cluster has no glyph of its own to begin a line with.
   Named residual. Not covered: a ligature of several units, which Chrome shapes again on each side of a break inside
   it. Next diff builds: text_run.h's head reshape. Absence shows as: `word-break: break-all` keeping an "ffi" one font
   joins whole where Chrome divides it. */
static bool tr_begins_cluster(const TextRunMeasure *m, size_t i)
{
    const TextRunItem *it = &m->items[i];

    return it->kind != TEXT_RUN_ITEM_CHAR || it->cp == 0x0009 || it->glyph_n > 0;
}

/* The hyphen of the U+00AD at item `i`. A run of them in one box shares its glyphs. */
static void tr_add_hyphen(TextRunMeasure *m, size_t i)
{
    lxb_dom_element_t *style = m->items[i].style;
    TextRunHyphen *h;

    if (m->nhyphens == m->hyphens_cap) {
        size_t cap = m->hyphens_cap ? 2 * m->hyphens_cap : 8;
        TextRunHyphen *grown = lexbor_realloc(m->hyphens, cap * sizeof *grown);

        CHECK(grown != NULL, "out of memory holding one text run's hyphens");
        m->hyphens = grown;
        m->hyphens_cap = cap;
    }
    h = &m->hyphens[m->nhyphens++];
    h->item = i;
    h->owns = m->nhyphens == 1 || m->items[h[-1].item].style != style;
    if (h->owns) shaped_string_hyphen(style, &h->text);
    else h->text = h[-1].text;
}

/* Item `i`'s hyphen, or NULL where no line shows one after it. */
static const TextRunHyphen *tr_hyphen_of(const TextRunMeasure *m, size_t i)
{
    size_t lo = 0, hi = m->nhyphens;

    if (m->items[i].cp != 0x00AD) return NULL;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;

        if (m->hyphens[mid].item < i) lo = mid + 1;
        else hi = mid;
    }
    return lo < m->nhyphens && m->hyphens[lo].item == i ? &m->hyphens[lo] : NULL;
}

/* css-text-4 §6's properties at the boundary before code point `i`, those of the box of the character before it: the
   annex's action tailored, then §6.4's emergency break at a position that has none. */
static void tr_style_tailor_at(TextRunMeasure *m, size_t i)
{
    size_t left = m->item_of_cp[i - 1], right = m->item_of_cp[i];
    const TextRunItem *l = &m->items[left], *r = &m->items[right];

    if (l->kind != TEXT_RUN_ITEM_CHAR) return;
    if (r->kind != TEXT_RUN_ITEM_CHAR) {
        if (m->actions[i] == LINE_BREAK_OPPORTUNITY && l->cp == 0x00AD && l->breaks.soft_hyphens) tr_add_hyphen(m, left);
        return;
    }
    m->actions[i] = line_break_tailor(&l->breaks, m->cps, m->ncps, i, m->actions[i]);
    if (m->actions[i] == LINE_BREAK_MANDATORY) return;
    if (!tr_begins_cluster(m, right)) {
        m->actions[i] = LINE_BREAK_PROHIBITED;
        return;
    }
    if (m->actions[i] == LINE_BREAK_PROHIBITED && l->breaks.overflow != OVERFLOW_WRAP_NORMAL && l->wraps &&
        (r->space == TEXT_RUN_SPACE_NONE || r->space == TEXT_RUN_SPACE_BREAKS))
        m->actions[i] = LINE_BREAK_EMERGENCY;
    if (m->actions[i] == LINE_BREAK_OPPORTUNITY && l->cp == 0x00AD && l->breaks.soft_hyphens) tr_add_hyphen(m, left);
}

/* css-sizing-3 §2.1 "Auto Box Sizes": "If the ideal max-content size would be smaller than the min-content
   size (e.g. due to the use of negative margins) the effective max-content size is floored by the min-content
   size." A negative margin box (an atomic inline's, or an inline box edge) lowers a max-content line's sum and
   not the widest min-content segment, so the floor is live on page input. Both answers are maxima over lines
   from text_run_measure_init's zero, so a line of negative extent answers zero. Under a negative `text-indent` the smaller
   answer is both, as in Chrome 159.0.8154.112: a float around `one two` indented by -300px is 0px wide. */
static void tr_floor_max_content(TextRunMeasure *m)
{
    if (m->indent.size.px < 0.0) m->min_content = css_px_min(m->min_content, m->max_content);
    m->max_content = css_px_max(m->max_content, m->min_content);
}

/* The phases between the closed collection and §2.1's walk, one item or position per step. */
typedef enum {
    TR_PREP_COUNT = 0,   /* the code-point-bearing items, counted */
    TR_PREP_EDGES,       /* a run of box edges only, summed as its one line */
    TR_PREP_COPY,        /* the code points and their items, copied out for [UAX14] and shaping */
    TR_PREP_EMOJI,       /* each emoji's face, one per step (core/image/image_host.h's tokens) */
    TR_PREP_SCRIPT,      /* each code point's script (core/fonts/run_segmenter.h) */
    TR_PREP_BIDI,        /* each code point's bidi level, one UAX #9 paragraph per step */
    TR_PREP_RUNS,        /* each character's item run and shape run */
    TR_PREP_SHAPE,       /* one shape run shaped per step */
    TR_PREP_BREAKS,      /* core/layout/line_break.h's pass */
    TR_PREP_TAILOR,      /* css-text-4 §6's properties, css-text-3 §5.5's U+00A0 and §3's preserved white space */
    TR_PREP_WALK         /* §2.1's walk */
} TrPrep;

void text_run_measure_set_indent(TextRunMeasure *m, CssTextIndent indent, bool first, CssPx basis)
{
    DCHECK(m != NULL && !m->released, "a line indent was set on no measurement, or on a released one");
    DCHECK(m->indent.size.px == 0.0 && m->indent.size.env == CSS_ENV_NONE,
           "a measurement's line indent was set twice, so its lines are summed at two different starts");
    m->indent.size = indent.length.kind == CSS_LENGTH_ABSOLUTE ? indent.length.px
                                                               : css_length_resolve_pct(indent.length, basis);
    m->indent.first = first;
    m->indent.hanging = indent.hanging;
    m->indent.each_line = indent.each_line;
}

CssPx text_run_measure_line_content(const TextRunMeasure *m, TextRunLine line)
{
    return css_px_sub(line.size, tr_line_indent(m, line.from));
}

void text_run_measure_finish_begin(TextRunMeasure *m)
{
    DCHECK(m != NULL, "a text run measurement was finished with nothing to finish");
    DCHECK(!m->finished, "a text run measurement was finished twice — the second call would run [UAX14] over a "
                         "collection the first one released");
    m->finished = true;
    m->prep = TR_PREP_COUNT;
    m->cursor = 0;
    m->copied = 0;
    if (m->count == 0) {
        /* An inline formatting context with no items: css-sizing-3 §2.1's two sizes are the size that "fits
           around its contents", and there are none, so both are zero. */
        DCHECK(m->items == NULL, "an empty run holds a collection it never appended to");
        m->answered = true;
    }
}

bool text_run_measure_finish_done(const TextRunMeasure *m)
{
    DCHECK(m != NULL && m->finished, "a text run measurement's walk was asked about before its collection closed");
    return m->answered;
}

/* The bidi paragraph level of the run: UAX #9's paragraph level from the computed `direction` of the block
   container establishing the context, as Blink's BidiParagraph takes the block's base direction.
   Named residual. Not covered: css-writing-modes-4's `unicode-bidi` embeddings and isolates of inline boxes.
   Next diff builds: the inline boxes' controls in the ubidi text. Absence shows as: an inline box with
   `unicode-bidi` and `direction` whose content is ordered as its parent's direction orders it, unlike Chrome. */
static UBiDiLevel tr_paragraph_level(const TextRunMeasure *m)
{
    lxb_dom_element_t *el = m->items[m->item_of_cp[0]].style;

    while (el != NULL && !block_flow_display_is_block_container(css_computed_display(el)))
        el = css_parent_element(el);
    DCHECK(el != NULL, "a text run has no block container ancestor to take its bidi paragraph level from");
    return css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL) ? 1 : 0;
}

/* UAX #9's embedding level of the code points of one paragraph, from `m->cursor`, by ICU's ubidi over its
   UTF-16 form; the step ends after it. §3.3.1 "The Paragraph Level"'s P1 makes paragraphs independent ("Split
   the text into separate paragraphs. A paragraph separator (type B) is kept with the previous paragraph. Within
   each paragraph, apply all the other rules of this algorithm"), and each is given the one level the block
   container's `direction` sets, so a paragraph a step is the levels ubidi gives the whole run. The run has no
   U+000D (§4.1.1 makes it a space), so a type B code point ends a paragraph alone.
   Named residual. Not covered: a step inside a paragraph. ubidi resolves a paragraph in one call, UAX #9's W
   and N rules read arbitrarily far past a boundary, and ubidi_setContext's edge context is not exact (ubidi.h's
   Note 3), so ICU's API admits no exact smaller split; the step is linear in the paragraph and charged one unit
   per code point of it. Next diff builds: a resolver
   of UAX #9 §3.3 whose isolating run sequences park between steps. Absence shows as: one step over a page's
   longest paragraph that is many quanta of work. */
static void tr_bidi_paragraph_step(TextRunMeasure *m)
{
    size_t lo = m->cursor, hi = lo, k;
    UChar *u;
    int32_t *at, len = 0;
    UErrorCode err = U_ZERO_ERROR;
    UBiDi *bidi;

    DCHECK(lo < m->ncps, "a bidi paragraph was resolved past the run's last code point");
    if (lo == 0) m->para_level = tr_paragraph_level(m);
    while (hi < m->ncps && u_charDirection((UChar32)m->cps[hi]) != U_BLOCK_SEPARATOR) hi++;
    if (hi < m->ncps) hi++;
    CHECKF(hi - lo <= INT32_MAX / 2, "a paragraph of %zu code points is past what ICU's ubidi indexes", hi - lo);
    u = lexbor_malloc(2 * (hi - lo) * sizeof *u);
    at = lexbor_malloc((hi - lo) * sizeof *at);
    CHECK(u != NULL && at != NULL, "out of memory resolving one paragraph's bidi levels");
    for (k = lo; k < hi; k++) {
        at[k - lo] = len;
        U16_APPEND_UNSAFE(u, len, m->cps[k]);
    }
    bidi = ubidi_openSized(len, 0, &err);
    ubidi_setPara(bidi, u, len, m->para_level, NULL, &err);
    CHECKF(U_SUCCESS(err), "ICU's ubidi failed over a paragraph of %d code units (%s)", len, u_errorName(err));
    DCHECK(ubidi_countParagraphs(bidi) == 1, "a text split at its type B code points held two paragraphs");
    for (k = lo; k < hi; k++) m->levels[k] = ubidi_getLevelAt(bidi, at[k - lo]);
    ubidi_close(bidi);
    free(u);
    free(at);
    thread_work_charge(THREAD_WORK_TEXT_SHAPE, hi - lo);
    m->cursor = hi;
}

/* Item `i`'s item run and shape run, given its code point `k`'s script and level. A character continues the
   previous item's item run when that is a character of the same element and level, and its shape run when it also
   has the same script and face, drawn alike (Blink's font run is one SimpleFontData), in the same case run of
   `font-variant-caps`, and neither is a tab. */
static void tr_form_runs_at(TextRunMeasure *m, size_t i, size_t k)
{
    TextRunItem *c = &m->items[i];
    const TextRunItem *p = i > 0 && m->items[i - 1].kind == TEXT_RUN_ITEM_CHAR ? &m->items[i - 1] : NULL;
    SmallCapsRun run = { CSS_KEYWORD_NORMAL, SMALL_CAPS_KEEP_CASE, false };
    bool joins, has_upper = false;
    CssKeyword caps;

    if (p != NULL && p->style == c->style && m->levels[k - 1] == m->levels[k])
        c->seg = p->seg;
    else
        c->seg = m->nsegs++;
    if (c->cp == 0x0009) return;
    joins = p != NULL && p->cp != 0x0009 && p->seg == c->seg && m->scripts[k - 1] == m->scripts[k] &&
            p->face == c->face && font_synthesis_same(p->synthesis, c->synthesis);
    caps = css_computed_keyword(c->style, "font-variant-caps");
    if (caps != CSS_KEYWORD_NORMAL) {
        has_upper = small_caps_has_upper(c->cp, joins && m->shapes[p->shape].has_upper);
        run = small_caps_run(c->face, m->scripts[k], caps,
                             css_computed_keyword_is(c->style, "font-synthesis-small-caps", CSS_KEYWORD_AUTO), has_upper);
        joins = joins && small_caps_run_equal(run, m->shapes[p->shape].caps);
    }
    if (joins) {
        c->shape = p->shape;
        m->shapes[c->shape].hi = i + 1;
        m->shapes[c->shape].has_upper = has_upper;
        return;
    }
    if (m->nshapes == m->shapes_cap) {
        size_t cap = m->shapes_cap ? 2 * m->shapes_cap : 16;
        TextRunShapeRun *grown = lexbor_realloc(m->shapes, cap * sizeof *grown);

        CHECK(grown != NULL, "out of memory holding one text run's shape runs");
        m->shapes = grown;
        m->shapes_cap = cap;
    }
    c->shape = (uint32_t)m->nshapes;
    m->shapes[m->nshapes].lo = i;
    m->shapes[m->nshapes].hi = i + 1;
    m->shapes[m->nshapes].face = c->face;
    m->shapes[m->nshapes].script = m->scripts[k];
    m->shapes[m->nshapes].rtl = (m->levels[k] & 1) != 0;
    m->shapes[m->nshapes].caps = run;
    m->shapes[m->nshapes].has_upper = has_upper;
    m->nshapes++;
}

/* Shape run `r`, whole, once: each cluster's glyphs and advance go to the cluster's first character, which may be
   cut before when HarfBuzz does not mark its first glyph unsafe to break. */
static void tr_shape_run(TextRunMeasure *m, const TextRunShapeRun *r)
{
    HarfBuzzGlyph *g;
    size_t n, start, j, glyphs;

    n = tr_shape(m, r, r->lo, r->hi, &g, &start);
    DCHECKF(g[0].cluster == start, "a shape run's first glyph is in cluster %u, not the run's first code point "
            "%zu; HarfBuzz's logical-order clusters begin at the run", g[0].cluster, start);
    glyphs = tr_append_glyphs(m, g, n);
    for (j = 0; j < n;) {
        TextRunItem *c = &m->items[r->lo + (g[j].cluster - start)];
        uint32_t cl = g[j].cluster;
        int64_t units = 0;

        c->glyph_lo = (uint32_t)(glyphs + j);
        c->safe_before = cl == start || !g[j].unsafe_to_break;
        for (; j < n && g[j].cluster == cl; j++) units += g[j].x_advance;
        c->glyph_n = (uint32_t)(glyphs + j - c->glyph_lo);
        c->advance = tr_cluster_advance(c, r->script, units);
    }
    free(g);
}

/* The next emoji's face, which one sequence of UTS #51's has whole (Blink's SymbolsIterator and FontFallbackIterator), or the
   tokens of some more of the run. */
static void tr_emoji_step(TextRunMeasure *m)
{
    size_t lo = m->cursor, hi;
    uint8_t kind = IMAGE_HOST_TEXT;
    FontFallbackFace face;

    if (lo == m->told) {
        m->told = image_host_emoji(m->cps, m->ncps, lo, m->emoji);
        thread_work_charge(THREAD_WORK_TEXT_SHAPE, m->told - lo);
        return;
    }
    while (lo < m->told && (kind = m->emoji[lo] & ~IMAGE_HOST_TOKEN) != IMAGE_HOST_EMOJI && kind != IMAGE_HOST_EMOJI_SELECTED) lo++;
    for (hi = lo; hi < m->told && (hi == lo || !(m->emoji[hi] & IMAGE_HOST_TOKEN)); hi++) {}
    m->cursor = hi;
    if (lo == hi) return;
    tr_faces(m, m->items[m->item_of_cp[lo]].style);
    if (!font_matching_font_for_emoji(&m->faces, &m->cps[lo], hi - lo, kind == IMAGE_HOST_EMOJI_SELECTED, &face)) return;
    for (TextRunItem *c; lo < hi; lo++) {
        c = &m->items[m->item_of_cp[lo]];
        c->face = face.id, c->synthesis = face.synthesis;
    }
}

/* One step before §2.1's walk. */
static void tr_prep_step(TextRunMeasure *m)
{
    switch ((TrPrep)m->prep) {
    case TR_PREP_COUNT:
        if (tr_kind_has_code_point(m->items[m->cursor].kind)) m->ncps++;
        if (++m->cursor < m->count) return;
        m->cursor = 0;
        if (m->ncps == 0) {
            /* A run of box edges only (empty inline boxes). [UAX14] is not run: css-text-3 §5.5's "inline box
               boundaries do not introduce a forced line break or soft wrap opportunity in the flow" leaves
               nowhere to break, so there is one line and both of css-sizing-3 §2.1's answers are its size,
               independent of any width. `splits` stays false, which tells the fill's caller it has no available
               width to derive. */
            tr_line_sum_open(m, &m->max_line, 0);
            tr_line_sum_open(m, &m->min_line, 0);
            m->prep = TR_PREP_EDGES;
            return;
        }
        m->cps = lexbor_malloc(m->ncps * sizeof *m->cps);
        m->classes = lexbor_malloc(m->ncps * sizeof *m->classes);
        m->actions = lexbor_malloc((m->ncps + 1) * sizeof *m->actions);
        m->item_of_cp = lexbor_malloc(m->ncps * sizeof *m->item_of_cp);
        CHECK(m->cps != NULL && m->classes != NULL && m->actions != NULL && m->item_of_cp != NULL,
              "out of memory running [UAX14]'s line breaking over one inline formatting context. Every allocation "
              "is one entry per code point of the run — its own text, its forced breaks and its atomic inlines — "
              "so a failure here is the physical floor");
        m->prep = TR_PREP_COPY;
        return;
    case TR_PREP_EDGES:
        tr_line_sum_add(m, &m->max_line, TEXT_RUN_SIZE_MAX_CONTENT);
        tr_line_sum_add(m, &m->min_line, TEXT_RUN_SIZE_MIN_CONTENT);
        if (++m->cursor < m->count) return;
        m->max_content = css_px_max(m->max_content, tr_line_sum_hung_size(m, &m->max_line));
        m->min_content = css_px_max(m->min_content, tr_line_sum_size(m, &m->min_line));
        tr_floor_max_content(m);
        m->answered = true;
        return;
    case TR_PREP_COPY: {
        size_t i = m->cursor++;

        if (tr_kind_has_code_point(m->items[i].kind)) {
            DCHECK(m->copied < m->ncps,
                   "the copy found more CODE-POINT-BEARING items than the count did, so the [UAX14] arrays are "
                   "sized for a run that is not the one being copied into them; nothing may append after the "
                   "collection closes");
            m->cps[m->copied] = tr_code_point_at(m, i);
            m->classes[m->copied] = (uint8_t)line_break_tailored_class(&m->items[i].breaks, m->cps[m->copied]);
            m->item_of_cp[m->copied] = i;
            /* The first emoji that is one by itself is U+231A; those before need a selector or a joiner. */
            if (m->emoji == NULL && (m->cps[m->copied] >= 0x231A || m->cps[m->copied] == 0x200D)) {
                m->emoji = lexbor_malloc(m->ncps);
                CHECK(m->emoji != NULL, "out of memory telling one text run's emoji");
            }
            m->copied++;
        }
        if (m->cursor < m->count) return;
        DCHECK(m->copied == m->ncps,
               "the copy found fewer CODE-POINT-BEARING items than the count did, so the [UAX14] arrays are "
               "sized for a run that is not the one copied into them");
        m->scripts = lexbor_malloc(m->ncps * sizeof *m->scripts);
        m->levels = lexbor_malloc(m->ncps * sizeof *m->levels);
        m->cut = lexbor_calloc(1, sizeof *m->cut);
        CHECK(m->scripts != NULL && m->levels != NULL && m->cut != NULL,
              "out of memory holding one text run's scripts and bidi levels");
        run_segmenter_begin(&m->segmenter);
        m->cursor = 0;
        m->prep = m->emoji != NULL ? TR_PREP_EMOJI : TR_PREP_SCRIPT;
        return;
    }
    case TR_PREP_EMOJI:
        tr_emoji_step(m);
        if (m->cursor == m->ncps) m->prep = TR_PREP_SCRIPT;
        return;
    case TR_PREP_SCRIPT:
        run_segmenter_step(&m->segmenter, m->cps, m->ncps, m->scripts);
        thread_work_charge(THREAD_WORK_TEXT_SHAPE, 1);
        if (!run_segmenter_done(&m->segmenter, m->ncps)) return;
        m->cursor = 0;
        m->prep = TR_PREP_BIDI;
        return;
    case TR_PREP_BIDI:
        tr_bidi_paragraph_step(m);
        if (m->cursor < m->ncps) return;
        m->cursor = 0;
        m->copied = 0;
        m->prep = TR_PREP_RUNS;
        return;
    case TR_PREP_RUNS: {
        size_t i = m->cursor++;

        if (tr_kind_has_code_point(m->items[i].kind)) {
            m->items[i].level = m->levels[m->copied];
            if (m->items[i].kind == TEXT_RUN_ITEM_CHAR) tr_form_runs_at(m, i, m->copied);
            m->copied++;
        }
        if (m->cursor < m->count) return;
        free(m->scripts);
        free(m->levels);
        m->scripts = NULL;
        m->levels = NULL;
        m->prep = TR_PREP_SHAPE;
        return;
    }
    case TR_PREP_SHAPE:
        if (m->shaped < m->nshapes) {
            tr_shape_run(m, &m->shapes[m->shaped]);
            m->shaped++;
        }
        if (m->shaped < m->nshapes) return;
        line_break_pass_begin(&m->breaks, m->cps, m->classes, m->ncps, m->actions);
        m->prep = TR_PREP_BREAKS;
        return;
    case TR_PREP_BREAKS:
        line_break_pass_step(&m->breaks);
        if (!line_break_pass_done(&m->breaks)) return;
        free(m->classes);
        m->classes = NULL;
        m->cursor = 1;
        m->prep = TR_PREP_TAILOR;
        return;
    case TR_PREP_TAILOR:
        /* css-text's tailorings, applied to the one array before any partition reads it. */
        if (m->cursor < m->ncps) {
            tr_style_tailor_at(m, m->cursor);
            tr_atomic_nbsp_tailor_at(m, m->cursor);
            tr_preserved_space_tailor_at(m, m->cursor);
            m->cursor++;
        }
        if (m->cursor < m->ncps) return;
        m->walk = 1;
        tr_line_sum_open(m, &m->max_line, 0);
        tr_line_sum_open(m, &m->min_line, 0);
        m->prep = TR_PREP_WALK;
        return;
    case TR_PREP_WALK:
        break;
    }
    DFAIL("css-sizing-3 §2.1's preparation was stepped in a phase TrPrep does not name, or in its walk");
}

/* The two answers are one walk over different lines, css-sizing-3 §2.1 "Auto Box Sizes"'s own construction: "if
   none of the soft wrap opportunities within the box were taken" against "if all soft wrap opportunities within
   the box were taken"; an atomic descendant's own opportunities are its answer, not breaks this run takes.
   Max-content lines are cut by forced breaks alone (CSS 2.2 §10.3.5 "Floating, non-replaced elements": "without
   breaking lines other than where explicit line breaks occur"), min-content lines by every break. Both open lines
   are summed forward to a position's item boundary one item per step, and the position is taken in a step of its
   own, so a step costs one item or one position however many box edges lie between two positions (css-text-3
   §5.5: "inline box boundaries do not introduce a forced line break or soft wrap opportunity"). `actions[ncps]`
   is LB3's mandatory break at eot, so the last position closes each answer's last line and there is no tail
   case. */
void text_run_measure_finish_step(TextRunMeasure *m)
{
    size_t i, at;
    bool forced, soft = false, emergency;

    DCHECK(m != NULL && m->finished && !m->answered && !m->released,
           "css-sizing-3 §2.1's walk was stepped outside its run: before the collection closed, after its last "
           "position, or after the release");
    if (m->prep != TR_PREP_WALK) {
        tr_prep_step(m);
        return;
    }
    i = m->walk;
    DCHECKF(i >= 1 && i <= m->ncps, "css-sizing-3 §2.1's walk reached position %zu of a run of %zu code points",
            i, m->ncps);
    /* The line ends at this break, in item coordinates (`tr_item_boundary_of_cp`). At `i == ncps` it runs
       to the end of the collection, because trailing box edges after the last code point are still on the
       last line: LB3 closes the text, not the items. */
    at = i == m->ncps ? m->count : tr_item_boundary_of_cp(m->item_of_cp, i);
    if (m->max_line.at < at) {
        tr_line_sum_add(m, &m->max_line, TEXT_RUN_SIZE_MAX_CONTENT);
        return;
    }
    if (m->min_line.at < at) {
        tr_line_sum_add(m, &m->min_line, TEXT_RUN_SIZE_MIN_CONTENT);
        return;
    }
    m->walk++;
    forced = m->actions[i] == LINE_BREAK_MANDATORY;

    /* At eot there is no right-hand code point and LB3 makes the action mandatory, so the opportunity arm is
       unreachable there. The guard is explicit because the index it protects, `item_of_cp[i]`, is one past
       the end at that position. */
    if (i < m->ncps && m->actions[i] == LINE_BREAK_OPPORTUNITY)
        soft = tr_opportunity_enabled(m, m->item_of_cp[i - 1], m->item_of_cp[i]);
    emergency = i < m->ncps && m->actions[i] == LINE_BREAK_EMERGENCY;
    DCHECK(i < m->ncps || forced,
           "[UAX14] LB3 \"Always break at the end of text\" did not make the action at eot MANDATORY. "
           "core/layout/line_break.h states that the action at position `count` always is, and the walk "
           "has no tail case precisely because of it");
    /* CSS 2.2 §9.4.2's theorem, recorded on the one pass that sees it: a break strictly inside the run. Eot
       is excluded because LB3's action there closes the run; counting it would report a run with nowhere to
       break as splittable. */
    if (i < m->ncps && (forced || soft || emergency)) m->splits = true;
    if (emergency) soft = m->items[m->item_of_cp[i - 1]].breaks.overflow == OVERFLOW_WRAP_ANYWHERE;
    if (forced && i < m->ncps) {
        LineBreakClass cls = line_break_class_of(m->cps[i - 1]);
        TextRunItemKind kind = m->items[m->item_of_cp[i - 1]].kind;

        /* An item's kind decides which class it may reach a mandatory action through, and the two are
           written by different components. A character of a collapsed run reaches one only as BK or NL
           (css-text-3 §5.5's forced classes "regardless of the white-space value"); §4.1.1 collapses CR and
           LF away (§4's CR is "treated identically to spaces (U+0020) in all respects", LF is the segment
           break). A forced break item reaches one only as LF, the code point HTML §15.3.4's `newline`
           names. An atomic inline never does: U+FFFC is class CB, and LB20 is an opportunity on both sides. */
        DCHECK(kind == TEXT_RUN_ITEM_FORCED_BREAK
                   ? cls == LB_CLASS_LF
                   : (kind == TEXT_RUN_ITEM_CHAR && (cls == LB_CLASS_BK || cls == LB_CLASS_NL)),
               "a FORCED line break inside a collapsed run came from an item whose [UAX14] class is not the "
               "one its kind implies. A CHARACTER may reach a mandatory action only as css-text-3 §5.5's BK "
               "or NL, since §4.1.1 collapses CR and LF away before this measurement sees them; a FORCED "
               "BREAK item may reach it only as LF, since HTML §15.3.4's `display-outside: newline` is the "
               "U+000A css-text-3 §4 names; and an ATOMIC INLINE may not reach one at all, since its U+FFFC "
               "is class CB and LB20 breaks before and after it rather than mandating. So this is Phase I's "
               "collapsible set, this file's two code-point constants, and [UAX14]'s classes having come "
               "apart");
    }
    if (forced) {
        m->max_content = css_px_max(m->max_content, tr_line_sum_hung_size(m, &m->max_line));
        tr_line_sum_open(m, &m->max_line, at);
    }
    if (forced || soft) {
        const TextRunHyphen *h = tr_hyphen_of(m, m->item_of_cp[i - 1]);
        CssPx size = tr_line_sum_size(m, &m->min_line);

        m->min_content = css_px_max(m->min_content, h != NULL ? css_px_add(size, h->text.width) : size);
        /* A `hanging` indent does not widen a line a soft wrap opens, as in Chrome 159.0.8154.112: `one two` hanging by 30px
           is 26.7px wide at min-content. */
        tr_line_sum_open_at(&m->min_line, at, forced ? tr_line_indent(m, at) : css_px(0.0));
    }
    if (i < m->ncps) return;
    DCHECK(m->max_line.lo == m->count && m->min_line.lo == m->count,
           "[UAX14] LB3 \"Always break at the end of text\" did not close the last line of one of the two "
           "answers over the whole ITEM collection, so a run's tail was collected and never measured. The last "
           "line runs to `count` rather than to a break position exactly so that a box edge after the final "
           "character is still on a line; a short answer here is that mapping and this walk disagreeing");
    tr_floor_max_content(m);
    /* The code points are not read again: every walk over this run asks the action at a position, and an
       advance is read off the item, which carries the element the code point belongs to. */
    free(m->cps);
    m->cps = NULL;
    m->answered = true;
}

void text_run_measure_release(TextRunMeasure *m)
{
    DCHECK(m != NULL, "a text run measurement was released with nothing to release");
    DCHECK(m->finished,
           "a text run measurement was released before [UAX14] ever ran over it, so the collection is being "
           "freed by a caller that never asked it anything. text_run.h states the sequence — collect, finish, "
           "read and fill, release — and a walk that skipped the middle of it measured a document and threw "
           "the measurement away");
    DCHECK(!m->released, "a text run measurement was released twice, and the second call frees pointers the "
                         "first one returned to the allocator");
    m->released = true;
    if (m->prep == TR_PREP_BREAKS) line_break_pass_release(&m->breaks);
    if (m->web_faces != NULL) css_font_selector_walk_free(m->web_faces);
    m->web_faces = NULL;
    font_fallback_list_free(&m->faces);
    free(m->items);
    free(m->actions);
    free(m->item_of_cp);
    free(m->cps);   /* held only while §2.1's walk is incomplete */
    free(m->classes);
    for (size_t i = 0; i < m->nhyphens; i++)
        if (m->hyphens[i].owns) free(m->hyphens[i].text.v);
    free(m->hyphens);
    free(m->emoji);
    free(m->scripts);
    free(m->levels);
    free(m->shapes);
    free(m->glyphs);
    if (m->cut != NULL) free(m->cut->adv);
    free(m->cut);
    m->emoji = NULL;
    m->scripts = NULL;
    m->levels = NULL;
    m->shapes = NULL;
    m->glyphs = NULL;
    m->cut = NULL;
    m->items = NULL;
    m->actions = NULL;
    m->item_of_cp = NULL;
    m->cps = NULL;
    m->classes = NULL;
    m->hyphens = NULL;
    m->nhyphens = 0;
    m->count = 0;
    m->capacity = 0;
    m->ncps = 0;
}

/* The relation between the two answers, asserted where they are read because it is about the pair, and
   established by `tr_floor_max_content` on every exit that sets `answered`. CSS 2.2 §10.3.5's
   `min(max(preferred minimum width, available width), preferred width)` and css-sizing-3 §2.1's
   `clamp(min-content, stretch-fit, max-content)` agree only while it holds. */
static void tr_require_answers(const TextRunMeasure *m)
{
    DCHECK(m != NULL, "css-sizing-3 §2.1's intrinsic inline sizes were read from no measurement");
    DCHECK(m->answered,
           "css-sizing-3 §2.1's intrinsic inline sizes were read from a measurement whose walk over its code "
           "point positions has not completed. text_run_measure_finish_step is what produces them, and the "
           "fields before its last position hold a partial maximum or the zero text_run_measure_init wrote — "
           "which is a plausible answer for a run with text in it and is why this is a crash rather than a "
           "default");
    DCHECK(!m->released,
           "a text run measurement was read AFTER `text_run_measure_release`. Every answer this component has "
           "— css-sizing-3 §2.1's two sizes and CSS 2.2 §9.4.2's line boxes — is derived from a collection "
           "that call returned to the allocator, so the numbers still sitting in the struct describe a run "
           "whose items are gone and the fill would walk freed memory. The measurement ENDS at the release");
    DCHECK(m->min_content.px <= m->max_content.px,
           "a text run's MIN-CONTENT inline size came out WIDER than its max-content inline size. css-sizing-3 "
           "§2.1 states the first as the size \"if ALL soft wrap opportunities within the box were taken\" and "
           "the second as the size \"if NONE\" were, and §2.1's floor makes the effective max-content size "
           "at least the min-content one; `tr_floor_max_content` applies it on every exit that sets "
           "`answered`, so this is an exit that skipped it");
}

/* CSS 2.2 §9.4.2's fill and its per-item positions are about a line that exists, so every box on it has one
   used width. An atomic inline carrying css-sizing-3 §5.2's two contributions has none: they are its sizes under
   hypothetical zero-sized and infinitely-sized containing blocks, neither of which is the width being filled,
   and reading either member would place the box at a size no layout assigned it. core/layout/line_box.c states
   each atomic's used margin-box width twice; core/layout/intrinsic_size.c hands over §5.2's pair and never
   fills. So the flag is false for every measurement that may be filled. */
static void tr_require_used_sizes(const TextRunMeasure *m)
{
    DCHECK(!m->atomic_sizes_differ,
           "CSS 2.2 §9.4.2's line boxes were asked of a run holding an ATOMIC INLINE whose two css-sizing-3 "
           "§5.2 \"Intrinsic Contributions\" differ, so that box has no USED width for a line to place it at. "
           "css-sizing-3 §5.1 \"Intrinsic Sizes\" defines the pair as the sizes the box would have under a "
           "hypothetical ZERO-sized and a hypothetical INFINITELY-sized containing block, and a line box is "
           "filled at neither — it is filled at a width the containing block has already determined. "
           "core/layout/line_box.c supplies `used_value_margin_edge_px` for both members precisely so that "
           "this cannot arise; a true flag here is an INTRINSIC measurement from core/layout/intrinsic_size.c "
           "being handed to the fill, and every box on the resulting line would be positioned at a size no "
           "layout ever assigned it");
}

CssPx text_run_measure_max_content(const TextRunMeasure *m)
{
    tr_require_answers(m);
    return m->max_content;
}

CssPx text_run_measure_min_content(const TextRunMeasure *m)
{
    tr_require_answers(m);
    return m->min_content;
}

lxb_dom_element_t *text_run_measure_item_style(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(m->items[i].style != NULL,
           "a collected item carries no element. `tr_append_item` writes one on every path for both kinds, so "
           "a NULL here is a record that was reached before it was filled");
    return m->items[i].style;
}

void text_run_measure_cost_styles(const TextRunMeasure *m)
{
    for (size_t i = 0; i < m->count; i++) layout_cost_from_style(text_run_measure_item_style(m, i));
}

bool text_run_measure_item_is_text(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_CHAR;
}

bool text_run_measure_item_is_kept_text(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_CHAR && tr_item_is_kept(&m->items[i]);
}

bool text_run_measure_item_is_forced_break(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_FORCED_BREAK;
}

bool text_run_measure_item_is_break_opportunity(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_BREAK_OPPORTUNITY;
}

bool text_run_measure_item_is_break_of(const TextRunMeasure *m, size_t i, const lxb_dom_element_t *el)
{
    tr_require_answers(m);
    DCHECK(i < m->count && el != NULL, "an item past a collected run's end was tested, or against no element");
    return (m->items[i].kind == TEXT_RUN_ITEM_FORCED_BREAK || m->items[i].kind == TEXT_RUN_ITEM_BREAK_OPPORTUNITY) &&
           m->items[i].src == lxb_dom_interface_node((lxb_dom_element_t *)el);
}

bool text_run_measure_item_is_atomic(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_ATOMIC;
}

TextRunRoom text_run_measure_item_room(const TextRunMeasure *m, size_t i)
{
    const TextRunItem *it;
    double px;

    tr_require_used_sizes(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    it = &m->items[i];
    if (it->kind == TEXT_RUN_ITEM_CHAR && (it->space != TEXT_RUN_SPACE_NONE || it->cp == '\t')) return TEXT_RUN_ROOM_BY_LINE;
    /* A float is beside the line and a placeholder's box out of flow (CSS 2.2 §9.5 and §9.6). */
    if (it->kind != TEXT_RUN_ITEM_CHAR && it->kind != TEXT_RUN_ITEM_ATOMIC && it->kind != TEXT_RUN_ITEM_EDGE) return TEXT_RUN_ROOM_NONE;
    px = it->kind == TEXT_RUN_ITEM_CHAR ? it->advance.px : it->size[TEXT_RUN_SIZE_MAX_CONTENT].px;
    if (px == 0.0) return TEXT_RUN_ROOM_NONE;
    return px < 0.0 || it->kind == TEXT_RUN_ITEM_EDGE ? TEXT_RUN_ROOM_BY_LINE : TEXT_RUN_ROOM_SOME;
}

bool text_run_measure_item_is_float(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_FLOAT;
}

bool text_run_measure_item_is_placeholder(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    return m->items[i].kind == TEXT_RUN_ITEM_PLACEHOLDER;
}

uint32_t text_run_measure_item_cp(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(m->items[i].kind == TEXT_RUN_ITEM_CHAR,
           "the CODE POINT of a collected item that is not a CHARACTER was read. Two other kinds carry one and "
           "neither is a character the document contains: a forced break's is the U+000A css-text-3 §4 names "
           "as HTML's newline, which `text_run_measure_add_forced_break` supplies from HTML §15.3.4 \"Phrasing "
           "content\"'s declaration for [UAX14] and for nothing else, and an atomic inline's is the U+FFFC "
           "whose [UAX14] class CB is how css-text-3 §5.5 \"Line Breaking Details\"' \"soft wrap opportunity "
           "before and after\" is expressed. Handing either to a painter draws a glyph for a code point no "
           "author wrote — ask `text_run_measure_item_is_text` first, which is what every walk over a line's "
           "items already asks for CSS 2.2 §9.4.2's zero-height rule");
    return m->items[i].cp;
}

const lxb_dom_node_t *text_run_measure_item_break_source(const TextRunMeasure *m, size_t i, uint32_t *off)
{
    DCHECK(text_run_measure_item_is_forced_break(m, i), "the source of a line break was asked of another item");
    *off = m->items[i].src_off;
    return m->items[i].src;
}

bool text_run_measure_item_source(const TextRunMeasure *m, size_t i, const lxb_dom_node_t **node, uint32_t *off,
                                  uint32_t *len)
{
    const TextRunItem *it;

    tr_require_answers(m);
    it = tr_char_at(m, i);
    if (it->src == NULL) return false;
    DCHECK(it->src_len > 0, "a character's source spans no code unit");
    *node = it->src;
    *off = it->src_off;
    *len = it->src_len;
    return true;
}

const ShapedString *text_run_measure_line_hyphen(const TextRunMeasure *m, TextRunLine line)
{
    const TextRunHyphen *h;

    tr_require_answers(m);
    DCHECK(line.hyphenated && line.to > line.from && line.to <= m->count, "a line that shows no hyphen was asked for it");
    h = tr_hyphen_of(m, line.to - 1);
    DCHECK(h != NULL, "a hyphenated line does not end after a U+00AD a line may end after");
    return &h->text;
}

size_t text_run_measure_item_glyphs(const TextRunMeasure *m, size_t i, const HarfBuzzGlyph **glyphs)
{
    const TextRunItem *c;

    tr_require_answers(m);
    c = tr_char_at(m, i);
    DCHECKF(c->glyph_lo + (size_t)c->glyph_n <= m->nglyphs,
            "item %zu's glyphs [%u, +%u) lie past the run's %zu shaped glyphs", i, c->glyph_lo, c->glyph_n,
            m->nglyphs);
    *glyphs = m->glyphs + c->glyph_lo;
    return c->glyph_n;
}

FontId text_run_measure_item_face(const TextRunMeasure *m, size_t i)
{
    tr_require_answers(m);
    DCHECK(i < m->count, "an item of a collected run was read past its end");
    DCHECK(m->items[i].kind == TEXT_RUN_ITEM_CHAR,
           "the FACE of a collected item that is not a character was read — only a character is drawn");
    DCHECK(m->items[i].face != FONT_ID_NONE,
           "a collected character carries no face. `tr_append` chooses one for every character, so this is a "
           "record reached before it was filled");
    return m->items[i].face;
}

FontSynthesis text_run_measure_item_synthesis(const TextRunMeasure *m, size_t i)
{
    (void)text_run_measure_item_face(m, i);   /* the same preconditions */
    return m->items[i].synthesis;
}

CssPx text_run_measure_item_font_size(const TextRunMeasure *m, size_t i)
{
    const TextRunItem *c;

    tr_require_answers(m);
    c = tr_char_at(m, i);
    return c->shape == TEXT_RUN_NO_SHAPE ? css_font_size_px(c->style) : tr_font_size(m, &m->shapes[c->shape]);
}

bool text_run_measure_splits(const TextRunMeasure *m)
{
    tr_require_answers(m);
    return m->splits;
}

/* ---- CSS 2.2 §9.4.2's distribution across line boxes ------------------------------------------------------
   "When several inline-level boxes cannot fit horizontally within a single line box, they are distributed among
   two or more vertically-stacked line boxes."
   The iteration is `text_run_measure_finish_step`'s: the same positions, `actions` and `tr_opportunity_enabled`
   question; only which positions are taken differs. `prev` is the last position that still fit, which makes it
   greedy: when a line grows past `available` the break goes back to `prev` and the segment after it opens the
   next line, walked again where `tr_fill_takes` passed a position in it over. With no such prefix (`prev == start`) nothing is emitted early, per §9.4.2: "if an inline box
   cannot be split … then the inline box overflows the line box." Every position either closes a line at a
   strictly greater boundary or leaves it alone, so the walk ends at the run's last position.
   A run with no code point has one position, eot: css-text-3 §5.5 "Line Breaking Details" says "out-of-flow
   boxes and inline box boundaries do not introduce a forced line break or soft wrap opportunity in the flow", so
   a run of box edges is one line box, and LB3's break at eot closes it as it closes any other run.
   The lines are non-empty and partition `[0, count)` (`tr_item_boundary_of_cp` is strictly increasing and the
   last line closes at `count`), which bounds the allocation at `count`. */
/* The comparison on numbers alone, so the fill's test at every position interns no form. */
static bool tr_fits_px(double size, double available)
{
    return size <= (floor(available * 64.0) + 1.0) / 64.0;
}

bool text_run_fits(CssPx size, CssPx available)
{
    return tr_fits_px(size.px, available.px);
}

void text_run_fill_begin(TextRunFill *f, const TextRunMeasure *m, CssPx available)
{
    tr_require_answers(m);
    tr_require_used_sizes(m);
    DCHECK(f != NULL, "CSS 2.2 §9.4.2's fill was begun with nowhere to hold it");
    f->available = available;
    f->walk = 1;
    f->n = 0;
    f->start = 0;
    f->prev = 0;
    f->prev_walk = 0;
    f->prev_emergency = f->passed = false;
    tr_line_sum_open(m, &f->line, 0);
    tr_line_sum_open(m, &f->at_prev, 0);
    tr_line_sum_open(m, &f->seg, 0);
    f->out = NULL;
    f->complete = false;
    if (m->count == 0) {
        /* §9.4.2: "line boxes are created as needed to hold inline-level content within an inline formatting
           context", and there is none: no line box at all, not the zero-height line box the section treats as
           not existing. */
        DCHECK(m->items == NULL, "an empty run holds a collection it never appended to");
        f->complete = true;
        return;
    }
    f->out = lexbor_malloc(m->count * sizeof *f->out);
    CHECK(f->out != NULL, "out of memory distributing one inline formatting context's content across CSS 2.2 "
                          "§9.4.2's line boxes. The array is one entry per collected item and the lines partition "
                          "them, so a failure here is the physical floor");
    DCHECK(m->ncps != 0 || !m->splits,
           "a run with no CODE POINTS in it reported a break position, and css-text-3 §5.5 says an inline box "
           "boundary is not one — so `finish` recorded a split from an item that carries no code point for "
           "[UAX14] to have decided about");
}

bool text_run_fill_done(const TextRunFill *f)
{
    DCHECK(f != NULL, "CSS 2.2 §9.4.2's fill was asked about with no fill");
    return f->complete;
}

/* One line ending at `to`, of inline size `size` before the hyphen it shows there. */
static void tr_fill_emit(TextRunFill *f, const TextRunMeasure *m, size_t to, CssPx size, bool forced, bool emergency)
{
    const TextRunHyphen *h = to > f->start ? tr_hyphen_of(m, to - 1) : NULL;

    DCHECK(f->n < m->count, "CSS 2.2 §9.4.2's fill produced more line boxes than the run has items, and the "
                            "lines partition the items — so a line was emitted empty or a boundary went "
                            "backwards");
    DCHECKF(size.px == tr_line_size(m, f->start, to, TEXT_RUN_SIZE_MAX_CONTENT).px,
            "the line [%zu, %zu) was fitted at %.17g px and measures %.17g px from its start: the forward sum and "
            "the line's own sum came apart", f->start, to, size.px,
            tr_line_size(m, f->start, to, TEXT_RUN_SIZE_MAX_CONTENT).px);
    f->out[f->n].from = f->start;
    f->out[f->n].to = to;
    f->out[f->n].hyphenated = h != NULL;
    f->out[f->n].forced = forced;
    f->out[f->n].emergency = emergency;
    f->out[f->n].opportunities = 0;
    f->out[f->n].room = css_px(0.0);
    f->out[f->n].size = h != NULL ? css_px_add(size, h->text.width) : size;
    f->n++;
    f->start = to;
}

/* Whether the open line, summed to a break position, may end there; false passes the position over. An
   `overflow-wrap` break is one only while the line has no other (css-text-4 §6.4), and one that shows a hyphen the
   line has no room for only when the line has nowhere earlier to end. */
static bool tr_fill_takes(const TextRunFill *f, const TextRunMeasure *m, bool emergency, const TextRunHyphen *h)
{
    if (f->prev == f->start) return true;
    if (emergency) return f->prev_emergency;
    return h == NULL || tr_fits_px(tr_end_size_px(m, &f->line.size, f->line.at) + h->text.width.px, f->available.px);
}

void text_run_fill_step(TextRunFill *f, const TextRunMeasure *m)
{
    size_t i, at;
    bool eot, forced, soft = false, emergency;

    DCHECK(f != NULL && !f->complete, "CSS 2.2 §9.4.2's fill was stepped after its last position");
    tr_require_answers(m);
    i = f->walk;
    DCHECKF(i >= 1 && i <= (m->ncps == 0 ? 1 : m->ncps),
            "CSS 2.2 §9.4.2's fill reached position %zu of a run of %zu code points", i, m->ncps);
    eot = i >= m->ncps;
    at = eot ? m->count : tr_item_boundary_of_cp(m->item_of_cp, i);
    /* The open line and the line that would open at `prev` are both summed forward to the position's boundary,
       one item per step, so no position re-sums a line from its start and no step sums more than one item. */
    if (f->line.at < at) {
        tr_line_sum_add(m, &f->line, TEXT_RUN_SIZE_MAX_CONTENT);
        return;
    }
    if (f->seg.at < at) {
        tr_line_sum_add(m, &f->seg, TEXT_RUN_SIZE_MAX_CONTENT);
        return;
    }
    f->walk++;
    DCHECK(!eot || m->ncps == 0 || m->actions[i] == LINE_BREAK_MANDATORY,
           "[UAX14] LB3 \"Always break at the end of text\" did not make the action at eot MANDATORY, which "
           "core/layout/line_break.h states it always is");
    forced = eot || m->actions[i] == LINE_BREAK_MANDATORY;
    if (!eot && m->actions[i] == LINE_BREAK_OPPORTUNITY)
        soft = tr_opportunity_enabled(m, m->item_of_cp[i - 1], m->item_of_cp[i]);
    emergency = !eot && m->actions[i] == LINE_BREAK_EMERGENCY;
    if (forced || soft || emergency) {
        DCHECK(at > f->prev, "CSS 2.2 §9.4.2's fill met two break positions at the SAME item boundary, so one of "
                             "them divides nothing. `tr_item_boundary_of_cp` is strictly increasing in the code "
                             "point index and the eot position maps past every item, so this is that mapping "
                             "having stopped being a function of the code point");
        /* "cannot fit horizontally within a single line box", measured over the line as it would be if this
           position were not taken: the comparison is at `at` and the emission at `prev`. `prev > start` is
           §9.4.2's cannot-be-split condition stated positively. */
        if (f->prev > f->start && !tr_fits_px(tr_end_size_px(m, &f->line.size, f->line.at), f->available.px)) {
            tr_fill_emit(f, m, f->prev, tr_line_sum_size(m, &f->at_prev), false, f->prev_emergency);
            if (f->passed) {
                /* A position the emitted line passed over may end the line it opened: the walk goes on from there. */
                f->walk = f->prev_walk + 1;
                f->passed = false;
                tr_line_sum_open(m, &f->line, f->prev);
                f->at_prev = f->seg = f->line;
                return;
            }
            f->line = f->seg;
        }
        if (!forced && !tr_fill_takes(f, m, emergency, soft ? tr_hyphen_of(m, at - 1) : NULL)) {
            f->passed = true;
            return;
        }
        if (forced) {
            /* css-text-3 §5.5 makes this break forced "regardless of the white-space value", so the line ends
               here whether or not anything overflowed; at `i == ncps` it is LB3 closing the run.
               Named residual. Not covered: §4.1.2 hangs a `pre-wrap` sequence before a forced break only
               conditionally, so the spaces that fit are part of the line when css-text-4 §7.1 aligns it; here
               they are left out of its size as on any other line. Next: this line's size is its hung size
               clamped to the larger of its size and the available width. Absence shows as a centred or
               end-aligned `pre-wrap` line that ends in spaces sitting further toward the end than a browser's. */
            tr_fill_emit(f, m, at, tr_line_sum_size(m, &f->line), !eot || tr_after_forced_break(m, at), false);
            tr_line_sum_open(m, &f->line, at);
        }
        f->prev = at;
        f->prev_walk = i;
        f->prev_emergency = emergency;
        f->passed = false;
        f->at_prev = f->line;
        tr_line_sum_open(m, &f->seg, at);
    }
    if (!eot) return;
    DCHECK(f->start == m->count,
           "[UAX14] LB3 \"Always break at the end of text\" did not close CSS 2.2 §9.4.2's last line box over "
           "the whole ITEM collection, so the run's tail is on no line at all. The last line runs to `count` "
           "rather than to a break position exactly so that a box edge after the final character is still on a "
           "line, and a caller reading these lines would place that box nowhere");
    DCHECK(f->n >= 1, "CSS 2.2 §9.4.2 produced NO line box for a run that has code points in it — \"line boxes "
                      "are created as needed to hold inline-level content\" and there is content");
    /* §9.4.2's overflow theorem, closed here: `text_run_measure_splits` lets a caller skip deriving an
       available width, which is safe only because a run with no inside position emits only at eot, one line
       box with `available` never compared. */
    DCHECK(m->splits || f->n == 1,
           "CSS 2.2 §9.4.2's fill divided a run that `text_run_measure_splits` says has nowhere to be divided. "
           "The section's \"if an inline box cannot be split … then the inline box overflows the line box\" is "
           "what makes that predicate a theorem, and a caller trusting it has passed an available width it "
           "derived from nothing");
    f->complete = true;
}

size_t text_run_fill_end(TextRunFill *f, const TextRunMeasure *m, TextRunLine **lines)
{
    size_t n;

    DCHECK(f != NULL && f->complete, "CSS 2.2 §9.4.2's fill was ended before its last position was taken");
    DCHECK(lines != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked for with nowhere to put them. The count alone is not the "
           "answer this entry has: a caller asks which line each BOX is on — §10.8's step 3 is two maxima over "
           "the boxes on ONE line — and a number cannot be asked that");
    DCHECK(f->n == 0 || f->out != NULL, "CSS 2.2 §9.4.2's fill reported line boxes and holds none of them");
    tr_require_answers(m);
    *lines = f->out;
    n = f->n;
    f->out = NULL;
    f->n = 0;
    return n;
}

size_t text_run_fill_lines(const TextRunFill *f, const TextRunLine **lines)
{
    DCHECK(f != NULL && lines != NULL, "CSS 2.2 §9.4.2's emitted lines were asked with no fill or nowhere");
    *lines = f->out;
    return f->n;
}

size_t text_run_fill_items_taken(const TextRunFill *f, const TextRunMeasure *m)
{
    size_t i;

    DCHECK(f != NULL && m != NULL, "CSS 2.2 §9.4.2's fill progress was asked with no fill or no run");
    if (f->complete) return m->count;
    i = f->walk - 1;
    if (i == 0) return 0;
    return i == m->ncps ? m->count : tr_item_boundary_of_cp(m->item_of_cp, i);
}

bool text_run_fill_open_overflows(const TextRunFill *f, const TextRunMeasure *m, CssPx *size)
{
    DCHECK(f != NULL && m != NULL && size != NULL,
           "CSS 2.2 §9.4.2's open line was asked about with no fill, no run or nowhere to put its size");
    if (f->complete || f->prev <= f->start) return false;
    *size = tr_line_sum_size(m, &f->at_prev);
    return !text_run_fits(*size, f->available);
}

void text_run_fill_set_available(TextRunFill *f, CssPx available)
{
    DCHECK(f != NULL && !f->complete, "CSS 2.2 §9.4.2's open line was narrowed after the fill's last position");
    f->available = available;
}

void text_run_fill_release(TextRunFill *f)
{
    DCHECK(f != NULL, "CSS 2.2 §9.4.2's fill was released with no fill");
    free(f->out);
    f->out = NULL;
}

void text_run_breaks_begin(TextRunBreakWalk *w, const TextRunMeasure *m, size_t from, size_t to)
{
    size_t lo = 0, hi = m->ncps;

    tr_require_answers(m);
    tr_require_used_sizes(m);
    DCHECK(from < to && to <= m->count, "the break positions of a range outside the run's items were asked for");
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;

        if (m->item_of_cp[mid] < from) lo = mid + 1;
        else hi = mid;
    }
    *w = (TextRunBreakWalk){ .walk = lo + 1, .to = to };
    tr_line_sum_open_at(&w->line, from, css_px(0.0));
}

bool text_run_breaks_step(TextRunBreakWalk *w, const TextRunMeasure *m, TextRunBreak *out)
{
    const size_t i = w->walk;
    const bool eot = i >= m->ncps;
    const size_t at = eot ? m->count : tr_item_boundary_of_cp(m->item_of_cp, i);
    const TextRunHyphen *h;

    DCHECK(!w->complete, "a walk over a line's break positions was stepped past its end");
    if (w->line.at < at) {
        const TextRunItem *it = &m->items[w->line.at];

        if (it->kind == TEXT_RUN_ITEM_CHAR ? it->space == TEXT_RUN_SPACE_BREAKS
                                           : tr_kind_has_size(it->kind) &&
                                             tr_sized_px(m, w->line.at, TEXT_RUN_SIZE_MAX_CONTENT).px < 0.0)
            w->uneven = true;
        tr_line_sum_add(m, &w->line, TEXT_RUN_SIZE_MAX_CONTENT);
        return false;
    }
    DCHECK(at <= w->to, "a line's last break position was passed over, so it ends where the run has none");
    w->walk++;
    w->complete = at == w->to;
    if (!w->complete && (m->actions[i] != LINE_BREAK_OPPORTUNITY ||
                         !tr_opportunity_enabled(m, m->item_of_cp[i - 1], m->item_of_cp[i])))
        return false;
    h = tr_hyphen_of(m, at - 1);
    out->at = at;
    out->hyphenated = h != NULL;
    out->end = tr_end_offset_px(m, &w->line.size, at) + (h != NULL ? h->text.width.px : 0.0);
    /* The next line's first glyph stands where this one's text runs on to it, with the kerning between them. */
    out->next = tr_end_offset_px(m, &w->line.sum, w->to);
    return true;
}

void text_run_line_begin(TextRunLineSum *s, const TextRunMeasure *m, const TextRunLine *line)
{
    DCHECK(line->from < line->to && line->to <= m->count, "a line outside the run's items was measured");
    tr_line_sum_open(m, s, line->from);
}

bool text_run_line_step(TextRunLineSum *s, const TextRunMeasure *m, TextRunLine *line)
{
    const TextRunHyphen *h;

    tr_line_sum_add(m, s, TEXT_RUN_SIZE_MAX_CONTENT);
    if (s->at < line->to) return false;
    h = tr_hyphen_of(m, line->to - 1);
    line->hyphenated = h != NULL;
    line->size = tr_line_sum_size(m, s);
    if (h != NULL) line->size = css_px_add(line->size, h->text.width);
    return true;
}

CssPx text_run_measure_indent(const TextRunMeasure *m, size_t from) { return tr_line_indent(m, from); }

bool text_run_measure_has_tab(const TextRunMeasure *m) { return m->has_tab; }

/* CSS 2.2 §9.4.2's per-item position on one line box: a distance from the line box's start edge, not a
   coordinate (see text_run.h). */
CssPx text_run_measure_line_offset(const TextRunMeasure *m, TextRunLine line, size_t i)
{
    CssPx at;

    tr_require_answers(m);
    tr_require_used_sizes(m);
    DCHECK(line.from <= line.to && line.to <= m->count,
           "CSS 2.2 §9.4.2's per-item position was asked over a line that is not one of the fill's — the fill's "
           "lines PARTITION the collected items, so a range outside `[0, count]` is a `TextRunLine` some other "
           "measurement produced and the offsets would be into another document's text");
    DCHECK(line.from <= i && i <= line.to,
           "CSS 2.2 §9.4.2's per-item position was asked for an item that is not on the line it was asked "
           "about. A box is on a line exactly when one of its items is (core/layout/line_box.c takes the "
           "intersection), so an index outside the line is a caller that has lost which fragment it is placing "
           "— and the answer would be a real distance measured along the wrong line. `line.to` itself IS "
           "admitted: it is where the line's last item ENDS, which is a fragment's far edge");
    at = tr_line_prefix(m, line.from, line.to, i, TEXT_RUN_SIZE_MAX_CONTENT);
    return line.hyphenated && i == line.to ? css_px_add(at, tr_hyphen_of(m, i - 1)->text.width) : at;
}

/* Whether item `i` begins a new piece of a line being reordered: a piece is the characters of one item run, or
   one item of another kind, and the line's trailing white space (from `trail`) is a piece of its own. */
static bool tr_piece_starts(const TextRunMeasure *m, size_t lo, size_t i, size_t trail)
{
    const TextRunItem *it = &m->items[i], *p;

    if (i == lo || i == trail) return true;
    p = &m->items[i - 1];
    return it->kind != TEXT_RUN_ITEM_CHAR || p->kind != TEXT_RUN_ITEM_CHAR || it->seg != p->seg;
}

/* UAX #9 L1's fourth clause over the line `[lo, hi)`, as Blink's LineBreaker::SplitTrailingBidiPreservedSpace
   takes it: the first of the white space characters that end the line, walking back over items with no code
   point and forced breaks and stopping at anything else; `hi` when none ends it. */
static size_t tr_line_trailing_space(const TextRunMeasure *m, size_t lo, size_t hi)
{
    size_t i, trail = hi;

    for (i = hi; i > lo; i--) {
        const TextRunItem *it = &m->items[i - 1];

        if (it->kind == TEXT_RUN_ITEM_CHAR) {
            if (it->space == TEXT_RUN_SPACE_NONE) break;
            trail = i - 1;
        } else if (it->kind == TEXT_RUN_ITEM_ATOMIC) {
            break;
        }
    }
    return trail;
}

/* Whether edge `i` closes its box: the item after it is outside the box (or there is none). An opening edge is
   followed by the box's content or its own closing edge, both inside it. */
static bool tr_edge_closes(const TextRunMeasure *m, size_t i)
{
    lxb_dom_element_t *box = m->items[i].style, *el;

    if (i + 1 == m->count) return true;
    for (el = m->items[i + 1].style; el != NULL && el != box; el = css_parent_element(el)) {}
    return el == NULL;
}

/* [UAX29] GB9's character that ends no grapheme cluster before it. */
static bool tr_extends_cluster(const TextRunItem *it)
{
    return it->kind == TEXT_RUN_ITEM_CHAR && u_hasBinaryProperty((UChar32)it->cp, UCHAR_GRAPHEME_EXTEND);
}

void text_run_measure_item_unit(const TextRunMeasure *m, size_t *lo, size_t *hi)
{
    const lxb_dom_node_t *src = m->items[*lo].src;

    DCHECK(*lo < *hi && *hi <= m->count, "a typographic character unit was asked for of no item");
    while (*lo > 0 && tr_extends_cluster(&m->items[*lo]) && m->items[*lo - 1].kind == TEXT_RUN_ITEM_CHAR &&
           m->items[*lo - 1].src == src)
        --*lo;
    src = m->items[*hi - 1].src;
    while (*hi < m->count && tr_extends_cluster(&m->items[*hi]) && m->items[*hi].src == src) ++*hi;
}

/* The opportunities beside item `i`, an atomic inline or the character that begins a grapheme cluster. The collapsible spaces
   css-text-4 §4.1.2 removes from the line's beginning have none. */
static JustificationOpportunity tr_justify_item(TextRunJustifyWalk *w, const TextRunMeasure *m, size_t i)
{
    const TextRunItem *it = &m->items[i];
    const JustificationOpportunity none = { false, false };

    if (it->kind != TEXT_RUN_ITEM_CHAR && it->kind != TEXT_RUN_ITEM_ATOMIC) return none;
    if (!w->content && !tr_item_is_kept(it)) return none;
    w->content = true;
    if (tr_extends_cluster(it)) return none;
    if (it->style != w->of) {
        w->of = it->style;
        w->method = css_computed_keyword(it->style, "text-justify");
    }
    return justification_opportunity(&w->context, w->method, it->kind == TEXT_RUN_ITEM_CHAR ? it->cp : JUSTIFICATION_ATOMIC);
}

void text_run_justify_begin(TextRunJustifyWalk *w, const TextRunMeasure *m, const TextRunLine *line)
{
    tr_require_answers(m);
    DCHECK(line->from < line->to && line->to <= m->count, "a line outside the run's items was justified");
    /* css-text-4 §4.1.2's hanging spaces are past the line's end, which the expansion does not move. */
    *w = (TextRunJustifyWalk){ .context = JUSTIFICATION_LINE_START, .i = line->from,
                               .end = tr_line_trailing_space(m, line->from, line->to) };
}

bool text_run_justify_step(TextRunJustifyWalk *w, const TextRunMeasure *m, TextRunLine *line, CssPx room)
{
    if (w->i < w->end) {
        JustificationOpportunity o = tr_justify_item(w, m, w->i++);

        w->count += (size_t)o.before + (size_t)o.after;
        return false;
    }
    if (line->hyphenated && w->of != NULL) {
        JustificationOpportunity o = justification_opportunity(&w->context, w->method, 0x2010);

        w->count += (size_t)o.before + (size_t)o.after;
    }
    /* The line's end is not expanded, nor a place that would push nothing. */
    if (w->context.after && w->count > 0) w->count--;
    if (w->count == 0 || room.px <= 0.0) return true;
    line->opportunities = w->count;
    line->room = room;
    return true;
}

CssPx text_run_line_extent(TextRunLine line)
{
    return line.opportunities > 0 ? css_px_add(line.size, line.room) : line.size;
}

/* The first `taken` places' share of a justified line's room: Blink's ShapeResultSpacing::NextExpansion gives each a whole
   number of 1/65536 px and the last what is left. */
static CssPx tr_expansion(const TextRunLine *line, size_t taken)
{
    const double each = floor(line->room.px * 65536.0 / (double)line->opportunities) / 65536.0;
    const double px = taken == line->opportunities ? line->room.px : each * (double)taken;

    DCHECK(taken <= line->opportunities, "a justified line was expanded at more places than were counted");
    if (line->room.env == CSS_ENV_NONE || taken == 0) return css_px(px);
    return css_px_atom_enclosed("Blink ShapeResultSpacing::NextExpansion",
                                css_px_scale(line->room, (double)taken / (double)line->opportunities),
                                -((double)taken + 1.0) / 65536.0, 1.0 / 65536.0, px);
}

/* Moves the offsets of `line`'s items (`off`, and `raw` unsnapped) by its expansion, and writes each one's share before its
   ink to `lead`. A shape run's width is snapped after it is expanded, and a preserved tab is one by itself. A place inside a
   ligature, and the one beside a hyphen, were counted and are not taken, as in Chrome 159.0.8154.112. */
static void tr_justify(const TextRunMeasure *m, const TextRunLine *line, CssPx *off, CssPx *raw, CssPx *lead)
{
    const size_t n = line->to - line->from;
    TextRunJustifyWalk w;
    CssPx start = off[0];   /* where item `k` began, before and after */
    CssPx moved = off[0];
    size_t taken = 0, k = 0;

    text_run_justify_begin(&w, m, line);
    while (k < n) {
        const TextRunItem *first = &m->items[line->from + k];
        const size_t at = taken, trail = w.end - line->from;
        size_t e = k;
        CssPx end, before = tr_expansion(line, at);

        do {
            const size_t i = line->from + e;

            off[e] = css_px_add(moved, css_px_add(css_px_sub(off[e], start), css_px_sub(tr_expansion(line, taken), before)));
            if (e > k) raw[e] = off[e];   /* `raw[k]` is the end of the run before this one */
            lead[e] = css_px(0.0);
            if (i < w.end) {
                JustificationOpportunity o = tr_justify_item(&w, m, i);

                if (m->items[i].kind == TEXT_RUN_ITEM_CHAR && m->items[i].cp != 0x0009 && m->items[i].glyph_n == 0)
                    o.before = o.after = false;
                if (o.before && taken < line->opportunities) {
                    lead[e] = css_px_sub(tr_expansion(line, taken + 1), tr_expansion(line, taken));
                    taken++;
                }
                if (o.after && taken < line->opportunities) taken++;
            }
            e++;
        } while (e < n && e != trail && first->kind == TEXT_RUN_ITEM_CHAR &&
                 m->items[line->from + e].kind == TEXT_RUN_ITEM_CHAR && m->items[line->from + e].seg == first->seg &&
                 first->cp != 0x0009 && m->items[line->from + e].cp != 0x0009);
        end = off[e];
        if (taken == at) {
            moved = css_px_add(moved, css_px_sub(end, start));
            raw[e] = css_px_add(moved, css_px_sub(raw[e], end));
        } else {
            CssPx size = css_px_add(css_px_sub(first->kind == TEXT_RUN_ITEM_CHAR ? raw[e] : end, start),
                                    css_px_sub(tr_expansion(line, taken), before));

            raw[e] = css_px_add(moved, size);
            moved = first->kind == TEXT_RUN_ITEM_CHAR ? css_px_add(moved, tr_snapped_width(size)) : raw[e];
        }
        start = end;
        off[e] = e < n ? end : moved;
        k = e;
    }
}

void text_run_visual_line_begin(TextRunVisualLine *v, const TextRunMeasure *m, TextRunLine line)
{
    size_t n = line.to - line.from, np = 0, k, i, trail, keep_hi;
    CssPx *off, *raw, x = css_px(0.0);
    size_t *plo;
    UBiDiLevel *lv, next;
    int32_t *map;
    TextRunLineSum s;
    bool reordered = false, rtl_para = (m->para_level & 1) != 0;
    const CssPx indent = tr_line_indent(m, line.from);

    tr_require_answers(m);
    tr_require_used_sizes(m);
    DCHECK(v != NULL && line.from <= line.to && line.to <= m->count,
           "a line was reordered with nowhere to hold it, or is not one of the fill's lines");
    v->line = line;
    off = layout_job_scratch_alloc((n + 2) * sizeof *off);
    raw = layout_job_scratch_alloc((n + 1) * sizeof *raw);
    plo = layout_job_scratch_alloc((n + 1) * sizeof *plo);
    lv = layout_job_scratch_alloc((n + 1) * sizeof *lv);
    map = layout_job_scratch_alloc((n + 1) * sizeof *map);
    CHECKF(n <= INT32_MAX, "a line of %zu items is past what ICU's ubidi_reorderVisual indexes", n);
    /* Every logical offset of the line in one forward walk, each exactly `text_run_measure_line_offset`'s. */
    keep_hi = tr_line_keep_hi(m, line.from, line.to);
    tr_line_sum_open(m, &s, line.from);
    for (k = 0; k <= n; k++) {
        tr_line_sum_to(m, &s, line.from + k, TEXT_RUN_SIZE_MAX_CONTENT);
        off[k] = tr_line_prefix_of(m, &s, keep_hi, line.to, &raw[k]);
    }
    v->lead = NULL;
    if (line.opportunities > 0) {
        v->lead = layout_job_scratch_alloc((n + 1) * sizeof *v->lead);
        tr_justify(m, &line, off, raw, v->lead);
    }
    if (line.hyphenated) {
        /* The hyphen is an item run of its own at the U+00AD, which has no advance, so the run before it ends there. */
        DCHECK(n >= 1, "a hyphenated line holds no U+00AD");
        off[n - 1] = raw[n - 1] = off[n];
        off[n] = raw[n] = css_px_add(off[n], tr_hyphen_of(m, line.to - 1)->text.width);
    }
    trail = tr_line_trailing_space(m, line.from, line.to);
    for (i = line.from; i < line.to; i++) {
        const TextRunItem *it = &m->items[i];

        if (tr_piece_starts(m, line.from, i, trail) || (line.hyphenated && i + 1 == line.to)) {
            plo[np] = i;
            /* A piece with no code point takes the level of the piece after it (0xFF), except a closing edge,
               which ends its box as Blink's close tag does, adding no line item: it takes the level of the
               piece before it (0xFE) where the line has one. */
            lv[np] = i >= trail && it->kind == TEXT_RUN_ITEM_CHAR                        ? m->para_level
                     : tr_kind_has_code_point(it->kind)                                 ? it->level
                     : it->kind == TEXT_RUN_ITEM_EDGE && tr_edge_closes(m, i) && np > 0 ? 0xFE
                                                                                         : 0xFF;
            np++;
        }
    }
    plo[np] = line.to;
    for (k = 0; k < np; k++)
        if (lv[k] == 0xFE) lv[k] = lv[k - 1] < 0xFE ? lv[k - 1] : 0xFF;
    for (next = m->para_level, k = np; k-- > 0;) {
        if (lv[k] == 0xFF) lv[k] = next;
        next = lv[k];
    }
    if (np > 0) ubidi_reorderVisual(lv, (int32_t)np, map);
    for (k = 0; k < np; k++) reordered = reordered || map[k] != (int32_t)k || (lv[k] & 1) != 0;
    /* The indent is at the line's start, which is its right in a right to left paragraph, so every piece moves. */
    reordered = reordered || (rtl_para && indent.px != 0.0);
    if (!rtl_para) x = indent;
    v->reordered = reordered;
    v->rtl = reordered ? layout_job_scratch_calloc(n + 1, sizeof *v->rtl) : NULL;
    if (reordered || v->lead != NULL) {
        v->left = layout_job_scratch_alloc((n + 1) * sizeof *v->left);
        v->right = layout_job_scratch_alloc((n + 1) * sizeof *v->right);
        for (i = 0; i < n && !reordered; i++) {
            v->left[i] = off[i];
            v->right[i] = off[i + 1];
        }
        v->left[n] = v->right[n] = off[n];
    } else {
        off[n + 1] = off[n];
        v->left = off;
        v->right = off + 1;
    }
    /* Each piece at its logical width, from the left: an even level's items keep their order inside it, an odd
       level's clusters are laid from its right end, each at the advances logically after it. */
    for (k = 0; k < np && reordered; k++) {
        size_t p = (size_t)map[k], a = plo[p] - line.from, b = plo[p + 1] - line.from;
        bool rtl = (lv[p] & 1) != 0;
        CssPx w = css_px_sub(off[b], off[a]);

        for (i = a; i < b; i++) {
            v->rtl[i] = rtl;
            if (!rtl) {
                v->left[i] = css_px_add(x, css_px_sub(off[i], off[a]));
                v->right[i] = i + 1 == b ? css_px_add(x, w) : css_px_add(x, css_px_sub(off[i + 1], off[a]));
            } else {
                v->left[i] = css_px_add(x, css_px_sub(raw[b], raw[i + 1]));
                v->right[i] = i == a ? css_px_add(x, w) : css_px_add(x, css_px_sub(raw[b], raw[i]));
            }
        }
        x = css_px_add(x, w);
    }
    if (reordered) v->left[n] = v->right[n] = x;
    /* An atomic inline's box stands after the expansion before it, where a character's ink alone does. */
    for (i = 0; v->lead != NULL && i < n; i++)
        if (m->items[line.from + i].kind == TEXT_RUN_ITEM_ATOMIC) v->left[i] = css_px_add(v->left[i], v->lead[i]);
    if (v->left != off) layout_job_scratch_free(off);
    layout_job_scratch_free(raw);
    layout_job_scratch_free(plo);
    layout_job_scratch_free(lv);
    layout_job_scratch_free(map);
}

static size_t tr_visual_index(const TextRunVisualLine *v, size_t i)
{
    DCHECK(v != NULL && v->left != NULL, "a reordered line was read after its release, or never placed");
    DCHECKF(v->line.from <= i && i <= v->line.to, "item %zu was read from a reordered line [%zu, %zu)", i,
            v->line.from, v->line.to);
    return i - v->line.from;
}

CssPx text_run_visual_line_left(const TextRunVisualLine *v, size_t i)
{
    return v->left[tr_visual_index(v, i)];
}

CssPx text_run_visual_line_right(const TextRunVisualLine *v, size_t i)
{
    return v->right[tr_visual_index(v, i)];
}

bool text_run_visual_line_rtl(const TextRunVisualLine *v, size_t i)
{
    size_t k = tr_visual_index(v, i);

    return v->rtl != NULL && v->rtl[k];
}

CssPx text_run_visual_line_lead(const TextRunVisualLine *v, size_t i)
{
    const size_t k = tr_visual_index(v, i);

    return v->lead != NULL && i < v->line.to ? v->lead[k] : css_px(0.0);
}

void text_run_visual_line_release(TextRunVisualLine *v)
{
    DCHECK(v != NULL && v->left != NULL, "a reordered line was released twice, or never placed");
    if (v->right != v->left + 1) layout_job_scratch_free(v->right);
    layout_job_scratch_free(v->left);
    layout_job_scratch_free(v->rtl);
    layout_job_scratch_free(v->lead);
    v->left = v->right = v->lead = NULL;
    v->rtl = NULL;
}
