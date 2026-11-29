/* A PNG reader over libpng's progressive reader. See png_image_decoder.h. */
#include "core/image/png_image_decoder.h"

#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <png.h>   /* the pinned store tree, engine/libpng.mjs */

#include "check.h"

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
        /* libpng reads but never writes the buffer it is handed. */
        png_process_data(r->png, r->info, (png_bytep)(uintptr_t)(r->in + r->fed), revealed - r->fed);
        r->fed = revealed;
    }
    if (r->goal_met) return pr_end_with(r, IMAGE_DECODE_DONE);
    return r->fed < r->n ? IMAGE_DECODE_MORE : pr_end_with(r, IMAGE_DECODE_INCOMPLETE);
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
    free(r->rgba);
    free(r);
}
