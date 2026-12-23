/* A CSS property as an ID: the one table of the properties whose computed value core/css/css_computed_value.h
 * derives and core/css/css_computed_style.h holds, each with its name, its lexbor registry id
 * (LXB_CSS_PROPERTY_*, or __UNDEF for a property this engine registers itself) and the shape its `Computed
 * value:` line gives it. Blink's CSSPropertyID under its own name. The registry column is checked against
 * lexbor's own table when the name index is built, so a lexbor sync that renames or drops a row crashes there.
 * A property with no row is one this engine derives no computed value for. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_ID_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_ID_H

#include <stdint.h> /* lexbor/css/property/const.h uses uintptr_t without including it */

#include <lexbor/css/property/const.h>

#include "core/css/css_keyword.h"

/* What a computed value is, per its property's `Computed value:` line. */
typedef enum {
    /* a keyword, number, string or list whose computed value is its serialization: owned text */
    CSS_COMPUTED_SHAPE_TEXT = 1,
    /* "the percentage as specified or the absolute length", or a keyword as specified: a `CssLength` */
    CSS_COMPUTED_SHAPE_LENGTH,
    /* css-inline-3 §5.1 "Line Spacing: the line-height property": a keyword, a number or a length */
    CSS_COMPUTED_SHAPE_LINE_HEIGHT,
    /* CSS 2.1 §17.6.1 "The separated borders model": "two absolute lengths" */
    CSS_COMPUTED_SHAPE_BORDER_SPACING,
    /* "specified keyword": one of the row's keyword set, a `CssKeyword` */
    CSS_COMPUTED_SHAPE_KEYWORD,
    /* css-display-3 §2's "pair of keywords ... or a <display-internal> or <display-box> keyword": a CssDisplay */
    CSS_COMPUTED_SHAPE_DISPLAY,
    /* css-align-3's "specified keyword(s)": a CssAlign (core/css/css_align.h) */
    CSS_COMPUTED_SHAPE_ALIGN,
    /* css-text-3 §4.2 "Tab Character Size: the tab-size property": "the specified number or absolute length" */
    CSS_COMPUTED_SHAPE_TAB_SIZE,
    /* css-text-4 §9.1 "First Line Indentation: the text-indent property": "computed
       <length-percentage> value, plus any specified keywords", a CssTextIndent */
    CSS_COMPUTED_SHAPE_TEXT_INDENT,
    /* CSS Color 4 §15's computed `<color>`: a colour, or the keyword `currentcolor`, a `CssStyleColor` */
    CSS_COMPUTED_SHAPE_COLOR,
    /* css-grid-1 §8.3's "specified keyword, identifier, and/or integer": a CssGridLine (core/css/css_grid_placement.h) */
    CSS_COMPUTED_SHAPE_GRID_LINE,
    /* css-grid-1 §7.7's "specified keyword(s)": a CssGridAutoFlow */
    CSS_COMPUTED_SHAPE_GRID_AUTO_FLOW,
    /* css-transforms-1 §3's `none` or `<transform-list>` with lengths absolute: a CssTransformList */
    CSS_COMPUTED_SHAPE_TRANSFORM_LIST,
    /* css-transforms-2 §5's `none` or the one function translate, rotate or scale equals: a CssTransformFunction */
    CSS_COMPUTED_SHAPE_TRANSFORM_FUNCTION,
    /* css-transforms-1 §4's and css-transforms-2 §9's position with a Z offset, and css-images-3 §4.6's position, whose
       Z is 0: a CssTransformOrigin */
    CSS_COMPUTED_SHAPE_ORIGIN,
    /* css-transforms-2 §8's "the keyword none or an absolute length": a CssPerspective */
    CSS_COMPUTED_SHAPE_PERSPECTIVE,
    /* css-viewport-1 §4's "as specified, but with <percentage> converted to the equivalent <number>": a CssZoom */
    CSS_COMPUTED_SHAPE_ZOOM,
    /* css-sizing-4 §5.1's `auto? [ none | <length> ]`, "as specified, with <length> values computed": a CssContainIntrinsic */
    CSS_COMPUTED_SHAPE_CONTAIN_INTRINSIC
} CssComputedShape;

/* The range a property's grammar admits for its numeric values, which css-values-4 §9.1 "Numeric Functions"
   clamps a math function's result to at computed value time where the value is resolved by then, and at used
   value time otherwise. ALL is a value with no such bound, or none at all (a keyword). */
typedef enum {
    CSS_RANGE_ALL = 1,
    CSS_RANGE_NON_NEGATIVE   /* `[0,∞]` */
} CssValueRange;

/* X(ID, name, lexbor id, shape, range, keywords). `keywords` is the core/css/css_keyword.h set the computed
 * value's keyword arm holds; css_keyword.c cites each set's `Value:` line. The first eighteen rows share one
 * `Computed value:` line: CSS 2.1 §8.3 and §8.4's margins and paddings and §10.2 and §10.5's `width` and `height` ("the percentage as specified or the
 * absolute length"), css-sizing-3's four limits, and CSS 2.1 §9.3.2 "Box offsets: `top`, `right`, `bottom`,
 * `left`"'s insets. core/layout/used_value.c reads the limits for CSS 2.1 §10.4's and §10.7's clamp; an inset's
 * used value is §9.4.3's or §10.3.7's equation, not a per-property read, so sharing the line makes the insets
 * no used_value_px group. The border widths are css-backgrounds-3 §3.3's "absolute length, snapped as a border
 * width". `font-size` is css-fonts-4 §2.5's "an absolute length" with no percentage or keyword arm, so it has
 * its own rule. `baseline-shift` (css-inline-3 §4.2.3 "Post-Alignment Shift: the baseline-shift longhand") and
 * `flex-basis` (css-flexbox-1 §7.2.3 "The flex-basis property") take the first rows' rule whole but are neither
 * box-model lengths nor limits: a baseline shift's percentage refers to the used `line-height`, which no cascade
 * step holds, so it survives to the computed value; a flex basis adds `content` to `width`'s keywords.
 * Each KEYWORD row's property states `Computed value: specified keyword`, or `specified value` over a
 * keyword-only grammar, and is held as its ID; css_keyword.c cites the property with its set. The overflow axes'
 * one value-to-value rule is css_computed_value.c's cv_keyword. */
