/* WOFF 1.0's decoder. See woff_decoder.h. */
#include <stdbool.h>
#include <string.h>

#include <zlib.h>

#include "check.h"
#include "core/fonts/sfnt_bytes.h"
#include "core/fonts/woff_decoder.h"

/* §4 "Table Directory"'s entry. */
typedef struct { uint32_t tag, offset, packed, len, checksum; } W1Table;

typedef enum { W1_DIRECTORY, W1_TABLES, W1_DONE } W1State;

struct WoffDecoder {
    const uint8_t *v;
    size_t         len;
    W1State        state;
    bool           invalid, inflating;
    W1Table       *table;
    uint32_t       n, next;
    size_t         left;       /* of the table being inflated */
    z_stream       z;
    SfntBuffer     out;
};

static void w1_directory(WoffDecoder *d)
{
    SfntReader r = sfnt_reader(d->v, d->len);
    uint32_t flavor, file_len, i, power = 1, log = 0;
    size_t at;

    (void)sfnt_u32(&r);   /* the signature, which chose this decoder */
    flavor = sfnt_u32(&r);
    file_len = sfnt_u32(&r);
    d->n = sfnt_u16(&r);
    if (sfnt_u16(&r) != 0 || file_len != d->len || d->n == 0 || d->n > 4095) r.failed = true;
    (void)sfnt_take(&r, 28);   /* totalSfntSize, the version, and the metadata's and private data's places */
    if (r.failed) {
        d->invalid = true;
        return;
    }
    d->table = lexbor_calloc(d->n, sizeof *d->table);
    CHECK(d->table != NULL, "out of memory holding a WOFF file's table directory");
    while (power * 2 <= d->n) power *= 2, log++;
    sfnt_put32(&d->out, flavor);
    sfnt_put16(&d->out, d->n);
    sfnt_put16(&d->out, power * 16);
    sfnt_put16(&d->out, log);
    sfnt_put16(&d->out, d->n * 16 - power * 16);
    at = 12 + (size_t)d->n * 16;
    for (i = 0; i < d->n && !r.failed; i++) {
        W1Table *t = &d->table[i];

        t->tag = sfnt_u32(&r);
        t->offset = sfnt_u32(&r);
        t->packed = sfnt_u32(&r);
        t->len = sfnt_u32(&r);
        t->checksum = sfnt_u32(&r);
        /* The entries ascend by tag, and a table is in the file, on a multiple of four, and no longer packed than it is. */
        if ((i > 0 && t->tag <= d->table[i - 1].tag) || (t->offset & 3) != 0 || t->offset > d->len ||
            t->packed > d->len - t->offset || t->packed > t->len || at > UINT32_MAX)
            r.failed = true;
        sfnt_put32(&d->out, t->tag);
        sfnt_put32(&d->out, t->checksum);
        sfnt_put32(&d->out, (uint32_t)at);
        sfnt_put32(&d->out, t->len);
        at += ((size_t)t->len + 3) & ~(size_t)3;
    }
    if (r.failed || at > UINT32_MAX) d->invalid = true;
    d->state = W1_TABLES;
}

/* The next table, or the next `work` bytes of it. */
static size_t w1_table(WoffDecoder *d, size_t work)
{
    const W1Table *t = &d->table[d->next];
    size_t n;
    int s;

    if (t->packed == t->len) {
        sfnt_put(&d->out, d->v + t->offset, t->len);
        sfnt_pad(&d->out);
        d->next++;
        return 1 + t->len / 16;   /* a copy */
    }
    if (!d->inflating) {
        memset(&d->z, 0, sizeof d->z);
        d->z.next_in = (Bytef *)(d->v + t->offset);
        d->z.avail_in = t->packed;
        CHECK(inflateInit(&d->z) == Z_OK, "out of memory inflating a WOFF table");
        d->inflating = true;
        d->left = t->len;
    }
    n = d->left < work ? d->left : work;
    d->z.next_out = sfnt_grow(&d->out, n);
    d->z.avail_out = (uInt)n;
    s = inflate(&d->z, Z_SYNC_FLUSH);
    d->left -= n;
    /* The last byte is out before the stream's own end is read. */
    if (d->left == 0 && s == Z_OK) s = inflate(&d->z, Z_SYNC_FLUSH);
    if (d->z.avail_out != 0 || s != (d->left == 0 ? Z_STREAM_END : Z_OK)) d->invalid = true;
    if (d->left == 0) {
        (void)inflateEnd(&d->z);
        d->inflating = false;
        sfnt_pad(&d->out);
        d->next++;
    }
    return n + 1;
}

FontContainerStatus woff_decoder_step(WoffDecoder *d, size_t work)
{
    size_t done = 0;

    while (!d->invalid && d->state != W1_DONE && done < work) {
        if (d->state == W1_DIRECTORY) {
            w1_directory(d);
            done += 1024;
        } else if (d->next == d->n) {
            d->state = W1_DONE;
        } else {
            done += w1_table(d, work - done);
        }
    }
    return d->invalid ? FONT_CONTAINER_INVALID : d->state == W1_DONE ? FONT_CONTAINER_DECODED : FONT_CONTAINER_DECODING;
}

WoffDecoder *woff_decoder_new(const uint8_t *v, size_t len)
{
    WoffDecoder *d = lexbor_calloc(1, sizeof *d);

    CHECK(d != NULL, "out of memory making a WOFF decoder");
    d->v = v;
    d->len = len;
    return d;
}

void woff_decoder_free(WoffDecoder *d)
{
    if (d == NULL) return;
    if (d->inflating) (void)inflateEnd(&d->z);
    lexbor_free(d->table);
    lexbor_free(d->out.v);
    lexbor_free(d);
}

uint8_t *woff_decoder_take(WoffDecoder *d, size_t *len)
{
    uint8_t *v = d->out.v;

    DCHECK(d->state == W1_DONE && !d->invalid, "a WOFF file's font was taken before it was decoded");
    *len = d->out.n;
    d->out = (SfntBuffer){ NULL, 0, 0 };
    return v;
}
