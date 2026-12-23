/* The Protocol Buffers wire format and gRPC's frames of it, read. See body_wire.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/json_buf.h"
#include "solver/body_wire.h"
#include "solver/reclaim.h"

WireFormat wire_format_of(const MimeType *type)
{
    /* The Protobuf media types draft §7.1's registration and its deprecated aliases, and Connect's unary type. */
    static const char *const MESSAGE[] = { "protobuf", "x-protobuf", "x-protobuffer", "vnd.google.protobuf", "proto" };
    /* PROTOCOL-WEB.md "Content-Type": the format is "+proto" where the type states none. */
    static const char *const FRAMES[] = { "grpc", "grpc+proto", "grpc-web", "grpc-web+proto", "connect+proto" };
    static const char *const FRAMES_TEXT[] = { "grpc-web-text", "grpc-web-text+proto" };

    if (!type->type || !type->subtype || strcmp(type->type, "application")) return WIRE_NONE;
    for (size_t i = 0; i < sizeof MESSAGE / sizeof MESSAGE[0]; i++)
        if (!strcmp(type->subtype, MESSAGE[i])) return WIRE_MESSAGE;
    for (size_t i = 0; i < sizeof FRAMES / sizeof FRAMES[0]; i++)
        if (!strcmp(type->subtype, FRAMES[i])) return WIRE_FRAMES;
    for (size_t i = 0; i < sizeof FRAMES_TEXT / sizeof FRAMES_TEXT[0]; i++)
        if (!strcmp(type->subtype, FRAMES_TEXT[i])) return WIRE_FRAMES_TEXT;
    return WIRE_NONE;
}

typedef struct { const uint8_t *p; size_t n; const EndpointBodySpan *span; int nspan; } Wire;

typedef enum { WT_VARINT = 0, WT_I64 = 1, WT_LEN = 2, WT_SGROUP = 3, WT_EGROUP = 4, WT_I32 = 5 } WireType;
static const char *const WIRE_NAME[] = { [WT_VARINT] = "varint", [WT_I64] = "i64", [WT_LEN] = "len",
                                         [WT_SGROUP] = "group", [WT_I32] = "i32" };

/* The first span that ends past `at`, `nspan` for none. The spans are sorted and disjoint. */
static int span_from(const Wire *w, size_t at)
{
    int lo = 0, hi = w->nspan;

    while (lo < hi) {
        const int mid = lo + (hi - lo) / 2;

        if (w->span[mid].off + w->span[mid].len <= at) lo = mid + 1; else hi = mid;
    }
    return lo;
}

/* Whether somebody wrote every byte of `[lo, hi)`; `own` asks that the page itself did. */
static bool written(const Wire *w, size_t lo, size_t hi, bool own)
{
    for (int i = span_from(w, lo); i < w->nspan && w->span[i].off < hi; i++)
        if (own || !w->span[i].known) return false;
    return true;
}

/* The varint at `*at`, before `end`, which its shortest spelling is. */
static bool varint(const Wire *w, size_t *at, size_t end, uint64_t *v)
{
    size_t i = *at;
    int shift = 0;

    *v = 0;
    for (; i < end && shift < 70; i++, shift += 7) {
        const uint8_t b = w->p[i];

        if (shift == 63 && b > 1) return false;
        *v |= (uint64_t)(b & 0x7f) << shift;
        if (b & 0x80) continue;
        if ((b == 0 && shift) || !written(w, *at, i + 1, false)) return false;
        *at = i + 1;
        return true;
    }
    return false;
}

typedef struct { uint32_t number; WireType type; size_t lo, hi; } Record;

/* The record at `*at` before `end`, its value's bytes `[lo, hi)`, which for a group are none. */
static bool record(const Wire *w, size_t *at, size_t end, Record *r)
{
    const size_t from = *at;
    uint64_t v;

    if (!varint(w, at, end, &v) || v > UINT32_MAX || v >> 3 == 0 || !written(w, from, *at, true)) return false;
    r->number = (uint32_t)(v >> 3);
    r->type = (WireType)(v & 7);
    r->lo = *at;
    switch (r->type) {
    case WT_VARINT: if (!varint(w, at, end, &v)) return false; break;
    case WT_I64: if (end - *at < 8) return false; *at += 8; break;
    case WT_I32: if (end - *at < 4) return false; *at += 4; break;
    case WT_LEN:
        if (!varint(w, at, end, &v) || v > end - *at) return false;
        r->lo = *at;
        *at += (size_t)v;
        break;
    case WT_SGROUP: case WT_EGROUP: break;
    default: return false;
    }
    r->hi = *at;
    return true;
}

