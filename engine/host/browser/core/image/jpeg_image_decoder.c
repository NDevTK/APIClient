/* Blink's JPEGImageReader over libjpeg-turbo. See jpeg_image_decoder.h. */
#include "core/image/jpeg_image_decoder.h"

#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <libjpeg_turbo.h>   /* the pinned store tree, engine/libjpeg_turbo.mjs */

#include "check.h"
#include "core/image/color_profile.h"
#include "core/image/exif_metadata.h"

/* JPEGImageReader's jstate, with the buffered-image loop's three resumable library calls named apart so a repeat
   after an early suspension re-enters the call that suspended. */
typedef enum {
    JR_HEADER,                 /* jpeg_read_header */
    JR_START,                  /* jpeg_start_decompress */
    JR_SEQUENTIAL,             /* rows of the one scan */
    JR_BUFFERED_CONSUME,       /* jpeg_consume_input until the end of the scans present */
    JR_BUFFERED_START_OUTPUT,  /* jpeg_start_output of the scan chosen */
    JR_BUFFERED_ROWS,          /* rows of that scan */
    JR_BUFFERED_FINISH_OUTPUT, /* jpeg_finish_output */
    JR_DONE,                   /* jpeg_finish_decompress */
    JR_ENDED
} JpegReaderState;

struct JpegImageReader {
    struct jpeg_decompress_struct info;    /* client_data is this reader */
    struct jpeg_error_mgr err;
    struct jpeg_source_mgr src;
    struct jpeg_progress_mgr progress;
    jmp_buf jmp;                /* the decode call's, where error_exit returns */
    const uint8_t *in;          /* borrowed, `n` bytes, of which `revealed` are the source's */
    size_t n, revealed;
    size_t resume_at;           /* where the source resumes while src.next_input_byte is NULL (a skip past it) */
    ImageDecodeGoal goal;
    JpegReaderState state;
    ImageDecodeStatus ended;
    int num_corrupt_warnings;   /* decoder_error_mgr's count, kept while in buffered-image mode */
    int consume_status;         /* the last jpeg_consume_input answer of the buffered-image loop */
    int first_scan_to_display;
    int output_scan;            /* the scan JR_BUFFERED_START_OUTPUT asks for */
    bool cmyk;                  /* out_color_space is JCS_CMYK, converted per row through `samples` */
    JSAMPARRAY samples;         /* libjpeg's (JPOOL_IMAGE), one CMYK row */
    bool have_size;
    bool no_room;               /* the error that ended the decode was an allocation libjpeg could not have */
    uint8_t *rgba;              /* owned until taken, width*height*4 */
    size_t rgba_len;
    bool frame_begun;
    ColorProfile *profile;      /* owned until taken, read with the header */
    ExifMetadata exif;          /* read with the header; no field set when the image has no Exif segment */
    char message[JMSG_LENGTH_MAX + 8];
};

/* Blink's g_scale_denominator: the decode is never scaled, since Chromium's desktop decoders run with no
   decoded-byte limit (DesiredScaleNumerator answers the denominator). */
#define JR_SCALE_DENOMINATOR 8
/* Blink's ProgressMonitor fails a progressive image at this many scans. */
#define JR_MAX_SCANS 100

static JpegImageReader *jr_of(j_common_ptr cinfo)
{
    return (JpegImageReader *)cinfo->client_data;
}

/* A refusal: the message, then back to the decode call's setjmp. */
static void jr_fail(JpegImageReader *r)
{
    longjmp(r->jmp, 1);
}

/* error_exit: libjpeg's message for the error as the refusal; never returns. */
static void jr_error_exit(j_common_ptr cinfo)
{
    JpegImageReader *r = jr_of(cinfo);
    char text[JMSG_LENGTH_MAX];

    (*cinfo->err->format_message)(cinfo, text);
    snprintf(r->message, sizeof r->message, "#jpeg: %s", text);
    r->no_room = cinfo->err->msg_code == JERR_OUT_OF_MEMORY;
    jr_fail(r);
}

