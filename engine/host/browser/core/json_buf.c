/* See json_buf.h. */
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator solver/reclaim.c gives the refusal edge */

#include "check.h"
#include "core/json_buf.h"
#include "solver/c_alloc.h"   /* c_alloc_rest_page: a composition between steps writes into the last one's pages */

/* The bytes a chunk holds: a page less its header and the NUL. */
#define JSON_CHUNK_ROOM (JSON_BUF_PAGE - offsetof(JsonChunk, b) - 1)

/* Releases every chunk, a JSON_BUF_AT_REST buffer's to the rest pages; the buffer is empty. Every chunk is a page
   whichever buffer made it, so one a splice moved between the two kinds goes back either way. */
static void json_buf_release(JsonBuf *b)
{
    for (JsonChunk *c = b->head, *next; c != NULL; c = next) {
        next = c->next;
        if (b->at_rest) c_free_rest_page(c);
        else free(c);
    }
    b->head = b->tail = NULL;
    b->n = 0;
}

/* The length of the trailing UTF-8 sequence the chunk's bytes leave incomplete: 0 when its last byte ends a
   character. A lead byte announces its length, so the incomplete tail is a lead byte within the last three bytes
   whose sequence runs past the end. */
static size_t json_chunk_open_tail(const JsonChunk *c)
{
    for (size_t k = 1; k <= 3 && k <= c->n; k++) {
        unsigned char u = (unsigned char)c->b[c->n - k];
        size_t len;

        if ((u & 0xC0) == 0x80) continue;
        len = u >= 0xF0 ? 4 : u >= 0xE0 ? 3 : u >= 0xC0 ? 2 : 1;
        return len > k ? k : 0;
    }
    return 0;
}

/* A fresh chunk at the end, carrying the incomplete sequence the old tail ended on, so no chunk splits a
   character. The chunk is a page from lexbor's allocator, whose refusal inside a flow step sells the frontier's tail
   and retries, or a JSON_BUF_AT_REST buffer's rest page; a refusal that stands is fatal for an ordinary buffer and,
   for a JSON_BUF_AT_REST one, releases the bytes and marks the buffer lost. Returns whether the chunk is there. */
static int json_buf_open_chunk(JsonBuf *b)
{
    JsonChunk *c = b->at_rest ? c_alloc_rest_page() : lexbor_malloc(JSON_BUF_PAGE);
    size_t carry;

    if (!c) {
        CHECK(b->at_rest, "json_buf: OOM growing a JSON buffer — a dropped record is a report that lies by "
                          "omission");
        json_buf_release(b);
        b->lost = 1;
        return 0;
    }
    c->next = NULL;
    c->n = 0;
    if (b->tail) {
        carry = json_chunk_open_tail(b->tail);
        memcpy(c->b, b->tail->b + b->tail->n - carry, carry);
        b->tail->n -= carry;
        c->n = carry;
        b->tail->next = c;
    } else {
        b->head = c;
    }
    b->tail = c;
    return 1;
}

char *json_buf_block(size_t n)
{
    DCHECK(n > 0, "json_buf: an output block of no bytes was asked — every composer's block holds at least its "
                  "closing NUL");
    return lexbor_malloc(n);
}

void json_buf_raw_n(JsonBuf *b, const char *s, size_t n)
{
    while (n > 0 && !b->lost) {
        size_t room = b->tail ? JSON_CHUNK_ROOM - b->tail->n : 0, k;

        if (room == 0) {
            if (!json_buf_open_chunk(b)) return;
            continue;
        }
        k = n < room ? n : room;
        memcpy(b->tail->b + b->tail->n, s, k);
        b->tail->n += k;
        b->n += k;
        s += k;
        n -= k;
    }
}

void json_buf_raw(JsonBuf *b, const char *s)
{
    json_buf_raw_n(b, s, strlen(s));
}

