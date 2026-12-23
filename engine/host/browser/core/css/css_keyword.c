/* A CSS keyword as an ID — see core/css/css_keyword.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "core/css/css_keyword.h"

static const char *const CSS_KEYWORD_NAMES[CSS_KEYWORD_COUNT] = {
    [CSS_KEYWORD_INVALID] = NULL,
#define CSS_KEYWORD_NAME_ROW(id, name) [CSS_KEYWORD_##id] = name,
    CSS_KEYWORD_LIST(CSS_KEYWORD_NAME_ROW)
#undef CSS_KEYWORD_NAME_ROW
};

static char css_keyword_ascii_lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c - 'A' + 'a') : c;
}

/* The spelling index: a power-of-two open-addressed table over the names, at most half full, built from the immutable
   name table by the platform's declare column before any flow. A slot holds an id, CSS_KEYWORD_INVALID for none. */
#define CSS_KEYWORD_INDEX_CAP 1024u
_Static_assert(CSS_KEYWORD_COUNT * 2 <= CSS_KEYWORD_INDEX_CAP,
               "the keyword index must stay at most half full; double CSS_KEYWORD_INDEX_CAP");
static uint16_t g_index[CSS_KEYWORD_INDEX_CAP];
static bool     g_index_built;

static uint32_t css_keyword_hash(const char *ident, size_t n)
{
    uint32_t h = 0x811c9dc5u;
    size_t i;

    for (i = 0; i < n; i++) {
        h ^= (unsigned char)css_keyword_ascii_lower(ident[i]);
        h *= 0x01000193u;
    }
    return h;
}

void css_keyword_init(void)
{
    unsigned k;

    if (g_index_built) return;
    for (k = CSS_KEYWORD_INVALID + 1; k < CSS_KEYWORD_COUNT; k++) {
        const char *name = CSS_KEYWORD_NAMES[k];
        uint32_t s = css_keyword_hash(name, strlen(name)) & (CSS_KEYWORD_INDEX_CAP - 1);

        while (g_index[s] != CSS_KEYWORD_INVALID) {
            DCHECKF(strcmp(CSS_KEYWORD_NAMES[g_index[s]], name) != 0, "core/css/css_keyword.h lists `%s` twice", name);
            s = (s + 1) & (CSS_KEYWORD_INDEX_CAP - 1);
        }
        g_index[s] = (uint16_t)k;
    }
    g_index_built = true;
}

CssKeyword css_keyword_of(const char *ident, size_t n)
{
    uint32_t s;
    size_t i;

    DCHECK(ident != NULL, "a keyword was looked up with no identifier");
    DCHECK(g_index_built, "a keyword was looked up before the platform's declare column built the spelling index");
    for (s = css_keyword_hash(ident, n) & (CSS_KEYWORD_INDEX_CAP - 1); g_index[s] != CSS_KEYWORD_INVALID;
         s = (s + 1) & (CSS_KEYWORD_INDEX_CAP - 1)) {
        const char *name = CSS_KEYWORD_NAMES[g_index[s]];

        if (strlen(name) != n) continue;
        for (i = 0; i < n && css_keyword_ascii_lower(ident[i]) == name[i]; i++) {}
        if (i == n) return (CssKeyword)g_index[s];
    }
    return CSS_KEYWORD_INVALID;
}

const char *css_keyword_name(CssKeyword k)
{
    DCHECKF(k > CSS_KEYWORD_INVALID && k < CSS_KEYWORD_COUNT, "keyword id %u names no keyword", (unsigned)k);
    return CSS_KEYWORD_NAMES[k];
}

/* The sets another set's grammar is composed of, each its own function so a composed set reads them rather
   than asking css_keyword_set_has again. Their productions are cited at their rows below. */
static bool kw_size(CssKeyword k)
{
    return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_STRETCH || k == CSS_KEYWORD_MIN_CONTENT ||
           k == CSS_KEYWORD_MAX_CONTENT || k == CSS_KEYWORD_FIT_CONTENT;
}

static bool kw_absolute_size(CssKeyword k)
{
    return k == CSS_KEYWORD_XX_SMALL || k == CSS_KEYWORD_X_SMALL || k == CSS_KEYWORD_SMALL ||
           k == CSS_KEYWORD_MEDIUM || k == CSS_KEYWORD_LARGE || k == CSS_KEYWORD_X_LARGE ||
           k == CSS_KEYWORD_XX_LARGE || k == CSS_KEYWORD_XXX_LARGE;
}

static bool kw_display_outside(CssKeyword k)
{
    return k == CSS_KEYWORD_BLOCK || k == CSS_KEYWORD_INLINE || k == CSS_KEYWORD_RUN_IN;
}

