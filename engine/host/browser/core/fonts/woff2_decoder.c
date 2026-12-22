/* WOFF2's decoder. See woff2_decoder.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/compression/brotli_decoder.h"
#include "core/fonts/sfnt_bytes.h"
#include "core/fonts/woff2_decoder.h"

#define W2_TAG(a, b, c, d) ((uint32_t)(a) << 24 | (uint32_t)(b) << 16 | (uint32_t)(c) << 8 | (uint32_t)(d))
#define W2_GLYF W2_TAG('g', 'l', 'y', 'f')
#define W2_LOCA W2_TAG('l', 'o', 'c', 'a')
#define W2_HMTX W2_TAG('h', 'm', 't', 'x')
#define W2_HHEA W2_TAG('h', 'h', 'e', 'a')
#define W2_TTCF W2_TAG('t', 't', 'c', 'f')
#define W2_NONE SIZE_MAX

/* The most output a compressed byte is believed to hold, Chromium's kMaxPlausibleCompressionRatio. */
#define W2_MAX_RATIO 100

/* §4.1's known tags. */
static const char W2_TAGS[63][5] = {
    "cmap", "head", "hhea", "hmtx", "maxp", "name", "OS/2", "post", "cvt ", "fpgm", "glyf", "loca", "prep", "CFF ", "VORG",
    "EBDT", "EBLC", "gasp", "hdmx", "kern", "LTSH", "PCLT", "VDMX", "vhea", "vmtx", "BASE", "GDEF", "GPOS", "GSUB", "EBSC",
    "JSTF", "MATH", "CBDT", "CBLC", "COLR", "CPAL", "SVG ", "sbix", "acnt", "avar", "bdat", "bloc", "bsln", "cvar", "fdsc",
    "feat", "fmtx", "fvar", "gvar", "hsty", "just", "lcar", "mort", "morx", "opbd", "prop", "trak", "Zapf", "Silf", "Glat",
    "Gloc", "Feat", "Sill",
};

/* One table: its place in the decompressed stream, and its OpenType bytes where a transform is undone (`made`). */
typedef struct {
    uint32_t   tag, orig;
    bool       transformed, done;
    size_t     from, len;
    SfntBuffer made;
    size_t     offset;       /* in the file written */
    uint16_t   glyphs;       /* a transformed 'glyf': its glyph count and each one's xMin, for §5.4 */
    int16_t   *x_min;
    size_t     loca;         /* a 'glyf': its 'loca', W2_NONE while no font has it */
} W2Table;

/* One font: its flavour and its tables, as indices. */
typedef struct { uint32_t flavor; size_t *table, n; } W2Font;

typedef enum { W2_DIRECTORY, W2_STREAM, W2_GLYPHS, W2_WRITE, W2_DONE } W2State;

/* §5.1's streams, and the glyph the reconstruction stands at. */
typedef struct {
    SfntReader     contours, points, flags, glyph, composite, bbox, instructions;
    const uint8_t *bbox_bitmap, *overlap;
    uint32_t       at, format;
    size_t         table, loca;
} W2Glyf;

struct Woff2Decoder {
    const uint8_t *v;
    size_t         len;
    W2State        state;
    bool           invalid;
    uint32_t       flavor, collection_version;
    W2Table       *table;
    size_t         ntables;
    W2Font        *font;
    size_t         nfonts;
    BrotliDecoder *brotli;
    const uint8_t *data;       /* the decompressed stream, the decoder's */
    size_t         ndata, next;
    W2Glyf         glyf;
    SfntBuffer     out;
};

/* ---- the directory (§3, §4) --------------------------------------------------------------------------------------- */

static uint32_t w2_255_u16(SfntReader *r)
{
    uint32_t c = sfnt_u8(r);

    switch (c) {
    case 253: return sfnt_u16(r);
    case 254: return sfnt_u8(r) + 253 * 2;
    case 255: return sfnt_u8(r) + 253;
    default:  return c;
    }
}

static uint32_t w2_base128(SfntReader *r)
{
    uint32_t v = 0, b, i;

    for (i = 0; i < 5; i++) {
        b = sfnt_u8(r);
        if ((i == 0 && b == 0x80) || (v & 0xfe000000) != 0) break;
        v = v << 7 | (b & 0x7f);
        if ((b & 0x80) == 0) return v;
    }
    r->failed = true;
    return 0;
}

