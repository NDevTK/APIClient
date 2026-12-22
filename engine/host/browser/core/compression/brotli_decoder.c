/* RFC 7932's decoder. See brotli_decoder.h. */
#include <stdbool.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/compression/brotli_decoder.h"
#include "core/compression/brotli_tables.h"

/* Appendix A "Static Dictionary Data" (brotli_dictionary.c). */
extern const uint8_t BROTLI_DICTIONARY[122784];

/* §8 "Static Dictionary"'s NDBITS and DOFFSET by word length. */
static const uint8_t BD_NDBITS[25] = { 0, 0, 0, 0, 10, 10, 11, 11, 10, 10, 10, 10, 10, 9, 9, 8, 7, 7, 8, 7, 7, 6, 6, 5, 5 };
static const uint32_t BD_DOFFSET[25] = { 0, 0, 0, 0, 0, 4096, 9216, 21504, 35840, 44032, 53248, 63488, 74752, 87040, 93696,
                                         100864, 104704, 106752, 108928, 113536, 115968, 118528, 119872, 121280, 122016 };

/* ---- prefix codes (§3) ------------------------------------------------------------------------------------------ */

#define BD_MAX_LENGTH 15
#define BD_ROOT 9
/* The largest alphabet of §3.3, the insert-and-copy lengths'. */
#define BD_MAX_ALPHABET 704

/* A canonical prefix code. `root` answers a code of at most BD_ROOT bits by the next bits of the stream, as its symbol
   above its length; a zero entry is a longer code, found by its counts. `single` is a code of one symbol, which takes no
   bits. */
typedef struct {
    bool     single;
    uint16_t count[BD_MAX_LENGTH + 1];
    uint16_t root[1 << BD_ROOT];
    uint16_t symbol[BD_MAX_ALPHABET];
} BdCode;

typedef struct { BdCode *code; uint32_t n; } BdGroup;

/* §6 "Encoding of Block-Switch Commands": one category's block types, its current block and the codes that switch it. */
typedef struct {
    uint32_t types, type, previous, left;
    BdCode   type_code, count_code;
} BdBlocks;

enum { BD_LITERAL = 0, BD_COMMAND, BD_DISTANCE, BD_CATEGORIES };

typedef enum {
    BD_STREAM, BD_META_BLOCK, BD_UNCOMPRESSED, BD_CODES, BD_NEXT_COMMAND, BD_INSERT, BD_READ_DISTANCE, BD_COPY, BD_END
} BdState;

struct BrotliDecoder {
    const uint8_t *in;
    size_t         len, bit;      /* the stream, and the next bit's place in it */
    uint8_t       *out;
    size_t         n, cap, limit;
    BdState        state;
    bool           invalid, last;
    size_t         window;        /* §9.1's window size, less its 16 bytes */
    size_t         left;          /* the meta-block's bytes still to come */
    uint32_t       distance[4];   /* §4's ring of the last four distances, the newest first */
    BdBlocks       blocks[BD_CATEGORIES];
    BdGroup        group[BD_CATEGORIES];
    uint32_t       category, tree;    /* the next code BD_CODES reads */
    uint8_t       *literal_map, *distance_map, *modes;   /* §7.3's context maps, and each literal block type's mode */
    uint32_t       npostfix, ndirect;
    size_t         insert, copy;  /* the open command's */
    uint32_t       copy_context, back;
    bool           implicit;      /* its distance is the last one, unread */
};

/* ---- the stream's bits (§1.5.1) --------------------------------------------------------------------------------- */

/* The next 24 bits or more, the first lowest, zeros past the end. */
static uint32_t bd_peek(const BrotliDecoder *d)
{
    size_t at = d->bit >> 3, i;
    uint32_t v = 0;

    for (i = 0; i < 4 && at + i < d->len; i++) v |= (uint32_t)d->in[at + i] << (8 * i);
    return v >> (d->bit & 7);
}

