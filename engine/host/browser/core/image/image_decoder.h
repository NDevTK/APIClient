/* The image decoder: one encoded image's bytes to its natural dimensions and its first frame's pixels, as
 * non-premultiplied RGBA8, top row first. It is Blink's ImageDecoder's role over Wuffs (engine/wuffs.mjs), the
 * library Chromium decodes GIF with, whose decoders are coroutines that suspend on a short read: a step reveals
 * one rest unit more of the bytes (solver/rest_unit.h's REST_UNIT_IMAGE_DECODE_BYTES) and resumes the decoder,
 * charged as core/timing/thread_work.h's image decode by the bytes it revealed.
 *
 * Which decoder runs is MIME Sniffing §6.1 "Matching an image type pattern" over the bytes, which is how Blink
 * picks one (the bytes decide, never the reply's type). The bytes are a server's: everything they can be is an
 * answer below, never an assert.
 *
 * Named residual. Not covered: ICO and CUR (a §6.1 row Wuffs has no decoder for), AVIF (Chromium sniffs its
 * `ftyp` box beside §6.1's table), lossy and extended WebP (image_decoder.c says why), the rows of a PNG
 * whose data ends early or breaks (Wuffs decompresses all of its image data before it filters a row), and colour
 * management (PNG's gAMA, cHRM, sRGB and iCCP, a JPEG's or WebP's ICC profile): a sample reaches the bitmap as
 * the file states it. Next diff builds: Chromium's ICO, AVIF and libwebp decoders bound beside Wuffs, a PNG
 * decode that writes each row as its data arrives, and skcms's transform from the image's profile to sRGB.
 * Absence shows as: an ICO, AVIF or lossy WebP `img` firing `error` where Chrome fires `load`, a truncated PNG
 * painting nothing where Chrome paints its top rows, and a profiled image's pixels differing from Chrome's in
 * every channel but alpha. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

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
/* One rest unit of the decode. Once it answers anything but MORE the decode has ended, and stepping it again
   is asserted against. */
ImageDecodeStatus image_decoder_step(ImageDecoder *d);
/* `image_decoder_step` until it answers anything but MORE, for a caller with no rest point between steps. */
ImageDecodeStatus image_decoder_run(ImageDecoder *d);
/* The natural dimensions, once the header was read: false before that, or when it never was. */
bool image_decoder_size(const ImageDecoder *d, uint32_t *w, uint32_t *h);
/* The first frame's bitmap, width*height*4 bytes in `*n`, handed to the caller to free: answered after DONE,
   and after INCOMPLETE or CORRUPT once the frame had begun (the rows the decoder wrote, transparent black
   elsewhere, which is what Chrome paints). NULL with `*n` 0 otherwise, or once taken. */
uint8_t *image_decoder_take_rgba(ImageDecoder *d, size_t *n);
/* The decoder's own message for a CORRUPT answer ("#png: bad checksum"), or this file's for a size Chromium's
   decoder fails; static; NULL for any other answer. */
const char *image_decoder_refusal(const ImageDecoder *d);
void image_decoder_free(ImageDecoder *d);

/* The first frame's bitmap of `bytes[0 .. n)`, decoded with no rest between steps, and its size in `*w`, `*h`;
   NULL with both 0 when the decode produced none. The caller frees it.
   Named residual. Not covered: its caller, update the rendering's paint (core/paint/box_paint.c), decodes the
   whole image inside one offer, and again at every paint. Next diff builds: the decoder held on the image
   request's record, stepped from box_paint_ready until it ends, its bitmap kept as a per-flow value beside the
   bytes. Absence shows as: a flow's slice overrun inside update the rendering step 22 with twImageDecodeBytes
   moving by a whole image within one offer. */
uint8_t *image_decoder_first_frame(const uint8_t *bytes, size_t n, uint32_t *w, uint32_t *h);

/* css-images-3 §4.1 "Object-Sizing Terminology"'s natural width and height of an encoded image, read by
   decoding its header: false when §6.1 matches no decodable format or the header does not decode. */
bool image_decoder_natural_size(const uint8_t *bytes, size_t n, uint32_t *w, uint32_t *h);

#endif