static void *grown(void *v, int n, int *cap, size_t size)
{
    if (n < *cap) return v;
    *cap = *cap ? *cap * 2 : 8;
    v = reclaim_realloc(v, (size_t)*cap * size);
    CHECK(v, "body wire: OOM reading a request body's fields");
    return v;
}

/* Whether `[lo, hi)` is one message to its last byte, its groups closed. What a LEN record holds is not asked. */
static bool message_whole(const Wire *w, size_t lo, size_t hi)
{
    uint32_t *group = NULL;
    int n = 0, cap = 0;
    bool whole = true;

    while (whole && lo < hi) {
        Record r;

        whole = record(w, &lo, hi, &r);
        if (whole && r.type == WT_SGROUP) {
            group = grown(group, n, &cap, sizeof *group);
            group[n++] = r.number;
        } else if (whole && r.type == WT_EGROUP) {
            whole = n > 0 && group[--n] == r.number;
        }
    }
    free(group);
    return whole && n == 0;
}

/* The bytes of the UTF-8 character at `p`, of at most `n`, 0 where it is none (Unicode §3.9, Table 3-7) or is a control
   character that is no white space, which text does not hold. */
static size_t character(const uint8_t *p, size_t n)
{
    static const struct { uint8_t lo, hi, min, max, len; } ROW[] = {
        { 0xC2, 0xDF, 0x80, 0xBF, 2 }, { 0xE0, 0xE0, 0xA0, 0xBF, 3 }, { 0xE1, 0xEC, 0x80, 0xBF, 3 },
        { 0xED, 0xED, 0x80, 0x9F, 3 }, { 0xEE, 0xEF, 0x80, 0xBF, 3 }, { 0xF0, 0xF0, 0x90, 0xBF, 4 },
        { 0xF1, 0xF3, 0x80, 0xBF, 4 }, { 0xF4, 0xF4, 0x80, 0x8F, 4 },
    };

    if (p[0] < 0x80) return (p[0] >= 0x20 && p[0] != 0x7f) || p[0] == '\t' || p[0] == '\n' || p[0] == '\r';
    for (size_t i = 0; i < sizeof ROW / sizeof ROW[0]; i++) {
        if (p[0] < ROW[i].lo || p[0] > ROW[i].hi) continue;
        if (n < ROW[i].len || p[1] < ROW[i].min || p[1] > ROW[i].max) return 0;
        for (size_t k = 2; k < ROW[i].len; k++)
            if ((p[k] & 0xC0) != 0x80) return 0;
        return ROW[i].len;
    }
    return 0;
}

/* Whether `[lo, hi)` is text, each unknown in it whole characters. */
static bool text_whole(const Wire *w, size_t lo, size_t hi)
{
    int k = span_from(w, lo);

    if (!written(w, lo, hi, false)) return false;
    while (lo < hi) {
        const size_t n = character(w->p + lo, hi - lo);

        if (n == 0) return false;
        for (; k < w->nspan && w->span[k].off < lo + n; k++) {
            const size_t end = w->span[k].off + w->span[k].len;

            if (w->span[k].off > lo || (end > lo && end < lo + n)) return false;
            if (end > lo) break;
        }
        lo += n;
    }
    return true;
}

/* Whether the spans `a` and `b`, one after the other, are pieces of one member read, as the units an encoder writes a
   string by are. */
static bool one_read(const EndpointBodySpan *a, const EndpointBodySpan *b)
{
    return a->off + a->len == b->off && a->known && b->known && a->read && b->read && !strcmp(a->read, b->read);
}

/* `[lo, hi)` in runs, each the page's own bytes, one unknown's or one member read's, added to `leaf`. */
static void runs_add(const Wire *w, BodyNode *leaf, size_t lo, size_t hi)
{
    for (int i = span_from(w, lo); lo < hi; i++) {
        const EndpointBodySpan *s = i < w->nspan && w->span[i].off < hi ? &w->span[i] : NULL, *last = s;
        const size_t from = s ? (s->off > lo ? s->off : lo) : hi;
        size_t to;

        while (last && i + 1 < w->nspan && w->span[i + 1].off < hi && one_read(last, &w->span[i + 1])) last = &w->span[++i];
        to = last && last->off + last->len < hi ? last->off + last->len : hi;
        body_node_run_add(leaf, w->p + lo, from - lo, NULL);
        if (s) {
            const bool whole = last == s && from == s->off && to == s->off + s->len;
            const BodyUnknown u = { last == s ? s->shape : s->read, s->root, whole ? s->ident : NULL, s->member };

            body_node_run_add(leaf, s->known ? w->p + from : NULL, to - from, &u);
        }
        lo = to;
    }
}

