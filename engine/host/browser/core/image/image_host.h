/* The image decoders this engine asks its host for: host/images, whose Edge answers these calls over bytes and pixels the engine
 * holds, in the process the engine runs in. The shipped engine imports them (host/engine/src/imports.rs), and a native one is linked
 * with them (engine/native_host.mjs's hostStaticLib), so both run one path. A caller keeps a call's arguments alive for the call alone. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_HOST_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_HOST_H

#include <stddef.h>
#include <stdint.h>

typedef enum {
    IMAGE_HOST_RESTS,        /* the work given is done and the decode is not */
    IMAGE_HOST_SIZED,        /* the size is known: the next step draws */
    IMAGE_HOST_DONE,
    IMAGE_HOST_INCOMPLETE,   /* the bytes ended first; the picture holds what was drawn */
    IMAGE_HOST_CORRUPT       /* the bytes are not the format's; as above */
} ImageHostState;

/* What a step came to. The size and the EXIF orientation (0 for none stated) are 0 before they are known. The density-corrected size,
   0 for none, is the one Blink's ExtractDensityCorrectedSize has the image shown at. */
typedef struct {
    uint32_t state;          /* an ImageHostState */
    uint32_t width, height;
    uint32_t orientation;
    uint32_t left;           /* of the work given, what the step did not need */
    uint32_t density_corrected_width, density_corrected_height;
} ImageHostStep;

/* Begins the decode of a PNG or a JPEG, of its first frame or, for `first_frame` 0, of its header alone, over a copy of the bytes. Its number,
   which is not 0 and is ended by image_host_end. */
uint32_t image_host_start(const uint8_t *bytes, size_t n, uint32_t first_frame);
/* Goes on by about `work` (at least 1) bytes read and made. How much a decode takes in all is a function of its bytes. Once it
   answered SIZED, `rgba` is the picture's `width * height * 4` bytes, zero at first and the same at each step: non-premultiplied
   sRGB, top row first. Not stepped again once it ended. */
void image_host_step(uint32_t decode, uint32_t work, uint8_t *rgba, size_t len, ImageHostStep *out);

/* What the samples a profile came with are. */
typedef enum { IMAGE_HOST_RGB, IMAGE_HOST_GREY, IMAGE_HOST_CMYK } ImageHostSamples;

/* The conversion to sRGB of an image's samples by its ICC profile. Its number, ended by image_host_end, or 0 where the profile is
   none for such samples or changes nothing. */
uint32_t image_host_profile(const uint8_t *icc, size_t n, uint32_t samples);
/* Converts `len` bytes of non-premultiplied RGBA, whole pixels, in their place. */
void image_host_convert(uint32_t profile, uint8_t *rgba, size_t len);

void image_host_end(uint32_t number);

/* A colour font's picture of a glyph at a size: its place from the pen's whole pixel on the baseline, right and down, and the work
   of making it, a function of the font and what was asked. */
typedef struct {
    int32_t left, top;
    uint32_t width, height, work;
} ImageHostGlyph;
/* The picture 'sbix' or 'CBDT' of the face `index` of `font[0, n)` has of `glyph` at `size` pixels (more than 0), the pen standing
   `place & 3` quarters of a pixel right of a whole one and the picture slanted where `place` has 4. `id` is the caller's number for
   the face, no other's. The picture's number, which image_host_glyph_draw ends, or 0 where the font has none. */
uint32_t image_host_glyph(uint32_t id, const uint8_t *font, size_t n, uint32_t index, uint32_t glyph, float size, uint32_t place,
                          ImageHostGlyph *out);
/* Its `width * height * 4` bytes, as a step's, at `alpha` of 255. */
void image_host_glyph_draw(uint32_t picture, uint32_t alpha, uint8_t *rgba, size_t len);
/* The advance its strike gives a glyph, in pixels, or a negative number for one that 'hmtx' is to answer. */
float image_host_glyph_advance(const uint8_t *font, size_t n, uint32_t index, uint32_t glyph, float size);

/* How a character is shown: that of its token, UTS #51's sequences being one token each. */
typedef enum {
    IMAGE_HOST_TEXT, IMAGE_HOST_EMOJI,
    IMAGE_HOST_EMOJI_SELECTED, IMAGE_HOST_TEXT_SELECTED,   /* by a variation selector */
    IMAGE_HOST_TOKEN = 0x80      /* beside the kind of the first of a token */
} ImageHostEmoji;
/* Writes the kinds of `text[0, n)` from the token at `from` on, some thousands at most, and answers where it stopped. */
size_t image_host_emoji(const uint32_t *text, size_t n, size_t from, uint8_t *kinds);

#endif
