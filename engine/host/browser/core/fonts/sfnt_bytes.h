/* A bounded read over a font file's big-endian bytes and a growing buffer of them, which the container decoders
 * (core/fonts/woff_decoder.c, core/fonts/woff2_decoder.c) share. A read past the end answers zero and marks the reader
 * failed, so a caller checks once after a group of reads. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_SFNT_BYTES_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_SFNT_BYTES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"

typedef struct { const uint8_t *p, *end; bool failed; } SfntReader;

static inline SfntReader sfnt_reader(const uint8_t *p, size_t n) { return (SfntReader){ p, p + n, false }; }

static inline size_t sfnt_left(const SfntReader *r) { return (size_t)(r->end - r->p); }

/* The next `n` bytes, or NULL where fewer are left. */
static inline const uint8_t *sfnt_take(SfntReader *r, size_t n)
{
    const uint8_t *at = r->p;

    if (n > sfnt_left(r)) {
        r->failed = true;
        r->p = r->end;
        return NULL;
    }
    r->p += n;
    return at;
}

static inline uint32_t sfnt_u8(SfntReader *r)
{
    const uint8_t *b = sfnt_take(r, 1);

    return b != NULL ? b[0] : 0;
}

static inline uint32_t sfnt_u16(SfntReader *r)
{
    const uint8_t *b = sfnt_take(r, 2);

    return b != NULL ? (uint32_t)b[0] << 8 | b[1] : 0;
}

static inline int32_t sfnt_i16(SfntReader *r) { return (int16_t)sfnt_u16(r); }

static inline uint32_t sfnt_u32(SfntReader *r)
{
    uint32_t high = sfnt_u16(r);

    return high << 16 | sfnt_u16(r);
}

typedef struct { uint8_t *v; size_t n, cap; } SfntBuffer;

/* Room for `n` bytes at the end, zeroed and counted, for the caller to fill. */
static inline uint8_t *sfnt_grow(SfntBuffer *b, size_t n)
{
    uint8_t *at;

    if (b->v == NULL || n > b->cap - b->n) {
        CHECK(n <= SIZE_MAX / 8 && b->n <= SIZE_MAX / 8, "a font file's bytes are more than memory holds");
        b->cap = (b->n + n) * 2 + 16;
        b->v = lexbor_realloc(b->v, b->cap);
        CHECK(b->v != NULL, "out of memory holding a font file's bytes");
    }
    at = b->v + b->n;
    memset(at, 0, n);
    b->n += n;
    return at;
}

static inline void sfnt_put16(SfntBuffer *b, uint32_t v)
{
    uint8_t *at = sfnt_grow(b, 2);

    at[0] = (uint8_t)(v >> 8);
    at[1] = (uint8_t)v;
}

static inline void sfnt_put32(SfntBuffer *b, uint32_t v)
{
    sfnt_put16(b, v >> 16);
    sfnt_put16(b, v & 0xffff);
}

static inline void sfnt_put(SfntBuffer *b, const uint8_t *v, size_t n)
{
    if (n != 0) memcpy(sfnt_grow(b, n), v, n);
}

/* Zero bytes to the next multiple of four, where OpenType begins a table. */
static inline void sfnt_pad(SfntBuffer *b) { (void)sfnt_grow(b, (4 - (b->n & 3)) & 3); }

#endif