static BodyNode *bytes_leaf(const Wire *w, size_t lo, size_t hi)
{
    BodyNode *leaf = body_node_bytes();

    runs_add(w, leaf, lo, hi);
    return leaf;
}

/* A VARINT record's value, which the wire does not say is signed, a boolean or an enumeration's: the number written.
   Where an unknown wrote it, one byte is the value and several are pieces of it, which the member read they are computed
   from states where there is one. */
static BodyNode *number_leaf(const Wire *w, size_t lo, size_t hi)
{
    BodyNode *leaf = body_node_digits();
    const int k = span_from(w, lo);
    char digits[24];
    uint64_t v;
    size_t at = lo;
    int n;
    const bool read = varint(w, &at, hi, &v);

    DCHECK(read && at == hi, "a record's number is not the bytes its record was read over");
    n = snprintf(digits, sizeof digits, "%llu", (unsigned long long)v);
    if (read && k < w->nspan && w->span[k].off < hi) {
        const EndpointBodySpan *s = &w->span[k];
        const bool one = hi - lo == 1;
        const BodyUnknown u = { one || !s->read ? s->shape : s->read, s->root, one ? s->ident : NULL, s->member };

        body_node_run_add(leaf, (const uint8_t *)digits, (size_t)n, &u);
    } else {
        body_node_run_add(leaf, (const uint8_t *)digits, (size_t)n, NULL);
    }
    return leaf;
}

/* The numbers `[lo, hi)` holds where it is a packed list of them, stated on the bytes `leaf` and in no place of them:
   nearly half of all byte strings read as such a list. */
static void packed_state(const Wire *w, BodyNode *leaf, size_t lo, size_t hi)
{
    JsonBuf b = { 0 };
    uint64_t v;

    if (lo == hi) return;
    for (size_t at = lo; at < hi; )
        if (!varint(w, &at, hi, &v)) return;
    while (lo < hi && varint(w, &lo, hi, &v)) json_buf_printf(&b, b.n ? ",\"%llu\"" : "\"%llu\"", (unsigned long long)v);
    body_node_packed(leaf, json_buf_take(&b));
}

typedef enum { LEN_BYTES, LEN_TEXT, LEN_MESSAGE } LenKind;

/* What a LEN record's value is: text where one unknown's encoding is the whole of it, text or a message where it reads
   whole as one of them and not as the other, and bytes otherwise. */
static LenKind len_kind(const Wire *w, size_t lo, size_t hi)
{
    const int k = span_from(w, lo);
    bool text, message;

    if (lo == hi) return LEN_BYTES;
    if (k < w->nspan && w->span[k].text && w->span[k].off == lo && w->span[k].len == hi - lo)
        return text_whole(w, lo, hi) ? LEN_TEXT : LEN_BYTES;
    text = text_whole(w, lo, hi);
    message = message_whole(w, lo, hi);
    return text == message ? LEN_BYTES : text ? LEN_TEXT : LEN_MESSAGE;
}

/* A message being read: its next record stands at `at`, and a group ends at its own end tag. */
typedef struct { BodyNode *node; size_t at, end; bool group; } Open;

