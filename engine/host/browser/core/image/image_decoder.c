/* The image decoder over Wuffs. See image_decoder.h. */
#include "core/image/image_decoder.h"

#include <stdlib.h>
#include <string.h>

#include <wuffs.h>   /* the pinned store tree, engine/wuffs.mjs */

#include "check.h"
#include "core/mime/mime_sniff.h"      /* mime_sniff_image_pattern: MIME Sniffing §6.1 */
#include "core/timing/thread_work.h"
#include "solver/rest_unit.h"

typedef enum { PHASE_CONFIG, PHASE_FRAME, PHASE_ENDED } DecodePhase;

/* The refusal for a size Chromium does not take (idec_size_taken). */
static const char IDEC_SIZE_REFUSED[] = "#image decoder: a size Chromium's decoder fails";

struct ImageDecoder {
    const uint8_t *in;           /* borrowed, `n` bytes */
    size_t n;
    ImageDecodeGoal goal;
    wuffs_base__image_decoder *dec;   /* owned (malloc'd by the module's alloc), NULL for an unsupported type */
    /* The bytes as the decoder's source: the whole body, of which `src.meta.wi` are revealed so far. It is never
       closed, so a decoder that runs out of revealed bytes suspends rather than failing, as Skia's stream does. */
    wuffs_base__io_buffer src;
    DecodePhase phase;
    ImageDecodeStatus ended;     /* the answer that ended the decode; meaningful in PHASE_ENDED */
    bool have_size;
    bool frame_begun;            /* `rgba` was allocated and handed to the decoder */
    wuffs_base__image_config config;
    wuffs_base__pixel_buffer pixels;
    uint8_t *rgba;               /* owned until taken, width*height*4 */
    size_t rgba_len;
    uint8_t *work;               /* owned, the decoder's workbuf */
    size_t work_len;
    const char *refusal;         /* Wuffs' status for CORRUPT, static */
    uint32_t max_side;           /* idec_alloc's side rule for the format */
};

/* The largest side the decoder Chromium runs for a type accepts, beyond which it fails the image as Chrome 155
   does (measured: the side below loads and one more fires `error`): SkPngRustCodec's kMaxPNGSize, libjpeg-turbo's
   JPEG_MAX_DIMENSION and BMPImageReader::IsInfoHeaderValid's 1 << 16. GIF's decoder is this one and WebP's sides
   are 14-bit fields, so neither has a rule of its own. */
#define IDEC_PNG_MAX_SIDE  1000000u
#define IDEC_JPEG_MAX_SIDE 65500u
#define IDEC_BMP_MAX_SIDE  65535u

/* MIME Sniffing §6.1's image type to the Wuffs module that decodes it, with the largest side it accepts; NULL for
   a type this engine has no decoder for. A WebP is decoded only in RFC 9649 §2.6 "Simple File Format
   (Lossless)", whose chunk after §2.4's 12-byte header is 'VP8L': Wuffs' VP8 decoder upsamples chroma unlike
   libwebp's, which Chromium runs (measured, up to 70 levels apart on a 4:2:0 image), so a lossy WebP is the
   header's residual rather than a wrong bitmap. */
static wuffs_base__image_decoder *idec_alloc(const uint8_t *b, size_t n, uint32_t *max_side)
{
    const char *type = mime_sniff_image_pattern(b, n);
    wuffs_base__image_decoder *d = NULL;

    *max_side = UINT32_MAX;
    if (type == NULL) return NULL;
    if (strcmp(type, "image/png") == 0) {
        d = wuffs_png__decoder__alloc_as__wuffs_base__image_decoder();
        *max_side = IDEC_PNG_MAX_SIDE;
    } else if (strcmp(type, "image/gif") == 0) {
        d = wuffs_gif__decoder__alloc_as__wuffs_base__image_decoder();
    } else if (strcmp(type, "image/jpeg") == 0) {
        d = wuffs_jpeg__decoder__alloc_as__wuffs_base__image_decoder();
        *max_side = IDEC_JPEG_MAX_SIDE;
    } else if (strcmp(type, "image/webp") == 0) {
        if (n < 16 || memcmp(b + 12, "VP8L", 4) != 0) return NULL;
        d = wuffs_webp__decoder__alloc_as__wuffs_base__image_decoder();
    } else if (strcmp(type, "image/bmp") == 0) {
        d = wuffs_bmp__decoder__alloc_as__wuffs_base__image_decoder();
        *max_side = IDEC_BMP_MAX_SIDE;
    } else {
        return NULL;
    }
    CHECK(d != NULL, "image decoder: OOM allocating a Wuffs decoder");
    /* Skia's SkWuffsCodec sets this one quirk on the GIF decoder Chromium runs (skia issue 12055): a frame's
       LZW data running past its rectangle is ignored rather than refused. */
    if (strcmp(type, "image/gif") == 0) {
        wuffs_base__status st = wuffs_base__image_decoder__set_quirk(d, WUFFS_GIF__QUIRK_IGNORE_TOO_MUCH_PIXEL_DATA, 1);
        CHECK(wuffs_base__status__is_ok(&st), "image decoder: the GIF decoder refused a quirk it defines");
    }
    return d;
}