static void bd_skip(BrotliDecoder *d, uint32_t n)
{
    d->bit += n;
    if (d->bit > d->len * 8) d->invalid = true;
}

static uint32_t bd_bits(BrotliDecoder *d, uint32_t n)
{
    uint32_t v;

    DCHECK(n <= 24, "more bits were read at once than a peek holds");
    v = n == 0 ? 0 : bd_peek(d) & ((1u << n) - 1);
    bd_skip(d, n);
    return v;
}

/* To the next byte, over bits that §9.2 makes zero. */
static void bd_align(BrotliDecoder *d)
{
    if ((d->bit & 7) != 0 && bd_bits(d, 8 - (uint32_t)(d->bit & 7)) != 0) d->invalid = true;
}

static uint32_t bd_symbol(BrotliDecoder *d, const BdCode *c)
{
    uint32_t v, e, code = 0, first = 0, index = 0, len;

    if (c->single) return c->symbol[0];
    v = bd_peek(d);
    e = c->root[v & ((1 << BD_ROOT) - 1)];
    if (e != 0) {
        bd_skip(d, e & 15);
        return e >> 4;
    }
    for (len = 1; len <= BD_MAX_LENGTH; len++) {
        code |= v & 1;
        v >>= 1;
        if (code - first < c->count[len]) {
            bd_skip(d, len);
            return c->symbol[index + (code - first)];
        }
        index += c->count[len];
        first = (first + c->count[len]) << 1;
        code <<= 1;
    }
    d->invalid = true;   /* unreachable for a complete code, which bd_code checks */
    return 0;
}

/* §3.2 "Use of Prefix Coding in the Brotli Format": the code whose symbols have the lengths `length[0, n)`. */
static void bd_build(BdCode *c, const uint8_t *length, uint32_t n)
{
    uint16_t offset[BD_MAX_LENGTH + 2];
    uint32_t i, len, code = 0, at = 0;

    memset(c->count, 0, sizeof c->count);
    memset(c->root, 0, sizeof c->root);
    for (i = 0; i < n; i++) c->count[length[i]]++;
    c->count[0] = 0;
    offset[1] = 0;
    for (len = 1; len <= BD_MAX_LENGTH; len++) offset[len + 1] = (uint16_t)(offset[len] + c->count[len]);
    for (i = 0; i < n; i++)
        if (length[i] != 0) c->symbol[offset[length[i]]++] = (uint16_t)i;
    c->single = false;
    for (len = 1; len <= BD_ROOT; len++, code <<= 1)
        for (i = 0; i < c->count[len]; i++, code++, at++) {
            uint32_t reversed = 0, b;

            for (b = 0; b < len; b++) reversed |= (code >> b & 1) << (len - 1 - b);
            for (b = reversed; b < 1u << BD_ROOT; b += 1u << len) c->root[b] = (uint16_t)(c->symbol[at] << 4 | len);
        }
}

/* §3.4 "Simple Prefix Codes". */
static void bd_simple_code(BrotliDecoder *d, BdCode *c, uint32_t alphabet)
{
    uint8_t length[BD_MAX_ALPHABET] = { 0 };
    static const uint8_t LENGTHS[4][4] = { { 0 }, { 1, 1 }, { 1, 2, 2 }, { 2, 2, 2, 2 } }, SKEWED[4] = { 1, 2, 3, 3 };
    const uint8_t *shape;
    uint32_t bits = 0, n = bd_bits(d, 2), s[4], i, k;

    while ((alphabet - 1) >> bits != 0) bits++;
    for (i = 0; i <= n; i++) {
        s[i] = bd_bits(d, bits);
        if (s[i] >= alphabet) d->invalid = true;
        for (k = 0; k < i; k++)
            if (s[k] == s[i]) d->invalid = true;
    }
    if (d->invalid) return;
    if (n == 0) {
        c->single = true;
        c->symbol[0] = (uint16_t)s[0];
        return;
    }
    shape = n == 3 && bd_bits(d, 1) != 0 ? SKEWED : LENGTHS[n];
    for (i = 0; i <= n; i++) length[s[i]] = shape[i];
    bd_build(c, length, alphabet);
}