static bool kw_display_inside(CssKeyword k)
{
    return k == CSS_KEYWORD_FLOW || k == CSS_KEYWORD_FLOW_ROOT || k == CSS_KEYWORD_TABLE ||
           k == CSS_KEYWORD_FLEX || k == CSS_KEYWORD_GRID || k == CSS_KEYWORD_RUBY;
}

static bool kw_display_internal(CssKeyword k)
{
    return k == CSS_KEYWORD_TABLE_ROW_GROUP || k == CSS_KEYWORD_TABLE_HEADER_GROUP ||
           k == CSS_KEYWORD_TABLE_FOOTER_GROUP || k == CSS_KEYWORD_TABLE_ROW || k == CSS_KEYWORD_TABLE_CELL ||
           k == CSS_KEYWORD_TABLE_COLUMN_GROUP || k == CSS_KEYWORD_TABLE_COLUMN ||
           k == CSS_KEYWORD_TABLE_CAPTION || k == CSS_KEYWORD_RUBY_BASE || k == CSS_KEYWORD_RUBY_TEXT ||
           k == CSS_KEYWORD_RUBY_BASE_CONTAINER || k == CSS_KEYWORD_RUBY_TEXT_CONTAINER;
}

static bool kw_display_box(CssKeyword k)
{
    return k == CSS_KEYWORD_CONTENTS || k == CSS_KEYWORD_NONE;
}

static bool kw_display_legacy(CssKeyword k)
{
    return k == CSS_KEYWORD_INLINE_BLOCK || k == CSS_KEYWORD_INLINE_TABLE || k == CSS_KEYWORD_INLINE_FLEX ||
           k == CSS_KEYWORD_INLINE_GRID || k == CSS_KEYWORD_WEBKIT_BOX || k == CSS_KEYWORD_WEBKIT_INLINE_BOX;
}

/* The baselines both `dominant-baseline` and `alignment-baseline` name. */
static bool kw_baseline(CssKeyword k)
{
    return k == CSS_KEYWORD_ALPHABETIC || k == CSS_KEYWORD_IDEOGRAPHIC || k == CSS_KEYWORD_MIDDLE ||
           k == CSS_KEYWORD_CENTRAL || k == CSS_KEYWORD_MATHEMATICAL || k == CSS_KEYWORD_HANGING ||
           k == CSS_KEYWORD_TEXT_BEFORE_EDGE || k == CSS_KEYWORD_TEXT_AFTER_EDGE;
}

/* Each set is the keyword arm of the `Computed value:` line of the properties core/css/css_property_id.h
   gives it, read off the `Value:` line beside it. */