/* Blink prints nothing a page could observe; libjpeg's default writes its first warning to stderr. */
static void jr_output_message(j_common_ptr cinfo)
{
    (void)cinfo;
}

/* Blink's emit_message, installed in buffered-image mode: counts the warnings whose text begins "Corrupt JPEG",
   which stop the buffered-image loop from consuming more input. */
static void jr_emit_message(j_common_ptr cinfo, int msg_level)
{
    JpegImageReader *r = jr_of(cinfo);
    const char *warning = NULL;
    int code = cinfo->err->msg_code;

    if (msg_level >= 0) return;
    cinfo->err->num_warnings++;
    if (code > 0 && code <= cinfo->err->last_jpeg_message) warning = cinfo->err->jpeg_message_table[code];
    if (warning != NULL && strncmp("Corrupt JPEG", warning, 12) == 0) r->num_corrupt_warnings++;
}

/* Blink's ProgressMonitor. */
static void jr_progress_monitor(j_common_ptr cinfo)
{
    JpegImageReader *r = jr_of(cinfo);

    if (((j_decompress_ptr)cinfo)->input_scan_number < JR_MAX_SCANS) return;
    snprintf(r->message, sizeof r->message, "#jpeg: %d or more scans, which Blink's ProgressMonitor fails",
             JR_MAX_SCANS);
    jr_fail(r);
}

/* The source over the revealed bytes, libjpeg's suspending data source (libjpeg.txt "I/O suspension"): libjpeg
   holds every revealed byte from its restart point on, fill_input_buffer suspends, and each resume extends the
   buffer to the new revealed end before libjpeg backs up to that restart point. The bytes are one buffer that
   neither moves nor shrinks, so it is extended in place, where Blink's FillBuffer instead re-reads from a
   recorded restart position because its segments may move. */
static void jr_source_extend(JpegImageReader *r)
{
    if (r->src.next_input_byte == NULL && r->resume_at <= r->revealed) r->src.next_input_byte = r->in + r->resume_at;
    if (r->src.next_input_byte != NULL)
        r->src.bytes_in_buffer = r->revealed - (size_t)(r->src.next_input_byte - r->in);
}

static void jr_init_source(j_decompress_ptr jd)
{
    (void)jd;
}

/* fill_input_buffer: libjpeg has read to the revealed end, so it suspends. At the end of every byte that is the
   suspension Blink fails the image on, with no inserted EOI. */
static boolean jr_fill_input_buffer(j_decompress_ptr jd)
{
    JpegImageReader *r = jr_of((j_common_ptr)jd);

    DCHECKF(r->src.next_input_byte == NULL ? r->resume_at >= r->revealed
                                           : r->src.next_input_byte + r->src.bytes_in_buffer == r->in + r->revealed,
            "libjpeg asked for bytes with its buffer ending short of the %zu revealed; each resume extends it to "
            "there", r->revealed);
    return FALSE;
}

/* skip_input_data, Blink's SkipBytes: within the buffer it moves past the bytes, beyond it it records where the
   source resumes, which a fill then reads from. */
static void jr_skip_input_data(j_decompress_ptr jd, long num_bytes)
{
    JpegImageReader *r = jr_of((j_common_ptr)jd);
    size_t at;

    if (num_bytes <= 0) return;
    if ((unsigned long)num_bytes < r->src.bytes_in_buffer) {
        r->src.next_input_byte += num_bytes;
        r->src.bytes_in_buffer -= (size_t)num_bytes;
        return;
    }
    DCHECK(r->src.next_input_byte != NULL, "libjpeg skipped past a buffer it does not hold; a skip beyond the buffer "
           "is followed by a fill, which suspends");
    at = (size_t)(r->src.next_input_byte - r->in);
    r->resume_at = (unsigned long)num_bytes >= r->n - at ? r->n : at + (size_t)num_bytes;
    r->src.next_input_byte = NULL;
    r->src.bytes_in_buffer = 0;
}

/* term_source runs once jpeg_finish_decompress has read the EOI: Blink's Complete marks the frame whole, which
   the DONE answer says here. */
static void jr_term_source(j_decompress_ptr jd)
{
    (void)jd;
}

