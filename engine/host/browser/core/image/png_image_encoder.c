/* A PNG writer — see png_image_encoder.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/compression/deflate.h"
#include "core/image/png_image_encoder.h"

struct PngImageEncoder {
    uint32_t   width, height, rows;
    Deflate    deflate;
    DeflateOut idat;
    uint8_t   *held;     /* filtered rows not yet written, `held_n` bytes of them */
    size_t     held_n;
};

/* The bytes gathered before a write, so that a stored block holds many rows. */
#define PNG_HELD_BYTES 65536

PngImageEncoder *png_image_encoder_new(uint32_t width, uint32_t height)
{
    PngImageEncoder *e = calloc(1, sizeof *e);

    DCHECK(width != 0 && height != 0, "a PNG was begun with a zero side, which IHDR makes invalid");
    CHECK(e != NULL, "a PNG's writer could not be allocated");
    e->width = width;
    e->height = height;
    e->held = malloc(PNG_HELD_BYTES + (size_t)width * 4 + 1);
    CHECK(e->held != NULL, "a PNG's rows could not be allocated");
    deflate_init(&e->deflate, DEFLATE_ZLIB);
    return e;
}

void png_image_encoder_free(PngImageEncoder *e)
{
    if (e == NULL) return;
    free(e->idat.b);
    free(e->held);
    free(e);
}

uint32_t png_image_encoder_rows(const PngImageEncoder *e)
{
    return e->rows;
}

void png_image_encoder_row(PngImageEncoder *e, const uint8_t *rgba)
{
    size_t n = (size_t)e->width * 4;

    DCHECK(e->rows < e->height, "a PNG was given more rows than its height");
    e->held[e->held_n++] = 0;   /* §9.2 "Filter types for filter method 0": None */
    memcpy(e->held + e->held_n, rgba, n);
    e->held_n += n;
    if (++e->rows == e->height || e->held_n >= PNG_HELD_BYTES) {
        deflate_write(&e->deflate, e->held, e->held_n, &e->idat);
        e->held_n = 0;
    }
}

static void png_u32(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)(v >> 24);
    p[1] = (uint8_t)(v >> 16);
    p[2] = (uint8_t)(v >> 8);
    p[3] = (uint8_t)v;
}

/* §5.3 "Chunk layout", whose CRC (§5.5) is over the type and the data. Answers the chunk's end. */
static uint8_t *png_chunk(uint8_t *at, const char type[4], const uint8_t *data, size_t n)
{
    uint32_t crc = 0xffffffffu;
    size_t i;
    int k;

    CHECK(n <= 0x7fffffffu, "a PNG's chunk is longer than its length field states");
    png_u32(at, (uint32_t)n);
    memcpy(at + 4, type, 4);
    if (n != 0) memcpy(at + 8, data, n);
    for (i = 0; i < n + 4; i++) {
        crc ^= at[4 + i];
        for (k = 0; k < 8; k++) crc = crc >> 1 ^ (crc & 1 ? 0xedb88320u : 0);
    }
    png_u32(at + 8 + n, ~crc);
    return at + 12 + n;
}

uint8_t *png_image_encoder_take(PngImageEncoder *e, size_t *len)
{
    static const uint8_t SIGNATURE[8] = { 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n' };
    uint8_t header[13] = { 0 }, *file, *at;

    DCHECK(e->rows == e->height, "a PNG was taken before its last row");
    deflate_finish(&e->deflate, &e->idat);
    png_u32(header, e->width);
    png_u32(header + 4, e->height);
    header[8] = 8;   /* bit depth */
    header[9] = 6;   /* truecolour with alpha */
    file = malloc(sizeof SIGNATURE + 3 * 12 + sizeof header + e->idat.n);
    CHECK(file != NULL, "a PNG could not be allocated");
    memcpy(file, SIGNATURE, sizeof SIGNATURE);
    at = png_chunk(file + sizeof SIGNATURE, "IHDR", header, sizeof header);
    at = png_chunk(at, "IDAT", e->idat.b, e->idat.n);
    at = png_chunk(at, "IEND", NULL, 0);
    *len = (size_t)(at - file);
    return file;
}