/* THE HALF THE PREPROCESSOR CANNOT SEE. json_buf_key's macro proves its argument is a LITERAL and says nothing
   about what is in it, and `json_buf_key(&b, "a\":1,\"b")` compiles: a literal that closes its own key and
   opens a second field. So the shape is asserted here — the text this function receives is always the macro's
   own `"` + name + `":`, so anything else means the name carried a quote or a backslash of its own.
   THE OFFENDING LITERAL IS THE ADDRESS. A DCHECK stamps the line it is written at, which for a helper is this
   line for every caller; naming the text in the message is what makes the crash actionable, because the text
   is the source of the one call site that produced it and a grep finds it exactly. */
void json_buf_key_(JsonBuf *b, const char *quoted_name_colon)
{
    size_t l = strlen(quoted_name_colon);

    DCHECKF(l >= 4 && quoted_name_colon[0] == '"' && quoted_name_colon[l - 2] == '"' &&
                quoted_name_colon[l - 1] == ':' && !memchr(quoted_name_colon + 1, '"', l - 3) &&
                !memchr(quoted_name_colon + 1, '\\', l - 3),
            "json_buf: `%s` is not ONE JSON member name — the name carries a quote or a backslash of its own, "
            "so these bytes close the key and open something else. Grep that text for the json_buf_key( that "
            "wrote it: the literal IS the call site, which is why it is in this message and not just this line",
            quoted_name_colon);
    json_buf_raw(b, quoted_name_colon);
}

void json_buf_str(JsonBuf *b, const char *s)
{
    json_buf_str_n(b, s, strlen(s));
}

void json_buf_str_n(JsonBuf *b, const char *s, size_t n)
{
    json_buf_raw_n(b, "\"", 1);
    json_buf_str_body(b, s, n);
    json_buf_raw_n(b, "\"", 1);
}

void json_buf_str_body(JsonBuf *b, const char *s, size_t n)
{
    const char *end = s + n, *run = s;

    DCHECK(!memchr(s, '\0', n), "json_buf_str_n was handed a slice holding a NUL, which no JSON string carries");
    for (; s < end; s++) {
        unsigned char c = (unsigned char)*s;
        char t[8];

        if (c != '"' && c != '\\' && c >= 0x20) continue;
        json_buf_raw_n(b, run, (size_t)(s - run));
        run = s + 1;
        if (c == '"' || c == '\\') { t[0] = '\\'; t[1] = (char)c; t[2] = 0; }
        else if (c == '\n') memcpy(t, "\\n", 3);
        else if (c == '\r') memcpy(t, "\\r", 3);
        else if (c == '\t') memcpy(t, "\\t", 3);
        else snprintf(t, sizeof t, "\\u%04x", c);
        json_buf_raw(b, t);
    }
    json_buf_raw_n(b, run, (size_t)(end - run));
}

/* One conversion of json_buf_printf, `spec` holding its whole text: the argument is read at the type the length
   modifier names and formatted into a stack buffer, since one converted scalar is far below a page. */
const char JSON_BUF_PIECE[] = "";

/* The pieces a json_buf_printf_pieces call splices, and how many it has taken. */
typedef struct {
    const JsonBuf *const *at;
    size_t n, taken;
} JsonBufPieces;