bool css_keyword_set_has(CssKeywordSet set, CssKeyword k)
{
    switch (set) {
    case CSS_KEYWORDS_UNTYPED:
        DFAILF("keyword %u was tested against a TEXT-shaped property's keyword set, which is not typed yet; "
               "give that row a set and its computed value a typed arm",
               (unsigned)k);
        return false;
    /* css-box-4 §4.1 "Page-relative (Physical) Padding Properties…" (`<length-percentage [0,∞]>`). */
    case CSS_KEYWORDS_NONE:
        return false;
    /* css-box-4 §3.1 "Page-relative (Physical) Margin Properties…": `<length-percentage> | auto`. */
    case CSS_KEYWORDS_MARGIN:
    /* css-position-3 §3.1 "Box Insets: the top, right, bottom, left, inset-block-start, inset-inline-start,
       inset-block-end, and inset-inline-end properties": `auto | <length-percentage>`. */
    case CSS_KEYWORDS_INSET:
        return k == CSS_KEYWORD_AUTO;
    /* css-sizing-3 §3.1.1 "Preferred Size Properties…" and §3.1.2 "Minimum Size Properties…": `auto |
       <box-size>`, where css-sizing-3 §3.2 "Sizing Values: the <length-percentage>, auto | none, stretch,
       min-content, max-content, and fit-content values" defines `<box-size> = <length-percentage [0,∞]> | stretch |
       min-content | max-content | fit-content`. */
    case CSS_KEYWORDS_SIZE:
        return kw_size(k);
    /* css-sizing-3 §3.1.3 "Maximum Size Properties…": `none | <box-size>`. */
    case CSS_KEYWORDS_MAX_SIZE:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_STRETCH || k == CSS_KEYWORD_MIN_CONTENT ||
               k == CSS_KEYWORD_MAX_CONTENT || k == CSS_KEYWORD_FIT_CONTENT;
    /* css-inline-3 §4.2.3 "Post-Alignment Shift: the baseline-shift longhand": `<length-percentage> | sub |
       super | top | center | bottom`. */
    case CSS_KEYWORDS_BASELINE_SHIFT:
        return k == CSS_KEYWORD_SUB || k == CSS_KEYWORD_SUPER || k == CSS_KEYWORD_TOP ||
               k == CSS_KEYWORD_CENTER || k == CSS_KEYWORD_BOTTOM;
    /* css-flexbox-1 §7.2.3 "The flex-basis property": `content | <'width'>`. */
    /* css-gaps-1 §2.1 "Row and Column Gutters: the row-gap and column-gap properties": `normal |
       <length-percentage [0,∞]> | <line-width>`, whose <line-width> keywords Chrome 155 refuses. */
    case CSS_KEYWORDS_GAP:
        return k == CSS_KEYWORD_NORMAL;
    /* css-multicol-2 §4.1 "The Inline Size of Columns: the column-width property" and §4.2 "The Block Size of Columns:
       the column-height property": `auto | <length [0,∞]>`. */
    case CSS_KEYWORDS_COLUMN_SIZE:
        return k == CSS_KEYWORD_AUTO;
    /* css-multicol-2 §4.4 "The overflow direction: the column-wrap property" */
    case CSS_KEYWORDS_COLUMN_WRAP:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_WRAP || k == CSS_KEYWORD_NOWRAP;
    /* css-multicol-2 §7.1 "column-span" and §8.1 "Column Balancing: the column-fill property". Chrome 159.0.8154.112
       refuses the first's `auto` and `<integer>`, and the second's `balance-all`. */
    case CSS_KEYWORDS_COLUMN_SPAN:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_ALL;
    case CSS_KEYWORDS_COLUMN_FILL:
        return k == CSS_KEYWORD_BALANCE || k == CSS_KEYWORD_AUTO;
    /* css-text-4 §8.1 "Word Spacing: the word-spacing property" and §8.2 "Tracking: the letter-spacing property":
       `normal | <length-percentage>`. */
    case CSS_KEYWORDS_TEXT_SPACING:
        return k == CSS_KEYWORD_NORMAL;
    /* css-text-decor-4 §2.4 "Text Decoration Line Thickness: the text-decoration-thickness property": `auto | from-font |
       <length-percentage>`. */
    case CSS_KEYWORDS_TEXT_DECORATION_THICKNESS:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_FROM_FONT;
    /* css-text-decor-4 §2.8 "Text Underline Offset: the text-underline-offset property": `auto | <length-percentage>`. */
    case CSS_KEYWORDS_TEXT_UNDERLINE_OFFSET:
        return k == CSS_KEYWORD_AUTO;
    /* css-text-decor-4 §2.10.4's `text-decoration-skip-ink`: `auto | none | all`. */
    case CSS_KEYWORDS_TEXT_DECORATION_SKIP_INK:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_ALL;
    /* css-text-4 §4.3 "White Space Collapsing: the white-space-collapse property", without the `preserve-spaces` and
       `discard` Chrome 159.0.8154.112 refuses. */
    case CSS_KEYWORDS_WHITE_SPACE_COLLAPSE:
        return k == CSS_KEYWORD_COLLAPSE || k == CSS_KEYWORD_PRESERVE || k == CSS_KEYWORD_PRESERVE_BREAKS ||
               k == CSS_KEYWORD_BREAK_SPACES;
    /* css-text-4 §5.1 "Deciding Whether to Wrap: the text-wrap-mode property". */
    case CSS_KEYWORDS_TEXT_WRAP_MODE:
        return k == CSS_KEYWORD_WRAP || k == CSS_KEYWORD_NOWRAP;
    /* css-text-4 §5.4 "Selecting How to Wrap: the text-wrap-style property", without the `avoid-orphans` Chrome
       159.0.8154.112 refuses. */
    case CSS_KEYWORDS_TEXT_WRAP_STYLE:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_BALANCE || k == CSS_KEYWORD_STABLE || k == CSS_KEYWORD_PRETTY;
    /* css-text-4 §7.5 "Justification Method: the text-justify property", without the `ruby` Chrome 159.0.8154.112 refuses. */
    case CSS_KEYWORDS_TEXT_JUSTIFY:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_INTER_WORD || k == CSS_KEYWORD_INTER_CHARACTER;
    /* css-text-4 §6.1 "Breaking Rules for Letters: the word-break property": `normal | break-all | keep-all | manual |
       auto-phrase | break-word`, of which Chrome 159.0.8154.112 refuses `manual`. */
    case CSS_KEYWORDS_WORD_BREAK:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_BREAK_ALL || k == CSS_KEYWORD_KEEP_ALL ||
               k == CSS_KEYWORD_AUTO_PHRASE || k == CSS_KEYWORD_BREAK_WORD;
    /* css-text-4 §6.2 "Line Breaking Strictness: the line-break property": `auto | loose | normal | strict | anywhere`. */
    case CSS_KEYWORDS_LINE_BREAK:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_LOOSE || k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_STRICT ||
               k == CSS_KEYWORD_ANYWHERE;
    /* css-text-4 §6.3.1 "Hyphenation Control: the hyphens property": `none | manual | auto`. */
    case CSS_KEYWORDS_HYPHENS:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_MANUAL || k == CSS_KEYWORD_AUTO;
    /* css-text-4 §6.4 "Overflow Wrapping: the overflow-wrap (word-wrap) property": `normal | break-word | anywhere`. */
    case CSS_KEYWORDS_OVERFLOW_WRAP:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_BREAK_WORD || k == CSS_KEYWORD_ANYWHERE;
    /* The properties of Chrome's first flexible box, `display: -webkit-box` (its css_properties.json5). */
    case CSS_KEYWORDS_WEBKIT_BOX_ORIENT:
        return k == CSS_KEYWORD_HORIZONTAL || k == CSS_KEYWORD_VERTICAL || k == CSS_KEYWORD_INLINE_AXIS ||
               k == CSS_KEYWORD_BLOCK_AXIS;
    case CSS_KEYWORDS_WEBKIT_BOX_DIRECTION:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_REVERSE;
    case CSS_KEYWORDS_WEBKIT_BOX_ALIGN:
        return k == CSS_KEYWORD_STRETCH || k == CSS_KEYWORD_START || k == CSS_KEYWORD_END || k == CSS_KEYWORD_CENTER ||
               k == CSS_KEYWORD_BASELINE;
    case CSS_KEYWORDS_WEBKIT_BOX_PACK:
        return k == CSS_KEYWORD_START || k == CSS_KEYWORD_END || k == CSS_KEYWORD_CENTER || k == CSS_KEYWORD_JUSTIFY;
    /* css-text-4 §2.1 "Case Transforms: the text-transform property". Chrome 159.0.8154.112 refuses its
       `full-width` and `full-size-kana`. */
    case CSS_KEYWORDS_TEXT_TRANSFORM:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_CAPITALIZE || k == CSS_KEYWORD_UPPERCASE ||
               k == CSS_KEYWORD_LOWERCASE || k == CSS_KEYWORD_MATH_AUTO;
    case CSS_KEYWORDS_FLEX_BASIS:
        return k == CSS_KEYWORD_CONTENT || kw_size(k);
    /* css-position-3 §2 "Choosing A Positioning Scheme: position property": `static | relative | absolute |
       sticky | fixed`. */
    case CSS_KEYWORDS_POSITION:
        return k == CSS_KEYWORD_STATIC || k == CSS_KEYWORD_RELATIVE || k == CSS_KEYWORD_ABSOLUTE ||
               k == CSS_KEYWORD_STICKY || k == CSS_KEYWORD_FIXED;
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property": `content-box | border-box`. */
    case CSS_KEYWORDS_BOX_SIZING:
        return k == CSS_KEYWORD_CONTENT_BOX || k == CSS_KEYWORD_BORDER_BOX;
    /* CSS 2 §9.5.2 "Controlling flow next to floats: the clear property"'s `none | left | right | both` and
       css-logical-1 §2.2 "Flow-Relative Values for the float and clear Properties"' `inline-start | inline-end`:
       Chrome 155's set, lexbor's `clear` row (names.py states the measurement). */
    case CSS_KEYWORDS_CLEAR:
        return k == CSS_KEYWORD_INLINE_START || k == CSS_KEYWORD_INLINE_END || k == CSS_KEYWORD_LEFT ||
               k == CSS_KEYWORD_RIGHT || k == CSS_KEYWORD_BOTH || k == CSS_KEYWORD_NONE;
    /* css-backgrounds-3 §3.3 "Line Thickness: the border-width properties": `<line-width> = <length [0,∞]> |
       thin | medium | thick`. */
    case CSS_KEYWORDS_LINE_WIDTH:
        return k == CSS_KEYWORD_THIN || k == CSS_KEYWORD_MEDIUM || k == CSS_KEYWORD_THICK;
    /* css-fonts-4 §2.5 "Font size: the font-size property": `<absolute-size> | <relative-size> |
       <length-percentage [0,∞]> | math`, where `<relative-size>` is `[ larger | smaller ]`. */
    case CSS_KEYWORDS_FONT_SIZE:
        return kw_absolute_size(k) || k == CSS_KEYWORD_LARGER ||
               k == CSS_KEYWORD_SMALLER || k == CSS_KEYWORD_MATH;
    /* css-fonts-4 §2.5's `<absolute-size>`: `[ xx-small | x-small | small | medium | large | x-large |
       xx-large | xxx-large ]`. */
    case CSS_KEYWORDS_ABSOLUTE_SIZE:
        return kw_absolute_size(k);
    /* css-display-3 §2 "Box Layout Modes: the display property"'s productions. `<display-outside> = block |
       inline | run-in`; `<display-inside> = flow | flow-root | table | flex | grid | ruby`; `<display-internal>
       = table-row-group | table-header-group | table-footer-group | table-row | table-cell | table-column-group
       | table-column | table-caption | ruby-base | ruby-text | ruby-base-container | ruby-text-container`;
       `<display-box> = contents | none`; `<display-legacy> = inline-block | inline-table | inline-flex |
       inline-grid`. */
    case CSS_KEYWORDS_DISPLAY_OUTSIDE:
        return kw_display_outside(k);
    case CSS_KEYWORDS_DISPLAY_INSIDE:
        return kw_display_inside(k);
    case CSS_KEYWORDS_DISPLAY_INTERNAL:
        return kw_display_internal(k);
    case CSS_KEYWORDS_DISPLAY_BOX:
        return kw_display_box(k);
    case CSS_KEYWORDS_DISPLAY_LEGACY:
        return kw_display_legacy(k);
    case CSS_KEYWORDS_DISPLAY:
        return k == CSS_KEYWORD_LIST_ITEM || kw_display_outside(k) ||
               kw_display_inside(k) ||
               kw_display_internal(k) ||
               kw_display_box(k) || kw_display_legacy(k);
    /* css-flexbox-1 §5.1 "Flex Flow Direction: the flex-direction property": `row | row-reverse | column |
       column-reverse`. */
    case CSS_KEYWORDS_FLEX_DIRECTION:
        return k == CSS_KEYWORD_ROW || k == CSS_KEYWORD_ROW_REVERSE || k == CSS_KEYWORD_COLUMN ||
               k == CSS_KEYWORD_COLUMN_REVERSE;
    /* css-flexbox-1 §5.2 "Flex Line Wrapping: the flex-wrap property": `nowrap | wrap | wrap-reverse`. */
    case CSS_KEYWORDS_FLEX_WRAP:
        return k == CSS_KEYWORD_NOWRAP || k == CSS_KEYWORD_WRAP || k == CSS_KEYWORD_WRAP_REVERSE;
    /* css-writing-modes-4 §2.1 "Specifying Directionality: the direction property": `ltr | rtl`. */
    case CSS_KEYWORDS_DIRECTION:
        return k == CSS_KEYWORD_LTR || k == CSS_KEYWORD_RTL;
    /* css-writing-modes-4 §3.2 "Block Flow Direction: the writing-mode property": `horizontal-tb | vertical-rl
       | vertical-lr | sideways-rl | sideways-lr`. */
    case CSS_KEYWORDS_WRITING_MODE:
        return k == CSS_KEYWORD_HORIZONTAL_TB || k == CSS_KEYWORD_VERTICAL_RL || k == CSS_KEYWORD_VERTICAL_LR ||
               k == CSS_KEYWORD_SIDEWAYS_RL || k == CSS_KEYWORD_SIDEWAYS_LR;
    /* css-writing-modes-4 §5.1 "Orienting Text: the text-orientation property": `mixed | upright | sideways`. */
    case CSS_KEYWORDS_TEXT_ORIENTATION:
        return k == CSS_KEYWORD_MIXED || k == CSS_KEYWORD_UPRIGHT || k == CSS_KEYWORD_SIDEWAYS;
    /* css-tables-3 §3.5.1 "The Table-Layout property": `auto | fixed`. */
    case CSS_KEYWORDS_TABLE_LAYOUT:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_FIXED;
    /* css-tables-3 §3.5.2 "The Border-Collapse property": `separate | collapse`. */
    case CSS_KEYWORDS_BORDER_COLLAPSE:
        return k == CSS_KEYWORD_SEPARATE || k == CSS_KEYWORD_COLLAPSE;
    /* css-tables-3 §3.5.3 "The Caption-Side property": `top | bottom`. */
    case CSS_KEYWORDS_CAPTION_SIDE:
        return k == CSS_KEYWORD_TOP || k == CSS_KEYWORD_BOTTOM;
    /* css-display-3 §4 "Invisibility: the visibility property": `visible | hidden | collapse`. */
    case CSS_KEYWORDS_VISIBILITY:
        return k == CSS_KEYWORD_VISIBLE || k == CSS_KEYWORD_HIDDEN || k == CSS_KEYWORD_COLLAPSE;
    /* css-backgrounds-3 §3.2 "Line Patterns: the border-style properties": `<line-style> = none | hidden |
       dotted | dashed | solid | double | groove | ridge | inset | outset`. */
    case CSS_KEYWORDS_LINE_STYLE:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_HIDDEN || k == CSS_KEYWORD_DOTTED ||
               k == CSS_KEYWORD_DASHED || k == CSS_KEYWORD_SOLID || k == CSS_KEYWORD_DOUBLE ||
               k == CSS_KEYWORD_GROOVE || k == CSS_KEYWORD_RIDGE || k == CSS_KEYWORD_INSET ||
               k == CSS_KEYWORD_OUTSET;
    /* css-ui-4 §3.3 "Outline Patterns: the outline-style property": `auto | <outline-line-style>`, which is
       <line-style> without `hidden`. */
    case CSS_KEYWORDS_OUTLINE_STYLE:
        return k != CSS_KEYWORD_HIDDEN && (k == CSS_KEYWORD_AUTO || css_keyword_set_has(CSS_KEYWORDS_LINE_STYLE, k));
    /* css-ui-4 §6.2 "Exclusion from Hit-testing: the pointer-events property"'s `auto | none`, and the values SVG 2 §15.6
       "The 'pointer-events' property" adds for SVG elements, which Chrome 159.0.8154.112 takes on any element, hits a CSS
       box under as under `auto`, and serializes in lowercase.
       Named residual. Not covered: a shape under one of them is hit by its box, whatever its fill, stroke and visibility.
       Next diff builds: the shape's own geometry in core/layout/hit_test.h. Absence shows as: a click beside a thin SVG
       line, inside its box, taking the line. */
    case CSS_KEYWORDS_POINTER_EVENTS:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_BOUNDING_BOX ||
               k == CSS_KEYWORD_VISIBLEPAINTED || k == CSS_KEYWORD_VISIBLEFILL || k == CSS_KEYWORD_VISIBLESTROKE ||
               k == CSS_KEYWORD_VISIBLE || k == CSS_KEYWORD_PAINTED || k == CSS_KEYWORD_FILL || k == CSS_KEYWORD_STROKE ||
               k == CSS_KEYWORD_ALL;
    /* css-lists-3 §3.5 "Positioning Markers: The list-style-position property": `inside | outside`. */
    case CSS_KEYWORDS_LIST_STYLE_POSITION:
        return k == CSS_KEYWORD_INSIDE || k == CSS_KEYWORD_OUTSIDE;
    /* css-inline-3 §4.2.1 "Alignment Baseline Source: the baseline-source longhand": `auto | first | last`. */
    case CSS_KEYWORDS_BASELINE_SOURCE:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_FIRST || k == CSS_KEYWORD_LAST;
    /* css-fonts-4 §6.3 "Kerning: the font-kerning property": `auto | normal | none`. */
    case CSS_KEYWORDS_FONT_KERNING:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_NONE;
    /* css-fonts-4 §2.8.1 "Controlling synthesized bold: The font-synthesis-weight property" and §2.8.3's
       small caps, `auto | none`; §2.8.2's style adds `oblique-only`, which Chrome 155 refuses. */
    case CSS_KEYWORDS_FONT_SYNTHESIS:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_NONE;
    /* css-fonts-4 §6.6 "Capitalization: the font-variant-caps property" */
    case CSS_KEYWORDS_FONT_VARIANT_CAPS:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_SMALL_CAPS || k == CSS_KEYWORD_ALL_SMALL_CAPS ||
               k == CSS_KEYWORD_PETITE_CAPS || k == CSS_KEYWORD_ALL_PETITE_CAPS || k == CSS_KEYWORD_UNICASE ||
               k == CSS_KEYWORD_TITLING_CAPS;
    /* css-fonts-4 §6.5 "Subscript and superscript forms: the font-variant-position property" */
    case CSS_KEYWORDS_FONT_VARIANT_POSITION:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_SUB || k == CSS_KEYWORD_SUPER;
    /* css-fonts-4 §9.3 "Selecting the text presentation style: the font-variant-emoji property" */
    case CSS_KEYWORDS_FONT_VARIANT_EMOJI:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_TEXT || k == CSS_KEYWORD_EMOJI ||
               k == CSS_KEYWORD_UNICODE;
    /* css-inline-3 §4.2.2 "Alignment Baseline Type: the alignment-baseline longhand"'s `baseline | <baseline-metric>`, which
       are `vertical-align`'s too. */
    case CSS_KEYWORDS_VERTICAL_ALIGN_BASELINE:
        return k == CSS_KEYWORD_BASELINE || k == CSS_KEYWORD_TEXT_BOTTOM || k == CSS_KEYWORD_ALPHABETIC ||
               k == CSS_KEYWORD_IDEOGRAPHIC || k == CSS_KEYWORD_MIDDLE || k == CSS_KEYWORD_CENTRAL ||
               k == CSS_KEYWORD_MATHEMATICAL || k == CSS_KEYWORD_HANGING || k == CSS_KEYWORD_TEXT_TOP;
    /* What Chrome 159.0.8154.112 takes of `alignment-baseline` itself: SVG 1.1's names of the edges for the last two. */
    case CSS_KEYWORDS_ALIGNMENT_BASELINE:
        if (k == CSS_KEYWORD_TEXT_TOP || k == CSS_KEYWORD_TEXT_BOTTOM) return true;
        /* fallthrough */
    case CSS_KEYWORDS_ALIGNMENT_BASELINE_DECLARED:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_BASELINE || k == CSS_KEYWORD_BEFORE_EDGE ||
               k == CSS_KEYWORD_AFTER_EDGE || kw_baseline(k);
    /* css-inline-3 §4.1 "Dominant Baselines: the dominant-baseline property", as Chrome 159.0.8154.112 takes SVG 1.1's
       values of it. */
    case CSS_KEYWORDS_DOMINANT_BASELINE:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_USE_SCRIPT || k == CSS_KEYWORD_NO_CHANGE ||
               k == CSS_KEYWORD_RESET_SIZE || kw_baseline(k);
    /* SVG 2 §11.10.1.1 "Text alignment, the ‘text-anchor’ property": `start | middle | end`. */
    case CSS_KEYWORDS_TEXT_ANCHOR:
        return k == CSS_KEYWORD_START || k == CSS_KEYWORD_MIDDLE || k == CSS_KEYWORD_END;
    /* css-overflow-3 §3.1 "Managing Overflow: the overflow-x, overflow-y, and overflow properties": `visible |
       hidden | clip | scroll | auto`. `overlay` is a legacy value alias of `auto`, converted at parse time
       (css-cascade-5 §4.1.1 "Value Aliasing"), so it is in no computed value and in no set. */
    case CSS_KEYWORDS_OVERFLOW:
        return k == CSS_KEYWORD_VISIBLE || k == CSS_KEYWORD_HIDDEN || k == CSS_KEYWORD_CLIP ||
               k == CSS_KEYWORD_SCROLL || k == CSS_KEYWORD_AUTO;
    /* compositing-2 §3.4.1 "The mix-blend-mode property": `<blend-mode> | plus-lighter`, `<blend-mode> = normal |
       darken | multiply | color-burn | lighten | screen | color-dodge | overlay | soft-light | hard-light |
       difference | exclusion | hue | saturation | color | luminosity`. */
    case CSS_KEYWORDS_MIX_BLEND_MODE:
        return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_DARKEN || k == CSS_KEYWORD_MULTIPLY ||
               k == CSS_KEYWORD_COLOR_BURN || k == CSS_KEYWORD_LIGHTEN || k == CSS_KEYWORD_SCREEN ||
               k == CSS_KEYWORD_COLOR_DODGE || k == CSS_KEYWORD_OVERLAY || k == CSS_KEYWORD_SOFT_LIGHT ||
               k == CSS_KEYWORD_HARD_LIGHT || k == CSS_KEYWORD_DIFFERENCE || k == CSS_KEYWORD_EXCLUSION ||
               k == CSS_KEYWORD_HUE || k == CSS_KEYWORD_SATURATION || k == CSS_KEYWORD_COLOR ||
               k == CSS_KEYWORD_LUMINOSITY || k == CSS_KEYWORD_PLUS_LIGHTER;
    /* compositing-2 §3.4.2 "The isolation property": `<isolation-mode> = auto | isolate`. */
    case CSS_KEYWORDS_ISOLATION:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_ISOLATE;
    /* css-images-3 §5.1 "Orienting an Image on the Page: the image-orientation property": `from-image | none |
       [ <angle> || flip ]`, whose third arm the section makes "optional to implement and deprecated"; Chrome
       155 parses only the two keywords (measured: CSS.supports answers false for `90deg`, `flip`, `0deg`). */
    case CSS_KEYWORDS_IMAGE_ORIENTATION:
        return k == CSS_KEYWORD_FROM_IMAGE || k == CSS_KEYWORD_NONE;
    /* css-images-3 §5.2 "Determining How To Scale an Image: the image-rendering property": `auto | smooth |
       high-quality | pixelated | crisp-edges`, of which Chrome 159.0.8154.112 refuses the second and third, and takes
       `-webkit-optimize-contrast`, which draws as `auto`. */
    case CSS_KEYWORDS_IMAGE_RENDERING:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_PIXELATED || k == CSS_KEYWORD_CRISP_EDGES ||
               k == CSS_KEYWORD_WEBKIT_OPTIMIZE_CONTRAST;
    /* css-images-3 §4.5 "Sizing Objects: the object-fit property": `fill | contain | cover | none | scale-down`.
       Chrome 155 refuses css-images-4's `[contain | cover] || scale-down` (measured: `contain scale-down` drops). */
    case CSS_KEYWORDS_OBJECT_FIT:
        return k == CSS_KEYWORD_FILL || k == CSS_KEYWORD_CONTAIN || k == CSS_KEYWORD_COVER || k == CSS_KEYWORD_NONE ||
               k == CSS_KEYWORD_SCALE_DOWN;
    /* css-transforms-1 §5 "Transform reference box: the transform-box property": `content-box | border-box | fill-box |
       stroke-box | view-box`. */
    case CSS_KEYWORDS_TRANSFORM_BOX:
        return k == CSS_KEYWORD_CONTENT_BOX || k == CSS_KEYWORD_BORDER_BOX || k == CSS_KEYWORD_FILL_BOX ||
               k == CSS_KEYWORD_STROKE_BOX || k == CSS_KEYWORD_VIEW_BOX;
    /* css-transforms-2 §10 "The backface-visibility Property": `visible | hidden`. */
    case CSS_KEYWORDS_BACKFACE_VISIBILITY:
        return k == CSS_KEYWORD_VISIBLE || k == CSS_KEYWORD_HIDDEN;
    /* css-transforms-2 §7 "The transform-style Property": `flat | preserve-3d`. */
    case CSS_KEYWORDS_TRANSFORM_STYLE:
        return k == CSS_KEYWORD_FLAT || k == CSS_KEYWORD_PRESERVE_3D;
    /* css-scrollbars-1 §3 "Scrollbar Thickness: the scrollbar-width property": `auto | thin | none`, whose
       lengths are core/paint/scrollbar_theme.h's. */
    case CSS_KEYWORDS_SCROLLBAR_WIDTH:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_THIN || k == CSS_KEYWORD_NONE;
    /* css-overflow-3 §5.2 "Reserving space for the scrollbar: the scrollbar-gutter property": `auto | stable && both-edges?`,
       the pair as core/css/css_scrollbar.h writes it. */
    case CSS_KEYWORDS_SCROLLBAR_GUTTER:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_STABLE || k == CSS_KEYWORD_STABLE_BOTH_EDGES;
    /* css-contain-2 §4 "Suppressing An Element's Contents Entirely: the content-visibility property": `visible | auto | hidden`. */
    case CSS_KEYWORDS_CONTENT_VISIBILITY:
        return k == CSS_KEYWORD_VISIBLE || k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_HIDDEN;
    /* css-overscroll-1 §4.3 "Physical Longhands for overscroll-behavior": `contain | none | auto | chain`. */
    case CSS_KEYWORDS_OVERSCROLL_BEHAVIOR:
        return k == CSS_KEYWORD_CONTAIN || k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_CHAIN;
    /* css-ui-4 §4.1 "Resizing Boxes: the resize property": `none | both | horizontal | vertical | block | inline`,
       and Chrome 155's `auto`, which core/css/css_computed_value.c's cv_keyword computes to `both`. */
    case CSS_KEYWORDS_RESIZE:
        return k == CSS_KEYWORD_NONE || k == CSS_KEYWORD_BOTH || k == CSS_KEYWORD_HORIZONTAL ||
               k == CSS_KEYWORD_VERTICAL || k == CSS_KEYWORD_BLOCK || k == CSS_KEYWORD_INLINE || k == CSS_KEYWORD_AUTO;
    /* SVG 2 §13.10.2 "The 'text-rendering' property": `auto | optimizeSpeed | optimizeLegibility |
       geometricPrecision`, which Chrome 155 serializes lowercase. */
    case CSS_KEYWORDS_TEXT_RENDERING:
        return k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_OPTIMIZESPEED || k == CSS_KEYWORD_OPTIMIZELEGIBILITY ||
               k == CSS_KEYWORD_GEOMETRICPRECISION;
    }
    DFAILF("keyword set %u is none of the sets core/css/css_keyword.h declares", (unsigned)set);
    return false;
}