/* §3.5 "Complex Prefix Codes", the first of whose code lengths `skip` leaves out. */
static void bd_complex_code(BrotliDecoder *d, BdCode *c, uint32_t alphabet, uint32_t skip)
{
    static const uint8_t ORDER[18] = { 1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15 };
    /* The code of the code lengths' lengths, by its next four bits. */
    static const uint8_t VALUE[16] = { 0, 4, 3, 2, 0, 4, 3, 1, 0, 4, 3, 2, 0, 4, 3, 5 };
    static const uint8_t WIDTH[16] = { 2, 2, 2, 3, 2, 2, 2, 4, 2, 2, 2, 3, 2, 2, 2, 4 };
    uint8_t length[BD_MAX_ALPHABET] = { 0 }, of_lengths[18] = { 0 };
    BdCode *lengths_code = c;   /* its own table is free until it is built */
    int32_t space = 32;
    uint32_t i, codes = 0, one = 0, previous = 8, repeat = 0, repeated = 0;

    for (i = skip; i < 18 && space > 0; i++) {
        uint32_t v = bd_peek(d) & 15;

        bd_skip(d, WIDTH[v]);
        of_lengths[ORDER[i]] = VALUE[v];
        if (VALUE[v] == 0) continue;
        space -= 32 >> VALUE[v];
        one = ORDER[i];
        codes++;
    }
    if (codes != 1 && space != 0) d->invalid = true;
    if (d->invalid) return;
    bd_build(lengths_code, of_lengths, 18);
    if (codes == 1) {
        lengths_code->single = true;
        lengths_code->symbol[0] = (uint16_t)one;
    }
    space = 1 << BD_MAX_LENGTH;
    for (i = 0; i < alphabet && space > 0 && !d->invalid;) {
        uint32_t s = bd_symbol(d, lengths_code), extra, value, before;

        if (s < 16) {
            length[i++] = (uint8_t)s;
            repeat = 0;
            if (s != 0) {
                previous = s;
                space -= 1 << (BD_MAX_LENGTH - s);
            }
            continue;
        }
        extra = s - 14;
        value = s == 16 ? previous : 0;
        if (value != repeated) repeat = 0;
        repeated = value;
        before = repeat;
        if (repeat > 0) repeat = (repeat - 2) << extra;
        repeat += bd_bits(d, extra) + 3;
        if (repeat - before > alphabet - i) {
            d->invalid = true;
            return;
        }
        memset(length + i, (int)value, repeat - before);
        i += repeat - before;
        if (value != 0) space -= (int32_t)((repeat - before) << (BD_MAX_LENGTH - value));
    }
    if (space != 0) d->invalid = true;
    if (!d->invalid) bd_build(c, length, alphabet);
}

static void bd_code(BrotliDecoder *d, BdCode *c, uint32_t alphabet)
{
    uint32_t skip = bd_bits(d, 2);

    DCHECK(alphabet >= 1 && alphabet <= BD_MAX_ALPHABET, "a prefix code was read for an alphabet larger than any");
    if (skip == 1) bd_simple_code(d, c, alphabet);
    else bd_complex_code(d, c, alphabet, skip);
}

/* ---- the meta-block's header (§9.2) ------------------------------------------------------------------------------ */

/* The variable-length code of NBLTYPES and NTREES, 1 to 256. */
static uint32_t bd_count(BrotliDecoder *d)
{
    uint32_t n;

    if (bd_bits(d, 1) == 0) return 1;
    n = bd_bits(d, 3);
    return 1 + (1u << n) + bd_bits(d, n);
}

