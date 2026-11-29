/* The image decoder over Wuffs, libwebp, libjpeg-turbo and libpng. See image_decoder.h. */
#include "core/image/image_decoder.h"

#include <float.h>
#include <limits.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <webp/decode.h>   /* the pinned store tree, engine/libwebp.mjs */
#include <webp/demux.h>
#include <wuffs.h>   /* the pinned store tree, engine/wuffs.mjs */

#include "check.h"
#include "core/image/color_profile.h"
#include "core/image/exif_metadata.h"
#include "core/image/jpeg_image_decoder.h"
#include "core/image/png_image_decoder.h"
#include "core/mime/mime_sniff.h"      /* mime_sniff_image_pattern: MIME Sniffing §6.1 */
#include "core/timing/thread_work.h"
#include "solver/metrics.h"
#include "solver/rest_unit.h"

/* PHASE_COLOR converts the ended decode's frame to sRGB, a rest unit of its bytes per step, before the decode
   answers how it ended. */
typedef enum { PHASE_CONFIG, PHASE_FRAME, PHASE_COLOR, PHASE_ENDED } DecodePhase;

/* Which library decodes the image: MIME Sniffing §6.1's type, as Blink's ImageDecoder::Create picks a decoder. */
typedef enum {
    IDEC_NONE,                   /* no pattern matched, or one this engine has no decoder for */
    IDEC_WUFFS,                  /* `dec` */
    IDEC_WEBP,                   /* libwebp, as Blink's WEBPImageDecoder is */
    IDEC_JPEG,                   /* `jpeg`, Blink's JPEGImageDecoder */
    IDEC_PNG                     /* `png`, libpng's progressive reader */
} IdecFormat;

/* The refusal for a size Chromium does not take (idec_size_taken). */
static const char IDEC_SIZE_REFUSED[] = "#image decoder: a size Chromium's decoder fails";

struct ImageDecoder {
    const uint8_t *in;           /* borrowed, `n` bytes */
    size_t n;
    ImageDecodeGoal goal;
    IdecFormat format;
    wuffs_base__image_decoder *dec;   /* owned (malloc'd by the module's alloc) for IDEC_WUFFS */
    JpegImageReader *jpeg;       /* owned, for IDEC_JPEG */
    PngImageReader *png;         /* owned, for IDEC_PNG */
    WebPDemuxer *demux;          /* owned, over all `n` bytes, once the WebP container parsed */
    WebPIDecoder *idec;          /* owned while the first frame decodes; writes into `rgba` */
    WebPDecBuffer wbuf;
    size_t frag_off, frag_len;   /* the first frame's bitstream within the bytes */
    /* The bytes as the decoder's source: the whole body, of which `src.meta.wi` are revealed so far. It is never
       closed, so a decoder that runs out of revealed bytes suspends rather than failing, as Skia's stream does. */
    wuffs_base__io_buffer src;
    DecodePhase phase;
    ColorProfile *profile;       /* owned, the image's embedded profile once its reader read one */
    size_t converted;            /* bytes of `rgba` PHASE_COLOR has converted */
    ImageDecodeStatus ended;     /* the answer that ended the decode; meaningful in PHASE_ENDED */
    bool have_size;
    ImageOrientation orientation;   /* ApplyExifMetadata's, once the size is known */
    bool has_density;            /* `density_w` by `density_h` are the preferred density-corrected dimensions */
    uint32_t density_w, density_h;
    bool frame_begun;            /* `rgba` was allocated and handed to the decoder */
    wuffs_base__image_config config;
    wuffs_base__pixel_buffer pixels;
    uint8_t *rgba;               /* owned until taken, width*height*4 */
    size_t rgba_len;
    uint8_t *work;               /* owned, the decoder's workbuf */
    size_t work_len;
    const char *refusal;         /* for CORRUPT: Wuffs' or libwebp's static status, or a reader's message */
    uint32_t max_side;           /* idec_alloc's side rule for the format */
};

/* The largest side the decoder Chromium runs for a type accepts, beyond which it fails the image as Chrome 155
   does (measured: the side below loads and one more fires `error`): BMPImageReader::IsInfoHeaderValid's 1 << 16.
   GIF's decoder is this one, WebP's sides are 14-bit fields, libjpeg refuses a side past its own
   JPEG_MAX_DIMENSION and the PNG reader states its own, so none of those has a rule here. */
#define IDEC_BMP_MAX_SIDE  65535u

