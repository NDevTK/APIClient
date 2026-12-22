/* A request body's structure, read off its text. See body_text.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/body_text.h"
#include "solver/concolic.h"

/* One piece of the text: the page's bytes, owned, or, where `lit` is NULL, an unknown the text's record holds. `key` is
   undefined but for an unknown JSON.stringify serialized, which stands for its value with the separator and the name
   before it, `key` in an object. */
typedef struct { char *lit; size_t len; JSValueConst hole, key; } Piece;

typedef struct {
    JSContext *ctx;
    Piece *p;
    int n, cap;
    int at;          /* the piece read next, and the byte of it */
    size_t off;
} Reader;

static void *grown(void *v, int n, int *cap, size_t size)
{
    if (n < *cap) return v;
    *cap = *cap ? *cap * 2 : 8;
    v = realloc(v, (size_t)*cap * size);
    CHECK(v, "body text: OOM reading a request body");
    return v;
}

static void piece_lit(Reader *r, const char *s, size_t len)
{
    char *own;

    if (len == 0) return;
    own = malloc(len);
    CHECK(own, "body text: OOM reading a request body's text");
    memcpy(own, s, len);
    r->p = grown(r->p, r->n, &r->cap, sizeof *r->p);
    r->p[r->n++] = (Piece){ own, len, JS_UNDEFINED, JS_UNDEFINED };
}

static void piece_hole(Reader *r, JSValueConst hole, JSValueConst key)
{
    r->p = grown(r->p, r->n, &r->cap, sizeof *r->p);
    r->p[r->n++] = (Piece){ NULL, 0, hole, key };
}

static void piece_string(Reader *r, JSValueConst s)
{
    size_t len;
    const char *c = JS_ToCStringLen(r->ctx, &len, s);

    CHECK(c, "body text: OOM reading a request body's text");
    piece_lit(r, c, len);
    JS_FreeCString(r->ctx, c);
}

static void reader_free(Reader *r)
{
    for (int i = 0; i < r->n; i++) free(r->p[i].lit);
    free(r->p);
}

/* The pieces of the text JSON.stringify wrote out of `n` operands: the output up to each unknown, its key and the unknown,
   and the output after the last (quickjs-builtin-json.inc.h's sj_take_unknown). An unknown met inside another's example
   has no output of its own, and one that is the `space` argument has no key. */
static void serialized_pieces(Reader *r, const JSValue *ops, int n)
{
    CHECK(n % 3 == 1, "body text: JSON.stringify's operands are not triples and a tail");
    for (int i = 0; i + 1 < n; i += 3) {
        if (JS_IsUndefined(ops[i])) continue;
        piece_string(r, ops[i]);
        if (!JS_IsNull(ops[i + 1]) && !JS_IsUndefined(ops[i + 1])) piece_hole(r, ops[i + 2], ops[i + 1]);
    }
    piece_string(r, ops[n - 1]);
}

/* An operand still to be read: a value, or the page's bytes where `lit` is set. */
typedef struct { JSValueConst v; const char *lit; } Operand;

/* The pieces of `text` in order: a serialization's segments and operands, a concatenation's sides at any depth, or the
   text itself. */
static void pieces_of(Reader *r, JSValueConst text)
{
    Operand *open = NULL;
    int n = 0, cap = 0;

    open = grown(open, n, &cap, sizeof *open);
    open[n++] = (Operand){ text, NULL };
    while (n > 0) {
        Operand o = open[--n];
        JSValueConst side[2];
        const char *lit;
        const JSValue *ops;
        int k;

        if (o.lit) {
            piece_lit(r, o.lit, strlen(o.lit));
        } else if (!concolic_is(o.v)) {
            piece_string(r, o.v);
        } else if ((k = concolic_kept_operands(o.v, "JSON.stringify", &ops)) > 0) {
            serialized_pieces(r, ops, k);
        } else if (concolic_concat_sides(o.v, side, &lit)) {
            for (int i = 1; i >= 0; i--) {
                open = grown(open, n, &cap, sizeof *open);
                open[n++] = (Operand){ side[i], concolic_is(side[i]) ? NULL : lit };
            }
        } else {
            piece_hole(r, o.v, JS_UNDEFINED);
        }
    }
    free(open);
}

