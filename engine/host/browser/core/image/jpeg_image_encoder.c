/* A baseline JPEG encoder. Contract in jpeg_image_encoder.h; the arithmetic is libjpeg-turbo's (jccolor.c, jcsample.c,
   jfdctint.c, jcdctmgr.c, jccoefct.c and jchuff.c), whose rounding the bytes depend on. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/image/jpeg_image_encoder.h"

/* A component's coefficients, `across` by `down` blocks, and the samples of the row of MCUs being gathered. */
typedef struct {
    uint32_t across, down;   /* the blocks that hold samples; an MCU's others are dummies */
    uint8_t *samples;        /* `stride` by 8 times the sampling factor */
    uint32_t stride;
    int16_t (*blocks)[64];   /* in zigzag order */
} JpegComponent;

struct JpegImageEncoder {
    uint32_t      width, height, at;   /* the rows given */
    uint32_t      factor;              /* 2 where the chroma is halved both ways, else 1 */
    uint32_t      mcus_across, mcus_down;
    uint16_t      quant[2][64];        /* natural order */
    uint8_t      *rgb;                 /* the rows of the MCU row being gathered: `factor` times 8 of them */
    JpegComponent comp[3];
};

/* T.81 figure A.6: the natural index of each zigzag position. */
static const uint8_t ZIGZAG[64] = {
    0,  1,  8,  16, 9,  2,  3,  10, 17, 24, 32, 25, 18, 11, 4,  5,  12, 19, 26, 33, 40, 48,
    41, 34, 27, 20, 13, 6,  7,  14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23,
    30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
};

/* T.81 tables K.1 and K.2. */
static const uint8_t QUANT[2][64] = {
    { 16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57,
      69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64,
      81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99 },
    { 17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99,
      99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
      99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99 },
};

/* The APP2 segment of the sRGB profile Chrome embeds (skcms's, "Google Inc. 2016"). */
static const uint8_t PROFILE[] = {
    0xff, 0xe2, 0x01, 0xd8, 0x49, 0x43, 0x43, 0x5f, 0x50, 0x52, 0x4f, 0x46, 0x49, 0x4c, 0x45, 0x00, 0x01, 0x01, 0x00,
    0x00, 0x01, 0xc8, 0x00, 0x00, 0x00, 0x00, 0x04, 0x30, 0x00, 0x00, 0x6d, 0x6e, 0x74, 0x72, 0x52, 0x47, 0x42, 0x20,
    0x58, 0x59, 0x5a, 0x20, 0x07, 0xe0, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x61, 0x63, 0x73,
    0x70, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0xf6, 0xd6, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x00, 0xd3, 0x2d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x64, 0x65,
    0x73, 0x63, 0x00, 0x00, 0x00, 0xf0, 0x00, 0x00, 0x00, 0x24, 0x72, 0x58, 0x59, 0x5a, 0x00, 0x00, 0x01, 0x14, 0x00,
    0x00, 0x00, 0x14, 0x67, 0x58, 0x59, 0x5a, 0x00, 0x00, 0x01, 0x28, 0x00, 0x00, 0x00, 0x14, 0x62, 0x58, 0x59, 0x5a,
    0x00, 0x00, 0x01, 0x3c, 0x00, 0x00, 0x00, 0x14, 0x77, 0x74, 0x70, 0x74, 0x00, 0x00, 0x01, 0x50, 0x00, 0x00, 0x00,
    0x14, 0x72, 0x54, 0x52, 0x43, 0x00, 0x00, 0x01, 0x64, 0x00, 0x00, 0x00, 0x28, 0x67, 0x54, 0x52, 0x43, 0x00, 0x00,
    0x01, 0x64, 0x00, 0x00, 0x00, 0x28, 0x62, 0x54, 0x52, 0x43, 0x00, 0x00, 0x01, 0x64, 0x00, 0x00, 0x00, 0x28, 0x63,
    0x70, 0x72, 0x74, 0x00, 0x00, 0x01, 0x8c, 0x00, 0x00, 0x00, 0x3c, 0x6d, 0x6c, 0x75, 0x63, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0c, 0x65, 0x6e, 0x55, 0x53, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x1c, 0x00, 0x73, 0x00, 0x52, 0x00, 0x47, 0x00, 0x42, 0x58, 0x59, 0x5a, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x6f, 0xa2, 0x00, 0x00, 0x38, 0xf5, 0x00, 0x00, 0x03, 0x90, 0x58, 0x59, 0x5a, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x62, 0x99, 0x00, 0x00, 0xb7, 0x85, 0x00, 0x00, 0x18, 0xda, 0x58, 0x59, 0x5a, 0x20, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x24, 0xa0, 0x00, 0x00, 0x0f, 0x84, 0x00, 0x00, 0xb6, 0xcf, 0x58, 0x59, 0x5a, 0x20, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0xf6, 0xd6, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0xd3, 0x2d, 0x70, 0x61, 0x72, 0x61, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x02, 0x66, 0x66, 0x00, 0x00, 0xf2, 0xa7, 0x00, 0x00, 0x0d, 0x59, 0x00,
    0x00, 0x13, 0xd0, 0x00, 0x00, 0x0a, 0x5b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x6d, 0x6c, 0x75, 0x63,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0c, 0x65, 0x6e, 0x55, 0x53, 0x00, 0x00, 0x00,
    0x20, 0x00, 0x00, 0x00, 0x1c, 0x00, 0x47, 0x00, 0x6f, 0x00, 0x6f, 0x00, 0x67, 0x00, 0x6c, 0x00, 0x65, 0x00, 0x20,
    0x00, 0x49, 0x00, 0x6e, 0x00, 0x63, 0x00, 0x2e, 0x00, 0x20, 0x00, 0x32, 0x00, 0x30, 0x00, 0x31, 0x00, 0x36,
};

