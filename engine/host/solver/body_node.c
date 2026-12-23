/* A request body's structure on an endpoint record. See body_node.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/body_node.h"
#include "solver/concolic.h"
#include "solver/reclaim.h"

typedef enum { NODE_OBJECT, NODE_ARRAY, NODE_FIELDS, NODE_MESSAGE, NODE_FRAMES, NODE_LEAF } NodeKind;

/* Part of a leaf's or a name's text: `shape`, an unknown's spelling, is NULL for the page's own bytes, `text` NULL for an
   unknown with no example. Of a leaf of bytes, `text` is the base64 of `length` of them and `gates`
   what BodyNode's are. Owned. */
typedef struct { char *text, *shape, *root, *gates; size_t length; } Span;
typedef struct { Span *s; int n; } Spans;

typedef struct {
    char *name;             /* NULL for an array's item */
    Spans name_spans;       /* empty for a name that is one determined string */
    BodyNode *value;
    bool submitter;
    char *filename, *content_type;
    uint32_t number;        /* a message's record's field, or a frame's flags */
    const char *wire;       /* a message's record's type, static */
} Member;

struct BodyNode {
    int refs;
    NodeKind kind;
    Member *m; int n;       /* a container's */
    const char *type;       /* a leaf's, static */
    const char *example_type;   /* the same of an unknown's example, NULL where `type` says it or there is none */
    Spans spans;
    char *gates;            /* `"key":value,…` the composing path proved of the leaf's unknown, NULL for none */
    char *control;          /* the same of the form control the value is held in */
    char **others; int n_others;
    char *member;           /* the member the leaf's unknown was read from, NULL for none or for several */
    char *packed;           /* `"1","2"`: the numbers of the packed list a leaf of bytes may be, NULL for none */
    char *may_be_text;      /* the text it may be, NULL for none */
};

/* `v`, holding `n` of `*cap` elements, with room for one more. The passes over a tree keep their own stack, since the page
   decides how deep it nests. */
static void *grown(void *v, int n, int *cap, size_t size)
{
    if (n < *cap) return v;
    *cap = *cap ? *cap * 2 : 8;
    v = realloc(v, (size_t)*cap * size);
    CHECK(v, "body node: OOM growing a request body's structure");
    return v;
}

static BodyNode *node_new(NodeKind kind)
{
    BodyNode *n = reclaim_calloc(1, sizeof *n);

    CHECK(n, "body node: OOM building a request body's structure");
    n->refs = 1;
    n->kind = kind;
    return n;
}

BodyNode *body_node_object(void) { return node_new(NODE_OBJECT); }
BodyNode *body_node_array(void) { return node_new(NODE_ARRAY); }
BodyNode *body_node_fields(void) { return node_new(NODE_FIELDS); }
BodyNode *body_node_message(void) { return node_new(NODE_MESSAGE); }
BodyNode *body_node_frames(void) { return node_new(NODE_FRAMES); }

BodyNode *body_node_ref(BodyNode *node)
{
    node->refs++;
    return node;
}

static void spans_release(Spans *sp)
{
    for (int i = 0; i < sp->n; i++) { free(sp->s[i].text); free(sp->s[i].shape); free(sp->s[i].root); free(sp->s[i].gates); }
    free(sp->s);
    *sp = (Spans){ 0 };
}

static void node_release(BodyNode *node)
{
    for (int i = 0; i < node->n; i++) {
        free(node->m[i].name);
        spans_release(&node->m[i].name_spans);
        free(node->m[i].filename);
        free(node->m[i].content_type);
    }
    free(node->m);
    spans_release(&node->spans);
    free(node->gates);
    free(node->control);
    for (int i = 0; i < node->n_others; i++) free(node->others[i]);
    free(node->others);
    free(node->member);
    free(node->packed);
    free(node->may_be_text);
    free(node);
}