/* Whether Chromium would take the image's size: its decoder's side rule above, then Blink's
   ImageDecoder::SetSize, which fails an image whose width * height * 4 overflows an int32 (measured: 23170
   square loads, 23171 square fires `error`, for PNG, JPEG and BMP alike). */
static bool idec_size_taken(const ImageDecoder *d, uint32_t w, uint32_t h)
{
    return w <= d->max_side && h <= d->max_side && (uint64_t)w * h * 4 <= INT32_MAX;
}

ImageDecoder *image_decoder_new(const uint8_t *bytes, size_t n, ImageDecodeGoal goal)
{
    ImageDecoder *d;

    DCHECK(bytes != NULL || n == 0, "an image decode was handed a length with no bytes");
    DCHECK(goal == IMAGE_DECODE_HEADER || goal == IMAGE_DECODE_FIRST_FRAME, "an image decode with no goal");
    d = calloc(1, sizeof *d);
    CHECK(d != NULL, "image decoder: OOM allocating its state");
    d->in = bytes;
    d->n = n;
    d->goal = goal;
    d->dec = n ? idec_alloc(bytes, n, &d->max_side) : NULL;
    /* Wuffs' readers never write through the source's pointer. */
    d->src = wuffs_base__ptr_u8__reader((uint8_t *)(uintptr_t)bytes, n, false);
    d->src.meta.wi = 0;
    d->phase = PHASE_CONFIG;
    return d;
}

static ImageDecodeStatus idec_end(ImageDecoder *d, ImageDecodeStatus st)
{
    d->phase = PHASE_ENDED;
    d->ended = st;
    return st;
}

/* The first frame's destination: the natural size in non-premultiplied RGBA8, zeroed so a frame that does not
   cover the image, or ends early, leaves transparent black, and the decoder's workbuf. A size the image's own
   header states that cannot be allocated is NO_ROOM, never an abort. */
static ImageDecodeStatus idec_begin_frame(ImageDecoder *d)
{
    uint32_t w = wuffs_base__pixel_config__width(&d->config.pixcfg);
    uint32_t h = wuffs_base__pixel_config__height(&d->config.pixcfg);
    uint64_t work = wuffs_base__image_decoder__workbuf_len(d->dec).max_incl;
    wuffs_base__status st;

    if ((uint64_t)w * h > (SIZE_MAX / 4) || work > SIZE_MAX) return IMAGE_DECODE_NO_ROOM;
    d->rgba_len = (size_t)w * h * 4;
    d->rgba = d->rgba_len ? calloc(d->rgba_len, 1) : NULL;
    d->work_len = (size_t)work;
    d->work = d->work_len ? malloc(d->work_len) : NULL;
    if ((d->rgba_len && d->rgba == NULL) || (d->work_len && d->work == NULL)) return IMAGE_DECODE_NO_ROOM;
    wuffs_base__pixel_config__set(&d->config.pixcfg, WUFFS_BASE__PIXEL_FORMAT__RGBA_NONPREMUL,
                                  WUFFS_BASE__PIXEL_SUBSAMPLING__NONE, w, h);
    st = wuffs_base__pixel_buffer__set_from_slice(&d->pixels, &d->config.pixcfg,
                                                  wuffs_base__make_slice_u8(d->rgba, d->rgba_len));
    CHECK(wuffs_base__status__is_ok(&st), "image decoder: Wuffs refused a pixel buffer sized from its own config");
    d->frame_begun = true;
    return IMAGE_DECODE_MORE;
}