static void *jpeg_alloc(size_t n, size_t size)
{
    void *p = calloc(n, size);

    CHECK(p != NULL, "a JPEG's encoding could not be allocated");
    return p;
}

JpegImageEncoder *jpeg_image_encoder_new(uint32_t width, uint32_t height, int quality)
{
    JpegImageEncoder *e = jpeg_alloc(1, sizeof *e);
    int scale, k, i, c;

    CHECK(width > 0 && height > 0 && width <= JPEG_IMAGE_MAX_SIDE && height <= JPEG_IMAGE_MAX_SIDE,
          "a JPEG was asked for of a size the format has none of");
    DCHECK(quality >= 0 && quality <= 100, "a JPEG quality is outside libjpeg's range");
    e->width = width;
    e->height = height;
    e->factor = quality == 100 ? 1 : 2;
    e->mcus_across = (width + 8 * e->factor - 1) / (8 * e->factor);
    e->mcus_down = (height + 8 * e->factor - 1) / (8 * e->factor);
    /* jpeg_quality_scaling, and jpeg_add_quant_table's baseline limits. */
    if (quality < 1) quality = 1;
    scale = quality < 50 ? 5000 / quality : 200 - quality * 2;
    for (k = 0; k < 2; k++)
        for (i = 0; i < 64; i++) {
            int q = (QUANT[k][i] * scale + 50) / 100;

            e->quant[k][i] = (uint16_t)(q < 1 ? 1 : q > 255 ? 255 : q);
        }
    e->rgb = jpeg_alloc((size_t)width * 8 * e->factor, 3);
    for (c = 0; c < 3; c++) {
        JpegComponent *p = &e->comp[c];
        uint32_t f = c == 0 ? e->factor : 1;

        p->across = c == 0 ? (width + 7) / 8 : e->mcus_across;
        p->down = c == 0 ? (height + 7) / 8 : e->mcus_down;
        p->stride = e->mcus_across * f * 8;
        p->samples = jpeg_alloc((size_t)p->stride * f * 8, 1);
        p->blocks = jpeg_alloc((size_t)p->across * p->down, sizeof *p->blocks);
    }
    return e;
}