enum { PEEK_END = -1, PEEK_HOLE = -2 };

/* The next byte, or PEEK_END or PEEK_HOLE. */
static int peek(Reader *r)
{
    while (r->at < r->n && r->p[r->at].lit && r->off == r->p[r->at].len) {
        r->at++;
        r->off = 0;
    }
    if (r->at == r->n) return PEEK_END;
    return r->p[r->at].lit ? (unsigned char)r->p[r->at].lit[r->off] : PEEK_HOLE;
}

static JSValueConst take_hole(Reader *r) { return r->p[r->at++].hole; }

/* The next byte past ECMA-404's insignificant whitespace. */
static int peek_token(Reader *r)
{
    int c;

    while ((c = peek(r)) == ' ' || c == '\t' || c == '\n' || c == '\r') r->off++;
    return c;
}

/* Whether the reader stands at an unknown JSON.stringify serialized. */
static bool at_serialized(Reader *r) { return peek_token(r) == PEEK_HOLE && !JS_IsUndefined(r->p[r->at].key); }

typedef struct { char *v; int n, cap; } Bytes;

static void byte_put(Bytes *b, char c)
{
    b->v = grown(b->v, b->n, &b->cap, 1);
    b->v[b->n++] = c;
}

/* The value of the token `b`, which is emptied; an exception where it is no JSON text. */
static JSValue token_value(Reader *r, Bytes *b)
{
    JSValue v;

    byte_put(b, '\0');
    v = JS_ParseJSONRecord(r->ctx, b->v, (size_t)b->n - 1, "<request body>");
    b->n = 0;
    return v;
}

/* `acc` then `part`, `acc` consumed: undefined joins as nothing. */
static JSValue joined(JSContext *ctx, JSValue acc, JSValueConst part)
{
    return JS_IsUndefined(acc) ? JS_DupValue(ctx, part) : concolic_string_concat(ctx, acc, JS_DupValue(ctx, part));
}

/* The String at the reader's quotation mark: its bytes decoded, joined with every unknown inside it. */
static JSValue read_string(Reader *r)
{
    JSValue acc = JS_UNDEFINED;
    Bytes b = { 0 };
    bool ended = false;

    r->off++;
    byte_put(&b, '"');
    while (!ended && !JS_IsException(acc)) {
        int c = peek(r);
        JSValue part;

        if (c == PEEK_END) break;
        if (c != PEEK_HOLE && c != '"') {
            byte_put(&b, (char)c);
            r->off++;
            if (c == '\\' && (c = peek(r)) >= 0) {
                byte_put(&b, (char)c);
                r->off++;
            }
            continue;
        }
        ended = c == '"';
        byte_put(&b, '"');
        part = token_value(r, &b);
        if (JS_IsException(part)) {
            JS_FreeValue(r->ctx, acc);
            acc = part;
            break;
        }
        acc = joined(r->ctx, acc, part);
        JS_FreeValue(r->ctx, part);
        if (ended) {
            r->off++;
        } else {
            byte_put(&b, '"');
            if (!JS_IsException(acc)) acc = joined(r->ctx, acc, take_hole(r));
        }
    }
    free(b.v);
    if (ended || JS_IsException(acc)) return acc;
    JS_FreeValue(r->ctx, acc);
    return JS_ThrowSyntaxError(r->ctx, "a request body's string has no end");
}

/* The Number or literal name at the reader. */
static JSValue read_scalar(Reader *r)
{
    Bytes b = { 0 };
    JSValue v;
    int c;

    while ((c = peek(r)) >= 0 && (c == '-' || c == '+' || c == '.' || (c >= '0' && c <= '9') ||
                                  (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))) {
        byte_put(&b, (char)c);
        r->off++;
    }
    v = token_value(r, &b);
    free(b.v);
    return v;
}