/* Resumes the decoder over what is revealed, until it suspends for more bytes or the goal is met. */
static ImageDecodeStatus idec_resume(ImageDecoder *d)
{
    for (;;) {
        wuffs_base__status st;

        if (d->phase == PHASE_CONFIG) {
            st = wuffs_base__image_decoder__decode_image_config(d->dec, &d->config, &d->src);
        } else {
            DCHECK(d->phase == PHASE_FRAME && d->frame_begun, "an image decode resumed a frame it never began");
            st = wuffs_base__image_decoder__decode_frame(d->dec, &d->pixels, &d->src, WUFFS_BASE__PIXEL_BLEND__SRC,
                                                         wuffs_base__make_slice_u8(d->work, d->work_len), NULL);
        }
        if (wuffs_base__status__is_ok(&st)) {
            if (d->phase == PHASE_FRAME) return idec_end(d, IMAGE_DECODE_DONE);
            if (!idec_size_taken(d, wuffs_base__pixel_config__width(&d->config.pixcfg),
                                 wuffs_base__pixel_config__height(&d->config.pixcfg))) {
                d->refusal = IDEC_SIZE_REFUSED;
                return idec_end(d, IMAGE_DECODE_CORRUPT);
            }
            d->have_size = true;
            if (d->goal == IMAGE_DECODE_HEADER) return idec_end(d, IMAGE_DECODE_DONE);
            d->phase = PHASE_FRAME;
            if (idec_begin_frame(d) != IMAGE_DECODE_MORE) return idec_end(d, IMAGE_DECODE_NO_ROOM);
            continue;
        }
        if (st.repr == wuffs_base__suspension__short_read) {
            if (d->src.meta.wi < d->n) return IMAGE_DECODE_MORE;
            return idec_end(d, IMAGE_DECODE_INCOMPLETE);
        }
        /* Every other suspension and note is one this file never asks for (metadata, I/O redirects), and a
           decoder's error is the bytes' doing. An error status is one whose message begins with '#'
           (wuffs_base__status__is_error's own test, spelled here so the release build's reader sees no call). */
        DCHECKF(st.repr != NULL && st.repr[0] == '#',
                "Wuffs answered %s, a status this decoder's configuration never asks for", st.repr);
        d->refusal = st.repr;
        return idec_end(d, IMAGE_DECODE_CORRUPT);
    }
}

ImageDecodeStatus image_decoder_step(ImageDecoder *d)
{
    ThreadWorkSpan span;
    size_t reveal;
    ImageDecodeStatus st;

    DCHECK(d != NULL && d->phase != PHASE_ENDED, "an image decode was stepped after it ended");
    if (d->dec == NULL) return idec_end(d, IMAGE_DECODE_UNSUPPORTED);
    reveal = d->n - d->src.meta.wi;
    if (reveal > rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES)) reveal = rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES);
    d->src.meta.wi += reveal;
    thread_work_begin(&span);
    st = idec_resume(d);
    thread_work_end(&span, THREAD_WORK_IMAGE_DECODE, reveal);
    thread_work_charge(THREAD_WORK_IMAGE_DECODE, reveal);
    return st;
}

ImageDecodeStatus image_decoder_run(ImageDecoder *d)
{
    ImageDecodeStatus st;

    do st = image_decoder_step(d); while (st == IMAGE_DECODE_MORE);
    return st;
}

bool image_decoder_size(const ImageDecoder *d, uint32_t *w, uint32_t *h)
{
    DCHECK(d != NULL && w != NULL && h != NULL, "an image's size was asked with nowhere to put it");
    if (!d->have_size) return false;
    *w = wuffs_base__pixel_config__width(&d->config.pixcfg);
    *h = wuffs_base__pixel_config__height(&d->config.pixcfg);
    return true;
}

uint8_t *image_decoder_take_rgba(ImageDecoder *d, size_t *n)
{
    uint8_t *out;

    DCHECK(d != NULL && n != NULL, "an image's pixels were taken with nowhere to put their length");
    *n = 0;
    if (d->phase != PHASE_ENDED || !d->frame_begun || d->ended == IMAGE_DECODE_NO_ROOM || d->rgba == NULL)
        return NULL;
    out = d->rgba;
    *n = d->rgba_len;
    d->rgba = NULL;
    d->rgba_len = 0;
    return out;
}

const char *image_decoder_refusal(const ImageDecoder *d)
{
    DCHECK(d != NULL, "an image decode's refusal was asked of nothing");
    return d->phase == PHASE_ENDED && d->ended == IMAGE_DECODE_CORRUPT ? d->refusal : NULL;
}

void image_decoder_free(ImageDecoder *d)
{
    if (d == NULL) return;
    free(d->dec);
    free(d->rgba);
    free(d->work);
    free(d);
}

bool image_decoder_natural_size(const uint8_t *bytes, size_t n, uint32_t *w, uint32_t *h)
{
    ImageDecoder *d = image_decoder_new(bytes, n, IMAGE_DECODE_HEADER);
    bool have = image_decoder_run(d) == IMAGE_DECODE_DONE && image_decoder_size(d, w, h);

    image_decoder_free(d);
    return have;
}

uint8_t *image_decoder_first_frame(const uint8_t *bytes, size_t n, uint32_t *w, uint32_t *h)
{
    ImageDecoder *d = image_decoder_new(bytes, n, IMAGE_DECODE_FIRST_FRAME);
    uint8_t *out;
    size_t len = 0;

    DCHECK(w != NULL && h != NULL, "an image's first frame was asked with nowhere to put its size");
    *w = *h = 0;
    (void)image_decoder_run(d);
    out = image_decoder_take_rgba(d, &len);
    if (out != NULL) {
        CHECK(image_decoder_size(d, w, h), "image decoder: a frame was begun with no size read");
        DCHECKF((size_t)*w * *h * 4 == len, "the decoder's %ux%u frame holds %zu bytes", *w, *h, len);
    }
    image_decoder_free(d);
    return out;
}