/* The font's first table of the tag, or W2_NONE. */
static size_t w2_index_of(const Woff2Decoder *d, const W2Font *f, uint32_t tag)
{
    size_t i;

    for (i = 0; i < f->n; i++)
        if (d->table[f->table[i]].tag == tag) return f->table[i];
    return W2_NONE;
}

/* §5.5 "Table order constraints" and §4.1: a font has both 'glyf' and 'loca' or neither, 'loca' the later, in a
   collection the next one, and both are transformed or neither is. */
static bool w2_pair(Woff2Decoder *d, const W2Font *f)
{
    size_t glyf = w2_index_of(d, f, W2_GLYF), loca = w2_index_of(d, f, W2_LOCA);

    if (glyf == W2_NONE || loca == W2_NONE) return glyf == loca;
    if (loca < glyf || (d->flavor == W2_TTCF && loca != glyf + 1)) return false;
    d->table[glyf].loca = loca;
    return d->table[glyf].transformed == d->table[loca].transformed;
}

/* One entry of the table directory, at `*from` in the stream. */
static void w2_entry(SfntReader *r, W2Table *t, size_t *from)
{
    uint32_t flags = sfnt_u8(r), version = flags >> 6;
    bool outline;

    if ((flags & 63) == 63) {
        t->tag = sfnt_u32(r);
    } else {
        const char *k = W2_TAGS[flags & 63];

        t->tag = W2_TAG(k[0], k[1], k[2], k[3]);
    }
    outline = t->tag == W2_GLYF || t->tag == W2_LOCA;
    t->orig = w2_base128(r);
    t->transformed = outline ? version != 3 : version != 0;
    if (t->transformed && !(outline ? version == 0 : t->tag == W2_HMTX && version == 1)) r->failed = true;
    t->len = t->transformed ? w2_base128(r) : t->orig;
    if (t->tag == W2_LOCA && t->transformed && t->len != 0) r->failed = true;
    t->from = *from;
    *from += t->len;
}

/* §4.2's collection directory, or the one font of a file that is none. */
static void w2_fonts(Woff2Decoder *d, SfntReader *r)
{
    size_t i, k;

    d->nfonts = 1;
    if (d->flavor == W2_TTCF) {
        d->collection_version = sfnt_u32(r);
        if (d->collection_version != 0x10000 && d->collection_version != 0x20000) r->failed = true;
        d->nfonts = w2_255_u16(r);
        if (d->nfonts == 0) r->failed = true;
    }
    if (r->failed) d->nfonts = 0;
    if (d->nfonts == 0) return;
    d->font = lexbor_calloc(d->nfonts, sizeof *d->font);
    CHECK(d->font != NULL, "out of memory holding a WOFF2 collection's fonts");
    for (i = 0; i < d->nfonts && !r->failed; i++) {
        W2Font *f = &d->font[i];

        f->n = d->flavor == W2_TTCF ? w2_255_u16(r) : d->ntables;
        f->flavor = d->flavor == W2_TTCF ? sfnt_u32(r) : d->flavor;
        if (f->n == 0 || f->n > 4095) r->failed = true;
        if (r->failed) return;
        f->table = lexbor_calloc(f->n, sizeof *f->table);
        CHECK(f->table != NULL, "out of memory holding a WOFF2 font's tables");
        for (k = 0; k < f->n; k++) {
            f->table[k] = d->flavor == W2_TTCF ? w2_255_u16(r) : k;
            if (f->table[k] >= d->ntables) {
                f->table[k] = 0;
                r->failed = true;
                return;
            }
        }
        if (!w2_pair(d, f)) r->failed = true;
    }
}

/* The data block at `offset` of `len` bytes, 0 and 0 for none, which must begin at `*at`, the end of the last one rounded
   up to a multiple of four. False where it does not or leaves the file. */
static bool w2_block(const Woff2Decoder *d, uint32_t offset, uint32_t len, size_t *at)
{
    if (offset == 0 && len == 0) return true;
    if (offset != *at || offset > d->len || len > d->len - offset) return false;
    *at = ((size_t)offset + len + 3) & ~(size_t)3;
    return true;
}