void body_node_free(BodyNode *node)
{
    BodyNode **open = NULL;
    int n = 0, cap = 0;

    if (!node) return;
    open = grown(open, n, &cap, sizeof *open);
    open[n++] = node;
    while (n > 0) {
        node = open[--n];
        DCHECK(node->refs > 0, "a request body's node was given back more often than it was taken");
        if (--node->refs > 0) continue;
        for (int i = 0; i < node->n; i++) {
            open = grown(open, n, &cap, sizeof *open);
            open[n++] = node->m[i].value;
        }
        node_release(node);
    }
    free(open);
}

static char *copy_n(const char *s, size_t n)
{
    char *out = reclaim_strndup(s, n);

    CHECK(out, "body node: OOM copying a request body's text");
    return out;
}

/* `text`, `shape` and `root` are taken. */
static void span_add(Spans *sp, char *text, char *shape, char *root)
{
    Span *g = realloc(sp->s, (size_t)(sp->n + 1) * sizeof *g);

    CHECK(g, "body node: OOM recording a request body's text");
    sp->s = g;
    sp->s[sp->n++] = (Span){ .text = text, .shape = shape, .root = root };
}

/* The spans of `v`'s spelling, whose hole bytes `mask` marks, over its example `ex` (NULL for none): the page's own
   bytes, and each hole with its root and the example bytes that stand under it. Those are known where the page's bytes
   after the hole occur once in what is left of the example, so a hole they do not bound states none. */
static void spans_of(Spans *sp, JSValueConst v, const char *spell, const unsigned char *mask, const char *ex)
{
    size_t n = strlen(spell), i = 0;

    while (i < n) {
        const bool hole = mask[i] != 0;
        size_t j = i;
        char *text = NULL;

        while (j < n && (mask[j] != 0) == hole) j++;
        if (!hole) {
            if (ex && !strncmp(ex, spell + i, j - i)) ex += j - i;
            else ex = NULL;
            span_add(sp, copy_n(spell + i, j - i), NULL, NULL);
            i = j;
            continue;
        }
        if (ex && j == n) {
            text = copy_n(ex, strlen(ex));
        } else if (ex) {
            size_t k = j;
            char *after;
            const char *at;

            while (k < n && !mask[k]) k++;
            after = copy_n(spell + j, k - j);
            at = strstr(ex, after);
            if (at && !strstr(at + 1, after)) {
                text = copy_n(ex, (size_t)(at - ex));
                ex = at;
            } else {
                ex = NULL;
            }
            free(after);
        }
        span_add(sp, text, copy_n(spell + i, j - i), concolic_shape_root(v, i, j));
        i = j;
    }
}

/* The spans of `v`, a primitive or an unknown. `as_json` when the text is a JSON value's: SerializeJSONProperty
   (ECMA-262 §25.5.4.2) writes nothing for undefined, so an unknown whose example is that has no example text. */
static void spans_read(JSContext *ctx, Spans *sp, JSValueConst v, bool as_json)
{
    const char *s;

    if (concolic_is(v)) {
        unsigned char *mask;
        char *spell = concolic_shape_spell(v, &mask);
        JSValue exv = concolic_example_present(v) ? concolic_example(ctx, v) : JS_UNDEFINED;
        const bool unwritten = JS_IsUndefined(exv) && as_json;

        JS_FreeValue(ctx, exv);
        exv = concolic_example_present(v) && !unwritten ? concolic_example_string(ctx, v) : JS_UNDEFINED;
        s = JS_IsUndefined(exv) ? NULL : JS_ToCString(ctx, exv);
        CHECK(spell && mask && (s || JS_IsUndefined(exv)), "body node: OOM spelling an unknown in a request body");
        spans_of(sp, v, spell, mask, s);
        if (s) JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, exv);
        free(spell);
        free(mask);
        return;
    }
    s = JS_ToCString(ctx, v);
    CHECK(s, "body node: OOM spelling a value of a request body");
    span_add(sp, copy_n(s, strlen(s)), NULL, NULL);
    JS_FreeCString(ctx, s);
}

static void key_sep(JsonBuf *b) { if (b->n) json_buf_raw(b, ","); }

/* What the running path proved of the value `ident` names, in the keys and spellings of an endpoint record's params
   (solver/endpoint.c's endpoint_row_json), or NULL for nothing. */
