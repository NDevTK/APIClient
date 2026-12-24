/* HTML §4.12.5.1.5 "Text styles" and §4.12.5.1.12 "Drawing text to the bitmap": a context's font and the text
 * preparation algorithm, as Chromium's canvas does them (third_party/blink/renderer/modules/canvas/canvas2d).
 *
 * A context holds its font as the string its getter answers, whose size is absolute, and every use reads it back.
 * Named residual. Not covered: an emoji's picture. Next diff builds: it as an image beside the text's path. Absence shows as: a
 * black sign or a box where Chrome draws an emoji.
 * Named residual. Not covered: a text's preparation is one step. Next diff builds: it as a machine that rests per shaped
 * run. Absence shows as: one fillText of a long text holding its page's other tasks.
 * Named residual. Not covered: `italic` (the faces installed have none), `font-variant-caps`, `font-stretch` and
 * `text-rendering`, which a context keeps and the preparation reads none of. Next diff builds: core/fonts/small_caps.h's
 * runs here. Absence shows as: small capitals painted as lowercase. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_TEXT_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/canvas/canvas_state.h"
#include "core/canvas/canvas_computed_style.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/raster_path.h"

/* The string `ctx.font` answers after `value` is assigned to it on a canvas of the computed `style`,
   malloc'd, or NULL for a value the setter ignores: one outside CSS's `font` grammar, or a CSS-wide keyword. Its
   'font-variant-caps' and 'font-stretch' are the context's own attributes and are not in it. */
char *canvas_font_specified(JSContext *realm, const CanvasComputedStyle *style, const char *value);
/* `font`, such a string, with the `small-caps` a `fontVariantCaps` of that value adds to what the getter answers. Malloc'd. */
char *canvas_font_with_small_caps(const char *font);
/* Whether that string depends on the style: the size is not an absolute length. */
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