void jpeg_image_encoder_free(JpegImageEncoder *e)
{
    int c;

    if (e == NULL) return;
    for (c = 0; c < 3; c++) {
        free(e->comp[c].samples);
        free(e->comp[c].blocks);
    }
    free(e->rgb);
    free(e);
}

uint32_t jpeg_image_encoder_rows(const JpegImageEncoder *e)
{
    return e->at;
}

/* ---- samples to coefficients ----------------------------------------------------------------------------------- */

/* jccolor.c's rgb_ycc_convert, in 16 fraction bits. */
static void jpeg_ycc(const uint8_t *p, int out[3])
{
    int32_t r = p[0], g = p[1], b = p[2];

    out[0] = (19595 * r + 38470 * g + 7471 * b + 32768) >> 16;
    out[1] = (-11059 * r - 21709 * g + 32768 * b + (128 << 16) + 32767) >> 16;
    out[2] = (32768 * r - 27439 * g - 5329 * b + (128 << 16) + 32767) >> 16;
}

/* The gathered rows as each component's samples, the last column and row repeated to the MCU's edge. The chroma is
   averaged over its square with jcsample.c's h2v2 bias, 1 and 2 by turns along a row, and its last averaged row is the one
   repeated (jcprepct.c's expand_bottom_edge). */
static void jpeg_samples(JpegImageEncoder *e, uint32_t rows)
{
    uint32_t f = e->factor, side = 8 * f, wide = e->mcus_across * side, squares = (rows + f - 1) / f, x, y, i, k;
    int ycc[3];

#define JPEG_PIXEL(x, y) (e->rgb + ((size_t)((y) < rows ? (y) : rows - 1) * e->width + ((x) < e->width ? (x) : e->width - 1)) * 3)
    for (y = 0; y < side; y++)
        for (x = 0; x < wide; x++) {
            jpeg_ycc(JPEG_PIXEL(x, y), ycc);
            e->comp[0].samples[(size_t)y * wide + x] = (uint8_t)ycc[0];
        }
    for (y = 0; y < 8; y++)
        for (x = 0; x < wide / f; x++) {
            uint32_t top = (y < squares ? y : squares - 1) * f, sum[2] = { 0, 0 };

            for (i = 0; i < f * f; i++) {
                jpeg_ycc(JPEG_PIXEL(x * f + i % f, top + i / f), ycc);
                for (k = 0; k < 2; k++) sum[k] += (uint32_t)ycc[1 + k];
            }
            for (k = 0; k < 2; k++)
                e->comp[1 + k].samples[y * (wide / f) + x] = (uint8_t)(f == 1 ? sum[k] : (sum[k] + 1 + (x & 1)) >> 2);
        }
#undef JPEG_PIXEL
}

/* One pass of jfdctint.c's jpeg_fdct_islow over eight values `step` apart: the rows' keeps 2 bits more than the columns'
   leaves. */
static void jpeg_fdct_pass(int32_t *d, int step, bool columns)
{
    int32_t t[8], s0, s1, s2, s3, z1, z2, z3, z4, z5, round, i;
    int down = columns ? 13 + 2 : 13 - 2;

    for (i = 0; i < 4; i++) {
        t[i] = d[i * step] + d[(7 - i) * step];
        t[7 - i] = d[i * step] - d[(7 - i) * step];
    }
    round = 1 << (down - 1);
    s0 = t[0] + t[3];
    s3 = t[0] - t[3];
    s1 = t[1] + t[2];
    s2 = t[1] - t[2];
    d[0] = columns ? (s0 + s1 + 2) >> 2 : (s0 + s1) * 4;
    d[4 * step] = columns ? (s0 - s1 + 2) >> 2 : (s0 - s1) * 4;
    z1 = (s2 + s3) * 4433;
    d[2 * step] = (z1 + s3 * 6270 + round) >> down;
    d[6 * step] = (z1 - s2 * 15137 + round) >> down;
    z1 = -(t[4] + t[7]) * 7373;
    z2 = -(t[5] + t[6]) * 20995;
    z3 = t[4] + t[6];
    z4 = t[5] + t[7];
    z5 = (z3 + z4) * 9633;
    z3 = -z3 * 16069 + z5;
    z4 = -z4 * 3196 + z5;
    d[7 * step] = (t[4] * 2446 + z1 + z3 + round) >> down;
    d[5 * step] = (t[5] * 16819 + z2 + z4 + round) >> down;
    d[3 * step] = (t[6] * 25172 + z2 + z3 + round) >> down;
    d[step] = (t[7] * 12299 + z1 + z4 + round) >> down;
}