static char *gates_read(const char *ident)
{
    JsonBuf b = { 0 };
    ConcolicBound bnd;
    int n = 0;
    const char *const *ex = concolic_excluded(ident, &n);
    const ConcolicPred *pr;
    const ConcolicLooseEq *lq;

    if (n) {
        json_buf_key(&b, "excludes");
        for (int i = 0; i < n; i++) { json_buf_raw(&b, i ? "," : "["); json_buf_str(&b, ex[i]); }
        json_buf_raw(&b, "]");
    }
    if (concolic_bound_read(ident, &bnd) && (bnd.has_lo || bnd.has_hi)) {
        key_sep(&b);
        json_buf_key(&b, "bounds");
        json_buf_raw(&b, "{");
        if (bnd.has_lo) {
            if (bnd.lo_incl) json_buf_key(&b, "minimum"); else json_buf_key(&b, "exclusiveMinimum");
            json_buf_raw(&b, bnd.lo_txt);
        }
        if (bnd.has_hi) {
            if (bnd.has_lo) json_buf_raw(&b, ",");
            if (bnd.hi_incl) json_buf_key(&b, "maximum"); else json_buf_key(&b, "exclusiveMaximum");
            json_buf_raw(&b, bnd.hi_txt);
        }
        json_buf_raw(&b, "}");
    }
    pr = concolic_strpred_read(ident, &n);
    if (n) {
        key_sep(&b);
        json_buf_key(&b, "predicates");
        for (int i = 0; i < n; i++) {
            json_buf_raw(&b, i ? ",{" : "[{");
            json_buf_key(&b, "method"); json_buf_str(&b, pr[i].method);
            json_buf_raw(&b, ","); json_buf_key(&b, "arguments"); json_buf_raw(&b, "[");
            for (int a = 0; a < pr[i].nargs; a++) { if (a) json_buf_raw(&b, ","); json_buf_str(&b, pr[i].args[a]); }
            json_buf_raw(&b, "],"); json_buf_key(&b, "holds"); json_buf_raw(&b, pr[i].holds ? "true}" : "false}");
        }
        json_buf_raw(&b, "]");
    }
    lq = concolic_looseeq_read(ident, &n);
    if (n) {
        key_sep(&b);
        json_buf_key(&b, "looselyEquals");
        for (int i = 0; i < n; i++) {
            json_buf_raw(&b, i ? ",{" : "[{");
            json_buf_key(&b, "value"); json_buf_str(&b, lq[i].tok);
            json_buf_raw(&b, ","); json_buf_key(&b, "type");
            json_buf_str(&b, concolic_lit_report_name((ConcolicLit)lq[i].kind));
            json_buf_raw(&b, "}");
        }
        json_buf_raw(&b, "]");
    }
    return b.n ? json_buf_take(&b) : NULL;
}

/* The JSON type of the primitive `v`. */
static const char *primitive_type(JSValueConst v)
{
    return JS_IsNumber(v) ? "number" : JS_IsBool(v) ? "boolean" : JS_IsNull(v) ? "null" : "string";
}

/* The JSON type of an unknown, where its type facet leaves one. */
static const char *unknown_type(JSValueConst v)
{
    switch (concolic_operand_types(v)) {
    case CONCOLIC_TYF_STRING: return "string";
    case CONCOLIC_TYF_NUMBER: return "number";
    case CONCOLIC_TYF_BOOLEAN: return "boolean";
    case CONCOLIC_TYF_NULL: return "null";
    default: return "unknown";
    }
}