/* §6's block count code. */
static uint32_t bd_block_count(BrotliDecoder *d, const BdCode *c)
{
    static const uint16_t BASE[26] = { 1, 5, 9, 13, 17, 25, 33, 41, 49, 65, 81, 97, 113, 145, 177, 209, 241, 305, 369, 497,
                                       753, 1265, 2289, 4337, 8433, 16625 };
    static const uint8_t EXTRA[26] = { 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 7, 8, 9, 10, 11, 12, 13, 24 };
    uint32_t s = bd_symbol(d, c);

    DCHECK(s < 26, "a block count code answered a symbol outside its alphabet");
    return BASE[s] + bd_bits(d, EXTRA[s]);
}

/* §7.3 "Encoding of Context Maps": `size` entries naming one of `trees`. */
static uint8_t *bd_context_map(BrotliDecoder *d, size_t size, uint32_t trees)
{
    uint8_t *map = lexbor_calloc(size, 1), order[256];
    uint32_t rle = 0, i;
    size_t at = 0;
    BdCode *code;

    CHECK(map != NULL, "out of memory holding a Brotli context map");
    if (trees < 2) return map;
    if (bd_bits(d, 1) != 0) rle = 1 + bd_bits(d, 4);
    code = lexbor_malloc(sizeof *code);
    CHECK(code != NULL, "out of memory reading a Brotli context map");
    bd_code(d, code, rle + trees);
    while (at < size && !d->invalid) {
        uint32_t s = bd_symbol(d, code);

        if (s == 0) {
            at++;
        } else if (s <= rle) {
            size_t run = ((size_t)1 << s) + bd_bits(d, s);

            if (run > size - at) d->invalid = true;
            else at += run;
        } else {
            map[at++] = (uint8_t)(s - rle);
        }
    }
    lexbor_free(code);
    if (d->invalid || bd_bits(d, 1) == 0) return map;
    for (i = 0; i < 256; i++) order[i] = (uint8_t)i;   /* the inverse move-to-front transform */
    for (at = 0; at < size; at++) {
        uint8_t k = map[at], v = order[k];

        memmove(order + 1, order, k);
        order[0] = map[at] = v;
    }
    return map;
}

static void bd_free_meta_block(BrotliDecoder *d)
{
    int i;

    for (i = 0; i < BD_CATEGORIES; i++) {
        lexbor_free(d->group[i].code);
        d->group[i] = (BdGroup){ NULL, 0 };
    }
    lexbor_free(d->literal_map);
    lexbor_free(d->distance_map);
    lexbor_free(d->modes);
    d->literal_map = d->distance_map = d->modes = NULL;
}

static uint32_t bd_alphabet(const BrotliDecoder *d, uint32_t category)
{
    return category == BD_LITERAL ? 256 : category == BD_COMMAND ? 704 : 16 + d->ndirect + (48u << d->npostfix);
}

/* The header of a compressed meta-block, down to its prefix codes, which BD_CODES reads one by one. */
static void bd_compressed_header(BrotliDecoder *d)
{
    uint32_t i, trees[BD_CATEGORIES];

    for (i = 0; i < BD_CATEGORIES; i++) {
        BdBlocks *b = &d->blocks[i];

        b->types = bd_count(d);
        b->type = 0;
        b->previous = 1;
        b->left = 1u << 24;
        if (b->types >= 2) {
            bd_code(d, &b->type_code, b->types + 2);
            if (!d->invalid) bd_code(d, &b->count_code, 26);
            if (!d->invalid) b->left = bd_block_count(d, &b->count_code);
        }
        if (d->invalid) return;
    }
    d->npostfix = bd_bits(d, 2);
    d->ndirect = bd_bits(d, 4) << d->npostfix;
    d->modes = lexbor_malloc(d->blocks[BD_LITERAL].types);
    CHECK(d->modes != NULL, "out of memory holding a Brotli meta-block's context modes");
    for (i = 0; i < d->blocks[BD_LITERAL].types; i++) d->modes[i] = (uint8_t)bd_bits(d, 2);
    trees[BD_LITERAL] = bd_count(d);
    d->literal_map = bd_context_map(d, (size_t)d->blocks[BD_LITERAL].types << 6, trees[BD_LITERAL]);
    if (d->invalid) return;
    trees[BD_DISTANCE] = bd_count(d);
    d->distance_map = bd_context_map(d, (size_t)d->blocks[BD_DISTANCE].types << 2, trees[BD_DISTANCE]);
    trees[BD_COMMAND] = d->blocks[BD_COMMAND].types;
    for (i = 0; i < BD_CATEGORIES && !d->invalid; i++) {
        d->group[i].n = trees[i];
        d->group[i].code = lexbor_malloc(trees[i] * sizeof *d->group[i].code);
        CHECK(d->group[i].code != NULL, "out of memory holding a Brotli meta-block's prefix codes");
    }
    d->category = d->tree = 0;
}