static void jpeg_block(const uint8_t *s, uint32_t stride, const uint16_t quant[64], int16_t out[64])
{
    int32_t d[64];
    int i;

    for (i = 0; i < 64; i++) d[i] = s[(size_t)(i / 8) * stride + (size_t)(i % 8)] - 128;
    for (i = 0; i < 8; i++) jpeg_fdct_pass(d + i * 8, 1, false);
    for (i = 0; i < 8; i++) jpeg_fdct_pass(d + i, 8, true);
    for (i = 0; i < 64; i++) {
        int32_t v = d[ZIGZAG[i]], q = quant[ZIGZAG[i]] * 8, a = ((v < 0 ? -v : v) + q / 2) / q;

        out[i] = (int16_t)(v < 0 ? -a : a);
    }
}

void jpeg_image_encoder_row(JpegImageEncoder *e, const uint8_t *rgba)
{
    uint32_t side = 8 * e->factor, in = e->at % side, row = e->at / side, x, y;
    uint8_t *to = e->rgb + (size_t)in * e->width * 3;
    int c;

    CHECK(e->at < e->height, "a JPEG was given more rows than its image has");
    for (x = 0; x < e->width; x++) memcpy(to + (size_t)x * 3, rgba + (size_t)x * 4, 3);
    if (++e->at % side != 0 && e->at < e->height) return;
    jpeg_samples(e, in + 1);
    for (c = 0; c < 3; c++) {
        JpegComponent *p = &e->comp[c];
        uint32_t f = c == 0 ? e->factor : 1;

        for (y = 0; y < f && row * f + y < p->down; y++)
            for (x = 0; x < p->across; x++)
                jpeg_block(p->samples + (size_t)y * 8 * p->stride + (size_t)x * 8, p->stride, e->quant[c != 0],
                           p->blocks[(size_t)(row * f + y) * p->across + x]);
    }
}

/* ---- the entropy coding ---------------------------------------------------------------------------------------- */

typedef struct {
    uint8_t  bits[17], values[256];   /* T.81 Annex C's BITS, from 1, and HUFFVAL */
    uint16_t code[256];
    uint8_t  size[256];
    int      n;
} JpegHuffman;

typedef struct {
    uint8_t *v;
    size_t   n, cap;
    uint32_t acc;
    int      held;
} JpegOut;

static void jpeg_put(JpegOut *o, const void *p, size_t n)
{
    if (o->cap - o->n < n) {
        o->cap = (o->cap + n) * 2;
        o->v = realloc(o->v, o->cap);
        CHECK(o->v != NULL, "a JPEG's bytes could not be allocated");
    }
    memcpy(o->v + o->n, p, n);
    o->n += n;
}

static void jpeg_byte(JpegOut *o, unsigned v)
{
    uint8_t b = (uint8_t)v;

    jpeg_put(o, &b, 1);
}

static void jpeg_bits(JpegOut *o, unsigned v, int n)
{
    o->acc = o->acc << n | (v & ((1u << n) - 1));
    for (o->held += n; o->held >= 8; o->held -= 8) {
        unsigned b = o->acc >> (o->held - 8) & 255;

        jpeg_byte(o, b);
        if (b == 255) jpeg_byte(o, 0);
    }
}

/* The least frequent symbol left, the greatest of equals, other than `not`; -1 for none. */
static int jpeg_least(const uint32_t freq[257], int not)
{
    int i, c = -1;

    for (i = 0; i <= 256; i++)
        if (freq[i] != 0 && i != not && (c < 0 || freq[i] <= freq[c])) c = i;
    return c;
}