JpegImageReader *jpeg_image_reader_new(const uint8_t *in, size_t n, ImageDecodeGoal goal)
{
    JpegImageReader *r;

    DCHECK(in != NULL && n > 0, "a JPEG decode was handed no bytes; MIME sniffing matched a JPEG signature");
    r = calloc(1, sizeof *r);
    CHECK(r != NULL, "jpeg decoder: OOM allocating its state");
    r->in = in;
    r->n = n;
    r->goal = goal;
    r->info.err = jpeg_std_error(&r->err);
    r->err.error_exit = jr_error_exit;
    r->err.output_message = jr_output_message;
    r->info.client_data = r;
    /* Creating the decompressor allocates and checks the library's struct sizes, both this build's own facts. */
    if (setjmp(r->jmp)) CHECK_FAILF("libjpeg could not create a decompressor: %s", r->message);
    jpeg_create_decompress(&r->info);
    r->src.init_source = jr_init_source;
    r->src.fill_input_buffer = jr_fill_input_buffer;
    r->src.skip_input_data = jr_skip_input_data;
    r->src.resync_to_restart = jpeg_resync_to_restart;
    r->src.term_source = jr_term_source;
    r->info.src = &r->src;
    r->progress.progress_monitor = jr_progress_monitor;
    r->info.progress = &r->progress;
    /* Blink keeps APP1 (EXIF, XMP), APP2 (ICC, MPF) and APP11 (JUMBF) for its metadata decoder; keeping them
       is also what libjpeg reads those markers by. */
    jpeg_save_markers(&r->info, JPEG_APP0 + 1, 0xFFFF);
    jpeg_save_markers(&r->info, JPEG_APP0 + 2, 0xFFFF);
    jpeg_save_markers(&r->info, JPEG_APP0 + 11, 0xFFFF);
    r->state = JR_HEADER;
    return r;
}

static ImageDecodeStatus jr_end(JpegImageReader *r, ImageDecodeStatus st)
{
    r->state = JR_ENDED;
    r->ended = st;
    return st;
}

static ImageDecodeStatus jr_refuse(JpegImageReader *r, const char *why)
{
    snprintf(r->message, sizeof r->message, "#jpeg: %s", why);
    return jr_end(r, IMAGE_DECODE_CORRUPT);
}

/* A library call suspended: before the end of the bytes it is repeated at the next call; at the end it is the
   suspension Blink's Decode answers false on, which fails an image whose data has all been received. */
static ImageDecodeStatus jr_suspended(JpegImageReader *r)
{
    return r->revealed < r->n ? IMAGE_DECODE_MORE : jr_end(r, IMAGE_DECODE_INCOMPLETE);
}

/* The decompression parameters Blink sets before jpeg_start_decompress, and its sample array, which only CMYK
   output needs: RGBA rows are written straight into the frame. */
static void jr_set_parameters(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;

    info->dct_method = JDCT_ISLOW;
    info->dither_mode = JDITHER_FS;
    info->do_fancy_upsampling = TRUE;
    info->do_block_smoothing = TRUE;
    info->enable_2pass_quant = FALSE;
    info->enable_external_quant = FALSE;
    info->enable_1pass_quant = FALSE;
    info->quantize_colors = FALSE;
    info->colormap = NULL;
    if (r->cmyk)
        r->samples = (*info->mem->alloc_sarray)((j_common_ptr)info, JPOOL_IMAGE, 4 * info->output_width, 1);
}

/* JPEGImageDecoder::OutputScanlines' frame, made at its first call: the decoded size, zero-filled. */
static bool jr_begin_frame(JpegImageReader *r)
{
    if (r->frame_begun) return true;
    r->rgba_len = (size_t)r->info.output_width * r->info.output_height * 4;
    r->rgba = calloc(r->rgba_len, 1);
    if (r->rgba == NULL) return false;
    r->frame_begun = true;
    return true;
}

/* OutputScanlines and OutputRows: rows until the output pass's last, false when libjpeg suspends. An Adobe CMYK
   row is libjpeg's inverted CMYK, so each colour is its sample times K over 255. */