static void bd_meta_block(BrotliDecoder *d)
{
    uint32_t nibbles, i;
    size_t skip = 0;

    bd_free_meta_block(d);
    if (d->last) {
        bd_align(d);
        d->state = BD_END;
        return;
    }
    d->last = bd_bits(d, 1) != 0;
    if (d->last && bd_bits(d, 1) != 0) return;   /* ISLASTEMPTY: the next call ends the stream */
    nibbles = bd_bits(d, 2);
    if (nibbles == 3) {   /* MNIBBLES 0: a meta-block of metadata */
        uint32_t bytes;

        if (bd_bits(d, 1) != 0) d->invalid = true;
        bytes = bd_bits(d, 2);
        for (i = 0; i < bytes; i++) {
            uint32_t v = bd_bits(d, 8);

            if (i + 1 == bytes && bytes > 1 && v == 0) d->invalid = true;
            skip |= (size_t)v << (8 * i);
        }
        if (bytes != 0) skip++;
        bd_align(d);
        if (skip > d->len - (d->bit >> 3 < d->len ? d->bit >> 3 : d->len)) d->invalid = true;
        else d->bit += skip * 8;
        return;
    }
    d->left = 0;
    for (i = 0; i < nibbles + 4; i++) {
        uint32_t v = bd_bits(d, 4);

        if (i + 1 == nibbles + 4 && nibbles > 0 && v == 0) d->invalid = true;
        d->left |= (size_t)v << (4 * i);
    }
    d->left++;
    if (d->left > d->limit - d->n) d->invalid = true;
    if (d->invalid) return;
    if (!d->last && bd_bits(d, 1) != 0) {
        bd_align(d);
        d->state = BD_UNCOMPRESSED;
        return;
    }
    bd_compressed_header(d);
    d->state = BD_CODES;
}

/* ---- the meta-block's data (§9.3) --------------------------------------------------------------------------------- */

/* Counts one symbol of category `i` against its block, switching the block first where it has ended. */
static uint32_t bd_block_type(BrotliDecoder *d, uint32_t i)
{
    BdBlocks *b = &d->blocks[i];

    if (b->left == 0) {
        uint32_t code, type;

        if (b->types < 2) {   /* 16,777,216 symbols in a meta-block that holds no more bytes */
            d->invalid = true;
            return 0;
        }
        code = bd_symbol(d, &b->type_code);
        type = code == 0 ? b->previous : code == 1 ? b->type + 1 : code - 2;
        if (type >= b->types) type -= b->types;
        b->previous = b->type;
        b->type = type;
        b->left = bd_block_count(d, &b->count_code);
    }
    b->left--;
    return b->type;
}

