/* The shipped engine's imports. See image_host.h. */
#include "core/image/image_host.h"

#if defined(__EMSCRIPTEN__)
#include <emscripten.h>

/* The native host defines these; a JavaScript realm that runs this module has no decoder, and says so. */
EM_JS(uint32_t, image_host_start, (const uint8_t *bytes, size_t n, uint32_t first_frame),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(void, image_host_step, (uint32_t decode, uint32_t work, uint8_t *rgba, size_t len, ImageHostStep *out),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(uint32_t, image_host_profile, (const uint8_t *icc, size_t n, uint32_t samples),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(void, image_host_convert, (uint32_t profile, uint8_t *rgba, size_t len),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(void, image_host_end, (uint32_t number), { throw new Error("@E this realm has no image decoder"); });
EM_JS(uint32_t, image_host_glyph, (uint32_t id, const uint8_t *font, size_t n, uint32_t index, uint32_t glyph, float size,
                                   uint32_t place, ImageHostGlyph *out), { throw new Error("@E this realm has no image decoder"); });
EM_JS(void, image_host_glyph_draw, (uint32_t picture, uint32_t alpha, uint8_t *rgba, size_t len),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(float, image_host_glyph_advance, (const uint8_t *font, size_t n, uint32_t index, uint32_t glyph, float size),
      { throw new Error("@E this realm has no image decoder"); });
EM_JS(size_t, image_host_emoji, (const uint32_t *text, size_t n, size_t from, uint8_t *kinds),
      { throw new Error("@E this realm has no image decoder"); });
#endif