static bool jr_output_scanlines(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;
    size_t stride = (size_t)info->output_width * 4;

    while (info->output_scanline < info->output_height) {
        uint8_t *px = r->rgba + (size_t)info->output_scanline * stride;
        JSAMPROW row = px;

        if (!r->cmyk) {
            if (jpeg_read_scanlines(info, &row, 1) != 1) return false;
            continue;
        }
        if (jpeg_read_scanlines(info, r->samples, 1) != 1) return false;
        for (JDIMENSION x = 0; x < info->output_width; x++, px += 4) {
            const JSAMPLE *s = r->samples[0] + (size_t)x * 4;
            unsigned k = s[3];

            px[0] = (uint8_t)(s[0] * k / 255);
            px[1] = (uint8_t)(s[1] * k / 255);
            px[2] = (uint8_t)(s[2] * k / 255);
            px[3] = 255;
        }
    }
    return true;
}

/* all_components_seen: a progressive image's components each have DC data once coef_bits says so; any other
   buffered image has all of them only once its input is complete. */
static bool jr_all_components_seen(j_decompress_ptr info)
{
    if (info->coef_bits == NULL) return jpeg_input_complete(info);
    for (int c = 0; c < info->num_components; c++)
        if (info->coef_bits[c][0] == -1) return false;
    return true;
}

/* JPEGImageReader::Decode's colour profile: the APP2 ICC profile, kept when its data colour space suits the
   image's (CMYK for CMYK and YCCK, grey or RGB for greyscale, RGB otherwise). */
static ColorProfile *jr_profile(JpegImageReader *r)
{
    JOCTET *icc = NULL;
    unsigned int len = 0;
    ColorProfile *p;
    ColorProfileDataSpace space;
    bool kept;

    if (!jpeg_read_icc_profile(&r->info, &icc, &len)) return NULL;
    p = color_profile_from_icc(icc, len);
    free(icc);
    if (p == NULL) return NULL;
    space = color_profile_data_space(p);
    switch (r->info.jpeg_color_space) {
    case JCS_CMYK:
    case JCS_YCCK: kept = space == COLOR_PROFILE_CMYK; break;
    case JCS_GRAYSCALE: kept = space == COLOR_PROFILE_GRAY || space == COLOR_PROFILE_RGB; break;
    default: kept = space == COLOR_PROFILE_RGB; break;
    }
    if (kept) return p;
    color_profile_free(p);
    return NULL;
}

/* SkJpegMetadataDecoderImpl::getExifMetadata: the first saved APP1 whose data begins "Exif\0" and holds more than
   that signature and its one padding byte, past those six bytes. Skia parses nothing when there is none. */
static void jr_exif(JpegImageReader *r)
{
    static const uint8_t sig[] = { 'E', 'x', 'i', 'f', '\0' };

    for (jpeg_saved_marker_ptr m = r->info.marker_list; m != NULL; m = m->next) {
        if (m->marker != JPEG_APP0 + 1 || m->data_length <= sizeof sig + 1 ||
            memcmp(m->data, sig, sizeof sig) != 0)
            continue;
        exif_metadata_parse(m->data + sizeof sig + 1, m->data_length - sizeof sig - 1, &r->exif);
        return;
    }
}

/* jpeg_read_header's continuation in JPEGImageReader::Decode: the output colour space, Blink's SetSize, the
   unscaled output size, the EXIF metadata ApplyExifMetadata reads, the colour profile and buffered-image mode. */
