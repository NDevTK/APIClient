/* A request body's structure on an endpoint record. See body_node.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/body_node.h"
#include "solver/concolic.h"
#include "solver/reclaim.h"

typedef enum { NODE_OBJECT, NODE_ARRAY, NODE_FIELDS, NODE_LEAF } NodeKind;

/* Part of a leaf's or a name's text: `root` is NULL for the page's own bytes, `text` NULL for an unknown with no
   example. Owned. */
typedef struct { char *text, *root; bool unknown; } Span;
typedef struct { Span *s; int n; } Spans;

typedef struct {
    char *name;             /* NULL for an array's item */
    Spans name_spans;       /* empty for a name that is one determined string */
    BodyNode *value;
    bool submitter;
    char *filename, *content_type;
} Member;

struct BodyNode {
    int refs;
    NodeKind kind;
    Member *m; int n;       /* a container's */
    const char *type;       /* a leaf's, static */
    Spans spans;
    char *gates;            /* `"key":value,…` the composing path proved of the leaf's unknown, NULL for none */
    char *control;          /* the same of the form control the value is held in */
    char **others; int n_others;
};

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

BodyNode *body_node_ref(BodyNode *node)
{
    node->refs++;
    return node;
}

static void spans_release(Spans *sp)
{
    for (int i = 0; i < sp->n; i++) { free(sp->s[i].text); free(sp->s[i].root); }
    free(sp->s);
    *sp = (Spans){ 0 };
}

void body_node_free(BodyNode *node)
{
    if (!node || --node->refs > 0) return;
    for (int i = 0; i < node->n; i++) {
        free(node->m[i].name);
        spans_release(&node->m[i].name_spans);
        body_node_free(node->m[i].value);
        free(node->m[i].filename);
        free(node->m[i].content_type);
    }
    free(node->m);
    spans_release(&node->spans);
    free(node->gates);
    free(node->control);
    for (int i = 0; i < node->n_others; i++) free(node->others[i]);
    free(node->others);
    free(node);
}

static char *copy_n(const char *s, size_t n)
{
    char *out = reclaim_strndup(s, n);

    CHECK(out, "body node: OOM copying a request body's text");
    return out;
}

/* `text` and `root` are taken. */
static void span_add(Spans *sp, char *text, char *root, bool unknown)
{
    Span *g = realloc(sp->s, (size_t)(sp->n + 1) * sizeof *g);

    CHECK(g, "body node: OOM recording a request body's text");
    sp->s = g;
    sp->s[sp->n++] = (Span){ text, root, unknown };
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
            span_add(sp, copy_n(spell + i, j - i), NULL, false);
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
        span_add(sp, text, concolic_shape_root(v, i, j), true);
        i = j;
    }
}