static BodyNode *leaf_read(JSContext *ctx, JSValueConst v, bool as_json)
{
    BodyNode *leaf = node_new(NODE_LEAF);

    DCHECK(concolic_is(v) || !JS_IsObject(v), "a request body's leaf was built over an object, whose members are nodes "
                                              "of their own");
    leaf->type = concolic_is(v) ? unknown_type(v) : primitive_type(v);
    if (concolic_is(v) && !strcmp(leaf->type, "unknown") && concolic_example_present(v)) {
        JSValue ex = concolic_example(ctx, v);

        if (JS_IsString(ex) || JS_IsNumber(ex) || JS_IsBool(ex) || JS_IsNull(ex)) leaf->example_type = primitive_type(ex);
        JS_FreeValue(ctx, ex);
    }
    spans_read(ctx, &leaf->spans, v, as_json);
    if (concolic_is(v)) {
        const char *ident = concolic_ident_c(v), *member = concolic_read_name_c(v);

        if (member) leaf->member = copy_n(member, strlen(member));

        /* A concatenation is no hole of its own: the gates stand on the one unknown it holds, where it holds one. */
        if (leaf->spans.n > 1) {
            size_t at = 0, len = 0, n, holes = 0;
            unsigned char *mask;
            char *spell = concolic_shape_spell(v, &mask);

            CHECK(spell && mask, "body node: OOM spelling an unknown in a request body");
            n = strlen(spell);
            for (size_t i = 0; i < n; i++) {
                if (!mask[i]) continue;
                if (i == 0 || !mask[i - 1]) { holes++; at = i; len = 0; }
                len++;
            }
            ident = holes == 1 ? concolic_hole_ident(v, at, at + len) : NULL;
            free(spell);
            free(mask);
        }
        if (ident) leaf->gates = gates_read(ident);
    }
    return leaf;
}

BodyNode *body_node_leaf(JSContext *ctx, JSValueConst v) { return leaf_read(ctx, v, true); }

BodyNode *body_node_text(JSContext *ctx, JSValueConst v)
{
    BodyNode *leaf = leaf_read(ctx, v, false);

    leaf->type = "string";
    leaf->example_type = NULL;
    return leaf;
}

BodyNode *body_node_file(void)
{
    BodyNode *leaf = node_new(NODE_LEAF);

    leaf->type = "file";
    return leaf;
}

static BodyNode *leaf_of(const char *type)
{
    BodyNode *leaf = node_new(NODE_LEAF);

    leaf->type = type;
    return leaf;
}

BodyNode *body_node_bytes(void) { return leaf_of("bytes"); }
BodyNode *body_node_string(void) { return leaf_of("string"); }
BodyNode *body_node_digits(void) { return leaf_of("number"); }

/* The member of the leaf's unknowns once one of them, read from `member`, is added: the one they share. */
static void member_join(BodyNode *leaf, const char *member)
{
    bool first = true;

    for (int i = 0; i < leaf->spans.n - 1; i++) first &= leaf->spans.s[i].shape == NULL;
    if (first) {
        leaf->member = member ? copy_n(member, strlen(member)) : NULL;
    } else if (leaf->member && (!member || strcmp(leaf->member, member))) {
        free(leaf->member);
        leaf->member = NULL;
    }
}

void body_node_run_add(BodyNode *leaf, const uint8_t *bytes, size_t len, const BodyUnknown *u)
{
    char *text = NULL;
    Span *s;

    DCHECK(leaf->kind == NODE_LEAF, "a run of bytes was added to a node that holds others");
    DCHECK(u || bytes, "bytes of the page's own were stated with none");
    if (len == 0) return;
    if (bytes && !strcmp(leaf->type, "bytes")) {
        const size_t cap = JS_Base64EncodedSize(len) + 1;

        text = reclaim_malloc(cap);
        CHECK(text, "body node: OOM encoding a request body's bytes");
        text[JS_Base64Encode(text, cap, bytes, len)] = 0;
    } else if (bytes) {
        text = copy_n((const char *)bytes, len);
        DCHECK(strlen(text) == len, "a run of a text leaf holds a NUL");
    }
    span_add(&leaf->spans, text, u ? copy_n(u->shape, strlen(u->shape)) : NULL,
             u && u->root ? copy_n(u->root, strlen(u->root)) : NULL);
    s = &leaf->spans.s[leaf->spans.n - 1];
    s->length = len;
    if (u && u->ident) s->gates = gates_read(u->ident);
    if (u) member_join(leaf, u->member);
}

