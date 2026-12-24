/* The image decoder: an encoded image's bytes to its natural dimensions and its first frame's pixels, as
 * non-premultiplied RGBA8 that is sRGB, top row first: Blink's ImageDecoder. host/images decodes PNG (core/image/image_host.h),
 * and the C libraries the followed Chromium decodes with the rest: libwebp for WebP (engine/libwebp.mjs), libjpeg-turbo for JPEG
 * through Blink's JPEGImageDecoder (core/image/jpeg_image_decoder.h, engine/libjpeg_turbo.mjs) and Wuffs for GIF, as Skia's
 * SkGifDecoder is (engine/wuffs.mjs), and for BMP, which Chromium decodes with Blink's C++ BMPImageReader. A step of a C
 * library's decode reveals one rest unit more of the bytes (REST_UNIT_IMAGE_DECODE_BYTES) and resumes; a frame with a colour
 * profile is then converted, a rest unit of its bytes per step. The frame stays in its encoded orientation: the header answers the
 * EXIF orientation it is drawn with and the density-corrected size, as Blink's ImageDecoder::ApplyExifMetadata reads them from a
 * JPEG's APP1 (core/image/exif_metadata.h) and Skia's PNG codec the orientation from an eXIf; Blink reads no EXIF from WebP or
 * GIF. MIME Sniffing §6.1 "Matching an image type pattern" over the bytes picks the decoder, as Blink sniffs, and everything
 * server bytes can be is an answer below, never an assert. */
/* Named residual. Not covered: ICO and CUR (Blink's ICOImageDecoder), AVIF (crabbyavif, Rust in Chromium), BMP
 * through Blink's reader and GIF through the Wuffs release Chromium compiles (wuffs-v0.3.c; engine/wuffs.mjs
 * compiles v0.4 for BMP). Next diff builds: ports of Blink's ICO and BMP readers, and v0.3 once BMP leaves Wuffs.
 * Absence shows as: an ICO or AVIF `img` firing `error` where Chrome fires `load`, and a GIF whose pixels differ
 * where the two Wuffs releases do. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/image_orientation.h"
#include "core/timing/thread_work.h"

typedef enum {
    IMAGE_DECODE_MORE = 0,       /* a rest unit was spent; call again */
    IMAGE_DECODE_DONE,           /* what was asked for is complete */
    IMAGE_DECODE_INCOMPLETE,     /* every byte was read and the decoder asked for more: the frame is partial, as
                                    Skia's kIncompleteInput is, and its bitmap holds the rows decoded */
    IMAGE_DECODE_UNSUPPORTED,    /* §6.1 matched no image pattern, or one this engine has no decoder for */
    IMAGE_DECODE_CORRUPT,        /* the decoder refused the bytes; image_decoder_refusal names how */
    IMAGE_DECODE_NO_ROOM         /* the bitmap or work buffer the image's own header asks for cannot be had */
} ImageDecodeStatus;

typedef enum {
    IMAGE_DECODE_HEADER,         /* stop once the natural dimensions are known */
    IMAGE_DECODE_FIRST_FRAME     /* decode the first frame's pixels */
} ImageDecodeGoal;

typedef struct ImageDecoder ImageDecoder;

/* Begins a decode of `bytes[0 .. n)`, borrowed: the caller keeps them alive and unchanged until the decoder is
   freed. Allocates the decoder (CHECKed); reads nothing yet. */
ImageDecoder *image_decoder_new(const uint8_t *bytes, size_t n, ImageDecodeGoal goal);
/* One rest unit of the decode, whose work, in the input of image_decoder_work_kind, is written and charged to nobody. Once it
   answers anything but MORE the decode has ended, and stepping it again is asserted against. */
ImageDecodeStatus image_decoder_step(ImageDecoder *d, size_t *work);
ThreadWorkKind image_decoder_work_kind(const ImageDecoder *d);
/* The encoded size, which the frame has, once the header was read: false before that, or when it never was. */
bool image_decoder_size(const ImageDecoder *d, uint32_t *w, uint32_t *h);
/* The EXIF orientation the frame is drawn with, the default until the header was read. */
ImageOrientation image_decoder_orientation(const ImageDecoder *d);
/* HTML §4.8.4.3.6 "Preparing an image for presentation"'s preferred density-corrected dimensions, in the encoded
   orientation, as Blink's ExtractDensityCorrectedSize computes them from the EXIF: false when they are null. */
bool image_decoder_density_corrected_size(const ImageDecoder *d, uint32_t *w, uint32_t *h);
/* The first frame's bitmap, width*height*4 bytes in `*n`, handed to the caller to free: answered after DONE,
   and after INCOMPLETE or CORRUPT once the frame had begun (the rows the decoder wrote, transparent black
   elsewhere, which is what Chrome paints). NULL with `*n` 0 otherwise, or once taken. */
uint8_t *image_decoder_take_rgba(ImageDecoder *d, size_t *n);
/* The decoder's own message for a CORRUPT answer ("#png: bad checksum"), or this file's for a size Chromium's
   decoder fails, valid until the decoder is freed; NULL for any other answer. */
const char *image_decoder_refusal(const ImageDecoder *d);
void image_decoder_free(ImageDecoder *d);

/* What an image's header states: its encoded size, the orientation it is drawn with and, when `has_preferred`,
   its preferred density-corrected dimensions in the encoded orientation. */
typedef struct {
    uint32_t width, height;
    ImageOrientation orientation;
    bool has_preferred;
    uint32_t preferred_width, preferred_height;
} ImageHeader;

/* Blink's BitmapImage::SizeWithConfig: the encoded size, or the preferred dimensions where `apply_density` and
   the header has them, transposed where `apply_orientation` and the orientation uses width as height. */
void image_header_size_with_config(const ImageHeader *hdr, bool apply_density, bool apply_orientation, uint32_t *w,
                                   uint32_t *h);

/* Blink's ImageDecoder::SetSize: false for a size whose width * height * 4 overflows an int32, which Chromium fails
   for every format (measured: 23170 square loads, 23171 square fires `error`, for PNG, JPEG and BMP alike). */
bool image_decoder_size_fits(uint32_t w, uint32_t h);

#endif