static void w2_directory(Woff2Decoder *d)
{
    SfntReader r = sfnt_reader(d->v, d->len);
    uint32_t file_len, compressed, meta, meta_len, priv, priv_len;
    size_t i, from = 0, at;
    const uint8_t *stream;

    (void)sfnt_u32(&r);   /* the signature, which chose this decoder */
    d->flavor = sfnt_u32(&r);
    file_len = sfnt_u32(&r);
    d->ntables = sfnt_u16(&r);
    (void)sfnt_u16(&r);   /* reserved, which a decoder does not refuse a file for */
    (void)sfnt_u32(&r);   /* totalSfntSize, a hint only */
    compressed = sfnt_u32(&r);
    (void)sfnt_u32(&r);   /* the version */
    meta = sfnt_u32(&r);
    meta_len = sfnt_u32(&r);
    (void)sfnt_u32(&r);
    priv = sfnt_u32(&r);
    priv_len = sfnt_u32(&r);
    d->invalid = true;
    if (r.failed || file_len != d->len || d->ntables == 0) return;
    d->table = lexbor_calloc(d->ntables, sizeof *d->table);
    CHECK(d->table != NULL, "out of memory holding a WOFF2 file's table directory");
    for (i = 0; i < d->ntables && !r.failed; i++) {
        d->table[i].loca = W2_NONE;
        w2_entry(&r, &d->table[i], &from);
    }
    if (!r.failed) w2_fonts(d, &r);
    stream = r.failed ? NULL : sfnt_take(&r, compressed);
    if (stream == NULL || from / W2_MAX_RATIO > d->len) return;
    /* The blocks fill the file: nothing lies between them or after the last. */
    at = ((size_t)(r.p - d->v) + 3) & ~(size_t)3;
    if (!w2_block(d, meta, meta_len, &at) || !w2_block(d, priv, priv_len, &at) || at < d->len) return;
    d->invalid = false;
    d->ndata = from;
    d->brotli = brotli_decoder_new(stream, compressed, from);
    d->state = W2_STREAM;
}

/* ---- 'glyf' and 'loca' (§5.1 to §5.3) ----------------------------------------------------------------------------- */

typedef struct { int32_t x, y; bool on; } W2Point;

static SfntReader w2_substream(SfntReader *r, size_t n)
{
    const uint8_t *at = sfnt_take(r, n);

    return at != NULL ? sfnt_reader(at, n) : sfnt_reader(r->end, 0);
}

/* Opens the transformed 'glyf' table `table`, which a font has with its 'loca'. */
static void w2_glyf_begin(Woff2Decoder *d, size_t table)
{
    W2Table *t = &d->table[table];
    W2Glyf *g = &d->glyf;
    SfntReader r = sfnt_reader(d->data + t->from, t->len);
    uint32_t options, size[7], i;

    memset(g, 0, sizeof *g);
    g->table = table;
    g->loca = t->loca;
    (void)sfnt_u16(&r);
    options = sfnt_u16(&r);
    t->glyphs = (uint16_t)sfnt_u16(&r);
    g->format = sfnt_u16(&r);
    for (i = 0; i < 7; i++) size[i] = sfnt_u32(&r);
    g->contours = w2_substream(&r, size[0]);
    g->points = w2_substream(&r, size[1]);
    g->flags = w2_substream(&r, size[2]);
    g->glyph = w2_substream(&r, size[3]);
    g->composite = w2_substream(&r, size[4]);
    g->bbox = w2_substream(&r, size[5]);
    g->instructions = w2_substream(&r, size[6]);
    g->bbox_bitmap = sfnt_take(&g->bbox, 4 * (((size_t)t->glyphs + 31) / 32));
    if ((options & 1) != 0) g->overlap = sfnt_take(&r, ((size_t)t->glyphs + 7) >> 3);
    if (r.failed || g->bbox.failed || g->format > 1 ||
        d->table[g->loca].orig != ((uint32_t)t->glyphs + 1) * (g->format == 0 ? 2u : 4u)) {
        d->invalid = true;
        return;
    }
    t->x_min = lexbor_calloc((size_t)t->glyphs + 1, sizeof *t->x_min);
    CHECK(t->x_min != NULL, "out of memory holding a WOFF2 font's glyph bounds");
}