void body_node_packed(BodyNode *leaf, char *numbers)
{
    DCHECK(leaf->kind == NODE_LEAF && !strcmp(leaf->type, "bytes") && !leaf->packed,
           "a packed list was stated on no leaf of bytes, or twice");
    leaf->packed = numbers;
}

bool body_node_container(const BodyNode *node) { return node->kind != NODE_LEAF; }

void body_node_may_be_text(BodyNode *leaf, const uint8_t *text, size_t len)
{
    DCHECK(leaf->kind == NODE_LEAF && !strcmp(leaf->type, "bytes") && !leaf->may_be_text,
           "a text was stated as what bytes may be on no leaf of them, or twice");
    leaf->may_be_text = copy_n((const char *)text, len);
}

const char *body_node_name(const BodyNode *node, int i)
{
    return (node->kind == NODE_OBJECT || node->kind == NODE_FIELDS) && i < node->n ? node->m[i].name : NULL;
}

const BodyNode *body_node_item(const BodyNode *node, int i)
{
    return node->kind != NODE_LEAF && i < node->n ? node->m[i].value : NULL;
}

const BodyNode *body_node_message_of(const BodyNode *node)
{
    if (node->kind == NODE_FRAMES && node->n) node = node->m[0].value;
    return node->kind == NODE_MESSAGE ? node : NULL;
}

uint32_t body_node_number(const BodyNode *message, int i)
{
    DCHECK(message->kind == NODE_MESSAGE, "a field number was asked of a node that is no message");
    return i < message->n ? message->m[i].number : 0;
}

const BodyNode *body_node_get(const BodyNode *node, const char *name)
{
    if (node->kind != NODE_OBJECT && node->kind != NODE_FIELDS) return NULL;
    for (int i = node->n; i-- > 0; )
        if (node->m[i].name_spans.n == 0 && node->m[i].name && !strcmp(node->m[i].name, name)) return node->m[i].value;
    return NULL;
}

const char *body_node_known(const BodyNode *node)
{
    return node->kind == NODE_LEAF && !strcmp(node->type, "string") && node->spans.n == 1 && !node->spans.s[0].shape
               ? node->spans.s[0].text : NULL;
}

void body_node_control(BodyNode *leaf, const BodyControl *c)
{
    JsonBuf b = { 0 };

    DCHECK(leaf->kind == NODE_LEAF && leaf->control == NULL, "a form control's constraints were stated on a node that "
                                                             "is no leaf, or twice");
    if (c->input_type) { json_buf_key(&b, "inputType"); json_buf_str(&b, c->input_type); }
    if (c->pattern) { key_sep(&b); json_buf_key(&b, "pattern"); json_buf_str(&b, c->pattern); }
    if (c->min_length >= 0) { key_sep(&b); json_buf_key(&b, "minLength"); json_buf_printf(&b, "%ld", c->min_length); }
    if (c->max_length >= 0) { key_sep(&b); json_buf_key(&b, "maxLength"); json_buf_printf(&b, "%ld", c->max_length); }
    if (c->required) { key_sep(&b); json_buf_key(&b, "required"); json_buf_raw(&b, "true"); }
    if (c->options) {
        key_sep(&b);
        json_buf_key(&b, "options");
        for (int i = 0; i < c->options; i++) {
            json_buf_raw(&b, i ? ",{" : "[{");
            json_buf_key(&b, "value"); json_buf_str(&b, c->option_values[i]);
            json_buf_raw(&b, ","); json_buf_key(&b, "label"); json_buf_str(&b, c->option_labels[i]);
            json_buf_raw(&b, "}");
        }
        json_buf_raw(&b, "]");
    }
    if (b.n) leaf->control = json_buf_take(&b);
}

static Member *member_add(BodyNode *node, BodyNode *child)
{
    Member *g = realloc(node->m, (size_t)(node->n + 1) * sizeof *g);

    CHECK(g, "body node: OOM adding to a request body's structure");
    node->m = g;
    node->m[node->n] = (Member){ .value = child };
    return &node->m[node->n++];
}

