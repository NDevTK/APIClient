/* An image's embedded colour profile and the conversion of its decoded samples to sRGB through skcms
 * (engine/skcms.mjs, Skia's modules/skcms at the followed Chromium's pin): Chromium's skia::ColorProfile
 * (skia/ext/color_profile.cc) with the parts of Skia's SkColorSpace it reads, and Blink's
 * ImageDecoder::SetEmbeddedColorProfile. A profile
 * either has an exact SkColorSpace, which Blink tags the image with and paint converts to the sRGB canvas, or it
 * does not, and the decoder first converts to the closest SkColorSpace (same gamut, sRGB curve) and paint then
 * converts that. The decoded frame here is sRGB, so both conversions run on it, in that order, with the 8-bit
 * frame between them as Blink's is. Both conversions are skcms_Transform here. */
/* Named residual. Not covered: ICC parsing as Chrome 155 does it, with Skia's Rust parser unless
 * kForceSkcmsICCParsing (this file parses with skcms, Chromium's own fallback); paint's conversion through Skia's
 * raster pipeline, whose rounding skcms_Transform does not always share; a display-p3 canvas, which Chrome
 * converts the image into where the frame here is sRGB; and HDR (PQ, HLG) images, which Chrome may tone-map for an
 * SDR canvas. Next diff builds: a frame tagged with its colour space, converted at paint to the canvas's by
 * Skia's pipeline stages. Absence shows as: a profiled image one level off Chrome in a rare sample, a profile the
 * two parsers answer differently loading with other colours than Chrome's, and a wide-gamut or HDR image drawn
 * into such a canvas reading back other samples than Chrome's. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_COLOR_PROFILE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_COLOR_PROFILE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct ColorProfile ColorProfile;

/* The profile's data colour space, ColorProfile::IsRGB/IsGray/IsCMYK's question. */
typedef enum {
    COLOR_PROFILE_RGB,
    COLOR_PROFILE_GRAY,
    COLOR_PROFILE_CMYK,
    COLOR_PROFILE_OTHER
} ColorProfileDataSpace;

/* ColorProfile::Make over ICC bytes `icc[0 .. n)`, which it copies: NULL when skcms_Parse refuses them. */
ColorProfile *color_profile_from_icc(const uint8_t *icc, size_t n);
/* SkColorSpace::MakeCICP over ITU-T H.273 code points, as a PNG's cICP chunk is read: NULL for a matrix other than
   identity, narrow range, or a primaries or transfer value Skia does not name. */
ColorProfile *color_profile_from_cicp(uint8_t primaries, uint8_t transfer, uint8_t matrix, bool full_range);
/* SkCodecs::ColorProfile::Make(fn, toXYZD50) for a PNG's gAMA and cHRM as Skia's PNG codec reads them: the curve
   x^(1/gamma) over the chromaticities `chrm` (white, red, green, blue x and y; NULL for sRGB's gamut). NULL when
   the chromaticities give no matrix. `gamma` > 0 (asserted). */
ColorProfile *color_profile_from_gamma(float gamma, const float chrm[8]);
ColorProfileDataSpace color_profile_data_space(const ColorProfile *p);
/* Whether converting to sRGB changes any sample: false when the profile's colour space is sRGB. */
bool color_profile_converts(const ColorProfile *p);
/* Converts `pixels` non-premultiplied RGBA8 pixels in place from the profile to sRGB. */
void color_profile_to_srgb(const ColorProfile *p, uint8_t *rgba, size_t pixels);
void color_profile_free(ColorProfile *p);

#endif
