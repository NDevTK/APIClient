/* Baseline JPEG (ITU-T T.81) of an RGB image, for HTML §4.12.5.6 "Serializing bitmaps to a file": the bytes Chrome 159
 * writes, which are libjpeg-turbo's compressor's under the options of Skia's SkJpegEncoder and Blink's ImageEncoder: 4:2:0
 * chroma (4:4:4 at a quality of 100), Huffman tables made for the image, and Google's sRGB profile.
 * Named residual. Not covered: a Display P3 bitmap is written under the sRGB profile, and the entropy coding, which needs
 * the whole image's symbols first, rests nowhere. Next diff builds: the P3 profile, and the coding a row of blocks a call.
 * Absence shows as: a P3 canvas's file dull, and a slice overrun at the end of a photograph's encoding. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_JPEG_IMAGE_ENCODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_JPEG_IMAGE_ENCODER_H

#include <stddef.h>
#include <stdint.h>

typedef struct JpegImageEncoder JpegImageEncoder;

/* The most pixels a side of a JPEG has (T.81's 16-bit X and Y, which libjpeg caps at JPEG_MAX_DIMENSION). */
#define JPEG_IMAGE_MAX_SIDE 65500u

/* An encoder of a `width` by `height` image, both from 1 to JPEG_IMAGE_MAX_SIDE, at a libjpeg quality of 0 to 100. */
JpegImageEncoder *jpeg_image_encoder_new(uint32_t width, uint32_t height, int quality);
/* The next row: `width` RGBA pixels, whose alpha is not read. */
void jpeg_image_encoder_row(JpegImageEncoder *e, const uint8_t *rgba);
uint32_t jpeg_image_encoder_rows(const JpegImageEncoder *e);
/* The file, once every row was given: `*len` bytes the caller frees with free(). */
uint8_t *jpeg_image_encoder_take(JpegImageEncoder *e, size_t *len);
void jpeg_image_encoder_free(JpegImageEncoder *e);

#endif
