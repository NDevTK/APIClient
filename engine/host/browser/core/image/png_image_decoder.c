/* A PNG reader over libpng's progressive reader. See png_image_decoder.h. */
#include "core/image/png_image_decoder.h"

#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <png.h>   /* the pinned store tree, engine/libpng.mjs */
#include <zlib.h>  /* its zlib, which an iCCP chunk's profile is inflated and a chunk's CRC checked with */

#include "check.h"
#include "core/image/color_profile.h"
#include "core/image/exif_metadata.h"

struct PngImageReader {
    png_structp png;            /* the progressive pointer is this reader */
    png_infop info;
    const uint8_t *in;          /* borrowed, `n` bytes, of which `fed` were handed to libpng */
    size_t n, fed;
    ImageDecodeGoal goal;
    bool ended;
    ImageDecodeStatus answer;   /* the answer that ended the decode, once `ended` */
    bool have_size;
    bool goal_met;              /* the header was taken (HEADER) or IEND was read (FIRST_FRAME) */
    bool no_room;               /* the frame this file allocates could not be had */
    bool interlaced;
    uint32_t w, h;
    uint8_t *rgba;              /* owned until taken, w*h*4; libpng's rows are written straight into it */
    size_t rgba_len;
    bool frame_begun;
    /* The chunks pr_info_chunks kept. */
    bool have_gama, have_chrm, srgb, have_cicp;
    uint32_t gama;
    uint32_t chrm[8];
    uint8_t cicp[4];
    uint8_t *iccp;              /* owned, the inflated profile, `iccp_len` bytes */
    size_t iccp_len;
    ColorProfile *profile;      /* owned until taken, read at the first IDAT */
    ExifMetadata exif;          /* the first eXIf's, read at the first IDAT; no field set when there is none */
    char message[256];
};

/* Blink's PNGImageDecoder::SetSize: Skia's kMaxPNGSize on each side, then ImageDecoder::SetSize's rule. */
#define PR_MAX_SIDE 1000000u

static PngImageReader *pr_of(png_structp png)
{
    return (PngImageReader *)png_get_progressive_ptr(png);
}

/* libpng's error: its message as the refusal, then back to png_image_reader_decode's setjmp. */
static void pr_error(png_structp png, png_const_charp msg)
{
    PngImageReader *r = (PngImageReader *)png_get_error_ptr(png);

    snprintf(r->message, sizeof r->message, "#png: %s", msg);
    png_longjmp(png, 1);
}

/* Blink's decoder prints nothing a page could observe. */
static void pr_warning(png_structp png, png_const_charp msg)
{
    (void)png;
    (void)msg;
}