/* jchuff.c's jpeg_gen_optimal_table (T.81 §K.2), whose symbol 256 keeps the code of all ones out, then Annex C's codes. */
static void jpeg_huffman(JpegHuffman *h, uint32_t freq[257])
{
    int size[257] = { 0 }, other[257], bits[258] = { 0 }, a, b, i, j, k = 0;
    unsigned code = 0;

    memset(h, 0, sizeof *h);
    for (i = 0; i <= 256; i++) other[i] = -1;
    freq[256] = 1;
    while ((a = jpeg_least(freq, -1)) >= 0 && (b = jpeg_least(freq, a)) >= 0) {
        freq[a] += freq[b];
        freq[b] = 0;
        for (size[a]++; other[a] >= 0; size[a]++) a = other[a];
        other[a] = b;
        for (size[b]++; other[b] >= 0; size[b]++) b = other[b];
    }
    for (i = 0; i <= 256; i++) bits[size[i]]++;
    for (i = 257; i > 16; i--)
        for (; bits[i] > 0; bits[i] -= 2) {
            for (j = i - 2; bits[j] == 0;) j--;
            bits[i - 1]++;
            bits[j + 1] += 2;
            bits[j]--;
        }
    while (bits[i] == 0) i--;
    bits[i]--;
    for (i = 1; i <= 16; i++) h->bits[i] = (uint8_t)bits[i];
    for (i = 1; i <= 256; i++)
        for (j = 0; j < 256; j++)
            if (size[j] == i) h->values[h->n++] = (uint8_t)j;
    for (i = 1; i <= 16; i++, code <<= 1)
        for (j = 0; j < h->bits[i]; j++, k++) {
            h->code[h->values[k]] = (uint16_t)code++;
            h->size[h->values[k]] = (uint8_t)i;
        }
}

static int jpeg_width(int v)
{
    int n = 0;

    for (v = v < 0 ? -v : v; v; v >>= 1) n++;
    return n;
}

/* T.81 §F.1.2: a block's symbols and their extra bits, counted in `freq` or written to `out` under `h`. */
static void jpeg_code_block(const int16_t b[64], int last_dc, uint32_t (*freq)[257], const JpegHuffman *h, JpegOut *out)
{
    int diff = b[0] - last_dc, n = jpeg_width(diff), run = 0, i;

    if (freq != NULL) {
        freq[0][n]++;
    } else {
        jpeg_bits(out, h[0].code[n], h[0].size[n]);
        jpeg_bits(out, (unsigned)(diff < 0 ? diff - 1 : diff), n);
    }
    for (i = 1; i < 64; i++) {
        if (b[i] == 0) {
            run++;
            continue;
        }
        for (; run > 15; run -= 16) {
            if (freq != NULL) freq[1][0xf0]++;
            else jpeg_bits(out, h[1].code[0xf0], h[1].size[0xf0]);
        }
        n = jpeg_width(b[i]);
        if (freq != NULL) {
            freq[1][run << 4 | n]++;
        } else {
            jpeg_bits(out, h[1].code[run << 4 | n], h[1].size[run << 4 | n]);
            jpeg_bits(out, (unsigned)(b[i] < 0 ? b[i] - 1 : b[i]), n);
        }
        run = 0;
    }
    if (run == 0) return;
    if (freq != NULL) freq[1][0]++;
    else jpeg_bits(out, h[1].code[0], h[1].size[0]);
}

/* The scan: each MCU's blocks, a component at a time. A block past the image's own is jccoefct.c's dummy: no coefficient
   but the DC of the block before it in the MCU. */