/* §5 "Encoding of Literal Insertion Lengths and Copy Lengths". */
static void bd_command(BrotliDecoder *d)
{
    static const uint8_t CELL[11] = { 0, 1, 0, 1, 8, 9, 2, 16, 10, 17, 18 };
    static const uint16_t INSERT[24] = { 0, 1, 2, 3, 4, 5, 6, 8, 10, 14, 18, 26, 34, 50, 66, 98, 130, 194, 322, 578, 1090,
                                         2114, 6210, 22594 };
    static const uint8_t INSERT_EXTRA[24] = { 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 12, 14, 24 };
    static const uint16_t COPY[24] = { 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 18, 22, 30, 38, 54, 70, 102, 134, 198, 326, 582,
                                       1094, 2118 };
    static const uint8_t COPY_EXTRA[24] = { 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 24 };
    uint32_t s = bd_symbol(d, &d->group[BD_COMMAND].code[bd_block_type(d, BD_COMMAND)]), insert, copy;

    if (d->invalid) return;
    DCHECK(s < 704, "a command code answered a symbol outside its alphabet");
    insert = (CELL[s >> 6] & 0x18) + (s >> 3 & 7);
    copy = (CELL[s >> 6] << 3 & 0x18) + (s & 7);
    d->insert = INSERT[insert] + bd_bits(d, INSERT_EXTRA[insert]);
    d->copy = COPY[copy] + bd_bits(d, COPY_EXTRA[copy]);
    d->copy_context = d->copy > 4 ? 3 : (uint32_t)d->copy - 2;
    d->implicit = s < 128;
    if (d->insert > d->left) d->invalid = true;
    d->state = BD_INSERT;
}

/* Room in the output for `n` bytes more, which the meta-block's length has been checked to hold. */
static void bd_room(BrotliDecoder *d, size_t n)
{
    DCHECK(n <= d->limit - d->n, "a Brotli meta-block writes past the output its length was checked against");
    if (n <= d->cap - d->n) return;
    d->cap = d->cap * 2 > d->n + n ? d->cap * 2 : d->n + n + 1024;
    d->out = lexbor_realloc(d->out, d->cap);
    CHECK(d->out != NULL, "out of memory holding a Brotli stream's output");
}

/* §7.1's context of the next literal, after the bytes `p1` and before it `p2`. */
static uint32_t bd_literal_context(uint32_t mode, uint8_t p1, uint8_t p2)
{
    switch (mode) {
    case 0:  return p1 & 0x3f;
    case 1:  return p1 >> 2;
    case 2:  return BROTLI_LUT0[p1] | BROTLI_LUT1[p2];
    default: return (uint32_t)BROTLI_LUT2[p1] << 3 | BROTLI_LUT2[p2];
    }
}

static size_t bd_insert(BrotliDecoder *d, size_t work)
{
    size_t n = d->insert < work ? d->insert : work, i;

    bd_room(d, n);
    for (i = 0; i < n && !d->invalid; i++) {
        uint32_t type = bd_block_type(d, BD_LITERAL);
        uint8_t p1 = d->n > 0 ? d->out[d->n - 1] : 0, p2 = d->n > 1 ? d->out[d->n - 2] : 0;
        uint32_t tree;

        if (d->invalid) break;
        tree = d->literal_map[type << 6 | bd_literal_context(d->modes[type], p1, p2)];
        DCHECK(tree < d->group[BD_LITERAL].n, "a context map names a prefix code its meta-block has none of");
        d->out[d->n++] = (uint8_t)bd_symbol(d, &d->group[BD_LITERAL].code[tree]);
    }
    d->insert -= i;
    d->left -= i;
    if (d->insert == 0) d->state = d->left == 0 ? BD_META_BLOCK : BD_READ_DISTANCE;
    return n;
}

/* Appendix B's Ferment of the UTF-8 character at `p`, of which `n` bytes are the word's; answers its length. */
static size_t bd_ferment(uint8_t *p, size_t n)
{
    if (p[0] < 0xc0) {
        if (p[0] >= 'a' && p[0] <= 'z') p[0] ^= 32;
        return 1;
    }
    if (p[0] < 0xe0) {
        if (n > 1) p[1] ^= 32;
        return 2;
    }
    if (n > 2) p[2] ^= 5;
    return 3;
}