/* The message `[lo, hi)`, which message_whole answered for. */
static BodyNode *message_read(const Wire *w, size_t lo, size_t hi)
{
    BodyNode *root = body_node_message();
    Open *open = NULL;
    int n = 0, cap = 0;

    open = grown(open, n, &cap, sizeof *open);
    open[n++] = (Open){ root, lo, hi, false };
    while (n > 0) {
        Open *top = &open[n - 1];
        BodyNode *held = NULL, *leaf = NULL;
        Record r;
        bool read;

        if (top->at == top->end) {
            DCHECK(!top->group, "a group of a message that was read whole has no end");
            n--;
            continue;
        }
        read = record(w, &top->at, top->end, &r);
        CHECK(read, "body wire: a message that was read whole holds a record that does not read");
        if (r.type == WT_EGROUP) {
            DCHECK(top->group && n > 1, "a message that was read whole ends a group it did not begin");
            open[n - 2].at = top->at;
            n--;
            continue;
        }
        switch (r.type) {
        case WT_VARINT: leaf = number_leaf(w, r.lo, r.hi); break;
        case WT_SGROUP: held = body_node_message(); break;
        case WT_LEN:
            switch (len_kind(w, r.lo, r.hi)) {
            case LEN_MESSAGE: held = body_node_message(); break;
            case LEN_TEXT: leaf = body_node_string(); runs_add(w, leaf, r.lo, r.hi); break;
            case LEN_BYTES:
                leaf = bytes_leaf(w, r.lo, r.hi);
                if (r.lo < r.hi && text_whole(w, r.lo, r.hi)) body_node_may_be_text(leaf, w->p + r.lo, r.hi - r.lo);
                packed_state(w, leaf, r.lo, r.hi);
                break;
            }
            break;
        default: leaf = bytes_leaf(w, r.lo, r.hi); break;
        }
        body_node_wire_field(top->node, r.number, WIRE_NAME[r.type], held ? held : leaf);
        if (held) {
            const Open in = { held, r.type == WT_SGROUP ? top->at : r.lo, r.type == WT_SGROUP ? top->end : r.hi,
                              r.type == WT_SGROUP };

            open = grown(open, n, &cap, sizeof *open);
            open[n++] = in;
        }
    }
    free(open);
    return root;
}

/* Every Length-Prefixed-Message of the body: a flags byte, a big-endian length, and the message, whose bytes stay bytes
   where the flags say anything of them ("Compressed-Flag"; Connect's "Envelope-Flags"). */
static BodyNode *frames_read(const Wire *w)
{
    BodyNode *frames = body_node_frames();
    size_t at = 0;

    while (at < w->n) {
        const uint8_t *p = w->p + at;
        size_t len;

        if (w->n - at < 5 || !written(w, at, at + 1, true) || !written(w, at + 1, at + 5, false)) break;
        len = (size_t)p[1] << 24 | (size_t)p[2] << 16 | (size_t)p[3] << 8 | p[4];
        if (len > w->n - at - 5) break;
        at += 5;
        body_node_frame(frames, p[0], p[0] == 0 && message_whole(w, at, at + len) ? message_read(w, at, at + len)
                                                                                 : bytes_leaf(w, at, at + len));
        at += len;
    }
    if (at == w->n) return frames;
    body_node_free(frames);
    return NULL;
}

/* The bytes of base64 text in which each run of frames may end in its own padding (PROTOCOL-WEB.md, "Text-encoded
   (response) streams"), malloc'd, NULL where it is no such text. */
static uint8_t *base64_runs(const char *s, size_t n, size_t *out_n)
{
    uint8_t *out = reclaim_malloc(JS_Base64DecodedMax(n) + 1);
    size_t k = 0;

    CHECK(out, "body wire: OOM decoding a request body's base64");
    if (n % 4) { free(out); return NULL; }
    while (n > 0) {
        const char *pad = memchr(s, '=', n);
        const size_t run = pad ? ((size_t)(pad - s) / 4 + 1) * 4 : n;
        const size_t room = JS_Base64DecodedMax(run);
        uint8_t *part = reclaim_malloc(room + 1);
        size_t got;
        int err = 0;

        CHECK(part, "body wire: OOM decoding a request body's base64");
        got = JS_Base64Decode(part, room, s, run, &err);
        if (!err) memcpy(out + k, part, got);
        free(part);
        if (err) { free(out); return NULL; }
        k += got;
        s += run;
        n -= run;
    }
    *out_n = k;
    return out;
}

BodyNode *body_wire_read(const EndpointBody *body, WireFormat format, BodyEncoding *encoding)
{
    Wire w = { (const uint8_t *)body->bytes, body->len, body->span, body->nspan };

    DCHECK(format != WIRE_NONE, "a body was read by a wire format its type does not name");
    if (body->kind == EPB_SHAPE) return NULL;
    if (format == WIRE_MESSAGE) {
        *encoding = BODY_ENCODING_PROTOBUF;
        return message_whole(&w, 0, w.n) ? message_read(&w, 0, w.n) : NULL;
    }
    if (format == WIRE_FRAMES_TEXT) {
        BodyNode *node;
        uint8_t *own = body->nspan ? NULL : base64_runs(body->bytes, body->len, &w.n);

        if (!own) return NULL;
        *encoding = BODY_ENCODING_GRPC_TEXT;
        w.p = own;
        node = frames_read(&w);
        free(own);
        return node;
    }
    *encoding = BODY_ENCODING_GRPC;
    return frames_read(&w);
}