static void member_name(JSContext *ctx, Member *m, JSValueConst name)
{
    if (concolic_is(name)) {
        spans_read(ctx, &m->name_spans, name, false);
        m->name = copy_n(concolic_shape_c(name), strlen(concolic_shape_c(name)));
    } else {
        const char *s = JS_ToCString(ctx, name);

        DCHECK(JS_IsString(name), "a request body's member was named by something that is no String");
        CHECK(s, "body node: OOM reading a member's name");
        m->name = copy_n(s, strlen(s));
        JS_FreeCString(ctx, s);
    }
}

void body_node_push(BodyNode *array, BodyNode *child)
{
    DCHECK(array->kind == NODE_ARRAY, "an unnamed node was added to a container whose members have names");
    member_add(array, child);
}

void body_node_member(JSContext *ctx, BodyNode *object, JSValueConst name, BodyNode *child)
{
    DCHECK(object->kind == NODE_OBJECT, "an object's member was added to another kind of node");
    member_name(ctx, member_add(object, child), name);
}

void body_node_field(JSContext *ctx, BodyNode *fields, JSValueConst name, BodyNode *child, bool submitter,
                     const char *filename, const char *content_type)
{
    Member *m;

    DCHECK(fields->kind == NODE_FIELDS, "a form's entry was added to another kind of node");
    m = member_add(fields, child);
    member_name(ctx, m, name);
    m->submitter = submitter;
    if (filename) m->filename = copy_n(filename, strlen(filename));
    if (content_type) m->content_type = copy_n(content_type, strlen(content_type));
}

void body_node_wire_field(BodyNode *message, uint32_t number, const char *wire, BodyNode *child)
{
    Member *m;

    DCHECK(message->kind == NODE_MESSAGE, "a record was added to a node that is no message");
    m = member_add(message, child);
    m->number = number;
    m->wire = wire;
}

void body_node_frame(BodyNode *frames, uint8_t flags, BodyNode *child)
{
    DCHECK(frames->kind == NODE_FRAMES, "a frame was added to a node that is no list of them");
    member_add(frames, child)->number = flags;
}

/* A leaf's whole text, malloc'd, or NULL where some part of it is an unknown with no example. */
static char *leaf_text(const BodyNode *leaf)
{
    size_t n = 0;
    char *out, *at;

    for (int i = 0; i < leaf->spans.n; i++) {
        if (!leaf->spans.s[i].text) return NULL;
        n += strlen(leaf->spans.s[i].text);
    }
    at = out = reclaim_malloc(n + 1);
    CHECK(out, "body node: OOM reading a leaf's text");
    for (int i = 0; i < leaf->spans.n; i++) {
        size_t k = strlen(leaf->spans.s[i].text);

        memcpy(at, leaf->spans.s[i].text, k);
        at += k;
    }
    *at = 0;
    return out;
}

static bool same_text(const char *a, const char *b) { return a == b || (a && b && !strcmp(a, b)); }

/* Two nodes that stand at one place of their two trees. */
typedef struct { BodyNode *into; const BodyNode *from; } Pair;

static bool same_members(const BodyNode *a, const BodyNode *b)
{
    if (a->kind != b->kind || a->n != b->n || (a->kind == NODE_LEAF && strcmp(a->type, b->type))) return false;
    for (int i = 0; i < a->n; i++)
        if (!same_text(a->m[i].name, b->m[i].name) || a->m[i].submitter != b->m[i].submitter ||
            a->m[i].number != b->m[i].number || !same_text(a->m[i].wire, b->m[i].wire)) return false;
    return true;
}

/* Whether a domain two sightings do not share was dropped from `*into`. */
static bool gates_merge(char **into, const char *from)
{
    if (!*into || same_text(*into, from)) return false;
    free(*into);
    *into = NULL;
    return true;
}

static bool bytes_merge(BodyNode *into, const BodyNode *from)
{
    bool changed = false;

    for (int i = 0; i < into->spans.n; i++)
        changed |= gates_merge(&into->spans.s[i].gates, i < from->spans.n ? from->spans.s[i].gates : NULL);
    return changed;
}