/* §8's word `id` of length `len`, transformed, written to the output. */
static void bd_dictionary_word(BrotliDecoder *d, size_t len, size_t id)
{
    uint8_t word[64];
    const char *prefix, *suffix;
    size_t transform, from, n, at, p, s;

    if (len < 4 || len > 24 || (transform = id >> BD_NDBITS[len]) >= 121) {
        d->invalid = true;
        return;
    }
    from = BD_DOFFSET[len] + (id & ((1u << BD_NDBITS[len]) - 1)) * len;
    n = len;
    if (BROTLI_TRANSFORM[transform].edit == BROTLI_WORD_OMIT_FIRST || BROTLI_TRANSFORM[transform].edit == BROTLI_WORD_OMIT_LAST) {
        size_t omit = BROTLI_TRANSFORM[transform].omit < n ? BROTLI_TRANSFORM[transform].omit : n;

        n -= omit;
        if (BROTLI_TRANSFORM[transform].edit == BROTLI_WORD_OMIT_FIRST) from += omit;
    }
    prefix = BROTLI_AFFIX[BROTLI_TRANSFORM[transform].prefix];
    suffix = BROTLI_AFFIX[BROTLI_TRANSFORM[transform].suffix];
    p = strlen(prefix);
    s = strlen(suffix);
    memcpy(word, prefix, p);
    memcpy(word + p, BROTLI_DICTIONARY + from, n);
    memcpy(word + p + n, suffix, s);
    if (BROTLI_TRANSFORM[transform].edit == BROTLI_WORD_FERMENT_FIRST) (void)bd_ferment(word + p, n);
    for (at = 0; BROTLI_TRANSFORM[transform].edit == BROTLI_WORD_FERMENT_ALL && at < n;)
        at += bd_ferment(word + p + at, n - at);
    n += p + s;
    if (n > d->left) {
        d->invalid = true;
        return;
    }
    bd_room(d, n);
    memcpy(d->out + d->n, word, n);
    d->n += n;
    d->left -= n;
}

/* §4 "Encoding of Distances", then the copy it starts or the word it names. */
static void bd_distance(BrotliDecoder *d)
{
    static const int8_t DELTA[16] = { 0, 0, 0, 0, -1, 1, -2, 2, -3, 3, -1, 1, -2, 2, -3, 3 };
    size_t reach = d->n < d->window ? d->n : d->window;
    uint32_t code = 0, distance;

    if (!d->implicit) {
        uint32_t type = bd_block_type(d, BD_DISTANCE);

        if (d->invalid) return;
        code = bd_symbol(d, &d->group[BD_DISTANCE].code[d->distance_map[type << 2 | d->copy_context]]);
    }
    if (code < 16) {
        int64_t v = (int64_t)d->distance[code < 4 ? code : code < 10 ? 0 : 1] + DELTA[code];

        if (v <= 0) {
            d->invalid = true;
            return;
        }
        distance = (uint32_t)v;
    } else if (code < 16 + d->ndirect) {
        distance = code - 15;
    } else {
        uint32_t c = code - d->ndirect - 16, extra = 1 + (c >> (d->npostfix + 1));
        uint32_t high = c >> d->npostfix, low = c & ((1u << d->npostfix) - 1);

        distance = (((2 + (high & 1)) << extra) - 4 + bd_bits(d, extra)) << d->npostfix;
        distance += low + d->ndirect + 1;
    }
    if (d->invalid) return;
    d->state = BD_NEXT_COMMAND;
    if (distance > reach) {
        bd_dictionary_word(d, d->copy, distance - reach - 1);
        if (d->left == 0) d->state = BD_META_BLOCK;
        return;
    }
    if (code != 0) {
        memmove(d->distance + 1, d->distance, 3 * sizeof *d->distance);
        d->distance[0] = distance;
    }
    if (d->copy > d->left) d->invalid = true;
    d->back = distance;
    d->state = BD_COPY;
}

static size_t bd_copy(BrotliDecoder *d, size_t work)
{
    size_t n = d->copy < work ? d->copy : work, i;

    bd_room(d, n);
    for (i = 0; i < n; i++) d->out[d->n + i] = d->out[d->n + i - d->back];   /* the two may overlap */
    d->n += n;
    d->left -= n;
    d->copy -= n;
    if (d->copy == 0) d->state = d->left == 0 ? BD_META_BLOCK : BD_NEXT_COMMAND;
    return n;
}

