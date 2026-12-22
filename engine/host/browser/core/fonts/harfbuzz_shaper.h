/* Blink's HarfBuzzShaper (third_party/blink/renderer/platform/fonts/shaping/harfbuzz_shaper.cc): one run of text
 * of one face, script and direction shaped by HarfBuzz (engine/harfbuzz.mjs's pinned tree) into glyphs and
 * clusters: a cluster is the code points HarfBuzz draws as a unit, a ligature or a base with its marks. The
 * run's segmentation is core/fonts/run_segmenter.h's and the bidi level's.
 *
 * Positions are HarfBuzz's hb_position_t at Blink's scale: the font's scale is the CSS pixel size in 16.16
 * fixed point (Blink's SkiaScalarToHarfBuzzPosition), so an advance in CSS pixels is the value over 65536.
 * HarfBuzz's own OpenType font functions answer the advances from 'hmtx', which equal Skia's unhinted
 * subpixel advances to the 1/64 px Blink snaps a width to, against Chrome 155 with the same faces.
 *
 * Named residual. Not covered: the content language (Blink passes the element's `lang` as the buffer's
 * language, which selects 'locl' forms). Next diff builds: a language in HarfBuzzShapeRequest read from the run's
 * element. Absence shows as: a run under `lang` whose glyphs or width differ from Chrome's. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_HARFBUZZ_SHAPER_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_HARFBUZZ_SHAPER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <harfbuzz/hb.h>
#include <unicode/uscript.h>

#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"
#include "core/fonts/small_caps.h"

/* HarfBuzz's buffer context length (HB_BUFFER_CONTEXT_LENGTH): the code points on each side of a run that
   its lookups may read and that a caller hands in as context. */
#define HARFBUZZ_SHAPER_CONTEXT 5

/* One shaped glyph. `cluster` is the offset, in the text handed to `harfbuzz_shaper_shape`, of the first code
   point of the cluster the glyph belongs to; a cluster's glyphs are adjacent. `unsafe_to_break` is HarfBuzz's
   HB_GLYPH_FLAG_UNSAFE_TO_BREAK: breaking the text at the start of this glyph's cluster needs both sides
   reshaped. */
typedef struct {
    uint16_t glyph;
    bool unsafe_to_break;
    uint32_t cluster;
    int32_t x_advance, x_offset, y_offset;   /* 16.16 CSS pixels; y up from the baseline, HarfBuzz's sense */
} HarfBuzzGlyph;

typedef struct {
    FontId face;
    double font_size_px;     /* the used `font-size` in CSS pixels, non-negative and finite */
    UScriptCode script;      /* the run's resolved script (core/fonts/run_segmenter.h) */
    bool rtl;                /* the run's bidi embedding level is odd */
    const hb_feature_t *features;   /* core/fonts/font_features.h's for the run's element */
    unsigned feature_count;
    /* core/fonts/small_caps.h's case mapping, each character mapped alone as Blink's CaseMappingHarfBuzzBufferFiller
       maps a run whose length it changes: what a character maps to is one cluster. `case_locale` is
       core/intl/case_map.h's, read under a mapping only. */
    SmallCapsCase map;
    const char *case_locale;
} HarfBuzzShapeRequest;

/* Creates one HarfBuzz face per installed face over its bytes, once per process; installed_font_init calls it
   after reading the faces. */
void harfbuzz_shaper_init(void);

/* The installed face's HarfBuzz font; valid after harfbuzz_shaper_init and never freed. Read through
   core/fonts/font_data.h, as every face's is. */
hb_font_t *harfbuzz_shaper_installed_font(InstalledFont face);
/* The immutable HarfBuzz font at its default scale of the face `index` of the file `m` was read from, whose bytes are
   borrowed for its life, or NULL where HarfBuzz reads those bytes as another face. */
hb_font_t *harfbuzz_shaper_font_new(const OpenTypeMetrics *m, unsigned index);

/* Shapes `text[start, start + len)` with the rest of `text` as HarfBuzz's pre- and post-context, `len` > 0, every
   element a Unicode scalar value (asserted). Answers the glyph count and stores a newly allocated array at
   `*out`, which the caller frees with free(); the glyphs are in logical order (an RTL run's are reversed from
   HarfBuzz's visual order, so clusters ascend). */
size_t harfbuzz_shaper_shape(const HarfBuzzShapeRequest *r, const uint32_t *text, size_t text_len, size_t start,
                             size_t len, HarfBuzzGlyph **out);

#endif