/* MIME Sniffing §6.1's image type to the decoder for it, with the largest side it accepts. */
static void idec_alloc(ImageDecoder *id)
{
    const char *type = mime_sniff_image_pattern(id->in, id->n);
    wuffs_base__image_decoder *d = NULL;

    id->max_side = UINT32_MAX;
    id->format = IDEC_NONE;
    if (type == NULL) return;
    if (strcmp(type, "image/png") == 0) {
        id->format = IDEC_PNG;
        id->png = png_image_reader_new(id->in, id->n, id->goal);
        return;
    } else if (strcmp(type, "image/gif") == 0) {
        d = wuffs_gif__decoder__alloc_as__wuffs_base__image_decoder();
    } else if (strcmp(type, "image/jpeg") == 0) {
        id->format = IDEC_JPEG;
        id->jpeg = jpeg_image_reader_new(id->in, id->n, id->goal);
        return;
    } else if (strcmp(type, "image/webp") == 0) {
        id->format = IDEC_WEBP;
        return;
    } else if (strcmp(type, "image/bmp") == 0) {
        d = wuffs_bmp__decoder__alloc_as__wuffs_base__image_decoder();
        id->max_side = IDEC_BMP_MAX_SIDE;
    } else {
        return;
    }
    CHECK(d != NULL, "image decoder: OOM allocating a Wuffs decoder");
    id->format = IDEC_WUFFS;
    id->dec = d;
    /* Skia's SkWuffsCodec sets this one quirk on the GIF decoder Chromium runs (skia issue 12055): a frame's
       LZW data running past its rectangle is ignored rather than refused. */
    if (strcmp(type, "image/gif") == 0) {
        wuffs_base__status st = wuffs_base__image_decoder__set_quirk(d, WUFFS_GIF__QUIRK_IGNORE_TOO_MUCH_PIXEL_DATA, 1);
        CHECK(wuffs_base__status__is_ok(&st), "image decoder: the GIF decoder refused a quirk it defines");
    }
}

bool image_decoder_size_fits(uint32_t w, uint32_t h)
{
    return (uint64_t)w * h * 4 <= INT32_MAX;
}

/* Whether Chromium would take the image's size: its decoder's side rule above, then Blink's SetSize. */
static bool idec_size_taken(const ImageDecoder *d, uint32_t w, uint32_t h)
{
    return w <= d->max_side && h <= d->max_side && image_decoder_size_fits(w, h);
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
    if (n) idec_alloc(d);
    /* Wuffs' readers never write through the source's pointer. */
    d->src = wuffs_base__ptr_u8__reader((uint8_t *)(uintptr_t)bytes, n, false);
    d->src.meta.wi = 0;
    d->phase = PHASE_CONFIG;
    d->orientation = IMAGE_ORIENTATION_TOP_LEFT;
    return d;
}

/* gfx::SizeF's clamp: a side at or below 8 float epsilons is 0. */
static float idec_sizef_side(float f)
{
    return f > 8.0f * FLT_EPSILON ? f : 0.0f;
}

/* gfx::ToRoundedInt, base::ClampRound<int>: half away from zero, saturated. */
static int64_t idec_clamp_round(float f)
{
    float r = roundf(f);

    if (!(r == r)) return 0;
    if (r >= 2147483648.0f) return INT_MAX;
    if (r <= -2147483648.0f) return INT_MIN;
    return (int64_t)r;
}

/* Blink's ExtractDensityCorrectedSize over the encoded `pw` by `ph`: an inch ResolutionUnit, both resolutions and
   both pixel dimensions present and nonzero as gfx's sizes keep them, and the size the resolutions give at 72 dpi
   rounding to the pixel dimensions. Where HTML §4.8.4.3.6 asks that size to equal them exactly, Chrome 155
   rounds (measured: 24x16 at 139.35 dpi with dimensions 12x8 loads at 12x8, image_decoder.c's own vectors). */