static void json_buf_convert(JsonBuf *b, const char *spec, size_t len, va_list *ap, JsonBufPieces *pieces)
{
    char fmt[32], out[512];
    const char conv = spec[len - 1];
    int stars = 0, w[2] = { 0, 0 }, wrote = -1;
    const char *lm = spec + len - 1;

    CHECK(len < sizeof fmt, "json_buf_printf: a conversion specification longer than any printf spelling");
    memcpy(fmt, spec, len);
    fmt[len] = 0;
    for (size_t i = 0; i < len; i++)
        if (spec[i] == '*') {
            DCHECK(stars < 2, "json_buf_printf: a conversion with more than a width and a precision star");
            w[stars++] = va_arg(*ap, int);
        }
    while (lm > spec + 1 && strchr("hljztL", lm[-1])) lm--;
    if (conv == 's') {
        const char *str = va_arg(*ap, const char *);
        const char *dot = memchr(spec, '.', len);

        DCHECK(str != NULL, "json_buf_printf: %s over a null pointer");
        if (str == JSON_BUF_PIECE) {
            const JsonBuf *piece;

            DCHECKF(pieces && pieces->taken < pieces->n && len == 2, "json_buf_printf: `%s` names a piece with "
                    "none left to splice, or with a precision", fmt);
            piece = pieces->at[pieces->taken++];
            if (piece->lost) json_buf_lose(b);
            else json_buf_append(b, piece, 0);
            return;
        }
        int width = 0;

        for (const char *q = spec + 1; q < (dot ? dot : spec + len - 1); q++)
            if ((*q >= '1' && *q <= '9') || *q == '*') width = 1;
        DCHECKF(!width, "json_buf_printf: `%s` sets a width on a string, which this formatter does not pad", fmt);
        if (dot && dot[1] == '*') json_buf_raw_n(b, str, strnlen(str, (size_t)(w[stars - 1] < 0 ? 0 : w[stars - 1])));
        else if (dot) json_buf_raw_n(b, str, strnlen(str, (size_t)strtoul(dot + 1, NULL, 10)));
        else json_buf_raw(b, str);
        return;
    }
#define JSON_BUF_EMIT(T)                                                                                          \
    do {                                                                                                          \
        T v_ = va_arg(*ap, T);                                                                                    \
        wrote = stars == 2   ? snprintf(out, sizeof out, fmt, w[0], w[1], v_)                                    \
                : stars == 1 ? snprintf(out, sizeof out, fmt, w[0], v_)                                          \
                             : snprintf(out, sizeof out, fmt, v_);                                               \
    } while (0)
    switch (conv) {
    case 'd': case 'i': case 'u': case 'o': case 'x': case 'X': case 'c':
        if (lm[0] == 'l' && lm[1] == 'l') JSON_BUF_EMIT(long long);
        else if (lm[0] == 'l') JSON_BUF_EMIT(long);
        else if (lm[0] == 'z') JSON_BUF_EMIT(size_t);
        else if (lm[0] == 'j') JSON_BUF_EMIT(intmax_t);
        else if (lm[0] == 't') JSON_BUF_EMIT(ptrdiff_t);
        else JSON_BUF_EMIT(int);
        break;
    case 'f': case 'F': case 'e': case 'E': case 'g': case 'G': case 'a': case 'A':
        if (lm[0] == 'L') JSON_BUF_EMIT(long double);
        else JSON_BUF_EMIT(double);
        break;
    case 'p':
        JSON_BUF_EMIT(void *);
        break;
    default:
        DFAILF("json_buf_printf: the conversion `%s` is not one this formatter performs", fmt);
        return;
    }
#undef JSON_BUF_EMIT
    CHECK(wrote >= 0 && (size_t)wrote < sizeof out, "json_buf_printf: one converted scalar outgrew its buffer");
    json_buf_raw_n(b, out, (size_t)wrote);
}

static void json_buf_vprintf(JsonBuf *b, JsonBufPieces *pieces, const char *fmt, va_list ap)
{
    va_list aq;   /* a copy, so one va_list object is consumed by every conversion through its address */

    va_copy(aq, ap);
    while (*fmt) {
        const char *pct = strchr(fmt, '%');
        size_t len;

        if (!pct) {
            json_buf_raw(b, fmt);
            break;
        }
        json_buf_raw_n(b, fmt, (size_t)(pct - fmt));
        if (pct[1] == '%') {
            json_buf_raw_n(b, "%", 1);
            fmt = pct + 2;
            continue;
        }
        len = 1 + strspn(pct + 1, "-+ #0123456789.*hljztL");
        DCHECKF(pct[len] != '\0', "json_buf_printf: the format `%s` ends inside a conversion", pct);
        json_buf_convert(b, pct, len + 1, &aq, pieces);
        fmt = pct + len + 1;
    }
    va_end(aq);
}