/* §5.2 "Decoding of variable-length X and Y coordinates": the next point's step from the last. */
static void w2_triplet(SfntReader *r, uint32_t flag, int32_t *dx, int32_t *dy)
{
    uint32_t f = flag & 0x7f, n = f < 84 ? 1 : f < 120 ? 2 : f < 124 ? 3 : 4, b[4] = { 0 }, i, x, y;

    for (i = 0; i < n; i++) b[i] = sfnt_u8(r);
    if (f < 10) {
        x = 0;
        y = ((f & 14) << 7) + b[0];
    } else if (f < 20) {
        x = (((f - 10) & 14) << 7) + b[0];
        y = 0;
    } else if (f < 84) {
        x = 1 + ((f - 20) & 0x30) + (b[0] >> 4);
        y = 1 + (((f - 20) & 0x0c) << 2) + (b[0] & 0x0f);
    } else if (f < 120) {
        x = 1 + ((f - 84) / 12 << 8) + b[0];
        y = 1 + (((f - 84) % 12 >> 2) << 8) + b[1];
    } else if (f < 124) {
        x = (b[0] << 4) + (b[1] >> 4);
        y = ((b[1] & 0x0f) << 8) + b[2];
    } else {
        x = (b[0] << 8) + b[1];
        y = (b[2] << 8) + b[3];
    }
    /* The low bit is the sign of x, or of the one coordinate a step along an axis has; the next is y's. */
    *dx = (f & 1) != 0 ? (int32_t)x : -(int32_t)x;
    *dy = ((f < 10 ? f : f >> 1) & 1) != 0 ? (int32_t)y : -(int32_t)y;
}

/* The points as OpenType's 'glyf' flags and coordinates: the flags, then the x and the y steps. */
static void w2_put_points(SfntBuffer *out, const W2Point *p, size_t n, bool overlap)
{
    size_t i, axis, at = out->n;

    (void)sfnt_grow(out, n);
    for (i = 0; i < n; i++) out->v[at + i] = p[i].on ? 1 : 0;
    if (overlap) out->v[at] |= 0x40;
    for (axis = 0; axis < 2; axis++) {
        int32_t last = 0;

        for (i = 0; i < n; i++) {
            int32_t v = axis == 0 ? p[i].x : p[i].y, step = v - last;
            uint32_t flag = 0;

            last = v;
            if (step == 0) {
                flag = 0x10;
            } else if (step > -256 && step < 256) {
                flag = 0x02 | (step > 0 ? 0x10 : 0);
                *sfnt_grow(out, 1) = (uint8_t)(step > 0 ? step : -step);
            } else {
                sfnt_put16(out, (uint32_t)step & 0xffff);
            }
            out->v[at + i] |= (uint8_t)(flag << axis);
        }
    }
}

static void w2_put_bbox(SfntBuffer *out, SfntReader *bbox, bool stated, const W2Point *p, size_t n, int16_t *x_min)
{
    int32_t box[4] = { 0, 0, 0, 0 };
    size_t i;

    for (i = 0; stated && i < 4; i++) box[i] = sfnt_i16(bbox);
    for (i = 0; !stated && i < n; i++) {
        if (i == 0 || p[i].x < box[0]) box[0] = p[i].x;
        if (i == 0 || p[i].y < box[1]) box[1] = p[i].y;
        if (i == 0 || p[i].x > box[2]) box[2] = p[i].x;
        if (i == 0 || p[i].y > box[3]) box[3] = p[i].y;
    }
    *x_min = (int16_t)box[0];
    for (i = 0; i < 4; i++) sfnt_put16(out, (uint32_t)box[i] & 0xffff);
}

static bool w2_put_instructions(W2Glyf *g, SfntBuffer *out)
{
    uint32_t n = w2_255_u16(&g->glyph);
    const uint8_t *v = sfnt_take(&g->instructions, n);

    if (g->glyph.failed || v == NULL) return false;
    sfnt_put16(out, n);
    sfnt_put(out, v, n);
    return true;
}

