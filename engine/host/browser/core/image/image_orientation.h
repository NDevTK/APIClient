/* An image's EXIF orientation, Blink's ImageOrientation (platform/graphics/image_orientation.h, Chromium
 * 155.0.8059.84): which corner of the encoded image the drawn image's first row and column start at, as EXIF's
 * Orientation tag 0x0112 states it. A frame is decoded in its encoded orientation and drawn through this, as
 * Blink's BitmapImage::Draw applies TransformFromDefault, so drawing it unoriented is the same frame. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_ORIENTATION_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_ORIENTATION_H

#include <stdbool.h>
#include <stdint.h>

/* ImageOrientationEnum, the EXIF values; every other value is reserved and reads as the default. */
typedef enum {
    IMAGE_ORIENTATION_TOP_LEFT = 1,      /* the default */
    IMAGE_ORIENTATION_TOP_RIGHT = 2,     /* mirrored along the y axis */
    IMAGE_ORIENTATION_BOTTOM_RIGHT = 3,  /* rotated 180 degrees */
    IMAGE_ORIENTATION_BOTTOM_LEFT = 4,   /* mirrored along the x axis */
    IMAGE_ORIENTATION_LEFT_TOP = 5,      /* mirrored along the x axis, then rotated 270 degrees clockwise */
    IMAGE_ORIENTATION_RIGHT_TOP = 6,     /* rotated 90 degrees clockwise */
    IMAGE_ORIENTATION_RIGHT_BOTTOM = 7,  /* mirrored along the x axis, then rotated 90 degrees clockwise */
    IMAGE_ORIENTATION_LEFT_BOTTOM = 8    /* rotated 270 degrees clockwise */
} ImageOrientation;

/* Whether `o` is one of the eight values (a value this codebase holds is always one; asserted where it is read). */
bool image_orientation_is_valid(int o);

/* UsesWidthAsHeight: orientations 5 to 8 swap the drawn width and height. */
bool image_orientation_uses_width_as_height(ImageOrientation o);

/* The drawn size of an encoded `w` by `h` image under `o`: the two transposed when `o` uses width as height. */
void image_orientation_drawn_size(ImageOrientation o, uint32_t w, uint32_t h, uint32_t *dw, uint32_t *dh);

/* The encoded pixel `*sx`, `*sy` of a `w` by `h` image that TransformFromDefault draws at pixel `x`, `y` of its
   drawn size, which lies inside that size (asserted). */
void image_orientation_source_pixel(ImageOrientation o, uint32_t w, uint32_t h, uint32_t x, uint32_t y, uint32_t *sx,
                                    uint32_t *sy);

#endif
