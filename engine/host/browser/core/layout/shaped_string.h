/* A string the engine writes on a line beside the document's characters, shaped alone in one element's font: the hyphen of
 * a line that ends after U+00AD (core/layout/text_run.h) and the ellipsis of a line that is cut (core/layout/line_box.h).
 * It takes the element's `font-size`, features and `direction` and no letter or word spacing, as Blink's HyphenResult and
 * LineTruncator shape theirs, and its width is snapped once for each run of one face. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SHAPED_STRING_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SHAPED_STRING_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/fonts/font_data.h"

typedef struct {
    uint16_t glyph;
    FontId face;
    FontSynthesis synthesis;
    double x, y;         /* its origin from the string's left end and above its baseline, in CSS pixels */
} ShapedStringGlyph;

typedef struct {
    ShapedStringGlyph *v;   /* owned: free() */
    size_t n;
    CssPx width;
} ShapedString;

/* The `n` code points at `cps`, scalar values; zero of them are a string of no width. */
void shaped_string(lxb_dom_element_t *style, const uint32_t *cps, size_t n, ShapedString *out);

/* U+2010, or U+002D where the first available font of `style` has none: css-text-4 §6.3.2 "Hyphens: the
   hyphenate-character property"'s `auto`, as Blink's ComputedStyle::HyphenString reads it. */
void shaped_string_hyphen(lxb_dom_element_t *style, ShapedString *out);
/* U+2026, or three full stops where that font has none: css-overflow-3 §6.1 "Overflow Ellipsis: the text-overflow
   property"'s ellipsis, as Blink's LineTruncator writes it. */
void shaped_string_ellipsis(lxb_dom_element_t *style, ShapedString *out);

#endif