static bool w2_simple_glyph(W2Glyf *g, SfntBuffer *out, uint32_t contours, bool stated, bool overlap, int16_t *x_min,
                            size_t *done)
{
    SfntBuffer ends = { NULL, 0, 0 };
    W2Point *p = NULL;
    size_t total = 0, i;
    int32_t x = 0, y = 0;
    bool ok = false;

    for (i = 0; i < contours; i++) {
        total += w2_255_u16(&g->points);
        if (g->points.failed || total == 0 || total > 65535) goto out;
        sfnt_put16(&ends, (uint32_t)total - 1);
    }
    if (total > sfnt_left(&g->flags)) goto out;
    p = lexbor_malloc(total * sizeof *p);
    CHECK(p != NULL, "out of memory holding a glyph's points");
    for (i = 0; i < total; i++) {
        uint32_t flag = sfnt_u8(&g->flags);
        int32_t dx, dy;

        w2_triplet(&g->glyph, flag, &dx, &dy);
        x += dx;
        y += dy;
        p[i] = (W2Point){ x, y, flag >> 7 == 0 };
    }
    if (g->glyph.failed) goto out;
    sfnt_put16(out, contours);
    w2_put_bbox(out, &g->bbox, stated, p, total, x_min);
    sfnt_put(out, ends.v, ends.n);
    ok = w2_put_instructions(g, out);
    if (ok) w2_put_points(out, p, total, overlap);
    *done += total * 4;
out:
    lexbor_free(p);
    lexbor_free(ends.v);
    return ok;
}

/* A composite glyph's components, copied; whether one carries WE_HAVE_INSTRUCTIONS goes to `*instructions`. */
static bool w2_components(SfntReader *r, SfntBuffer *out, bool *instructions)
{
    uint32_t flags;

    *instructions = false;
    do {
        const uint8_t *body;
        size_t n;

        flags = sfnt_u16(r);
        n = 2 + ((flags & 0x0001) != 0 ? 4 : 2);   /* the glyph and ARG_1_AND_2_ARE_WORDS' arguments */
        if ((flags & 0x0008) != 0) n += 2;         /* WE_HAVE_A_SCALE */
        else if ((flags & 0x0040) != 0) n += 4;    /* WE_HAVE_AN_X_AND_Y_SCALE */
        else if ((flags & 0x0080) != 0) n += 8;    /* WE_HAVE_A_TWO_BY_TWO */
        body = sfnt_take(r, n);
        if (r->failed) return false;
        if ((flags & 0x0100) != 0) *instructions = true;
        sfnt_put16(out, flags);
        sfnt_put(out, body, n);
    } while ((flags & 0x0020) != 0);               /* MORE_COMPONENTS */
    return true;
}

/* The next glyph's record, or the end of 'loca' after the last. Answers the work it took. */
static size_t w2_glyph(Woff2Decoder *d)
{
    W2Glyf *g = &d->glyf;
    W2Table *t = &d->table[g->table], *loca = &d->table[g->loca];
    uint32_t i = g->at++, contours;
    bool stated, overlap, ok = true, instructions = false;
    size_t done = 8;

    /* 'loca' holds the offset of each glyph and of the end, halved in its short format. */
    if (g->format == 0 && t->made.n > 0x1fffe) d->invalid = true;
    if (g->format == 0) sfnt_put16(&loca->made, (uint32_t)(t->made.n >> 1));
    else sfnt_put32(&loca->made, (uint32_t)t->made.n);
    if (i == t->glyphs || d->invalid) return done;
    contours = sfnt_u16(&g->contours);
    stated = (g->bbox_bitmap[i >> 3] & (0x80 >> (i & 7))) != 0;
    overlap = g->overlap != NULL && (g->overlap[i >> 3] & (0x80 >> (i & 7))) != 0;
    if (contours == 0) {
        ok = !stated;
    } else if (contours == 0xffff) {
        sfnt_put16(&t->made, 0xffff);
        w2_put_bbox(&t->made, &g->bbox, true, NULL, 0, &t->x_min[i]);
        ok = stated && w2_components(&g->composite, &t->made, &instructions) &&
             (!instructions || w2_put_instructions(g, &t->made));
    } else {
        ok = w2_simple_glyph(g, &t->made, contours, stated, overlap, &t->x_min[i], &done);
    }
    if (!ok || g->contours.failed || g->bbox.failed) d->invalid = true;
    sfnt_pad(&t->made);
    return done;
}

/* ---- 'hmtx' (§5.4) -------------------------------------------------------------------------------------------------- */