#define CSS_PROPERTY_LIST(X)                                                                          \
    X(MARGIN_TOP,          "margin-top",          LXB_CSS_PROPERTY_MARGIN_TOP,     LENGTH, ALL, MARGIN)           \
    X(MARGIN_RIGHT,        "margin-right",        LXB_CSS_PROPERTY_MARGIN_RIGHT,   LENGTH, ALL, MARGIN)           \
    X(MARGIN_BOTTOM,       "margin-bottom",       LXB_CSS_PROPERTY_MARGIN_BOTTOM,  LENGTH, ALL, MARGIN)           \
    X(MARGIN_LEFT,         "margin-left",         LXB_CSS_PROPERTY_MARGIN_LEFT,    LENGTH, ALL, MARGIN)           \
    X(PADDING_TOP,         "padding-top",         LXB_CSS_PROPERTY_PADDING_TOP,    LENGTH, NON_NEGATIVE, NONE)    \
    X(PADDING_RIGHT,       "padding-right",       LXB_CSS_PROPERTY_PADDING_RIGHT,  LENGTH, NON_NEGATIVE, NONE)    \
    X(PADDING_BOTTOM,      "padding-bottom",      LXB_CSS_PROPERTY_PADDING_BOTTOM, LENGTH, NON_NEGATIVE, NONE)    \
    X(PADDING_LEFT,        "padding-left",        LXB_CSS_PROPERTY_PADDING_LEFT,   LENGTH, NON_NEGATIVE, NONE)    \
    X(WIDTH,               "width",               LXB_CSS_PROPERTY_WIDTH,          LENGTH, NON_NEGATIVE, SIZE)    \
    X(HEIGHT,              "height",              LXB_CSS_PROPERTY_HEIGHT,         LENGTH, NON_NEGATIVE, SIZE)    \
    X(MIN_WIDTH,           "min-width",           LXB_CSS_PROPERTY_MIN_WIDTH,      LENGTH, NON_NEGATIVE, SIZE)    \
    X(MAX_WIDTH,           "max-width",           LXB_CSS_PROPERTY_MAX_WIDTH,      LENGTH, NON_NEGATIVE, MAX_SIZE) \
    X(MIN_HEIGHT,          "min-height",          LXB_CSS_PROPERTY_MIN_HEIGHT,     LENGTH, NON_NEGATIVE, SIZE)    \
    X(MAX_HEIGHT,          "max-height",          LXB_CSS_PROPERTY_MAX_HEIGHT,     LENGTH, NON_NEGATIVE, MAX_SIZE) \
    X(TOP,                 "top",                 LXB_CSS_PROPERTY_TOP,            LENGTH, ALL, INSET)            \
    X(RIGHT,               "right",               LXB_CSS_PROPERTY_RIGHT,          LENGTH, ALL, INSET)            \
    X(BOTTOM,              "bottom",              LXB_CSS_PROPERTY_BOTTOM,         LENGTH, ALL, INSET)            \
    X(LEFT,                "left",                LXB_CSS_PROPERTY_LEFT,           LENGTH, ALL, INSET)            \
    X(BORDER_TOP_WIDTH,    "border-top-width",    LXB_CSS_PROPERTY__UNDEF,         LENGTH, NON_NEGATIVE, LINE_WIDTH)\
    X(BORDER_RIGHT_WIDTH,  "border-right-width",  LXB_CSS_PROPERTY__UNDEF,         LENGTH, NON_NEGATIVE, LINE_WIDTH)\
    X(BORDER_BOTTOM_WIDTH, "border-bottom-width", LXB_CSS_PROPERTY__UNDEF,         LENGTH, NON_NEGATIVE, LINE_WIDTH)\
    X(BORDER_LEFT_WIDTH,   "border-left-width",   LXB_CSS_PROPERTY__UNDEF,         LENGTH, NON_NEGATIVE, LINE_WIDTH)\
    X(OUTLINE_WIDTH,       "outline-width",       LXB_CSS_PROPERTY_OUTLINE_WIDTH,  LENGTH, NON_NEGATIVE, LINE_WIDTH)\
    X(SCROLL_MARGIN_TOP,      "scroll-margin-top",    LXB_CSS_PROPERTY__UNDEF, LENGTH, ALL, NONE)                \
    X(SCROLL_MARGIN_RIGHT,    "scroll-margin-right",  LXB_CSS_PROPERTY__UNDEF, LENGTH, ALL, NONE)                \
    X(SCROLL_MARGIN_BOTTOM,   "scroll-margin-bottom", LXB_CSS_PROPERTY__UNDEF, LENGTH, ALL, NONE)                \
    X(SCROLL_MARGIN_LEFT,     "scroll-margin-left",   LXB_CSS_PROPERTY__UNDEF, LENGTH, ALL, NONE)                \
    X(SCROLL_PADDING_TOP,     "scroll-padding-top",   LXB_CSS_PROPERTY__UNDEF, LENGTH, NON_NEGATIVE, INSET)      \
    X(SCROLL_PADDING_RIGHT,   "scroll-padding-right", LXB_CSS_PROPERTY__UNDEF, LENGTH, NON_NEGATIVE, INSET)      \
    X(SCROLL_PADDING_BOTTOM,  "scroll-padding-bottom",LXB_CSS_PROPERTY__UNDEF, LENGTH, NON_NEGATIVE, INSET)      \
    X(SCROLL_PADDING_LEFT,    "scroll-padding-left",  LXB_CSS_PROPERTY__UNDEF, LENGTH, NON_NEGATIVE, INSET)      \
    X(OVERSCROLL_BEHAVIOR_X,   "overscroll-behavior-x", LXB_CSS_PROPERTY__UNDEF, KEYWORD, ALL, OVERSCROLL_BEHAVIOR) \
    X(OVERSCROLL_BEHAVIOR_Y,   "overscroll-behavior-y", LXB_CSS_PROPERTY__UNDEF, KEYWORD, ALL, OVERSCROLL_BEHAVIOR) \
    X(CONTENT_VISIBILITY,  "content-visibility",  LXB_CSS_PROPERTY__UNDEF, KEYWORD, ALL, CONTENT_VISIBILITY)          \
    X(CONTAIN_INTRINSIC_WIDTH, "contain-intrinsic-width", LXB_CSS_PROPERTY__UNDEF, CONTAIN_INTRINSIC, NON_NEGATIVE, NONE) \
    X(CONTAIN_INTRINSIC_HEIGHT, "contain-intrinsic-height", LXB_CSS_PROPERTY__UNDEF, CONTAIN_INTRINSIC, NON_NEGATIVE, NONE) \
    X(ZOOM,                "zoom",                LXB_CSS_PROPERTY__UNDEF, ZOOM, NON_NEGATIVE, UNTYPED)               \
    X(OUTLINE_OFFSET,      "outline-offset",      LXB_CSS_PROPERTY_OUTLINE_OFFSET, LENGTH, ALL, NONE)            \
    X(FONT_SIZE,           "font-size",           LXB_CSS_PROPERTY_FONT_SIZE,      LENGTH, NON_NEGATIVE, FONT_SIZE) \
    X(BASELINE_SHIFT,      "baseline-shift",      LXB_CSS_PROPERTY_BASELINE_SHIFT, LENGTH, ALL, BASELINE_SHIFT)   \
    X(FLEX_BASIS,          "flex-basis",          LXB_CSS_PROPERTY_FLEX_BASIS,     LENGTH, NON_NEGATIVE, FLEX_BASIS) \
    X(ROW_GAP,             "row-gap",             LXB_CSS_PROPERTY_ROW_GAP,        LENGTH, NON_NEGATIVE, GAP)     \
    X(COLUMN_GAP,          "column-gap",          LXB_CSS_PROPERTY_COLUMN_GAP,     LENGTH, NON_NEGATIVE, GAP)     \
    X(COLUMN_WIDTH,        "column-width",        LXB_CSS_PROPERTY_COLUMN_WIDTH,   LENGTH, NON_NEGATIVE, COLUMN_SIZE) \
    X(COLUMN_HEIGHT,       "column-height",       LXB_CSS_PROPERTY_COLUMN_HEIGHT,  LENGTH, NON_NEGATIVE, COLUMN_SIZE) \
    X(LETTER_SPACING,      "letter-spacing",      LXB_CSS_PROPERTY_LETTER_SPACING, LENGTH, ALL, TEXT_SPACING)     \
    X(WORD_SPACING,        "word-spacing",        LXB_CSS_PROPERTY_WORD_SPACING,   LENGTH, ALL, TEXT_SPACING)     \
    X(TEXT_DECORATION_THICKNESS, "text-decoration-thickness", LXB_CSS_PROPERTY_TEXT_DECORATION_THICKNESS, LENGTH, ALL, \
      TEXT_DECORATION_THICKNESS) \
    X(TEXT_UNDERLINE_OFFSET, "text-underline-offset", LXB_CSS_PROPERTY_TEXT_UNDERLINE_OFFSET, LENGTH, ALL, \
      TEXT_UNDERLINE_OFFSET) \
    X(LINE_HEIGHT,         "line-height",         LXB_CSS_PROPERTY_LINE_HEIGHT,    LINE_HEIGHT, NON_NEGATIVE, NONE) \
    X(BORDER_SPACING,      "border-spacing",      LXB_CSS_PROPERTY__UNDEF,         BORDER_SPACING, NON_NEGATIVE, NONE) \
    X(TAB_SIZE,            "tab-size",            LXB_CSS_PROPERTY_TAB_SIZE,       TAB_SIZE, NON_NEGATIVE, NONE)  \
    X(TEXT_INDENT,         "text-indent",         LXB_CSS_PROPERTY_TEXT_INDENT,    TEXT_INDENT, ALL, NONE)        \
    X(POSITION,            "position",            LXB_CSS_PROPERTY_POSITION,       KEYWORD, ALL, POSITION)        \
    X(DISPLAY,             "display",             LXB_CSS_PROPERTY_DISPLAY,        DISPLAY, ALL, DISPLAY)         \
    X(BOX_SIZING,          "box-sizing",          LXB_CSS_PROPERTY_BOX_SIZING,     KEYWORD, ALL, BOX_SIZING)      \
    X(CLEAR,               "clear",               LXB_CSS_PROPERTY_CLEAR,          KEYWORD, ALL, CLEAR)           \
    X(FLEX_DIRECTION,      "flex-direction",      LXB_CSS_PROPERTY_FLEX_DIRECTION, KEYWORD, ALL, FLEX_DIRECTION) \
    X(FLEX_WRAP,           "flex-wrap",           LXB_CSS_PROPERTY_FLEX_WRAP,      KEYWORD, ALL, FLEX_WRAP)       \
    X(DIRECTION,           "direction",           LXB_CSS_PROPERTY_DIRECTION,      KEYWORD, ALL, DIRECTION)       \
    X(WRITING_MODE,        "writing-mode",        LXB_CSS_PROPERTY_WRITING_MODE,   KEYWORD, ALL, WRITING_MODE)    \
    X(TEXT_ORIENTATION,    "text-orientation",    LXB_CSS_PROPERTY_TEXT_ORIENTATION, KEYWORD, ALL, TEXT_ORIENTATION) \
    X(CAPTION_SIDE,        "caption-side",        LXB_CSS_PROPERTY_CAPTION_SIDE,   KEYWORD, ALL, CAPTION_SIDE)    \
    X(TABLE_LAYOUT,        "table-layout",        LXB_CSS_PROPERTY_TABLE_LAYOUT,   KEYWORD, ALL, TABLE_LAYOUT)    \
    X(BORDER_COLLAPSE,     "border-collapse",     LXB_CSS_PROPERTY_BORDER_COLLAPSE, KEYWORD, ALL, BORDER_COLLAPSE) \
    X(VISIBILITY,          "visibility",          LXB_CSS_PROPERTY_VISIBILITY,     KEYWORD, ALL, VISIBILITY)      \
    X(BORDER_TOP_STYLE,    "border-top-style",    LXB_CSS_PROPERTY_BORDER_TOP_STYLE, KEYWORD, ALL, LINE_STYLE)    \
    X(BORDER_RIGHT_STYLE,  "border-right-style",  LXB_CSS_PROPERTY_BORDER_RIGHT_STYLE, KEYWORD, ALL, LINE_STYLE)  \
    X(BORDER_BOTTOM_STYLE, "border-bottom-style", LXB_CSS_PROPERTY_BORDER_BOTTOM_STYLE, KEYWORD, ALL, LINE_STYLE) \
    X(BORDER_LEFT_STYLE,   "border-left-style",   LXB_CSS_PROPERTY_BORDER_LEFT_STYLE, KEYWORD, ALL, LINE_STYLE)   \
    X(OUTLINE_STYLE,       "outline-style",       LXB_CSS_PROPERTY_OUTLINE_STYLE,  KEYWORD, ALL, OUTLINE_STYLE)  \
    X(POINTER_EVENTS,      "pointer-events",      LXB_CSS_PROPERTY_POINTER_EVENTS, KEYWORD, ALL, POINTER_EVENTS)  \
    X(LIST_STYLE_POSITION, "list-style-position", LXB_CSS_PROPERTY_LIST_STYLE_POSITION, KEYWORD, ALL, LIST_STYLE_POSITION) \
    X(DOMINANT_BASELINE,   "dominant-baseline",   LXB_CSS_PROPERTY_DOMINANT_BASELINE, KEYWORD, ALL, DOMINANT_BASELINE) \
    X(TEXT_ANCHOR,         "text-anchor",         LXB_CSS_PROPERTY__UNDEF, KEYWORD, ALL, TEXT_ANCHOR)          \
    X(ALIGNMENT_BASELINE,  "alignment-baseline",  LXB_CSS_PROPERTY_ALIGNMENT_BASELINE, KEYWORD, ALL, ALIGNMENT_BASELINE)\
    X(BASELINE_SOURCE,     "baseline-source",     LXB_CSS_PROPERTY_BASELINE_SOURCE, KEYWORD, ALL, BASELINE_SOURCE) \
    X(FONT_KERNING,        "font-kerning",        LXB_CSS_PROPERTY_FONT_KERNING,   KEYWORD, ALL, FONT_KERNING)    \
    X(FONT_SYNTHESIS_WEIGHT, "font-synthesis-weight", LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT, KEYWORD, ALL, FONT_SYNTHESIS) \
    X(FONT_SYNTHESIS_STYLE, "font-synthesis-style", LXB_CSS_PROPERTY_FONT_SYNTHESIS_STYLE, KEYWORD, ALL, FONT_SYNTHESIS) \
    X(FONT_SYNTHESIS_SMALL_CAPS, "font-synthesis-small-caps", LXB_CSS_PROPERTY_FONT_SYNTHESIS_SMALL_CAPS, KEYWORD, ALL, FONT_SYNTHESIS) \
    X(FONT_VARIANT_CAPS,   "font-variant-caps",   LXB_CSS_PROPERTY_FONT_VARIANT_CAPS, KEYWORD, ALL, FONT_VARIANT_CAPS) \
    X(FONT_VARIANT_POSITION, "font-variant-position", LXB_CSS_PROPERTY_FONT_VARIANT_POSITION, KEYWORD, ALL, FONT_VARIANT_POSITION) \
    X(FONT_VARIANT_EMOJI,  "font-variant-emoji",  LXB_CSS_PROPERTY_FONT_VARIANT_EMOJI, KEYWORD, ALL, FONT_VARIANT_EMOJI) \
    X(COLUMN_WRAP,         "column-wrap",         LXB_CSS_PROPERTY_COLUMN_WRAP,    KEYWORD, ALL, COLUMN_WRAP)     \
    X(COLUMN_SPAN,         "column-span",         LXB_CSS_PROPERTY_COLUMN_SPAN,    KEYWORD, ALL, COLUMN_SPAN)     \
    X(COLUMN_FILL,         "column-fill",         LXB_CSS_PROPERTY_COLUMN_FILL,    KEYWORD, ALL, COLUMN_FILL)     \
    X(TEXT_TRANSFORM,      "text-transform",      LXB_CSS_PROPERTY_TEXT_TRANSFORM, KEYWORD, ALL, TEXT_TRANSFORM)  \
    X(WORD_BREAK,          "word-break",          LXB_CSS_PROPERTY_WORD_BREAK,     KEYWORD, ALL, WORD_BREAK)      \
    X(LINE_BREAK,          "line-break",          LXB_CSS_PROPERTY_LINE_BREAK,     KEYWORD, ALL, LINE_BREAK)      \
    X(HYPHENS,             "hyphens",             LXB_CSS_PROPERTY_HYPHENS,        KEYWORD, ALL, HYPHENS)         \
    X(OVERFLOW_WRAP,       "overflow-wrap",       LXB_CSS_PROPERTY_OVERFLOW_WRAP,  KEYWORD, ALL, OVERFLOW_WRAP)   \
    X(WHITE_SPACE_COLLAPSE, "white-space-collapse", LXB_CSS_PROPERTY_WHITE_SPACE_COLLAPSE, KEYWORD, ALL, WHITE_SPACE_COLLAPSE) \
    X(TEXT_WRAP_MODE,      "text-wrap-mode",      LXB_CSS_PROPERTY_TEXT_WRAP_MODE, KEYWORD, ALL, TEXT_WRAP_MODE)  \
    X(TEXT_WRAP_STYLE,     "text-wrap-style",     LXB_CSS_PROPERTY_TEXT_WRAP_STYLE, KEYWORD, ALL, TEXT_WRAP_STYLE) \
    X(TEXT_JUSTIFY,        "text-justify",        LXB_CSS_PROPERTY_TEXT_JUSTIFY,   KEYWORD, ALL, TEXT_JUSTIFY)    \
    X(TEXT_DECORATION_SKIP_INK, "text-decoration-skip-ink", LXB_CSS_PROPERTY_TEXT_DECORATION_SKIP_INK, KEYWORD, ALL, \
      TEXT_DECORATION_SKIP_INK) \
    X(WEBKIT_BOX_ORIENT,   "-webkit-box-orient",  LXB_CSS_PROPERTY__WEBKIT_BOX_ORIENT, KEYWORD, ALL, WEBKIT_BOX_ORIENT) \
    X(WEBKIT_BOX_DIRECTION, "-webkit-box-direction", LXB_CSS_PROPERTY__WEBKIT_BOX_DIRECTION, KEYWORD, ALL, WEBKIT_BOX_DIRECTION) \
    X(WEBKIT_BOX_ALIGN,    "-webkit-box-align",   LXB_CSS_PROPERTY__WEBKIT_BOX_ALIGN, KEYWORD, ALL, WEBKIT_BOX_ALIGN) \
    X(WEBKIT_BOX_PACK,     "-webkit-box-pack",    LXB_CSS_PROPERTY__WEBKIT_BOX_PACK, KEYWORD, ALL, WEBKIT_BOX_PACK) \
    X(OVERFLOW_X,          "overflow-x",          LXB_CSS_PROPERTY_OVERFLOW_X,     KEYWORD, ALL, OVERFLOW)        \
    X(OVERFLOW_Y,          "overflow-y",          LXB_CSS_PROPERTY_OVERFLOW_Y,     KEYWORD, ALL, OVERFLOW)        \
    X(ALIGN_CONTENT,       "align-content",       LXB_CSS_PROPERTY_ALIGN_CONTENT,  ALIGN, ALL, NONE)              \
    X(JUSTIFY_CONTENT,     "justify-content",     LXB_CSS_PROPERTY_JUSTIFY_CONTENT, ALIGN, ALL, NONE)             \
    X(ALIGN_ITEMS,         "align-items",         LXB_CSS_PROPERTY_ALIGN_ITEMS,    ALIGN, ALL, NONE)              \
    X(JUSTIFY_ITEMS,       "justify-items",       LXB_CSS_PROPERTY_JUSTIFY_ITEMS,  ALIGN, ALL, NONE)              \
    X(ALIGN_SELF,          "align-self",          LXB_CSS_PROPERTY_ALIGN_SELF,     ALIGN, ALL, NONE)              \
    X(JUSTIFY_SELF,        "justify-self",        LXB_CSS_PROPERTY_JUSTIFY_SELF,   ALIGN, ALL, NONE)              \
    X(MIX_BLEND_MODE,      "mix-blend-mode",      LXB_CSS_PROPERTY_MIX_BLEND_MODE, KEYWORD, ALL, MIX_BLEND_MODE)  \
    X(ISOLATION,           "isolation",           LXB_CSS_PROPERTY_ISOLATION,      KEYWORD, ALL, ISOLATION)       \
    X(IMAGE_ORIENTATION,   "image-orientation",   LXB_CSS_PROPERTY_IMAGE_ORIENTATION, KEYWORD, ALL, IMAGE_ORIENTATION) \
    X(IMAGE_RENDERING,     "image-rendering",     LXB_CSS_PROPERTY_IMAGE_RENDERING, KEYWORD, ALL, IMAGE_RENDERING) \
    X(OBJECT_POSITION,     "object-position",     LXB_CSS_PROPERTY__UNDEF,         ORIGIN, ALL, NONE)            \
    X(OBJECT_FIT,          "object-fit",          LXB_CSS_PROPERTY_OBJECT_FIT,     KEYWORD, ALL, OBJECT_FIT)      \
    X(SCROLLBAR_GUTTER,    "scrollbar-gutter",    LXB_CSS_PROPERTY__UNDEF, KEYWORD, ALL, SCROLLBAR_GUTTER)       \
    X(SCROLLBAR_WIDTH,     "scrollbar-width",     LXB_CSS_PROPERTY_SCROLLBAR_WIDTH, KEYWORD, ALL, SCROLLBAR_WIDTH) \
    X(RESIZE,              "resize",              LXB_CSS_PROPERTY_RESIZE,         KEYWORD, ALL, RESIZE)          \
    X(TEXT_RENDERING,      "text-rendering",      LXB_CSS_PROPERTY_TEXT_RENDERING, KEYWORD, ALL, TEXT_RENDERING)  \
    X(TRANSFORM_BOX,       "transform-box",       LXB_CSS_PROPERTY__UNDEF,        KEYWORD, ALL, TRANSFORM_BOX)       \
    X(BACKFACE_VISIBILITY, "backface-visibility", LXB_CSS_PROPERTY__UNDEF,        KEYWORD, ALL, BACKFACE_VISIBILITY) \
    X(TRANSFORM_STYLE,     "transform-style",     LXB_CSS_PROPERTY__UNDEF,        KEYWORD, ALL, TRANSFORM_STYLE)     \
    X(TRANSFORM,           "transform",           LXB_CSS_PROPERTY__UNDEF,        TRANSFORM_LIST, ALL, NONE)         \
    X(TRANSLATE,           "translate",           LXB_CSS_PROPERTY__UNDEF,        TRANSFORM_FUNCTION, ALL, NONE)     \
    X(ROTATE,              "rotate",              LXB_CSS_PROPERTY__UNDEF,        TRANSFORM_FUNCTION, ALL, NONE)     \
    X(SCALE,               "scale",               LXB_CSS_PROPERTY__UNDEF,        TRANSFORM_FUNCTION, ALL, NONE)     \
    X(TRANSFORM_ORIGIN,    "transform-origin",    LXB_CSS_PROPERTY__UNDEF,        ORIGIN, ALL, NONE)                 \
    X(PERSPECTIVE_ORIGIN,  "perspective-origin",  LXB_CSS_PROPERTY_PERSPECTIVE_ORIGIN, ORIGIN, ALL, NONE)                 \
    X(PERSPECTIVE,         "perspective",         LXB_CSS_PROPERTY__UNDEF,        PERSPECTIVE, NON_NEGATIVE, NONE)   \
    X(GRID_ROW_START,      "grid-row-start",      LXB_CSS_PROPERTY__UNDEF,         GRID_LINE, ALL, NONE)          \
    X(GRID_ROW_END,        "grid-row-end",        LXB_CSS_PROPERTY__UNDEF,         GRID_LINE, ALL, NONE)          \
    X(GRID_COLUMN_START,   "grid-column-start",   LXB_CSS_PROPERTY__UNDEF,         GRID_LINE, ALL, NONE)          \
    X(GRID_COLUMN_END,     "grid-column-end",     LXB_CSS_PROPERTY__UNDEF,         GRID_LINE, ALL, NONE)          \
    X(GRID_AUTO_FLOW,      "grid-auto-flow",      LXB_CSS_PROPERTY__UNDEF,         GRID_AUTO_FLOW, ALL, NONE)     \
    CSS_PROPERTY_TEXT_LIST(X)