static size_t bd_uncompressed(BrotliDecoder *d, size_t work)
{
    size_t at = d->bit >> 3, n = d->left < work ? d->left : work;

    if (at > d->len || n > d->len - at) {
        d->invalid = true;
        return 0;
    }
    bd_room(d, n);
    memcpy(d->out + d->n, d->in + at, n);
    d->n += n;
    d->bit += n * 8;
    d->left -= n;
    if (d->left == 0) d->state = BD_META_BLOCK;
    return n;
}

/* §9.1 "Format of the Stream Header": WBITS. */
static void bd_stream_header(BrotliDecoder *d)
{
    uint32_t bits = 16, n;

    if (bd_bits(d, 1) != 0) {
        n = bd_bits(d, 3);
        if (n != 0) {
            bits = 17 + n;
        } else {
            n = bd_bits(d, 3);
            if (n == 1) d->invalid = true;
            bits = n == 0 ? 17 : 8 + n;
        }
    }
    d->window = ((size_t)1 << bits) - 16;
    d->state = BD_META_BLOCK;
}

BrotliStatus brotli_decoder_step(BrotliDecoder *d, size_t work)
{
    size_t done = 0;

    DCHECK(d != NULL && work > 0, "a Brotli decoder was stepped with no work to do");
    while (!d->invalid && d->state != BD_END && done < work) {
        switch (d->state) {
        case BD_STREAM:       bd_stream_header(d); done++; break;
        case BD_META_BLOCK:   bd_meta_block(d); done += 64; break;
        case BD_UNCOMPRESSED: done += bd_uncompressed(d, work - done); break;
        case BD_CODES:
            if (d->tree == d->group[d->category].n) {
                d->tree = 0;
                if (++d->category == BD_CATEGORIES) d->state = BD_NEXT_COMMAND;
                break;
            }
            bd_code(d, &d->group[d->category].code[d->tree++], bd_alphabet(d, d->category));
            done += bd_alphabet(d, d->category);
            break;
        case BD_NEXT_COMMAND: bd_command(d); done++; break;
        case BD_INSERT:       done += bd_insert(d, work - done); break;
        case BD_READ_DISTANCE: bd_distance(d); done++; break;
        case BD_COPY:         done += bd_copy(d, work - done); break;
        case BD_END:          break;
        }
    }
    return d->invalid ? BROTLI_INVALID : d->state == BD_END ? BROTLI_DECODED : BROTLI_DECODING;
}

BrotliDecoder *brotli_decoder_new(const uint8_t *in, size_t len, size_t limit)
{
    BrotliDecoder *d = lexbor_calloc(1, sizeof *d);

    CHECK(d != NULL, "out of memory making a Brotli decoder");
    DCHECK(in != NULL && len <= SIZE_MAX / 8, "a Brotli decoder was made over no stream or one longer than memory");
    d->in = in;
    d->len = len;
    d->limit = limit;
    d->distance[0] = 4;
    d->distance[1] = 11;
    d->distance[2] = 15;
    d->distance[3] = 16;
    return d;
}

void brotli_decoder_free(BrotliDecoder *d)
{
    if (d == NULL) return;
    bd_free_meta_block(d);
    lexbor_free(d->out);
    lexbor_free(d);
}

const uint8_t *brotli_decoder_output(const BrotliDecoder *d, size_t *len)
{
    *len = d->n;
    return d->out;
}

uint8_t *brotli_decoder_take(BrotliDecoder *d, size_t *len)
{
    uint8_t *out = d->out;

    DCHECK(d->state == BD_END && !d->invalid, "a Brotli stream's output was taken before it was decoded");
    *len = d->n;
    d->out = NULL;
    d->n = d->cap = 0;
    return out;
}