/* A leaf over `v`, consumed, made by `make`; NULL, with the exception discharged, where it is one: the text is the page's, and one that
   is no JSON states no structure. */
static BodyNode *leaf_of(Reader *r, JSValue v, BodyNode *(*make)(JSContext *, JSValueConst))
{
    BodyNode *leaf;

    if (JS_IsException(v)) {
        JS_FreeValue(r->ctx, JS_GetException(r->ctx));
        return NULL;
    }
    leaf = make(r->ctx, v);
    JS_FreeValue(r->ctx, v);
    return leaf;
}

/* A container still open, held by its parent. */
typedef struct { BodyNode *node; bool object; } Open;

/* The name of the member at the reader, past its colon, or an exception where there is none. */
static JSValue read_name(Reader *r)
{
    JSValue name;

    if (at_serialized(r)) return JS_ToString(r->ctx, r->p[r->at].key);
    if (peek_token(r) != '"') return JS_ThrowSyntaxError(r->ctx, "a request body's member has no name");
    name = read_string(r);
    if (JS_IsException(name) || peek_token(r) == ':') {
        if (!JS_IsException(name)) r->off++;
        return name;
    }
    JS_FreeValue(r->ctx, name);
    return JS_ThrowSyntaxError(r->ctx, "a request body's member has no value");
}

/* The value at the reader where it is no container: an unknown, a String, a Number or a literal name. */
static BodyNode *read_leaf(Reader *r, int c)
{
    if (c == PEEK_HOLE) return body_node_leaf(r->ctx, take_hole(r));
    if (c == '"') return leaf_of(r, read_string(r), body_node_text);
    return c == PEEK_END ? NULL : leaf_of(r, read_scalar(r), body_node_leaf);
}

/* Past the containers that end at the reader, and the comma before what the innermost one holds next, which a serialized
   unknown on either side stands for. Answers whether what follows can stand there. `*n` is how many are open. */
static bool read_close(Reader *r, const Open *open, int *n, bool after_value, bool after_serialized)
{
    int c;

    while (*n > 0 && peek_token(r) == (open[*n - 1].object ? '}' : ']')) {
        r->off++;
        --*n;
        after_value = true;
        after_serialized = false;
    }
    c = peek_token(r);
    if (*n == 0) return c == PEEK_END;
    if (!after_value) return true;
    if (c == ',') r->off++;
    return c == ',' || after_serialized || at_serialized(r);
}

/* Reads one value with all it holds and the end of the text, answering it whole or NULL. */
static BodyNode *read_value(Reader *r)
{
    Open *open = NULL;
    int n = 0, cap = 0;
    BodyNode *root = NULL;
    bool ok = true;

    do {
        const bool member = n > 0 && open[n - 1].object;
        JSValue name = member ? read_name(r) : JS_UNDEFINED;
        const int c = peek_token(r);
        const bool object = c == '{', container = object || c == '[', serialized = at_serialized(r);
        BodyNode *node = NULL;

        if (JS_IsException(name)) JS_FreeValue(r->ctx, JS_GetException(r->ctx));
        else node = object ? body_node_object() : container ? body_node_array() : read_leaf(r, c);
        if (node && n == 0) root = node;
        else if (node && member) body_node_member(r->ctx, open[n - 1].node, name, node);
        else if (node) body_node_push(open[n - 1].node, node);
        JS_FreeValue(r->ctx, name);
        if (!node) { ok = false; break; }
        if (container) {
            r->off++;
            open = grown(open, n, &cap, sizeof *open);
            open[n++] = (Open){ node, object };
        }
        ok = read_close(r, open, &n, !container, serialized);
    } while (ok && n > 0);
    free(open);
    if (ok) return root;
    body_node_free(root);
    return NULL;
}