static void jpeg_scan(const JpegImageEncoder *e, uint32_t (*freq)[2][257], const JpegHuffman (*h)[2], JpegOut *out)
{
    int last[3] = { 0, 0, 0 }, c;
    uint32_t my, mx, x, y;

    for (my = 0; my < e->mcus_down; my++)
        for (mx = 0; mx < e->mcus_across; mx++)
            for (c = 0; c < 3; c++) {
                const JpegComponent *p = &e->comp[c];
                uint32_t f = c == 0 ? e->factor : 1;

                for (y = 0; y < f; y++)
                    for (x = 0; x < f; x++) {
                        uint32_t bx = mx * f + x, by = my * f + y;
                        int16_t dummy[64] = { 0 };
                        const int16_t *b = dummy;

                        if (bx < p->across && by < p->down) b = p->blocks[(size_t)by * p->across + bx];
                        else dummy[0] = (int16_t)last[c];
                        jpeg_code_block(b, last[c], freq ? freq[c != 0] : NULL, h ? h[c != 0] : NULL, out);
                        last[c] = b[0];
                    }
            }
}

/* ---- the file --------------------------------------------------------------------------------------------------- */

static void jpeg_segment(JpegOut *o, unsigned marker, size_t body)
{
    uint8_t b[4] = { 255, (uint8_t)marker, (uint8_t)((body + 2) >> 8), (uint8_t)(body + 2) };

    jpeg_put(o, b, 4);
}

uint8_t *jpeg_image_encoder_take(JpegImageEncoder *e, size_t *len)
{
    static const uint8_t HEAD[] = { 0xff, 0xd8, 0xff, 0xe0, 0, 16, 'J', 'F', 'I', 'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0 };
    static const uint8_t WHOLE[] = { 0, 63, 0 }, END[] = { 0xff, 0xd9 };   /* every coefficient, in one approximation */
    uint32_t (*freq)[2][257] = jpeg_alloc(2, sizeof *freq);
    JpegHuffman (*h)[2] = jpeg_alloc(2, sizeof *h);
    JpegOut o = { 0 };
    int k, i, c;

    CHECK(e->at == e->height, "a JPEG was finished before its last row");
    jpeg_scan(e, freq, NULL, NULL);
    for (k = 0; k < 4; k++) jpeg_huffman(&h[k / 2][k % 2], freq[k / 2][k % 2]);
    jpeg_put(&o, HEAD, sizeof HEAD);
    jpeg_put(&o, PROFILE, sizeof PROFILE);
    for (k = 0; k < 2; k++) {
        jpeg_segment(&o, 0xdb, 65);
        jpeg_byte(&o, (unsigned)k);
        for (i = 0; i < 64; i++) jpeg_byte(&o, e->quant[k][ZIGZAG[i]]);
    }
    jpeg_segment(&o, 0xc0, 15);
    jpeg_byte(&o, 8);
    jpeg_byte(&o, e->height >> 8);
    jpeg_byte(&o, e->height);
    jpeg_byte(&o, e->width >> 8);
    jpeg_byte(&o, e->width);
    jpeg_byte(&o, 3);
    for (c = 0; c < 3; c++) {
        jpeg_byte(&o, (unsigned)c + 1);
        jpeg_byte(&o, c == 0 ? e->factor * 17 : 17);
        jpeg_byte(&o, c != 0);
    }
    for (k = 0; k < 4; k++) {   /* DC then AC, the luma's then the chroma's */
        const JpegHuffman *t = &h[k / 2][k % 2];

        jpeg_segment(&o, 0xc4, 17 + (size_t)t->n);
        jpeg_byte(&o, (unsigned)(k % 2 << 4 | k / 2));
        jpeg_put(&o, t->bits + 1, 16);
        jpeg_put(&o, t->values, (size_t)t->n);
    }
    jpeg_segment(&o, 0xda, 10);
    jpeg_byte(&o, 3);
    for (c = 0; c < 3; c++) {
        jpeg_byte(&o, (unsigned)c + 1);
        jpeg_byte(&o, c == 0 ? 0 : 17);
    }
    jpeg_put(&o, WHOLE, sizeof WHOLE);
    jpeg_scan(e, NULL, (const JpegHuffman (*)[2])h, &o);
    if (o.held > 0) jpeg_bits(&o, 127, 7);
    jpeg_put(&o, END, sizeof END);
    free(freq);
    free(h);
    *len = o.n;
    return o.v;
}