static bool idec_density_corrected(const ExifMetadata *m, uint32_t pw, uint32_t ph, uint32_t *w, uint32_t *h)
{
    float rx = idec_sizef_side(m->has_x_resolution ? m->x_resolution : 0.0f);
    float ry = idec_sizef_side(m->has_y_resolution ? m->y_resolution : 0.0f);
    /* gfx::Size takes the dimensions as int, and a negative side is 0. */
    int32_t dx = (int32_t)(m->has_pixel_x_dimension ? m->pixel_x_dimension : 0);
    int32_t dy = (int32_t)(m->has_pixel_y_dimension ? m->pixel_y_dimension : 0);

    if (!m->has_resolution_unit || m->resolution_unit != 2 || rx == 0.0f || ry == 0.0f || dx <= 0 || dy <= 0)
        return false;
    /* The width is an int times the unsigned 72, so the product is unsigned before it meets the float. */
    if (idec_clamp_round(idec_sizef_side((float)(pw * 72u) / rx)) != dx ||
        idec_clamp_round(idec_sizef_side((float)(ph * 72u) / ry)) != dy)
        return false;
    *w = (uint32_t)dx;
    *h = (uint32_t)dy;
    return true;
}

/* ImageDecoder::ApplyExifMetadata once the size is known: the orientation SkExif parsed, or the default, and the
   density-corrected size. Skia's PNG codec takes only the orientation from an eXIf. */
static void idec_apply_exif(ImageDecoder *d, const ExifMetadata *m, bool density)
{
    uint32_t w = wuffs_base__pixel_config__width(&d->config.pixcfg);
    uint32_t h = wuffs_base__pixel_config__height(&d->config.pixcfg);

    DCHECK(m != NULL && d->have_size, "EXIF was applied to an image whose reader has not read its header");
    if (m->has_origin) {
        DCHECKF(image_orientation_is_valid((int)m->origin), "the EXIF parser kept an orientation of %u, which it "
                "keeps only from 1 to 8", m->origin);
        d->orientation = (ImageOrientation)m->origin;
    }
    if (density) d->has_density = idec_density_corrected(m, w, h, &d->density_w, &d->density_h);
}

static ImageDecodeStatus idec_end(ImageDecoder *d, ImageDecodeStatus st)
{
    d->phase = PHASE_ENDED;
    d->ended = st;
    return st;
}

/* A reader's decode ended with `st`: the frame it wrote, if any, is converted from the image's profile to sRGB
   before the decode answers `st`. */
static ImageDecodeStatus idec_frame_ended(ImageDecoder *d, ImageDecodeStatus st)
{
    if (d->rgba == NULL || d->profile == NULL || !color_profile_converts(d->profile)) return idec_end(d, st);
    d->phase = PHASE_COLOR;
    d->ended = st;
    return IMAGE_DECODE_MORE;
}

/* One rest unit of PHASE_COLOR, whole pixels, at least one; the bytes it converted are its work. */
static size_t idec_convert(ImageDecoder *d)
{
    size_t pixels = rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES) / 4, left = (d->rgba_len - d->converted) / 4;

    if (pixels == 0) pixels = 1;
    if (pixels > left) pixels = left;
    color_profile_to_srgb(d->profile, d->rgba + d->converted, pixels);
    d->converted += pixels * 4;
    return pixels * 4;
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

/* libwebp's answer for a bitstream it refused, as a refusal. */
static const char *idec_webp_refusal(VP8StatusCode c)
{
    switch (c) {
    case VP8_STATUS_OUT_OF_MEMORY: return "#webp: out of memory";
    case VP8_STATUS_INVALID_PARAM: return "#webp: invalid param";
    case VP8_STATUS_BITSTREAM_ERROR: return "#webp: bitstream error";
    case VP8_STATUS_UNSUPPORTED_FEATURE: return "#webp: unsupported feature";
    case VP8_STATUS_SUSPENDED: return "#webp: bitstream ends early";
    case VP8_STATUS_USER_ABORT: return "#webp: user abort";
    case VP8_STATUS_NOT_ENOUGH_DATA: return "#webp: not enough data";
    case VP8_STATUS_OK: break;
    }
    DFAIL("libwebp's success was handed to its refusal; idec_resume_webp ends the decode on it instead");
    return "#webp: refused";
}

/* WEBPImageDecoder::ReadColorProfile: a still image's ICCP chunk, kept when its profile is RGB. Blink reads none
   for an animated image. */
static ColorProfile *idec_webp_profile(ImageDecoder *d)
{
    uint32_t flags = WebPDemuxGetI(d->demux, WEBP_FF_FORMAT_FLAGS);
    WebPChunkIterator it;
    ColorProfile *p = NULL;

    if ((flags & ANIMATION_FLAG) || !(flags & ICCP_FLAG)) return NULL;
    if (WebPDemuxGetChunk(d->demux, "ICCP", 1, &it)) p = color_profile_from_icc(it.chunk.bytes, it.chunk.size);
    WebPDemuxReleaseChunkIterator(&it);
    if (p != NULL && color_profile_data_space(p) != COLOR_PROFILE_RGB) {
        color_profile_free(p);
        p = NULL;
    }
    return p;
}

