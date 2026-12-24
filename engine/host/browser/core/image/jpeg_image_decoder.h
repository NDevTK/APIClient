/* Blink's JPEGImageDecoder and JPEGImageReader (platform/image-decoders/jpeg/jpeg_image_decoder.cc, Chromium
 * 155.0.8059.84) over libjpeg-turbo at that Chromium's DEPS pin (engine/libjpeg_turbo.mjs): a JPEG's natural size
 * and its first frame as non-premultiplied RGBA8, top row first.
 * Each call resumes the reader over the bytes revealed so far. libjpeg suspends when it runs out of them, and the
 * reader repeats that same library call at the next call, so Blink's own decisions (which progressive scan to
 * show, when the image fails) see only the suspension at the end of every byte, as Blink's one Decode over a fully
 * received image does. A malformed datastream is libjpeg's error, which ends the decode as CORRUPT. */
/* Named residual. Not covered: Chromium's SIMD inverse DCT, which saturates a sample the coefficients put out of
 * range where libjpeg-turbo's C one, which both targets compile (engine/libjpeg_turbo.mjs), wraps it through its
 * range-limit mask; only corrupt entropy data puts a sample there. Next diff builds: a SIMD libjpeg-turbo for
 * wasm64, taken by both targets. Absence shows as: a JPEG with corrupt scan data whose damaged blocks hold a
 * pixel Chrome paints dark and this engine light, or the reverse. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_JPEG_IMAGE_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_JPEG_IMAGE_DECODER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/exif_metadata.h"
#include "core/image/image_decoder.h"

typedef struct JpegImageReader JpegImageReader;

/* A reader over `in[0 .. n)`, borrowed until it is freed, toward `goal`. Allocates (CHECKed); reads nothing. */
JpegImageReader *jpeg_image_reader_new(const uint8_t *in, size_t n, ImageDecodeGoal goal);
/* Resumes the decode over `in[0 .. revealed)`, where `revealed` never shrinks and is at most `n` (asserted).
   MORE while it waits for bytes not yet revealed; any other answer ends the decode, and calling again is
   asserted against. */
ImageDecodeStatus jpeg_image_reader_decode(JpegImageReader *r, size_t revealed);
/* image_host.h's number for the conversion by the image's APP2 colour profile, once its header was read for a frame, handed to the
   caller to end; 0 before, when it has none Blink would take or that changes a sample, or once taken. */
uint32_t jpeg_image_reader_take_profile(JpegImageReader *r);
/* The image's EXIF metadata once its header was read, owned by the reader; NULL before. */
const ExifMetadata *jpeg_image_reader_exif(const JpegImageReader *r);
/* The image's size once its header was read and Blink's SetSize took it; false before. */
bool jpeg_image_reader_size(const JpegImageReader *r, uint32_t *w, uint32_t *h);
/* The frame once the decode has ended and its frame was begun, width*height*4 bytes in `*n`, handed to the caller:
   the rows libjpeg wrote and transparent black below them. NULL with `*n` 0 otherwise, or once taken. */
uint8_t *jpeg_image_reader_take_rgba(JpegImageReader *r, size_t *n);
/* For a CORRUPT answer, libjpeg's message ("#jpeg: Unsupported JPEG data precision 12") or Blink's reason, owned
   by the reader until it is freed; NULL otherwise. */
const char *jpeg_image_reader_refusal(const JpegImageReader *r);
void jpeg_image_reader_free(JpegImageReader *r);

#endif