static bool leaf_merge(BodyNode *into, const BodyNode *from)
{
    char *text, *held;
    bool changed = false, known;

    if (!strcmp(into->type, "bytes")) return bytes_merge(into, from);
    text = leaf_text(from);
    held = leaf_text(into);
    known = !text || same_text(text, held);
    for (int i = 0; i < into->n_others && !known; i++) known = !strcmp(into->others[i], text);
    free(held);
    if (!known) {
        char **g = realloc(into->others, (size_t)(into->n_others + 1) * sizeof *g);

        CHECK(g, "body node: OOM recording another sighting's text");
        into->others = g;
        into->others[into->n_others++] = text;
        changed = true;
    } else {
        free(text);
    }
    return gates_merge(&into->gates, from->gates) || changed;
}

bool body_node_merge(BodyNode *into, const BodyNode *from)
{
    Pair *at = NULL;
    int n = 0, cap = 0;
    bool same = true, changed = false;

    if (into == from) return false;
    at = grown(at, n, &cap, sizeof *at);
    at[n++] = (Pair){ into, from };
    /* Every pair, a node before what it holds, and then what the leaves of two alike trees add. */
    for (int i = 0; i < n && same; i++) {
        const Pair p = at[i];

        same = same_members(p.into, p.from);
        for (int k = 0; same && k < p.into->n; k++) {
            at = grown(at, n, &cap, sizeof *at);
            at[n++] = (Pair){ p.into->m[k].value, p.from->m[k].value };
        }
    }
    for (int i = 0; same && i < n; i++)
        if (at[i].into->kind == NODE_LEAF) changed |= leaf_merge(at[i].into, at[i].from);
    free(at);
    return changed;
}