/* The container and the first frame's decoder, Blink's WEBPImageDecoder::UpdateDemuxer and DecodeSingleFrame with
   all data received: a container that does not parse to its end, or holds no frame, fails the image; the canvas
   size takes Blink's SetSize rule; the first frame decodes as non-premultiplied RGBA into its rectangle of the
   zeroed canvas. */
static ImageDecodeStatus idec_webp_begin(ImageDecoder *d)
{
    WebPData data = { d->in, d->n };
    WebPDemuxState ds = WEBP_DEMUX_PARSE_ERROR;
    WebPIterator it;
    uint32_t w, h;

    d->demux = WebPDemuxPartial(&data, &ds);
    if (d->demux == NULL || ds != WEBP_DEMUX_DONE || WebPDemuxGetI(d->demux, WEBP_FF_FRAME_COUNT) == 0) {
        d->refusal = "#webp: the container does not parse whole, or holds no frame";
        return idec_end(d, IMAGE_DECODE_CORRUPT);
    }
    w = WebPDemuxGetI(d->demux, WEBP_FF_CANVAS_WIDTH);
    h = WebPDemuxGetI(d->demux, WEBP_FF_CANVAS_HEIGHT);
    if (!idec_size_taken(d, w, h)) {
        d->refusal = IDEC_SIZE_REFUSED;
        return idec_end(d, IMAGE_DECODE_CORRUPT);
    }
    wuffs_base__pixel_config__set(&d->config.pixcfg, WUFFS_BASE__PIXEL_FORMAT__RGBA_NONPREMUL,
                                  WUFFS_BASE__PIXEL_SUBSAMPLING__NONE, w, h);
    d->have_size = true;
    if (d->goal == IMAGE_DECODE_HEADER) return idec_end(d, IMAGE_DECODE_DONE);
    d->profile = idec_webp_profile(d);
    /* The demuxer validated every frame's rectangle against the canvas, so the first one lies inside it. */
    CHECK(WebPDemuxGetFrame(d->demux, 1, &it), "libwebp: a parsed container with a frame count gave no first frame");
    CHECK(it.x_offset >= 0 && it.y_offset >= 0 && it.width > 0 && it.height > 0 &&
              (uint32_t)it.x_offset + (uint32_t)it.width <= w && (uint32_t)it.y_offset + (uint32_t)it.height <= h,
          "libwebp: a frame the demuxer validated lies outside its canvas");
    d->frag_off = (size_t)(it.fragment.bytes - d->in);
    d->frag_len = it.fragment.size;
    d->rgba_len = (size_t)w * h * 4;
    d->rgba = calloc(d->rgba_len, 1);
    if (d->rgba == NULL) {
        WebPDemuxReleaseIterator(&it);
        return idec_end(d, IMAGE_DECODE_NO_ROOM);
    }
    CHECK(WebPInitDecBuffer(&d->wbuf), "libwebp: its decode buffer's ABI does not match its headers");
    d->wbuf.colorspace = MODE_RGBA;
    d->wbuf.is_external_memory = 1;
    d->wbuf.u.RGBA.rgba = d->rgba + ((size_t)it.y_offset * w + (size_t)it.x_offset) * 4;
    d->wbuf.u.RGBA.stride = (int)(w * 4);
    d->wbuf.u.RGBA.size = ((size_t)(it.height - 1) * w + (size_t)it.width) * 4;
    WebPDemuxReleaseIterator(&it);
    d->idec = WebPINewDecoder(&d->wbuf);
    CHECK(d->idec != NULL, "libwebp: OOM making an incremental decoder");
    d->frame_begun = true;
    d->phase = PHASE_FRAME;
    return IMAGE_DECODE_MORE;
}

/* Feeds the first frame's revealed bytes to libwebp, which resumes where it suspended. A decode libwebp refuses,
   or whose bitstream ends before its frame does, fails with no frame, as Blink's Clear() leaves none. */
