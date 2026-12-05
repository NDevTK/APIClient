/* A glyph's outline, drawn by HarfBuzz's draw API (hb_font_draw_glyph_or_fail; engine/harfbuzz.mjs builds it in)
 * into the one segment stream this engine fills, core/graphics/raster_path.h's RasterPath. HarfBuzz reads every
 * outline format a face may carry ('glyf' with its composites and variations, 'CFF ', 'CFF2'), so this is the
 * engine's one outline reader; Chromium draws with Skia's scaler, which this engine does not carry.
 *
 * Coordinates arrive in font design units (the font is at HarfBuzz's default scale, unitsPerEm) with y up from
 * the baseline, and leave in device pixels with y down: x' = origin_x + x * scale, y' = origin_y - y * scale.
 * HarfBuzz's draw session closes every contour it opens. The draw has no work budget (HB_BUDGET_UNLIMITED).
 *
 * Named residual. Not covered: a 'glyf' glyph past HarfBuzz's structural limits, which an unlimited budget
 * keeps (Glyph.hh: composite depth HB_MAX_NESTING_LEVEL, a graph edge count, HB_GLYF_MAX_POINTS) and OpenType
 * does not set ("There is no minimum nesting depth that must be supported"). Next diff builds: those limits
 * lifted in engine/harfbuzz.mjs's defines. Absence shows as: `glyph_outline_append` answering false for a
 * glyph whose outline table is valid. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_GLYPH_OUTLINE_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_GLYPH_OUTLINE_H

#include <stdbool.h>
#include <stdint.h>

#include <harfbuzz/hb.h>

#include "core/graphics/raster_path.h"

/* Appends glyph `glyph` of `font` to `out` (not cleared, so a run may share one path), placed with its pen
   position at (`origin_x`, `origin_y`), the y being the baseline, at `scale` device pixels per design unit.
   `font` is at its default scale (asserted). The placement is finite and the scale positive (asserted): both are
   this codebase's arithmetic over lengths CSS has already refused non-finite values for. Answers false when the
   face holds no outline HarfBuzz draws for the glyph (a bitmap-only or colour-only glyph); a glyph with an empty
   outline, such as U+0020's, answers true and appends nothing. */
bool glyph_outline_append(hb_font_t *font, uint16_t glyph, double origin_x, double origin_y, double scale,
                          RasterPath *out);

#endif /* ENGINE_HOST_BROWSER_CORE_FONTS_GLYPH_OUTLINE_H */
