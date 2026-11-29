/* A PNG's natural size and its first frame as non-premultiplied RGBA8, top row first, through libpng's
 * progressive reader (libpng 1.6.58 at the followed Chromium's in-tree copy, engine/libpng.mjs, over its zlib):
 * Chromium 155 decodes PNG with SkPngRustDecoder, which no engine code may be, and libpng is the C decoder whose
 * answers matched Chrome 155's on every vector measured, truncated data included. The transforms are Blink's
 * former PNGImageDecoder's (palette and low-bit grey expanded, tRNS to alpha, 16 bits stripped to 8, grey to
 * RGB), with an opaque alpha added so every row is RGBA. Each call hands png_process_data the bytes revealed
 * since the last, so a row is written as its data arrives; a malformed datastream is libpng's error, which ends
 * the decode as CORRUPT with the rows written so far. */
/* The colour chunks (cICP, iCCP, sRGB, gAMA, cHRM) are read as Chromium's png crate keeps them and give the
 * image's colour profile as Skia's PNG codec builds it (core/image/color_profile.h); its eXIf gives the EXIF
 * metadata Skia reads the orientation from. */
/* Named residual. Not covered: an APNG's frames after the first (acTL, fcTL, fdAT), which libpng 1.6 skips as
 * unknown chunks, and a 16-bit image whose profile has no exact SkColorSpace, which Skia converts from its 16-bit
 * samples where this reader strips them to 8 first. Next diff builds: an APNG reader over the same chunks, then
 * 16-bit rows into the colour conversion. Absence shows as: an animated PNG that never advances past its default
 * image, and a 16-bit table-profiled PNG one level off Chrome in some samples. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_PNG_IMAGE_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_PNG_IMAGE_DECODER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/color_profile.h"
#include "core/image/exif_metadata.h"
#include "core/image/image_decoder.h"

typedef struct PngImageReader PngImageReader;

/* A reader over `in[0 .. n)`, borrowed until it is freed, toward `goal`. Allocates (CHECKed); reads nothing. */
PngImageReader *png_image_reader_new(const uint8_t *in, size_t n, ImageDecodeGoal goal);
/* Feeds libpng `in[fed .. revealed)`, where `revealed` never shrinks and is at most `n` (asserted). MORE while
   the goal waits on bytes not yet revealed; any other answer ends the decode, and calling again is asserted
   against. */
ImageDecodeStatus png_image_reader_decode(PngImageReader *r, size_t revealed);
/* The image's colour profile once its first IDAT was reached, handed to the caller; NULL before, when it has none
   Skia would take, or once taken. */
ColorProfile *png_image_reader_take_profile(PngImageReader *r);
/* The first eXIf chunk's EXIF metadata once the first IDAT was reached, owned by the reader; NULL before. */
const ExifMetadata *png_image_reader_exif(const PngImageReader *r);
/* The image's size once its IHDR was read and taken; false before. */
bool png_image_reader_size(const PngImageReader *r, uint32_t *w, uint32_t *h);
/* The frame once the decode has ended and its frame was begun, width*height*4 bytes in `*n`, handed to the caller:
   the rows libpng delivered and transparent black elsewhere. NULL with `*n` 0 otherwise, or once taken. */
uint8_t *png_image_reader_take_rgba(PngImageReader *r, size_t *n);
/* For a CORRUPT answer, libpng's message ("#png: IHDR: CRC error") or this file's, owned by the reader until it is
   freed; NULL otherwise. */
const char *png_image_reader_refusal(const PngImageReader *r);
void png_image_reader_free(PngImageReader *r);

#endif