static ImageDecodeStatus idec_resume_webp(ImageDecoder *d)
{
    size_t avail;
    VP8StatusCode c;

    if (d->phase == PHASE_CONFIG && idec_webp_begin(d) != IMAGE_DECODE_MORE) return d->ended;
    avail = d->src.meta.wi > d->frag_off ? d->src.meta.wi - d->frag_off : 0;
    if (avail > d->frag_len) avail = d->frag_len;
    if (avail == 0) return IMAGE_DECODE_MORE;
    c = WebPIUpdate(d->idec, d->in + d->frag_off, avail);
    if (c == VP8_STATUS_OK) return idec_frame_ended(d, IMAGE_DECODE_DONE);
    if (c == VP8_STATUS_SUSPENDED && avail < d->frag_len) return IMAGE_DECODE_MORE;
    d->refusal = idec_webp_refusal(c);
    free(d->rgba);
    d->rgba = NULL;
    d->rgba_len = 0;
    d->frame_begun = false;
    return idec_end(d, IMAGE_DECODE_CORRUPT);
}

/* The JPEG reader's resume, with its size and refusal read into this decoder's once it has them. */
static ImageDecodeStatus idec_resume_jpeg(ImageDecoder *d)
{
    ImageDecodeStatus st = jpeg_image_reader_decode(d->jpeg, d->src.meta.wi);
    uint32_t w, h;

    if (!d->have_size && jpeg_image_reader_size(d->jpeg, &w, &h)) {
        wuffs_base__pixel_config__set(&d->config.pixcfg, WUFFS_BASE__PIXEL_FORMAT__RGBA_NONPREMUL,
                                      WUFFS_BASE__PIXEL_SUBSAMPLING__NONE, w, h);
        d->have_size = true;
        idec_apply_exif(d, jpeg_image_reader_exif(d->jpeg), true);
    }
    if (st == IMAGE_DECODE_MORE) return st;
    d->refusal = jpeg_image_reader_refusal(d->jpeg);
    d->rgba = jpeg_image_reader_take_rgba(d->jpeg, &d->rgba_len);
    d->frame_begun = d->rgba != NULL;
    d->profile = jpeg_image_reader_take_profile(d->jpeg);
    return idec_frame_ended(d, st);
}

/* The PNG reader's resume, with its size and refusal read into this decoder's once it has them. */
static ImageDecodeStatus idec_resume_png(ImageDecoder *d)
{
    ImageDecodeStatus st = png_image_reader_decode(d->png, d->src.meta.wi);
    uint32_t w, h;

    if (!d->have_size && png_image_reader_size(d->png, &w, &h)) {
        wuffs_base__pixel_config__set(&d->config.pixcfg, WUFFS_BASE__PIXEL_FORMAT__RGBA_NONPREMUL,
                                      WUFFS_BASE__PIXEL_SUBSAMPLING__NONE, w, h);
        d->have_size = true;
        idec_apply_exif(d, png_image_reader_exif(d->png), false);
    }
    if (st == IMAGE_DECODE_MORE) return st;
    d->refusal = png_image_reader_refusal(d->png);
    d->rgba = png_image_reader_take_rgba(d->png, &d->rgba_len);
    d->frame_begun = d->rgba != NULL;
    d->profile = png_image_reader_take_profile(d->png);
    return idec_frame_ended(d, st);
}

ImageDecodeStatus image_decoder_step(ImageDecoder *d)
{
    ThreadWorkSpan span;
    size_t reveal;
    ImageDecodeStatus st = IMAGE_DECODE_UNSUPPORTED;

    DCHECK(d != NULL && d->phase != PHASE_ENDED, "an image decode was stepped after it ended");
    if (d->format == IDEC_NONE) return idec_end(d, IMAGE_DECODE_UNSUPPORTED);
    if (d->phase == PHASE_COLOR) {
        size_t bytes;

        thread_work_begin(&span);
        bytes = idec_convert(d);
        thread_work_end(&span, THREAD_WORK_IMAGE_DECODE, bytes);
        thread_work_charge(THREAD_WORK_IMAGE_DECODE, bytes);
        return d->converted < d->rgba_len ? IMAGE_DECODE_MORE : idec_end(d, d->ended);
    }
    reveal = d->n - d->src.meta.wi;
    if (reveal > rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES)) reveal = rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES);
    d->src.meta.wi += reveal;
    thread_work_begin(&span);
    switch (d->format) {
    case IDEC_WUFFS: st = idec_resume(d); break;
    case IDEC_WEBP: st = idec_resume_webp(d); break;
    case IDEC_JPEG: st = idec_resume_jpeg(d); break;
    case IDEC_PNG: st = idec_resume_png(d); break;
    case IDEC_NONE: DFAIL("an image with no decoder was resumed; the step ends it as UNSUPPORTED first"); break;
    }
    thread_work_end(&span, THREAD_WORK_IMAGE_DECODE, reveal);
    thread_work_charge(THREAD_WORK_IMAGE_DECODE, reveal);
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