/* `bytes` says the spans are of a leaf of bytes. */
static void spans_json(JsonBuf *b, const Spans *sp, bool bytes)
{
    json_buf_raw(b, "[");
    for (int i = 0; i < sp->n; i++) {
        const Span *s = &sp->s[i];

        json_buf_raw(b, i ? ",{" : "{");
        if (bytes) {
            json_buf_key(b, "length"); json_buf_printf(b, "%zu", s->length);
            if (s->text) { json_buf_raw(b, ","); json_buf_key(b, "base64"); json_buf_str(b, s->text); }
        } else if (s->text) {
            json_buf_key(b, "text"); json_buf_str(b, s->text);
        }
        if (s->shape) {
            if (bytes || s->text) json_buf_raw(b, ",");
            json_buf_key(b, "root");
            if (s->root) json_buf_str(b, s->root); else json_buf_raw(b, "false");
            json_buf_raw(b, ","); json_buf_key(b, "attackerSource");
            json_buf_raw(b, concolic_root_attackers_any(s->root) ? "true" : "false");
            json_buf_raw(b, ","); json_buf_key(b, "shape"); json_buf_str(b, s->shape);
            if (s->gates) {
                json_buf_raw(b, ","); json_buf_key(b, "domain");
                json_buf_raw(b, "{"); json_buf_raw(b, s->gates); json_buf_raw(b, "}");
            }
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

static void leaf_json(JsonBuf *b, const BodyNode *leaf)
{
    if (leaf->example_type) { json_buf_raw(b, ","); json_buf_key(b, "exampleType"); json_buf_str(b, leaf->example_type); }
    json_buf_raw(b, ","); json_buf_key(b, "spans"); spans_json(b, &leaf->spans, !strcmp(leaf->type, "bytes"));
    if (leaf->gates || leaf->control) {
        json_buf_raw(b, ","); json_buf_key(b, "domain"); json_buf_raw(b, "{");
        if (leaf->gates) json_buf_raw(b, leaf->gates);
        if (leaf->gates && leaf->control) json_buf_raw(b, ",");
        if (leaf->control) json_buf_raw(b, leaf->control);
        json_buf_raw(b, "}");
    }
    if (leaf->may_be_text) { json_buf_raw(b, ","); json_buf_key(b, "text"); json_buf_str(b, leaf->may_be_text); }
    if (leaf->packed) {
        json_buf_raw(b, ","); json_buf_key(b, "packed");
        json_buf_raw(b, "["); json_buf_raw(b, leaf->packed); json_buf_raw(b, "]");
    }
    if (leaf->n_others) {
        json_buf_raw(b, ","); json_buf_key(b, "others");
        for (int i = 0; i < leaf->n_others; i++) { json_buf_raw(b, i ? "," : "["); json_buf_str(b, leaf->others[i]); }
        json_buf_raw(b, "]");
    }
}

/* One node, which stands at `m` in a container of kind `in`, or is the body's own where `m` is NULL. */
static void node_json(JsonBuf *b, const BodyNode *node, const Member *m, NodeKind in)
{
    static const char *const CONTAINER[] = { [NODE_OBJECT] = "object", [NODE_ARRAY] = "array", [NODE_FIELDS] = "fields",
                                             [NODE_MESSAGE] = "message", [NODE_FRAMES] = "frames" };

    json_buf_raw(b, "{");
    if (m && m->name) {
        json_buf_key(b, "name"); json_buf_str(b, m->name); json_buf_raw(b, ",");
        if (m->name_spans.n) { json_buf_key(b, "nameSpans"); spans_json(b, &m->name_spans, false); json_buf_raw(b, ","); }
    }
    if (m && m->wire) {
        json_buf_key(b, "field"); json_buf_printf(b, "%u", m->number); json_buf_raw(b, ",");
        json_buf_key(b, "wire"); json_buf_str(b, m->wire); json_buf_raw(b, ",");
    } else if (m && in == NODE_FRAMES) {
        json_buf_key(b, "flags"); json_buf_printf(b, "%u", m->number); json_buf_raw(b, ",");
    }
    json_buf_key(b, "type"); json_buf_str(b, node->kind == NODE_LEAF ? node->type : CONTAINER[node->kind]);
    if (node->kind == NODE_LEAF) {
        leaf_json(b, node);
        if (m && !m->name && node->member) {
            json_buf_raw(b, ","); json_buf_key(b, "member"); json_buf_str(b, node->member);
        }
    } else {
        json_buf_raw(b, ","); json_buf_key(b, "members"); json_buf_printf(b, "%d", node->n);
    }
    if (m && m->submitter) { json_buf_raw(b, ","); json_buf_key(b, "submitter"); json_buf_raw(b, "true"); }
    if (m && m->filename) { json_buf_raw(b, ","); json_buf_key(b, "filename"); json_buf_str(b, m->filename); }
    if (m && m->content_type) { json_buf_raw(b, ","); json_buf_key(b, "contentType"); json_buf_str(b, m->content_type); }
    json_buf_raw(b, "}");
}

/* A container whose members are being written, and how many of them have been. */
typedef struct { const BodyNode *node; int i; } Level;

void body_node_json(JsonBuf *b, BodyEncoding encoding, const BodyNode *node)
{
    static const char *const NAME[] = { NULL, "json", "form", "multipart", "text", "bytes", "protobuf", "grpc", "grpc-text" };
    Level *open = NULL;
    int n = 0, cap = 0;

    CHECK(encoding > BODY_ENCODING_UNSTATED && encoding <= BODY_ENCODING_GRPC_TEXT,
          "a request body's structure was emitted with no encoding stated");
    json_buf_raw(b, "{"); json_buf_key(b, "encoding"); json_buf_str(b, NAME[encoding]);
    json_buf_raw(b, ","); json_buf_key(b, "nodes"); json_buf_raw(b, "[");
    node_json(b, node, NULL, NODE_LEAF);
    open = grown(open, n, &cap, sizeof *open);
    open[n++] = (Level){ node, 0 };
    while (n > 0) {
        Level *top = &open[n - 1];
        const Member *m;

        if (top->i == top->node->n) { n--; continue; }
        m = &top->node->m[top->i++];
        json_buf_raw(b, ",");
        node_json(b, m->value, m, top->node->kind);
        open = grown(open, n, &cap, sizeof *open);
        open[n++] = (Level){ m->value, 0 };
    }
    free(open);
    json_buf_raw(b, "]}");
}