/* The unknown a form's text spells at `hole`, whose encoding the parser undoes: the operand of encodeURIComponent, or of
   the percent-encoding URLSearchParams writes a value with (URL §5.2). */
static JSValueConst form_value_of(JSValueConst hole)
{
    const JSValue *op;

    if (concolic_kept_operands(hole, "encodeURIComponent", &op) == 1) return op[0];
    return concolic_kept_operands(hole, "urlencode", &op) == 1 ? op[0] : hole;
}

static int hex_digit(int c)
{
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
}

/* A percent-encoded byte's value where one stands at the reader, past its `%`, or -1. */
static int percent_byte(const Reader *r)
{
    const Piece *p = &r->p[r->at];
    int hi, lo;

    if (r->off + 2 >= p->len) return -1;
    hi = hex_digit(p->lit[r->off + 1]);
    lo = hex_digit(p->lit[r->off + 2]);
    return hi < 0 || lo < 0 ? -1 : hi * 16 + lo;
}

/* One name, up to its `=`, or value of a form's text at the reader, decoded as URL §5.1's parser decodes it. */
static JSValue form_half(Reader *r, bool name)
{
    JSValue acc = JS_UNDEFINED;
    Bytes b = { 0 };
    bool ended = false;

    while (!ended) {
        int c = peek(r), byte;
        JSValue part;

        ended = c == PEEK_END || c == '&' || (name && c == '=');
        if (!ended && c != PEEK_HOLE) {
            byte = c == '%' ? percent_byte(r) : -1;
            byte_put(&b, (char)(byte >= 0 ? byte : c == '+' ? ' ' : c));
            r->off += byte >= 0 ? 3 : 1;
            continue;
        }
        if (b.n > 0 || (ended && JS_IsUndefined(acc))) {
            part = JS_NewStringLen(r->ctx, b.v ? b.v : "", (size_t)b.n);
            CHECK(!JS_IsException(part), "body text: OOM decoding a form's text");
            acc = joined(r->ctx, acc, part);
            JS_FreeValue(r->ctx, part);
            b.n = 0;
        }
        if (!ended) acc = joined(r->ctx, acc, form_value_of(take_hole(r)));
        CHECK(!JS_IsException(acc), "body text: OOM joining a form's text");
    }
    free(b.v);
    return acc;
}

static void form_entry(JSContext *ctx, BodyNode *fields, JSValueConst name, JSValueConst value)
{
    body_node_field(ctx, fields, name, body_node_text(ctx, value), false, NULL, NULL);
}

BodyNode *body_text_form(JSContext *ctx, JSValueConst text)
{
    BodyNode *fields = body_node_fields();
    Reader r = { .ctx = ctx };
    const JSValue *half;
    const int n = concolic_kept_operands(text, "URLSearchParams.toString", &half);

    /* A URLSearchParams states its list. */
    for (int i = 0; i + 1 < n; i += 2) form_entry(ctx, fields, half[i], half[i + 1]);
    if (n == 0) pieces_of(&r, text);
    while (n == 0 && peek(&r) != PEEK_END) {
        JSValue name, value;

        if (peek(&r) == '&') { r.off++; continue; }
        name = form_half(&r, true);
        if (peek(&r) == '=') r.off++;
        value = form_half(&r, false);
        form_entry(ctx, fields, name, value);
        JS_FreeValue(ctx, name);
        JS_FreeValue(ctx, value);
    }
    reader_free(&r);
    if (body_node_name(fields, 0)) return fields;
    body_node_free(fields);
    return NULL;
}

BodyNode *body_text_json(JSContext *ctx, JSValueConst text)
{
    Reader r = { .ctx = ctx };
    BodyNode *node = NULL;

    pieces_of(&r, text);
    /* An unknown alone is one value whose structure nothing here states, unless JSON.stringify wrote it. */
    if (r.n != 1 || r.p[0].lit || !JS_IsUndefined(r.p[0].key)) node = read_value(&r);
    reader_free(&r);
    return node;
}