static ImageDecodeStatus jr_header_read(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;

    switch (info->jpeg_color_space) {
    case JCS_YCbCr:
    case JCS_GRAYSCALE:
    case JCS_RGB:
        /* Blink asks for JCS_EXT_BGRA, Skia's N32 on this platform; the same samples in RGBA order. */
        info->out_color_space = JCS_EXT_RGBA;
        break;
    case JCS_CMYK:
    case JCS_YCCK:
        info->out_color_space = JCS_CMYK;
        r->cmyk = true;
        break;
    default:
        return jr_refuse(r, "a colour space Blink's decoder does not output");
    }
    if (!image_decoder_size_fits(info->image_width, info->image_height))
        return jr_refuse(r, "a size Chromium's decoder fails");
    info->scale_num = JR_SCALE_DENOMINATOR;
    info->scale_denom = JR_SCALE_DENOMINATOR;
    jpeg_calc_output_dimensions(info);
    DCHECKF(info->output_width == info->image_width && info->output_height == info->image_height,
            "an unscaled JPEG decode outputs %ux%u for its %ux%u image", info->output_width, info->output_height,
            info->image_width, info->image_height);
    r->have_size = true;
    jr_exif(r);
    r->profile = jr_profile(r);
    /* A sequential image needs no coefficient buffer; a multi-scan one shows its scans as they arrive. */
    info->buffered_image = jpeg_has_multiple_scans(info);
    if (info->buffered_image) {
        r->err.emit_message = jr_emit_message;
        r->num_corrupt_warnings = 0;
    }
    if (r->goal == IMAGE_DECODE_HEADER) return jr_end(r, IMAGE_DECODE_DONE);
    jr_set_parameters(r);
    r->state = JR_START;
    return IMAGE_DECODE_MORE;
}

/* The buffered-image consume loop: input until its end or a corrupt-data warning, noting the first scan in which
   every component has been seen. A suspension before the end of the bytes repeats the loop at the next call. */
static ImageDecodeStatus jr_buffered_consume(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;

    do {
        if (r->num_corrupt_warnings) break;
        r->consume_status = jpeg_consume_input(info);
        if (r->consume_status == JPEG_SUSPENDED && r->revealed < r->n) return IMAGE_DECODE_MORE;
        if ((r->consume_status == JPEG_REACHED_SOS || r->consume_status == JPEG_REACHED_EOI ||
             r->consume_status == JPEG_SUSPENDED) &&
            !r->first_scan_to_display && jr_all_components_seen(info))
            r->first_scan_to_display = info->input_scan_number;
    } while (!(r->consume_status == JPEG_SUSPENDED || r->consume_status == JPEG_REACHED_EOI));
    if (!r->first_scan_to_display)
        return r->num_corrupt_warnings ? jr_refuse(r, "corrupt data before any scan could be shown")
                                       : jr_end(r, IMAGE_DECODE_INCOMPLETE);
    r->state = JR_BUFFERED_START_OUTPUT;
    r->output_scan = 0;
    return IMAGE_DECODE_MORE;
}

/* The output loop's head: the scan to show. Before anything was shown, with a whole scan beyond the first in
   which every component appeared, the last whole scan is shown rather than the one still arriving. */
static void jr_choose_output_scan(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;
    int scan = info->input_scan_number;

    if (!info->output_scan_number && scan > r->first_scan_to_display && r->consume_status != JPEG_REACHED_EOI)
        --scan;
    r->output_scan = scan;
}