static uint32_t pr_be32(const png_byte *p)
{
    return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

/* The png crate's default DecodeOptions limit, which an inflated iCCP profile is bounded by. */
#define PR_ICCP_LIMIT ((size_t)64 << 20)

/* An iCCP chunk's profile as the png crate's parse_iccp_raw reads it: a keyword of 1 to 79 bytes and its NUL,
   compression method 0, then a zlib stream inflated whole within PR_ICCP_LIMIT. Anything else leaves none. */
static void pr_iccp(PngImageReader *r, const uint8_t *d, size_t n)
{
    size_t k = 0, cap = 0;
    z_stream z;
    int zr = Z_BUF_ERROR;

    while (k < n && k < 80 && d[k] != 0) k++;
    if (k == 0 || k == 80 || k + 1 >= n || d[k + 1] != 0) return;
    k += 2;
    memset(&z, 0, sizeof z);
    if (inflateInit(&z) != Z_OK) return;
    /* zlib reads but never writes its input. */
    z.next_in = (Bytef *)(uintptr_t)(d + k);
    z.avail_in = (uInt)(n - k);
    do {
        uint8_t *grown;

        if (r->iccp_len == cap) {
            if (cap == PR_ICCP_LIMIT) break;
            cap = cap ? (cap * 2 > PR_ICCP_LIMIT ? PR_ICCP_LIMIT : cap * 2) : 4096;
            grown = realloc(r->iccp, cap);
            if (grown == NULL) break;
            r->iccp = grown;
        }
        z.next_out = r->iccp + r->iccp_len;
        z.avail_out = (uInt)(cap - r->iccp_len);
        zr = inflate(&z, Z_NO_FLUSH);
        r->iccp_len = cap - z.avail_out;
    } while (zr == Z_OK);
    inflateEnd(&z);
    if (zr != Z_STREAM_END) {
        free(r->iccp);
        r->iccp = NULL;
        r->iccp_len = 0;
    }
}

/* The colour chunks and the eXIf before the first IDAT, read from the bytes libpng was handed, as the png crate
   keeps them (decoder/stream.rs): an ancillary chunk whose CRC fails is skipped, and a chunk of the wrong length,
   a repeat of one already kept, a gAMA of 0, an sRGB intent past 3, and a cICP after PLTE, with a matrix other
   than 0 or a full-range flag past 1, are dropped; the first iCCP is the only one read even when it yields no
   profile, and a second eXIf is the crate's DuplicateChunk, which it ignores as a bad ancillary chunk. Skia's
   GetEncodedOrigin parses the eXIf kept. libpng has read every chunk before this IDAT, so each lies whole within
   the bytes fed. */
static void pr_info_chunks(PngImageReader *r)
{
    bool plte = false, iccp_seen = false, exif_seen = false;

    for (size_t at = 8; at + 12 <= r->fed;) {
        uint32_t len = pr_be32(r->in + at);
        const uint8_t *type = r->in + at + 4, *d = type + 4;

        if (len > r->fed - at - 12 || memcmp(type, "IDAT", 4) == 0) break;
        at += 12 + (size_t)len;
        if (memcmp(type, "PLTE", 4) == 0) plte = true;
        if (!(type[0] & 0x20)) continue;
        if (pr_be32(d + len) != (uint32_t)crc32(crc32(0, type, 4), d, len)) continue;
        if (memcmp(type, "gAMA", 4) == 0) {
            if (len == 4 && !r->have_gama && pr_be32(d) != 0) {
                r->gama = pr_be32(d);
                r->have_gama = true;
            }
        } else if (memcmp(type, "cHRM", 4) == 0) {
            if (len == 32 && !r->have_chrm) {
                for (int i = 0; i < 8; i++) r->chrm[i] = pr_be32(d + 4 * i);
                r->have_chrm = true;
            }
        } else if (memcmp(type, "sRGB", 4) == 0) {
            if (len == 1 && d[0] <= 3) r->srgb = true;
        } else if (memcmp(type, "cICP", 4) == 0) {
            if (len == 4 && !r->have_cicp && !plte && d[2] == 0 && d[3] <= 1) {
                memcpy(r->cicp, d, 4);
                r->have_cicp = true;
            }
        } else if (memcmp(type, "iCCP", 4) == 0 && !iccp_seen) {
            iccp_seen = true;
            pr_iccp(r, d, len);
        } else if (memcmp(type, "eXIf", 4) == 0 && !exif_seen) {
            exif_seen = true;
            exif_metadata_parse(d, len, &r->exif);
        }
    }
}

/* Skia's SkPngRustCodec CreateColorProfile over the kept chunks: cICP, then the iCCP profile, then none for sRGB,
   then gAMA with cHRM (none for a gAMA within 5% of 1/2.2 with no cHRM), and isCompatibleColorProfileAndType's
   refusal of a CMYK profile, and of a grey one on a colour image. */
static ColorProfile *pr_profile(PngImageReader *r, int color_type)
{
    ColorProfile *p = NULL;
    bool grey = color_type == PNG_COLOR_TYPE_GRAY || color_type == PNG_COLOR_TYPE_GRAY_ALPHA;

    if (r->have_cicp) p = color_profile_from_cicp(r->cicp[0], r->cicp[1], r->cicp[2], r->cicp[3] == 1);
    if (p == NULL && r->iccp != NULL) p = color_profile_from_icc(r->iccp, r->iccp_len);
    if (p == NULL && !r->srgb && r->have_gama) {
        /* png_u32_into_f32 in Skia's rust/png/FFI.rs. */
        float gamma = 0.00001f * (float)r->gama, chrm[8], neutral = gamma * 2.2f;

        for (int i = 0; i < 8; i++) chrm[i] = 0.00001f * (float)r->chrm[i];
        if (r->have_chrm || !(0.95f < neutral && neutral < 1.05f))
            p = color_profile_from_gamma(gamma, r->have_chrm ? chrm : NULL);
    }
    if (p == NULL) return NULL;
    switch (color_profile_data_space(p)) {
    case COLOR_PROFILE_CMYK: break;
    case COLOR_PROFILE_GRAY: if (grey) return p; break;
    default: return p;
    }
    color_profile_free(p);
    return NULL;
}

static void pr_refuse(PngImageReader *r, const char *why)
{
    snprintf(r->message, sizeof r->message, "#png: %s", why);
    png_longjmp(r->png, 1);
}

/* Blink's HeaderAvailable: the size taken or refused, the transforms that make every row 8-bit RGB, an opaque
   alpha where the image has none, and the zero-filled frame the rows are written into. */
static void pr_info(png_structp png, png_infop info)
{
    PngImageReader *r = pr_of(png);
    png_uint_32 w, h;
    int bit_depth, color_type, interlace;

    png_get_IHDR(png, info, &w, &h, &bit_depth, &color_type, &interlace, NULL, NULL);
    if (w > PR_MAX_SIDE || h > PR_MAX_SIDE || !image_decoder_size_fits(w, h))
        pr_refuse(r, "a size Chromium's decoder fails");
    r->w = w;
    r->h = h;
    r->have_size = true;
    pr_info_chunks(r);
    r->profile = pr_profile(r, color_type);
    if (r->goal == IMAGE_DECODE_HEADER) {
        r->goal_met = true;
        png_process_data_pause(png, 0);
        return;
    }
    if (color_type == PNG_COLOR_TYPE_PALETTE || (color_type == PNG_COLOR_TYPE_GRAY && bit_depth < 8))
        png_set_expand(png);
    if (png_get_valid(png, info, PNG_INFO_tRNS)) png_set_expand(png);
    png_set_strip_16(png);
    if (color_type == PNG_COLOR_TYPE_GRAY || color_type == PNG_COLOR_TYPE_GRAY_ALPHA) png_set_gray_to_rgb(png);
    /* Where Blink wrote a 3-channel row's pixels opaque itself, libpng adds the opaque alpha. */
    png_set_add_alpha(png, 0xff, PNG_FILLER_AFTER);
    r->interlaced = interlace == PNG_INTERLACE_ADAM7;
    if (r->interlaced) (void)png_set_interlace_handling(png);
    png_read_update_info(png, info);
    DCHECKF(png_get_channels(png, info) == 4 && png_get_rowbytes(png, info) == (size_t)w * 4,
            "libpng's rows after the RGBA transforms hold %d channels and %zu bytes for a width of %u",
            (int)png_get_channels(png, info), (size_t)png_get_rowbytes(png, info), (unsigned)w);
    /* png_handle_IHDR refuses a zero width or height before this callback. */
    DCHECKF(w > 0 && h > 0, "libpng took a %ux%u IHDR", (unsigned)w, (unsigned)h);
    r->rgba_len = (size_t)w * h * 4;
    r->rgba = calloc(r->rgba_len, 1);
    if (r->rgba == NULL) {
        r->no_room = true;
        png_longjmp(png, 1);
    }
    r->frame_begun = true;
}

/* A row as libpng delivers it: a non-interlaced one is the row, an interlaced pass's is combined into what the
   earlier passes wrote. A pass that delivers no new data for the row hands NULL. */
static void pr_row(png_structp png, png_bytep row, png_uint_32 y, int pass)
{
    PngImageReader *r = pr_of(png);
    uint8_t *dst;

    (void)pass;
    if (row == NULL) return;
    DCHECKF(r->frame_begun && y < r->h, "libpng delivered row %u of a %u-row frame", (unsigned)y, (unsigned)r->h);
    dst = r->rgba + (size_t)y * r->w * 4;
    if (r->interlaced) png_progressive_combine_row(png, dst, row);
    else memcpy(dst, row, (size_t)r->w * 4);
}

/* IEND: the frame is complete; bytes after it are not the image's. */
static void pr_end(png_structp png, png_infop info)
{
    PngImageReader *r = pr_of(png);

    (void)info;
    r->goal_met = true;
    png_process_data_pause(png, 0);
}

PngImageReader *png_image_reader_new(const uint8_t *in, size_t n, ImageDecodeGoal goal)
{
    PngImageReader *r;

    DCHECK(in != NULL && n > 0, "a PNG decode was handed no bytes; MIME sniffing matched a PNG signature");
    r = calloc(1, sizeof *r);
    CHECK(r != NULL, "png decoder: OOM allocating its state");
    r->in = in;
    r->n = n;
    r->goal = goal;
    r->png = png_create_read_struct(PNG_LIBPNG_VER_STRING, r, pr_error, pr_warning);
    CHECK(r->png != NULL, "png decoder: libpng could not create a reader (OOM, or a header/library version split)");
    r->info = png_create_info_struct(r->png);
    CHECK(r->info != NULL, "png decoder: OOM allocating libpng's info");
    png_set_progressive_read_fn(r->png, r, pr_info, pr_row, pr_end);
    return r;
}

static ImageDecodeStatus pr_end_with(PngImageReader *r, ImageDecodeStatus st)
{
    r->ended = true;
    r->answer = st;
    return st;
}

ImageDecodeStatus png_image_reader_decode(PngImageReader *r, size_t revealed)
{
    DCHECK(r != NULL && !r->ended, "a PNG decode was resumed after it ended");
    DCHECKF(revealed >= r->fed && revealed <= r->n, "a PNG decode was resumed over %zu bytes after %zu of its "
            "%zu; the revealed prefix only grows", revealed, r->fed, r->n);
    if (setjmp(png_jmpbuf(r->png))) return pr_end_with(r, r->no_room ? IMAGE_DECODE_NO_ROOM : IMAGE_DECODE_CORRUPT);
    if (revealed > r->fed) {
        size_t from = r->fed;

        /* `fed` covers the bytes handed before libpng's callbacks read them (pr_info_chunks). libpng reads but
           never writes the buffer it is handed. */
        r->fed = revealed;
        png_process_data(r->png, r->info, (png_bytep)(uintptr_t)(r->in + from), revealed - from);
    }
    if (r->goal_met) return pr_end_with(r, IMAGE_DECODE_DONE);
    return r->fed < r->n ? IMAGE_DECODE_MORE : pr_end_with(r, IMAGE_DECODE_INCOMPLETE);
}

const ExifMetadata *png_image_reader_exif(const PngImageReader *r)
{
    DCHECK(r != NULL, "a PNG's EXIF was asked of nothing");
    return r->have_size ? &r->exif : NULL;
}

ColorProfile *png_image_reader_take_profile(PngImageReader *r)
{
    ColorProfile *p;

    DCHECK(r != NULL, "a PNG's colour profile was taken from nothing");
    p = r->profile;
    r->profile = NULL;
    return p;
}

bool png_image_reader_size(const PngImageReader *r, uint32_t *w, uint32_t *h)
{
    DCHECK(r != NULL && w != NULL && h != NULL, "a PNG's size was asked with nowhere to put it");
    if (!r->have_size) return false;
    *w = r->w;
    *h = r->h;
    return true;
}

uint8_t *png_image_reader_take_rgba(PngImageReader *r, size_t *n)
{
    uint8_t *out;

    DCHECK(r != NULL && n != NULL, "a PNG's pixels were taken with nowhere to put their length");
    *n = 0;
    if (!r->ended || !r->frame_begun || r->answer == IMAGE_DECODE_NO_ROOM) return NULL;
    out = r->rgba;
    *n = r->rgba_len;
    r->rgba = NULL;
    r->rgba_len = 0;
    return out;
}

const char *png_image_reader_refusal(const PngImageReader *r)
{
    DCHECK(r != NULL, "a PNG decode's refusal was asked of nothing");
    return r->ended && r->answer == IMAGE_DECODE_CORRUPT ? r->message : NULL;
}

void png_image_reader_free(PngImageReader *r)
{
    if (r == NULL) return;
    png_destroy_read_struct(&r->png, &r->info, NULL);
    color_profile_free(r->profile);
    free(r->iccp);
    free(r->rgba);
    free(r);
}