void json_buf_printf(JsonBuf *b, const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    json_buf_vprintf(b, NULL, fmt, ap);
    va_end(ap);
}

void json_buf_printf_pieces(JsonBuf *b, const JsonBuf *const *pieces, size_t n, const char *fmt, ...)
{
    JsonBufPieces p = { pieces, n, 0 };
    va_list ap;

    va_start(ap, fmt);
    json_buf_vprintf(b, &p, fmt, ap);
    va_end(ap);
    DCHECKF(p.taken == n, "json_buf_printf_pieces: %zu pieces were handed and the format spliced %zu", n,
            p.taken);
}

void json_buf_splice(JsonBuf *dst, JsonBuf *src)
{
    if (dst->lost) { json_buf_release(src); return; }
    if (src->lost) {
        CHECK(dst->at_rest, "json_buf: a lost composition was spliced into a buffer that may not be lost");
        json_buf_release(dst);
        dst->lost = 1;
        return;
    }
    if (!src->head) return;
    DCHECK(!dst->tail || json_chunk_open_tail(dst->tail) == 0,
           "json_buf: a splice after a chunk that ends inside a UTF-8 sequence would split the character");
    if (dst->tail) dst->tail->next = src->head;
    else dst->head = src->head;
    dst->tail = src->tail;
    dst->n += src->n;
    src->head = src->tail = NULL;
    src->n = 0;
}

void json_buf_append(JsonBuf *dst, const JsonBuf *src, size_t from)
{
    DCHECKF(from <= src->n, "json_buf: an append from offset %zu of a %zu-byte buffer", from, src->n);
    for (const JsonChunk *c = src->head; c != NULL; c = c->next) {
        if (from >= c->n) { from -= c->n; continue; }
        json_buf_raw_n(dst, c->b + from, c->n - from);
        from = 0;
    }
}

char json_buf_at(const JsonBuf *b, size_t i)
{
    DCHECKF(i < b->n, "json_buf: byte %zu of a %zu-byte buffer", i, b->n);
    for (const JsonChunk *c = b->head; c != NULL; c = c->next) {
        if (i < c->n) return c->b[i];
        i -= c->n;
    }
    DFAIL("json_buf: the chunks hold fewer bytes than the buffer's count");
    return 0;
}

char json_buf_last(const JsonBuf *b)
{
    DCHECK(b->n > 0 && b->tail && b->tail->n > 0, "json_buf: the last byte of an empty buffer");
    return b->tail->b[b->tail->n - 1];
}

void json_buf_write(const JsonBuf *b, size_t from, FILE *f)
{
    DCHECKF(from <= b->n, "json_buf: a write from offset %zu of a %zu-byte buffer", from, b->n);
    for (const JsonChunk *c = b->head; c != NULL; c = c->next) {
        if (from >= c->n) { from -= c->n; continue; }
        CHECK(fwrite(c->b + from, 1, c->n - from, f) == c->n - from, "json_buf: a document write fell short");
        from = 0;
    }
}

char *json_buf_take(JsonBuf *b)
{
    char *out, *at;

    if (b->lost) return NULL;   /* a JSON_BUF_AT_REST buffer the allocator refused: its composition is absent */
    out = lexbor_malloc(b->n + 1);
    if (!out) {
        CHECK(b->at_rest, "json_buf: OOM taking a JSON buffer");
        json_buf_release(b);
        b->lost = 1;
        return NULL;
    }
    at = out;
    for (const JsonChunk *c = b->head; c != NULL; c = c->next) {
        memcpy(at, c->b, c->n);
        at += c->n;
    }
    *at = 0;
    json_buf_release(b);
    return out;
}

void json_buf_free(JsonBuf *b)
{
    json_buf_release(b);
}

void json_buf_lose(JsonBuf *b)
{
    CHECK(b->at_rest, "json_buf: a buffer that may not be absent was made absent");
    json_buf_release(b);
    b->lost = 1;
}