/* The text-shaped rows. Which `Computed value:` line each derives, and which algorithm reads it, is stated at
 * its arm of css_computed_value.c's derivation. */
#define CSS_PROPERTY_TEXT_LIST(X)                                                                     \
    X(FLOAT,               "float",               LXB_CSS_PROPERTY_FLOAT,          TEXT, ALL, UNTYPED)            \
    X(TEXT_ALIGN,          "text-align",          LXB_CSS_PROPERTY_TEXT_ALIGN,     TEXT, ALL, UNTYPED)            \
    X(TEXT_ALIGN_LAST,     "text-align-last",     LXB_CSS_PROPERTY_TEXT_ALIGN_LAST, TEXT, ALL, UNTYPED)            \
    X(WEBKIT_LINE_CLAMP,   "-webkit-line-clamp",  LXB_CSS_PROPERTY__WEBKIT_LINE_CLAMP, TEXT, ALL, UNTYPED)         \
    X(WEBKIT_BOX_FLEX,     "-webkit-box-flex",    LXB_CSS_PROPERTY__WEBKIT_BOX_FLEX, TEXT, ALL, UNTYPED)           \
    X(WEBKIT_BOX_ORDINAL_GROUP, "-webkit-box-ordinal-group", LXB_CSS_PROPERTY__WEBKIT_BOX_ORDINAL_GROUP, TEXT, ALL, UNTYPED) \
    X(TEXT_OVERFLOW,       "text-overflow",       LXB_CSS_PROPERTY_TEXT_OVERFLOW,  TEXT, ALL, UNTYPED)            \
    X(CONTAIN,             "contain",             LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(WILL_CHANGE,         "will-change",         LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CONTAINER_TYPE,      "container-type",      LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CONTAINER_NAME,      "container-name",      LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(OPACITY,             "opacity",             LXB_CSS_PROPERTY_OPACITY,        TEXT, ALL, UNTYPED)            \
    X(UNICODE_BIDI,        "unicode-bidi",        LXB_CSS_PROPERTY_UNICODE_BIDI,   TEXT, ALL, UNTYPED)            \
    X(TEXT_DECORATION_LINE, "text-decoration-line", LXB_CSS_PROPERTY_TEXT_DECORATION_LINE, TEXT, ALL, UNTYPED) \
    X(TEXT_DECORATION_STYLE, "text-decoration-style", LXB_CSS_PROPERTY_TEXT_DECORATION_STYLE, TEXT, ALL, UNTYPED) \
    X(COLOR,               "color",               LXB_CSS_PROPERTY_COLOR,          COLOR, ALL, UNTYPED)           \
    X(BACKGROUND_COLOR,    "background-color",    LXB_CSS_PROPERTY_BACKGROUND_COLOR, COLOR, ALL, UNTYPED)         \
    X(BORDER_TOP_COLOR,    "border-top-color",    LXB_CSS_PROPERTY_BORDER_TOP_COLOR, COLOR, ALL, UNTYPED)         \
    X(BORDER_RIGHT_COLOR,  "border-right-color",  LXB_CSS_PROPERTY_BORDER_RIGHT_COLOR, COLOR, ALL, UNTYPED)       \
    X(BORDER_BOTTOM_COLOR, "border-bottom-color", LXB_CSS_PROPERTY_BORDER_BOTTOM_COLOR, COLOR, ALL, UNTYPED)      \
    X(BORDER_LEFT_COLOR,   "border-left-color",   LXB_CSS_PROPERTY_BORDER_LEFT_COLOR, COLOR, ALL, UNTYPED)        \
    X(OUTLINE_COLOR,       "outline-color",       LXB_CSS_PROPERTY_OUTLINE_COLOR,  COLOR, ALL, UNTYPED)           \
    X(TEXT_DECORATION_COLOR, "text-decoration-color", LXB_CSS_PROPERTY_TEXT_DECORATION_COLOR, COLOR, ALL, UNTYPED) \
    X(WEBKIT_TEXT_FILL_COLOR, "-webkit-text-fill-color", LXB_CSS_PROPERTY__WEBKIT_TEXT_FILL_COLOR, COLOR, ALL, UNTYPED) \
    X(FILL,                "fill",                LXB_CSS_PROPERTY_FILL,           TEXT, ALL, UNTYPED)            \
    X(FILL_RULE,           "fill-rule",           LXB_CSS_PROPERTY_FILL_RULE,      TEXT, ALL, UNTYPED)            \
    X(FILL_OPACITY,        "fill-opacity",        LXB_CSS_PROPERTY_FILL_OPACITY,   TEXT, ALL, UNTYPED)            \
    X(STROKE,              "stroke",              LXB_CSS_PROPERTY_STROKE,         TEXT, ALL, UNTYPED)            \
    X(STROKE_WIDTH,        "stroke-width",        LXB_CSS_PROPERTY_STROKE_WIDTH,   TEXT, ALL, UNTYPED)            \
    X(STROKE_LINECAP,      "stroke-linecap",      LXB_CSS_PROPERTY_STROKE_LINECAP, TEXT, ALL, UNTYPED)            \
    X(STROKE_LINEJOIN,     "stroke-linejoin",     LXB_CSS_PROPERTY_STROKE_LINEJOIN, TEXT, ALL, UNTYPED)           \
    X(STROKE_MITERLIMIT,   "stroke-miterlimit",   LXB_CSS_PROPERTY_STROKE_MITERLIMIT, TEXT, ALL, UNTYPED)         \
    X(STROKE_DASHARRAY,    "stroke-dasharray",    LXB_CSS_PROPERTY_STROKE_DASHARRAY, TEXT, ALL, UNTYPED)          \
    X(STROKE_DASHOFFSET,   "stroke-dashoffset",   LXB_CSS_PROPERTY_STROKE_DASHOFFSET, TEXT, ALL, UNTYPED)         \
    X(STROKE_OPACITY,      "stroke-opacity",      LXB_CSS_PROPERTY_STROKE_OPACITY, TEXT, ALL, UNTYPED)            \
    X(STOP_COLOR,          "stop-color",          LXB_CSS_PROPERTY_STOP_COLOR,     COLOR, ALL, UNTYPED)           \
    X(STOP_OPACITY,        "stop-opacity",        LXB_CSS_PROPERTY_STOP_OPACITY,   TEXT, ALL, UNTYPED)            \
    X(APPEARANCE,          "appearance",          LXB_CSS_PROPERTY_APPEARANCE,     TEXT, ALL, UNTYPED)            \
    X(COLOR_SCHEME,        "color-scheme",        LXB_CSS_PROPERTY_COLOR_SCHEME,   TEXT, ALL, UNTYPED)            \
    X(FILTER,              "filter",              LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKDROP_FILTER,     "backdrop-filter",     LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CLIP_PATH,           "clip-path",           LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CLIP,                "clip",                LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CURSOR,              "cursor",              LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(USER_SELECT,         "user-select",         LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(TEXT_SIZE_ADJUST,    "text-size-adjust",    LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(ASPECT_RATIO,        "aspect-ratio",        LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(SCROLLBAR_COLOR,     "scrollbar-color",     LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(TOUCH_ACTION,        "touch-action",        LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BOX_SHADOW,          "box-shadow",          LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(TEXT_SHADOW,         "text-shadow",         LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_IMAGE,    "background-image",    LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_CLIP,     "background-clip",     LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_ORIGIN,  "background-origin",     LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_POSITION, "background-position", LXB_CSS_PROPERTY_BACKGROUND_POSITION, TEXT, ALL, UNTYPED)       \
    X(BACKGROUND_SIZE,    "background-size",       LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_REPEAT,  "background-repeat",     LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(BACKGROUND_ATTACHMENT, "background-attachment", LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_IMAGE,        "mask-image",          LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_POSITION,     "mask-position",       LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_SIZE,         "mask-size",           LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_REPEAT,       "mask-repeat",         LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_ORIGIN,       "mask-origin",         LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_CLIP,         "mask-clip",           LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_COMPOSITE,    "mask-composite",      LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(MASK_MODE,         "mask-mode",           LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(ANIMATION_NAME,            "animation-name",            LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_DURATION,        "animation-duration",        LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_TIMING_FUNCTION, "animation-timing-function", LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_ITERATION_COUNT, "animation-iteration-count", LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_DIRECTION,       "animation-direction",       LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_PLAY_STATE,      "animation-play-state",      LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_DELAY,           "animation-delay",           LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_FILL_MODE,       "animation-fill-mode",       LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(ANIMATION_COMPOSITION,     "animation-composition",     LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(TRANSITION_PROPERTY,        "transition-property",        LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(TRANSITION_DURATION,        "transition-duration",        LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(TRANSITION_TIMING_FUNCTION, "transition-timing-function", LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(TRANSITION_DELAY,           "transition-delay",           LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(TRANSITION_BEHAVIOR,        "transition-behavior",        LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED) \
    X(FLEX_GROW,           "flex-grow",           LXB_CSS_PROPERTY_FLEX_GROW,      TEXT, NON_NEGATIVE, UNTYPED)   \
    X(FLEX_SHRINK,         "flex-shrink",         LXB_CSS_PROPERTY_FLEX_SHRINK,    TEXT, NON_NEGATIVE, UNTYPED)   \
    X(ORDER,               "order",               LXB_CSS_PROPERTY_ORDER,          TEXT, ALL, UNTYPED)            \
    X(Z_INDEX,             "z-index",             LXB_CSS_PROPERTY_Z_INDEX,        TEXT, ALL, UNTYPED)            \
    X(LIST_STYLE_TYPE,     "list-style-type",     LXB_CSS_PROPERTY_LIST_STYLE_TYPE, TEXT, ALL, UNTYPED)           \
    X(LIST_STYLE_IMAGE,    "list-style-image",    LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)            \
    X(CONTENT,             "content",             LXB_CSS_PROPERTY_CONTENT,        TEXT, ALL, UNTYPED)            \
    X(COUNTER_RESET,       "counter-reset",       LXB_CSS_PROPERTY_COUNTER_RESET,  TEXT, ALL, UNTYPED)            \
    X(COUNTER_INCREMENT,   "counter-increment",   LXB_CSS_PROPERTY_COUNTER_INCREMENT, TEXT, ALL, UNTYPED)         \
    X(COUNTER_SET,         "counter-set",         LXB_CSS_PROPERTY_COUNTER_SET,    TEXT, ALL, UNTYPED)            \
    X(COLUMN_COUNT,        "column-count",        LXB_CSS_PROPERTY_COLUMN_COUNT,   TEXT, ALL, UNTYPED)            \
    X(QUOTES,              "quotes",              LXB_CSS_PROPERTY_QUOTES,         TEXT, ALL, UNTYPED)            \
    X(FONT_VARIANT_LIGATURES, "font-variant-ligatures", LXB_CSS_PROPERTY_FONT_VARIANT_LIGATURES, TEXT, ALL, UNTYPED) \
    X(FONT_VARIANT_NUMERIC, "font-variant-numeric", LXB_CSS_PROPERTY_FONT_VARIANT_NUMERIC, TEXT, ALL, UNTYPED) \
    X(FONT_VARIANT_EAST_ASIAN, "font-variant-east-asian", LXB_CSS_PROPERTY_FONT_VARIANT_EAST_ASIAN, TEXT, ALL, UNTYPED) \
    X(FONT_VARIANT_ALTERNATES, "font-variant-alternates", LXB_CSS_PROPERTY_FONT_VARIANT_ALTERNATES, TEXT, ALL, UNTYPED) \
    X(FONT_FAMILY,         "font-family",         LXB_CSS_PROPERTY_FONT_FAMILY,    TEXT, ALL, UNTYPED)            \
    X(FONT_WEIGHT,         "font-weight",         LXB_CSS_PROPERTY_FONT_WEIGHT,    TEXT, ALL, UNTYPED)            \
    X(FONT_STYLE,          "font-style",          LXB_CSS_PROPERTY_FONT_STYLE,     TEXT, ALL, UNTYPED)            \
    X(FONT_STRETCH,        "font-stretch",        LXB_CSS_PROPERTY_FONT_STRETCH,   TEXT, ALL, UNTYPED)            \
    X(FONT_FEATURE_SETTINGS, "font-feature-settings", LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED)               \
    X(FONT_VARIATION_SETTINGS, "font-variation-settings", LXB_CSS_PROPERTY__UNDEF, TEXT, ALL, UNTYPED)           \
    X(FONT_OPTICAL_SIZING, "font-optical-sizing", LXB_CSS_PROPERTY__UNDEF,         TEXT, ALL, UNTYPED)

typedef enum {
#define CSS_PROPERTY_ID_ROW(id, name, lxb, shape, range, keywords) CSS_PROPERTY_##id,
    CSS_PROPERTY_LIST(CSS_PROPERTY_ID_ROW)
#undef CSS_PROPERTY_ID_ROW
    CSS_PROPERTY_COUNT,
    /* A name with no row: answered by the name index, never stored. */
    CSS_PROPERTY_INVALID = CSS_PROPERTY_COUNT
} CssPropertyId;

/* Builds the name index and checks each row against lexbor's registry, once per process: core/platform.c's declare
   column calls it before any flow, and a later runtime's finds it built. It is process data over immutable rows,
   not agent state, so nothing releases it. */
void css_property_id_init(void);

/* The row `name` names, or CSS_PROPERTY_INVALID. One hash probe and one string compare. */
CssPropertyId css_property_id_of(const char *name);

/* The row of a name a caller asks a computed value of: `name` must have one, which is always checked, since the id indexes
   the rows. */
CssPropertyId css_property_id_asked(const char *name);

/* The row a string literal names, found by the compiler: each comparison folds, so a call site costs a constant. A literal
   no row has does not compile. */
CssPropertyId css_property_literal_has_no_row(void)
    __attribute__((error("this property has no row in core/css/css_property_id.h: build its computed value there")));
static inline __attribute__((always_inline)) CssPropertyId css_property_id_literal(const char *name)
{
#define CSS_PROPERTY_LITERAL_ROW(id, row, lxb, shape, range, keywords) \
    if (__builtin_strcmp(name, row) == 0) return CSS_PROPERTY_##id;
    CSS_PROPERTY_LIST(CSS_PROPERTY_LITERAL_ROW)
#undef CSS_PROPERTY_LITERAL_ROW
    return css_property_literal_has_no_row();
}
#define CSS_PROPERTY_ID_OF(name) \
    __builtin_choose_expr(__builtin_constant_p(name), css_property_id_literal(name), css_property_id_asked(name))

/* A row's name, shape, range and keyword set. `id` must be a row. */
const char *css_property_name(CssPropertyId id);
CssComputedShape css_property_shape(CssPropertyId id);
CssValueRange css_property_range(CssPropertyId id);
CssKeywordSet css_property_keywords(CssPropertyId id);

/* css-cascade-5 §7.2 "Inheritance"'s `Inherited:` line of the row. */
bool css_property_id_inherited(CssPropertyId id);

/* css-cascade-5 §7.1 "Initial Values"' value of a KEYWORD row. */
CssKeyword css_property_initial_keyword(CssPropertyId id);

/* Does lexbor's property registry parse the row's declarations? FALSE for a row whose registry column is
   __UNDEF, whose declarations reach the cascade as raw tokens for core/css/css_shorthand.c to validate. */
bool css_property_lexbor_parses(CssPropertyId id);

/* The row's lexbor registry id, LXB_CSS_PROPERTY__UNDEF where the registry does not carry it. */
uintptr_t css_property_lexbor_id(CssPropertyId id);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_ID_H */
