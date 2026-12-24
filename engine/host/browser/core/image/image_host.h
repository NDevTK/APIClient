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

/* What a step came to. The size and the EXIF orientation (0 for none stated) are 0 before they are known. */
typedef struct {
    uint32_t state;          /* an ImageHostState */
    uint32_t width, height;
    uint32_t orientation;
    uint32_t left;           /* of the work given, what the step did not need */
} ImageHostStep;

/* Begins a PNG's decode, of its first frame or, for `first_frame` 0, of its header alone, over a copy of the bytes. Its number,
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

#endif