static void w2_hmtx(Woff2Decoder *d, const W2Font *f, W2Table *t)
{
    size_t hhea_at = w2_index_of(d, f, W2_HHEA), glyf_at = w2_index_of(d, f, W2_GLYF);
    const W2Table *hhea, *glyf;
    SfntReader r = sfnt_reader(d->data + t->from, t->len), lsb, rest;
    uint32_t flags, metrics, i;
    const uint8_t *advance;

    d->invalid = true;
    if (hhea_at == W2_NONE || glyf_at == W2_NONE) return;
    hhea = &d->table[hhea_at];
    glyf = &d->table[glyf_at];
    if (hhea->len < 36 || !glyf->transformed) return;
    metrics = (uint32_t)d->data[hhea->from + 34] << 8 | d->data[hhea->from + 35];
    flags = sfnt_u8(&r);
    if ((flags & 0xfc) != 0 || (flags & 3) == 0 || metrics < 1 || metrics > glyf->glyphs) return;
    advance = sfnt_take(&r, (size_t)metrics * 2);
    lsb = w2_substream(&r, (flags & 1) != 0 ? 0 : (size_t)metrics * 2);
    rest = w2_substream(&r, (flags & 2) != 0 ? 0 : ((size_t)glyf->glyphs - metrics) * 2);
    if (r.failed) return;
    for (i = 0; i < glyf->glyphs; i++) {
        bool proportional = i < metrics;

        if (proportional) sfnt_put(&t->made, advance + i * 2, 2);
        sfnt_put16(&t->made, (flags & (proportional ? 1 : 2)) != 0 ? (uint16_t)glyf->x_min[i]
                                                                  : sfnt_u16(proportional ? &lsb : &rest));
    }
    t->done = true;
    d->invalid = false;
}

/* ---- the file -------------------------------------------------------------------------------------------------------- */

/* A font's directory ascends by tag. */
static void w2_sort(const Woff2Decoder *d, W2Font *f)
{
    size_t i, k;

    for (i = 1; i < f->n; i++)
        for (k = i; k > 0 && d->table[f->table[k - 1]].tag > d->table[f->table[k]].tag; k--) {
            size_t t = f->table[k];

            f->table[k] = f->table[k - 1];
            f->table[k - 1] = t;
        }
}

static size_t w2_table_len(const W2Table *t) { return t->transformed ? t->made.n : t->len; }

/* The headers and directories; the tables follow them in the order of the file. */
static void w2_headers(Woff2Decoder *d)
{
    size_t i, k, head = 0, at;

    if (d->flavor == W2_TTCF) head = 12 + d->nfonts * 4 + (d->collection_version == 0x20000 ? 12 : 0);
    at = head;
    for (i = 0; i < d->nfonts; i++) at += 12 + d->font[i].n * 16;
    for (i = 0; i < d->ntables; i++) {
        d->table[i].offset = at;
        at += (w2_table_len(&d->table[i]) + 3) & ~(size_t)3;
    }
    if (at > UINT32_MAX) {
        d->invalid = true;
        return;
    }
    if (d->flavor == W2_TTCF) {
        sfnt_put32(&d->out, W2_TTCF);
        sfnt_put32(&d->out, d->collection_version);
        sfnt_put32(&d->out, (uint32_t)d->nfonts);
        for (i = 0; i < d->nfonts; i++) {
            sfnt_put32(&d->out, (uint32_t)head);
            head += 12 + d->font[i].n * 16;
        }
        if (d->collection_version == 0x20000) (void)sfnt_grow(&d->out, 12);   /* no 'DSIG' */
    }
    for (i = 0; i < d->nfonts; i++) {
        W2Font *f = &d->font[i];
        uint32_t power = 1, log = 0;

        w2_sort(d, f);
        while (power * 2 <= f->n) power *= 2, log++;
        sfnt_put32(&d->out, f->flavor);
        sfnt_put16(&d->out, (uint32_t)f->n);
        sfnt_put16(&d->out, power * 16);
        sfnt_put16(&d->out, log);
        sfnt_put16(&d->out, (uint32_t)f->n * 16 - power * 16);
        for (k = 0; k < f->n; k++) {
            const W2Table *t = &d->table[f->table[k]];

            sfnt_put32(&d->out, t->tag);
            sfnt_put32(&d->out, 0);   /* the checksum, which no reader here asks for */
            sfnt_put32(&d->out, (uint32_t)t->offset);
            sfnt_put32(&d->out, (uint32_t)w2_table_len(t));
        }
    }
}

