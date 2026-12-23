/* css-text-decor-4 §2 "Line Decoration: Underline, Overline, and Strike-Through" as ink: one decorating box's line on one
 * stretch of text, in its thickness (§2.4), style (§2.2), offset (§2.8) and skipping of ink (§2.10.4), and the shadows of
 * §4 "Text Shadows: the text-shadow property" that fall from it. Every number is Chrome 159.0.8154.112's, read from
 * screenshots of its lines over fonts of 10 to 60px and thicknesses of 1 to 10px. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_TEXT_DECORATION_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_TEXT_DECORATION_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/css/css_shadow.h"
#include "core/layout/line_box.h"
#include "core/paint/display_list.h"

typedef enum { TEXT_DECORATION_UNDERLINE = 1, TEXT_DECORATION_OVERLINE, TEXT_DECORATION_LINE_THROUGH } TextDecorationLine;

/* The characters `g[0..n)` of one line that a line decorates, from `x0` to `x1`, both in client coordinates as `baseline` is,
   which is the decorating box's. Each glyph stands at its own place plus (`origin_x`, `origin_y`). `line_over` is the text's
   line-over edge, which a line-through is measured from. */
typedef struct {
    const LineBoxGlyph *g;
    size_t n;
    CssPx x0, x1, baseline, line_over;
    CssPx origin_x, origin_y;
} TextDecorationSpan;

/* Lays decorating box `box`'s `line` over `span`, or one shadow of it: an underline and an overline stop at the ink they would
   cross. False where the box's colour could not be answered. */
bool text_decoration_paint(DisplayList *out, lxb_dom_element_t *box, TextDecorationLine line, const TextDecorationSpan *span,
                           const CssShadow *shadow);

#endif