/* The spans of `v`, a primitive or an unknown. */
static void spans_read(JSContext *ctx, Spans *sp, JSValueConst v)
{
    const char *s;

    if (concolic_is(v)) {
        unsigned char *mask;
        char *spell = concolic_shape_spell(v, &mask);
        JSValue exv = concolic_example_present(v) ? concolic_example_string(ctx, v) : JS_UNDEFINED;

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
    span_add(sp, copy_n(s, strlen(s)), NULL, false);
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

/* The JSON type of an unknown, where its type facet leaves one. */
static const char *unknown_type(JSValueConst v)
{
    const char *src = concolic_src_c(v);

    switch (src ? concolic_types(src) : 0) {
    case CONCOLIC_TYF_STRING: return "string";
    case CONCOLIC_TYF_NUMBER: return "number";
    case CONCOLIC_TYF_BOOLEAN: return "boolean";
    case CONCOLIC_TYF_NULL: return "null";
    default: return "unknown";
    }
}

BodyNode *body_node_leaf(JSContext *ctx, JSValueConst v)
{
    BodyNode *leaf = node_new(NODE_LEAF);

    DCHECK(concolic_is(v) || !JS_IsObject(v), "a request body's leaf was built over an object, whose members are nodes "
                                              "of their own");
    leaf->type = concolic_is(v) ? unknown_type(v) : JS_IsNumber(v) ? "number" : JS_IsBool(v) ? "boolean"
               : JS_IsNull(v) ? "null" : "string";
    spans_read(ctx, &leaf->spans, v);
    if (concolic_is(v)) {
        const char *ident = concolic_ident_c(v);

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

BodyNode *body_node_file(void)
{
    BodyNode *leaf = node_new(NODE_LEAF);

    leaf->type = "file";
    return leaf;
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
        spans_read(ctx, &m->name_spans, name);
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

static bool same_structure(const BodyNode *a, const BodyNode *b)
{
    if (a->kind != b->kind || a->n != b->n || (a->kind == NODE_LEAF && strcmp(a->type, b->type))) return false;
    for (int i = 0; i < a->n; i++)
        if (!same_text(a->m[i].name, b->m[i].name) || a->m[i].submitter != b->m[i].submitter ||
            !same_structure(a->m[i].value, b->m[i].value))
            return false;
    return true;
}

static bool leaf_merge(BodyNode *into, const BodyNode *from)
{
    char *text = leaf_text(from), *held = leaf_text(into);
    bool changed = false, known = !text || same_text(text, held);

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
    if (into->gates && !same_text(into->gates, from->gates)) {
        free(into->gates);
        into->gates = NULL;
        changed = true;
    }
    return changed;
}

static bool merge_same(BodyNode *into, const BodyNode *from)
{
    bool changed = into->kind == NODE_LEAF && leaf_merge(into, from);

    for (int i = 0; i < into->n; i++) changed |= merge_same(into->m[i].value, from->m[i].value);
    return changed;
}

bool body_node_merge(BodyNode *into, const BodyNode *from)
{
    return into != from && same_structure(into, from) && merge_same(into, from);
}

static void spans_json(JsonBuf *b, const Spans *sp)
{
    json_buf_raw(b, "[");
    for (int i = 0; i < sp->n; i++) {
        const Span *s = &sp->s[i];

        json_buf_raw(b, i ? ",{" : "{");
        if (s->text) { json_buf_key(b, "text"); json_buf_str(b, s->text); }
        if (s->unknown) {
            if (s->text) json_buf_raw(b, ",");
            json_buf_key(b, "root");
            if (s->root) json_buf_str(b, s->root); else json_buf_raw(b, "false");
            json_buf_raw(b, ","); json_buf_key(b, "attackerSource");
            json_buf_raw(b, concolic_root_delivered_any(s->root) ? "true" : "false");
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

static void node_json(JsonBuf *b, const BodyNode *node);

static void members_json(JsonBuf *b, const BodyNode *node)
{
    json_buf_raw(b, "[");
    for (int i = 0; i < node->n; i++) {
        const Member *m = &node->m[i];

        if (i) json_buf_raw(b, ",");
        if (node->kind == NODE_ARRAY) {
            node_json(b, m->value);
            continue;
        }
        json_buf_raw(b, "{"); json_buf_key(b, "name"); json_buf_str(b, m->name);
        if (m->name_spans.n) { json_buf_raw(b, ","); json_buf_key(b, "nameSpans"); spans_json(b, &m->name_spans); }
        json_buf_raw(b, ","); json_buf_key(b, "value"); node_json(b, m->value);
        if (m->submitter) { json_buf_raw(b, ","); json_buf_key(b, "submitter"); json_buf_raw(b, "true"); }
        if (m->filename) { json_buf_raw(b, ","); json_buf_key(b, "filename"); json_buf_str(b, m->filename); }
        if (m->content_type) { json_buf_raw(b, ","); json_buf_key(b, "contentType"); json_buf_str(b, m->content_type); }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

static void node_json(JsonBuf *b, const BodyNode *node)
{
    json_buf_raw(b, "{");
    json_buf_key(b, "type");
    switch (node->kind) {
    case NODE_OBJECT: json_buf_str(b, "object"); json_buf_raw(b, ","); json_buf_key(b, "members"); break;
    case NODE_ARRAY: json_buf_str(b, "array"); json_buf_raw(b, ","); json_buf_key(b, "items"); break;
    case NODE_FIELDS: json_buf_str(b, "fields"); json_buf_raw(b, ","); json_buf_key(b, "fields"); break;
    case NODE_LEAF: json_buf_str(b, node->type); json_buf_raw(b, ","); json_buf_key(b, "spans"); break;
    }
    if (node->kind != NODE_LEAF) {
        members_json(b, node);
        json_buf_raw(b, "}");
        return;
    }
    spans_json(b, &node->spans);
    if (node->gates || node->control) {
        json_buf_raw(b, ","); json_buf_key(b, "domain"); json_buf_raw(b, "{");
        if (node->gates) json_buf_raw(b, node->gates);
        if (node->gates && node->control) json_buf_raw(b, ",");
        if (node->control) json_buf_raw(b, node->control);
        json_buf_raw(b, "}");
    }
    if (node->n_others) {
        json_buf_raw(b, ","); json_buf_key(b, "others");
        for (int i = 0; i < node->n_others; i++) { json_buf_raw(b, i ? "," : "["); json_buf_str(b, node->others[i]); }
        json_buf_raw(b, "]");
    }
    json_buf_raw(b, "}");
}

void body_node_json(JsonBuf *b, BodyEncoding encoding, const BodyNode *node)
{
    static const char *const NAME[] = { NULL, "json", "form", "multipart", "text", "bytes" };

    CHECK(encoding > BODY_ENCODING_UNSTATED && encoding <= BODY_ENCODING_BYTES,
          "a request body's structure was emitted with no encoding stated");
    json_buf_raw(b, "{"); json_buf_key(b, "encoding"); json_buf_str(b, NAME[encoding]);
    json_buf_raw(b, ","); json_buf_key(b, "value"); node_json(b, node);
    json_buf_raw(b, "}");
}