/* Goes on to the next transformed 'glyf', or after the last undoes every 'hmtx' and writes the headers. */
static void w2_next_table(Woff2Decoder *d)
{
    size_t i, k;

    for (i = 0; i < d->ntables; i++)
        if (d->table[i].loca != W2_NONE && d->table[i].transformed && !d->table[i].done) {
            w2_glyf_begin(d, i);
            d->state = W2_GLYPHS;
            return;
        }
    for (i = 0; i < d->nfonts; i++)
        for (k = 0; k < d->font[i].n && !d->invalid; k++) {
            W2Table *t = &d->table[d->font[i].table[k]];

            if (t->tag == W2_HMTX && t->transformed && !t->done) w2_hmtx(d, &d->font[i], t);
        }
    if (!d->invalid) w2_headers(d);
    d->next = 0;
    d->state = W2_WRITE;
}

static size_t w2_write(Woff2Decoder *d)
{
    const W2Table *t;
    size_t n;

    if (d->next == d->ntables) {
        d->state = W2_DONE;
        return 1;
    }
    t = &d->table[d->next++];
    n = w2_table_len(t);
    DCHECK(d->out.n == t->offset, "a table is written elsewhere than its directory says");
    sfnt_put(&d->out, t->transformed ? t->made.v : d->data + t->from, n);
    sfnt_pad(&d->out);
    return 1 + n / 16;   /* a copy */
}

static size_t w2_stream(Woff2Decoder *d, size_t work)
{
    size_t before, after;
    BrotliStatus s;

    (void)brotli_decoder_output(d->brotli, &before);
    s = brotli_decoder_step(d->brotli, work);
    d->data = brotli_decoder_output(d->brotli, &after);
    if (s == BROTLI_INVALID || (s == BROTLI_DECODED && after != d->ndata)) d->invalid = true;
    else if (s == BROTLI_DECODED) w2_next_table(d);
    return s == BROTLI_DECODING ? work : after - before + 1;
}

FontContainerStatus woff2_decoder_step(Woff2Decoder *d, size_t work)
{
    size_t done = 0;

    while (!d->invalid && d->state != W2_DONE && done < work) {
        switch (d->state) {
        case W2_DIRECTORY:
            w2_directory(d);
            done += 1024;
            break;
        case W2_STREAM:
            done += w2_stream(d, work - done);
            break;
        case W2_GLYPHS:
            done += w2_glyph(d);
            if (d->invalid || d->glyf.at <= d->table[d->glyf.table].glyphs) break;
            d->table[d->glyf.table].done = d->table[d->glyf.loca].done = true;
            w2_next_table(d);
            break;
        case W2_WRITE:
            done += w2_write(d);
            break;
        case W2_DONE:
            break;
        }
    }
    return d->invalid ? FONT_CONTAINER_INVALID : d->state == W2_DONE ? FONT_CONTAINER_DECODED : FONT_CONTAINER_DECODING;
}

Woff2Decoder *woff2_decoder_new(const uint8_t *v, size_t len)
{
    Woff2Decoder *d = lexbor_calloc(1, sizeof *d);

    CHECK(d != NULL, "out of memory making a WOFF2 decoder");
    d->v = v;
    d->len = len;
    return d;
}

void woff2_decoder_free(Woff2Decoder *d)
{
    size_t i;

    if (d == NULL) return;
    for (i = 0; d->table != NULL && i < d->ntables; i++) {
        lexbor_free(d->table[i].made.v);
        lexbor_free(d->table[i].x_min);
    }
    for (i = 0; d->font != NULL && i < d->nfonts; i++) lexbor_free(d->font[i].table);
    lexbor_free(d->table);
    lexbor_free(d->font);
    lexbor_free(d->out.v);
    brotli_decoder_free(d->brotli);
    lexbor_free(d);
}

uint8_t *woff2_decoder_take(Woff2Decoder *d, size_t *len)
{
    uint8_t *v = d->out.v;

    DCHECK(d->state == W2_DONE && !d->invalid, "a WOFF2 file's font was taken before it was decoded");
    *len = d->out.n;
    d->out = (SfntBuffer){ NULL, 0, 0 };
    return v;
}
