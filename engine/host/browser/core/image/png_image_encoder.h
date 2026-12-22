/* PNG (W3C PNG Third Edition) of an RGBA image, eight bits a channel: HTML §4.12.5.6 "Serializing bitmaps to a file"'s
 * "a serialization of this bitmap's image as a file".
 * Named residual. Not covered: compression, since core/compression/deflate.h writes stored blocks, so rows are not filtered
 * either. Next diff builds: RFC 1951 §3.2.6's Huffman blocks there, and §12.7 "Filter selection" here. Absence shows as: a
 * data URL about 4 bytes a pixel long. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_PNG_IMAGE_ENCODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_PNG_IMAGE_ENCODER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct PngImageEncoder PngImageEncoder;

/* An encoder of a `width` by `height` image, both nonzero. */
PngImageEncoder *png_image_encoder_new(uint32_t width, uint32_t height);
/* The next row: `width` straight RGBA pixels. */
void png_image_encoder_row(PngImageEncoder *e, const uint8_t *rgba);
uint32_t png_image_encoder_rows(const PngImageEncoder *e);
/* The file, once every row was given: `*len` bytes the caller frees with free(). */
uint8_t *png_image_encoder_take(PngImageEncoder *e, size_t *len);
void png_image_encoder_free(PngImageEncoder *e);

#endif