ImageOrientation image_decoder_orientation(const ImageDecoder *d)
{
    DCHECK(d != NULL, "an image's orientation was asked of nothing");
    return d->orientation;
}

bool image_decoder_density_corrected_size(const ImageDecoder *d, uint32_t *w, uint32_t *h)
{
    DCHECK(d != NULL && w != NULL && h != NULL, "an image's density-corrected size was asked with nowhere to put it");
    if (!d->has_density) return false;
    *w = d->density_w;
    *h = d->density_h;
    return true;
}

void image_header_size_with_config(const ImageHeader *hdr, bool apply_density, bool apply_orientation, uint32_t *w,
                                   uint32_t *h)
{
    uint32_t sw, sh;

    DCHECK(hdr != NULL && w != NULL && h != NULL, "an image header's size was asked with nowhere to put it");
    sw = hdr->width;
    sh = hdr->height;
    if (apply_density && hdr->has_preferred) {
        sw = hdr->preferred_width;
        sh = hdr->preferred_height;
    }
    if (apply_orientation) image_orientation_drawn_size(hdr->orientation, sw, sh, w, h);
    else {
        *w = sw;
        *h = sh;
    }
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

/* The coordinate: every step either reveals bytes or converts them, never both, so the sum grows at each step. */
static size_t idec_coordinate(const ImageDecoder *d)
{
    return d->src.meta.wi + d->converted;
}

size_t image_decoder_revealed(const ImageDecoder *d)
{
    DCHECK(d != NULL, "an image decode's coordinate was asked of nothing");
    return idec_coordinate(d);
}

void image_decoder_free(ImageDecoder *d)
{
    if (d == NULL) return;
    WebPIDelete(d->idec);
    WebPDemuxDelete(d->demux);
    jpeg_image_reader_free(d->jpeg);
    png_image_reader_free(d->png);
    color_profile_free(d->profile);
    free(d->dec);
    free(d->rgba);
    free(d->work);
    free(d);
}

ImageDecoder *image_decoder_at(ImageDecoder **cache, const uint8_t *bytes, size_t n, ImageDecodeGoal goal,
                               size_t revealed)
{
    ImageDecoder *d;

    DCHECK(cache != NULL, "an image decode was asked for at a coordinate with no cache slot");
    d = *cache;
    if (d != NULL && d->in == bytes && d->n == n && d->goal == goal && idec_coordinate(d) == revealed) return d;
    image_decoder_free(d);
    d = *cache = image_decoder_new(bytes, n, goal);
    if (revealed == 0) return d;
    thread_work_residency_begin();
    while (idec_coordinate(d) < revealed) {
        ImageDecodeStatus st = image_decoder_step(d);

        DCHECKF(st == IMAGE_DECODE_MORE, "an image decode replayed to %zu of the %zu its path paid for ended with "
                "%d; a decode is a function of its bytes", idec_coordinate(d), revealed, (int)st);
    }
    thread_work_residency_end();
    DCHECKF(idec_coordinate(d) == revealed, "an image decode replayed to %zu, past the %zu its path paid for; a "
            "step reveals or converts one rest unit", idec_coordinate(d), revealed);
    METRIC_ADD(image_decodes_rederived, 1);
    return d;
}

ImageHeaderAnswer image_decoder_header_step(ImageDecoder **cache, const uint8_t *bytes, size_t n, size_t *revealed,
                                            ImageHeader *hdr)
{
    ImageDecoder *d = image_decoder_at(cache, bytes, n, IMAGE_DECODE_HEADER, *revealed);
    ImageDecodeStatus st;
    bool sized;

    rest_unit_begin(REST_UNIT_IMAGE_DECODE_BYTES);
    st = image_decoder_step(d);
    rest_unit_end();
    *revealed = idec_coordinate(d);
    if (st == IMAGE_DECODE_MORE) return IMAGE_HEADER_RESTS;
    sized = st == IMAGE_DECODE_DONE && image_decoder_size(d, &hdr->width, &hdr->height);
    if (sized) {
        hdr->orientation = d->orientation;
        hdr->has_preferred = image_decoder_density_corrected_size(d, &hdr->preferred_width, &hdr->preferred_height);
    }
    image_decoder_free(d);
    *cache = NULL;
    return sized ? IMAGE_HEADER_SIZED : IMAGE_HEADER_NONE;
}