/* JPEGImageReader::Decode from the current state until a library call suspends or the decode ends. */
static ImageDecodeStatus jr_run(JpegImageReader *r)
{
    struct jpeg_decompress_struct *info = &r->info;
    ImageDecodeStatus st;

    for (;;) {
        switch (r->state) {
        case JR_HEADER:
            if (jpeg_read_header(info, TRUE) == JPEG_SUSPENDED) return jr_suspended(r);
            if ((st = jr_header_read(r)) != IMAGE_DECODE_MORE) return st;
            break;
        case JR_START:
            if (!jpeg_start_decompress(info)) return jr_suspended(r);
            if (info->buffered_image) {
                r->first_scan_to_display = jr_all_components_seen(info) ? info->input_scan_number : 0;
                r->state = JR_BUFFERED_CONSUME;
            } else {
                r->state = JR_SEQUENTIAL;
            }
            break;
        case JR_SEQUENTIAL:
            if (!jr_begin_frame(r)) return jr_end(r, IMAGE_DECODE_NO_ROOM);
            if (!jr_output_scanlines(r)) return jr_suspended(r);
            r->state = JR_DONE;
            break;
        case JR_BUFFERED_CONSUME:
            if ((st = jr_buffered_consume(r)) != IMAGE_DECODE_MORE || r->state == JR_BUFFERED_CONSUME) return st;
            break;
        case JR_BUFFERED_START_OUTPUT:
            if (r->output_scan == 0) jr_choose_output_scan(r);
            if (!jpeg_start_output(info, r->output_scan)) return jr_suspended(r);
            r->state = JR_BUFFERED_ROWS;
            break;
        case JR_BUFFERED_ROWS:
            if (!jr_begin_frame(r)) return jr_end(r, IMAGE_DECODE_NO_ROOM);
            if (!jr_output_scanlines(r)) return jr_suspended(r);
            r->state = JR_BUFFERED_FINISH_OUTPUT;
            break;
        case JR_BUFFERED_FINISH_OUTPUT:
            if (!jpeg_finish_output(info)) return jr_suspended(r);
            if (jpeg_input_complete(info) && info->input_scan_number == info->output_scan_number) {
                r->state = JR_DONE;
            } else {
                info->output_scanline = 0;
                r->output_scan = 0;
                r->state = JR_BUFFERED_START_OUTPUT;
            }
            break;
        case JR_DONE:
            if (!jpeg_finish_decompress(info)) return jr_suspended(r);
            return jr_end(r, IMAGE_DECODE_DONE);
        case JR_ENDED:
            DFAIL("a JPEG decode was resumed after it ended");
            return r->ended;
        }
    }
}

ImageDecodeStatus jpeg_image_reader_decode(JpegImageReader *r, size_t revealed)
{
    DCHECK(r != NULL && r->state != JR_ENDED, "a JPEG decode was resumed after it ended");
    DCHECKF(revealed >= r->revealed && revealed <= r->n, "a JPEG decode was resumed over %zu bytes after %zu of "
            "its %zu; the revealed prefix only grows", revealed, r->revealed, r->n);
    r->revealed = revealed;
    jr_source_extend(r);
    if (setjmp(r->jmp)) return jr_end(r, r->no_room ? IMAGE_DECODE_NO_ROOM : IMAGE_DECODE_CORRUPT);
    return jr_run(r);
}

bool jpeg_image_reader_size(const JpegImageReader *r, uint32_t *w, uint32_t *h)
{
    DCHECK(r != NULL && w != NULL && h != NULL, "a JPEG's size was asked with nowhere to put it");
    if (!r->have_size) return false;
    *w = r->info.image_width;
    *h = r->info.image_height;
    return true;
}

const ExifMetadata *jpeg_image_reader_exif(const JpegImageReader *r)
{
    DCHECK(r != NULL, "a JPEG's EXIF was asked of nothing");
    return r->have_size ? &r->exif : NULL;
}

ColorProfile *jpeg_image_reader_take_profile(JpegImageReader *r)
{
    ColorProfile *p;

    DCHECK(r != NULL, "a JPEG's colour profile was taken from nothing");
    p = r->profile;
    r->profile = NULL;
    return p;
}

uint8_t *jpeg_image_reader_take_rgba(JpegImageReader *r, size_t *n)
{
    uint8_t *out;

    DCHECK(r != NULL && n != NULL, "a JPEG's pixels were taken with nowhere to put their length");
    *n = 0;
    if (r->state != JR_ENDED || !r->frame_begun || r->ended == IMAGE_DECODE_NO_ROOM) return NULL;
    out = r->rgba;
    *n = r->rgba_len;
    r->rgba = NULL;
    r->rgba_len = 0;
    return out;
}

const char *jpeg_image_reader_refusal(const JpegImageReader *r)
{
    DCHECK(r != NULL, "a JPEG decode's refusal was asked of nothing");
    return r->state == JR_ENDED && r->ended == IMAGE_DECODE_CORRUPT ? r->message : NULL;
}

void jpeg_image_reader_free(JpegImageReader *r)
{
    if (r == NULL) return;
    jpeg_destroy_decompress(&r->info);
    color_profile_free(r->profile);
    free(r->rgba);
    free(r);
}
