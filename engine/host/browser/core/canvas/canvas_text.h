/* HTML §4.12.5.1.5 "Text styles" and §4.12.5.1.12 "Drawing text to the bitmap": a context's font and the text
 * preparation algorithm, as Chromium's canvas does them (third_party/blink/renderer/modules/canvas/canvas2d).
 *
 * A context holds its font as the string its getter answers, whose size is absolute, and every use reads it back.
 * Named residual. Not covered: a text's preparation is one step, and an `@font-face` family is not asked for. Next diff
 * builds: the preparation as a machine that rests per shaped run, over the document's font set. Absence shows as: a chart's
 * labels in its web font painted in the fallback face.
 * Named residual. Not covered: `italic` (the faces installed have none), `font-variant-caps`, `font-stretch` and
 * `text-rendering`, which a context keeps and the preparation reads none of. Next diff builds: core/fonts/small_caps.h's
 * runs here. Absence shows as: small capitals painted as lowercase. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_TEXT_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/canvas/canvas_state.h"
#include "core/css/css_length.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/raster_path.h"

/* The string `ctx.font` answers after `value` is assigned to it on a canvas whose computed 'font-size' is `em`, malloc'd,
   or NULL for a value the setter ignores: one outside CSS's `font` grammar, or a CSS-wide keyword. */
char *canvas_font_specified(JSContext *realm, CssPx em, const char *value);
/* Whether that string depends on `em`: the size is not an absolute length. */
bool canvas_font_reads_style(const char *value);

/* The pixels a `letterSpacing` or `wordSpacing` string is at a font size of `size`: a number and a length unit, or
   -infinity for anything else, which the setters ignore. */
double canvas_text_spacing(const char *value, double size);

/* The effects of the `filter` string `value` (§4.12.5.1.20 "Filters"), its font-relative lengths against the context's
   `font`, or false for a value the setter ignores. `*out` is lexbor_malloc'd, `*n` of them. */
bool canvas_filter_effects(JSContext *realm, const char *value, const char *font, FilterEffect **out, uint32_t *n);

/* §4.12.5.1.12's measureText members, from the text's own anchor point. */
typedef struct {
    double width;
    double left, right, ascent, descent;            /* actualBoundingBox* */
    double font_ascent, font_descent;               /* fontBoundingBox* */
    double hanging, alphabetic, ideographic;        /* the baselines */
} CanvasTextMetrics;

/* A prepared text: its glyphs at their pen positions from the anchor point, and its metrics. */
typedef struct CanvasTextGlyph CanvasTextGlyph;
typedef struct {
    CanvasTextGlyph  *v;
    size_t            n;
    double            size;
    CanvasTextMetrics metrics;
} CanvasText;

/* Prepares the `len` bytes of UTF-8 at `text` under `s`; `rtl` is what a `direction` of `inherit` is. */
void canvas_text_prepare(JSContext *ctx, const CanvasState *s, const char *text, size_t len, bool rtl, CanvasText *out);
/* Appends its outlines to `out` with the anchor point at (x, y), scaled horizontally by `squeeze`. */
void canvas_text_outline(const CanvasText *t, double x, double y, double squeeze, RasterPath *out);
void canvas_text_free(CanvasText *t);

#endif
