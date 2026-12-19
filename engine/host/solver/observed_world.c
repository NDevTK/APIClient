/* See observed_world.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_free: document_title's allocator */
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/mutation_record.h"
#include "core/url/url.h"
#include "solver/observed_world.h"

/* One kind's count: Chrome's capture keys a record by its type, its target's name and, for an attribute, the
   attribute's local name (chrome_observe.cjs's kindOf). Open addressing over `g_kinds`; a NULL key is an empty slot. */
typedef struct {
    char *key;
    long n;
} KindCount;

static lxb_dom_node_t *g_top;           /* the top-level document the log is about, or NULL */
static KindCount *g_kinds;
static size_t g_kinds_cap, g_kinds_n;
static long g_total;
static JsonBuf g_head;                  /* the first OBSERVED_WORLD_HEAD_RECORDS records, comma-separated objects */
static int g_head_n;
static char *g_values;                  /* the last read-back's object, owned, or NULL before the first */
static const char *g_values_at;
static const lxb_dom_node_t *g_noted_target;
static int g_noted_type = -1;

static const char *const TYPE_NAME[] = { [MR_TYPE_ATTRIBUTES] = "attributes",
                                         [MR_TYPE_CHARACTER_DATA] = "characterData",
                                         [MR_TYPE_CHILD_LIST] = "childList" };

void observed_world_begin(lxb_dom_document_t *top)
{
    DCHECK(top != NULL && g_top == NULL, "the person's world stated its top-level document twice, or stated none");
    g_top = lxb_dom_interface_node(top);
    DCHECK(g_top->first_child == NULL,
           "the person's world stated its top-level document after a node was inserted, so the log misses the "
           "records an observer registered at the document's creation receives");
}

void observed_world_end(void)
{
    for (size_t i = 0; i < g_kinds_cap; i++) free(g_kinds[i].key);
    free(g_kinds);
    g_kinds = NULL;
    g_kinds_cap = g_kinds_n = 0;
    g_total = 0;
    json_buf_free(&g_head);
    g_head = (JsonBuf){ 0 };
    g_head_n = 0;
    free(g_values);
    g_values = NULL;
    g_values_at = NULL;
    g_noted_target = NULL;
    g_noted_type = -1;
    g_top = NULL;
}

bool observed_world_logs(const lxb_dom_node_t *target)
{
    const lxb_dom_node_t *n = target;

    if (!g_top || !target) return false;
    while (n->parent) n = n->parent;
    return n == g_top;
}

/* Chrome's capture's name for a node: an element's local name and `#id` where its id is not empty, any other node's
   nodeName (chrome_observe.cjs's name). Appended to `b` raw: the caller quotes. */
static void node_name(JsonBuf *b, const lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *s;

    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_element_t *el = lxb_dom_interface_element((lxb_dom_node_t *)n);

        s = lxb_dom_element_local_name(el, &len);
        json_buf_raw_n(b, (const char *)s, len);
        s = lxb_dom_element_id(el, &len);
        if (s && len) {
            json_buf_raw(b, "#");
            json_buf_raw_n(b, (const char *)s, len);
        }
        return;
    }
    s = lxb_dom_node_name((lxb_dom_node_t *)n, &len);
    if (s) json_buf_raw_n(b, (const char *)s, len);
}

/* `n` bytes of DOM text as one JSON string value: text a page wrote may hold U+0000, which json_buf_str_n does not
   take, so each one is written as its escape. */
static void text_json(JsonBuf *b, const char *s, size_t n)
{
    json_buf_raw(b, "\"");
    for (const char *end = s + n; s < end;) {
        const char *nul = memchr(s, 0, (size_t)(end - s));
        size_t run = (size_t)((nul ? nul : end) - s);

        json_buf_str_body(b, s, run);
        s += run;
        if (nul) { json_buf_raw(b, "\\u0000"); s++; }
    }
    json_buf_raw(b, "\"");
}

/* `n`'s name as one JSON string value. */
static void node_name_json(JsonBuf *b, const lxb_dom_node_t *n)
{
    JsonBuf raw = { 0 };
    size_t len;
    char *s;

    node_name(&raw, n);
    len = raw.n;
    s = json_buf_take(&raw);
    CHECK(s != NULL, "a mutation record's node name could not be allocated");
    text_json(b, s, len);
    free(s);
}

static uint64_t kind_hash(const char *s)
{
    uint64_t h = 14695981039346656037ull;

    for (; *s; s++) h = (h ^ (uint8_t)*s) * 1099511628211ull;
    return h;
}

/* Counts one record of kind `key`, OWNED: kept as the slot's key when the kind is new, freed when it is not. */
static void kind_count(char *key)
{
    size_t i;

    if (2 * (g_kinds_n + 1) > g_kinds_cap) {
        size_t cap = g_kinds_cap ? 2 * g_kinds_cap : 64;
        KindCount *t = calloc(cap, sizeof *t);

        CHECK(t != NULL, "the observed world's mutation kinds could not grow");
        for (size_t j = 0; j < g_kinds_cap; j++) {
            if (!g_kinds[j].key) continue;
            for (i = kind_hash(g_kinds[j].key) & (cap - 1); t[i].key; i = (i + 1) & (cap - 1)) {}
            t[i] = g_kinds[j];
        }
        free(g_kinds);
        g_kinds = t;
        g_kinds_cap = cap;
    }
    for (i = kind_hash(key) & (g_kinds_cap - 1); g_kinds[i].key; i = (i + 1) & (g_kinds_cap - 1)) {
        if (!strcmp(g_kinds[i].key, key)) {
            g_kinds[i].n++;
            free(key);
            return;
        }
    }
    g_kinds[i].key = key;
    g_kinds[i].n = 1;
    g_kinds_n++;
}

static void node_list_json(JsonBuf *b, const lxb_dom_node_t *const *nodes, size_t n)
{
    json_buf_raw(b, "[");
    for (size_t i = 0; i < n && i < OBSERVED_WORLD_RECORD_NODES; i++) {
        if (i) json_buf_raw(b, ",");
        node_name_json(b, nodes[i]);
    }
    json_buf_raw(b, "]");
}

void observed_world_mutation(int type, const lxb_dom_node_t *target, const char *attr,
                             const lxb_dom_node_t *const *added, size_t n_added,
                             const lxb_dom_node_t *const *removed, size_t n_removed)
{
    JsonBuf kind = { 0 };
    char *key;

    DCHECK(type == MR_TYPE_ATTRIBUTES || type == MR_TYPE_CHARACTER_DATA || type == MR_TYPE_CHILD_LIST,
           "a mutation record of no type DOM §4.3.2 names reached the observed world's log");
    DCHECK((attr != NULL) == (type == MR_TYPE_ATTRIBUTES),
           "a mutation record names an attribute exactly when it is of type attributes (DOM §4.3.3)");
    if (!observed_world_logs(target)) return;
    g_noted_target = target;
    g_noted_type = type;
    g_total++;
    json_buf_raw(&kind, TYPE_NAME[type]);
    json_buf_raw(&kind, " ");
    node_name(&kind, target);
    if (attr) {
        json_buf_raw(&kind, " @");
        json_buf_raw(&kind, attr);
    }
    key = json_buf_take(&kind);
    CHECK(key != NULL, "a mutation record's kind could not be allocated");
    if (g_head_n < OBSERVED_WORLD_HEAD_RECORDS) {
        if (g_head_n++) json_buf_raw(&g_head, ",");
        json_buf_raw(&g_head, "{");
        json_buf_key(&g_head, "type"); json_buf_str(&g_head, TYPE_NAME[type]);
        json_buf_raw(&g_head, ","); json_buf_key(&g_head, "target"); node_name_json(&g_head, target);
        json_buf_raw(&g_head, ","); json_buf_key(&g_head, "attribute");
        if (attr) json_buf_str(&g_head, attr); else json_buf_raw(&g_head, "null");
        json_buf_raw(&g_head, ","); json_buf_key(&g_head, "added"); node_list_json(&g_head, added, n_added);
        json_buf_raw(&g_head, ","); json_buf_key(&g_head, "removed"); node_list_json(&g_head, removed, n_removed);
        json_buf_raw(&g_head, "}");
    }
    kind_count(key);
}

size_t observed_world_between(const lxb_dom_node_t *parent, const lxb_dom_node_t *prev, const lxb_dom_node_t *next,
                              const lxb_dom_node_t **out)
{
    const lxb_dom_node_t *n = prev ? prev->next : parent->first_child;
    size_t count = 0;

    DCHECK(prev == NULL || prev->parent == parent, "a record's previousSibling is not a child of its target");
    for (; n != next; n = n->next) {
        DCHECK(n != NULL, "a record's nextSibling does not follow its previousSibling among its target's children");
        if (count < OBSERVED_WORLD_RECORD_NODES) out[count] = n;
        count++;
    }
    return count;
}

void observed_world_check_noted(int type, const lxb_dom_node_t *target, const char *file, int line)
{
    if (!observed_world_logs(target)) return;
    DCHECKF(g_noted_target == target && g_noted_type == type,
            "%s:%d queued a %s record for a node of the person's top-level document that the observed world's log "
            "was not handed (last noted: type %d) — call observed_world_mutation at that site before queueing",
            file, line, TYPE_NAME[type], g_noted_type);
    g_noted_target = NULL;
    g_noted_type = -1;
}

/* HTML §2.6.1's reflection of a URL content attribute, as `script.src` and `iframe.src` answer: the attribute parsed
   against the document base URL, serialized, or its own value where parsing fails, and the empty string where it is
   absent. */
static void url_attr_json(JsonBuf *b, lxb_dom_element_t *el, const UrlRecord *base)
{
    size_t len = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"src", 3, &len);
    UrlRecord rec;
    char *abs = NULL;

    if (!v) { json_buf_str(b, ""); return; }
    url_record_init(&rec);
    if (url_parse(&rec, (const char *)v, len, base)) abs = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    if (abs) { json_buf_str(b, abs); free(abs); }
    else text_json(b, (const char *)v, len);
}

static bool local_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *s = lxb_dom_element_local_name(el, &len);

    return s && len == strlen(name) && !memcmp(s, name, len);
}

void observed_world_read_back(const char *at)
{
    JsonBuf b = { 0 }, scripts = { 0 }, frames = { 0 };
    const lxb_dom_document_t *doc;
    const char *base_url;
    UrlRecord base;
    bool have_base;
    long elements = 0, inline_scripts = 0;
    int n_scripts = 0, n_frames = 0;
    size_t title_n = 0;
    char *title;

    if (!g_top) return;
    doc = lxb_dom_interface_document(g_top);
    base_url = document_base_url_of(doc);
    url_record_init(&base);
    have_base = base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    /* The tree in order, as getElementsByTagName("*") and querySelectorAll answer: no shadow tree, no template
       contents. */
    for (lxb_dom_node_t *n = g_top->first_child; n;) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            lxb_dom_element_t *el = lxb_dom_interface_element(n);

            elements++;
            if (local_is(el, "script")) {
                size_t len;

                if (lxb_dom_element_get_attribute(el, (const lxb_char_t *)"src", 3, &len)) {
                    if (n_scripts++) json_buf_raw(&scripts, ",");
                    url_attr_json(&scripts, el, have_base ? &base : NULL);
                } else inline_scripts++;
            } else if (local_is(el, "iframe")) {
                if (n_frames++) json_buf_raw(&frames, ",");
                url_attr_json(&frames, el, have_base ? &base : NULL);
            }
        }
        if (n->first_child) { n = n->first_child; continue; }
        while (n && !n->next && n != g_top) n = n->parent;
        n = (n && n != g_top) ? n->next : NULL;
    }
    url_record_free(&base);
    title = document_title(g_top, &title_n);
    json_buf_raw(&b, "{");
    json_buf_key(&b, "title"); text_json(&b, title, title_n);
    lexbor_free(title);
    DCHECK(document_url_of(doc) != NULL, "the person's top-level document has no URL to read back");
    json_buf_raw(&b, ","); json_buf_key(&b, "location"); json_buf_str(&b, document_url_of(doc));
    json_buf_raw(&b, ","); json_buf_key(&b, "readyState"); json_buf_str(&b, document_readiness_of(g_top));
    json_buf_raw(&b, ","); json_buf_key(&b, "elements"); json_buf_printf(&b, "%ld", elements);
    json_buf_raw(&b, ","); json_buf_key(&b, "scriptSrc"); json_buf_raw(&b, "[");
    json_buf_splice(&b, &scripts);
    json_buf_raw(&b, "],"); json_buf_key(&b, "inlineScripts"); json_buf_printf(&b, "%ld", inline_scripts);
    json_buf_raw(&b, ","); json_buf_key(&b, "frames"); json_buf_raw(&b, "[");
    json_buf_splice(&b, &frames);
    json_buf_raw(&b, "]}");
    free(g_values);
    g_values = json_buf_take(&b);
    CHECK(g_values != NULL, "the observed world's read-back could not be allocated");
    g_values_at = at;
}

int observed_world_json(JsonBuf *b)
{
    bool first = true;

    if (!g_top) { json_buf_raw(b, "null"); return !b->lost; }
    json_buf_raw(b, "{");
    json_buf_key(b, "mutations");
    json_buf_raw(b, "{");
    json_buf_key(b, "total"); json_buf_printf(b, "%ld", g_total);
    json_buf_raw(b, ","); json_buf_key(b, "counts"); json_buf_raw(b, "{");
    for (size_t i = 0; i < g_kinds_cap; i++) {
        if (!g_kinds[i].key) continue;
        if (!first) json_buf_raw(b, ",");
        first = false;
        text_json(b, g_kinds[i].key, strlen(g_kinds[i].key));
        json_buf_printf(b, ":%ld", g_kinds[i].n);
    }
    json_buf_raw(b, "},"); json_buf_key(b, "head"); json_buf_raw(b, "[");
    json_buf_append(b, &g_head, 0);
    json_buf_raw(b, "]},");
    json_buf_key(b, "values"); json_buf_raw(b, g_values ? g_values : "null");
    json_buf_raw(b, ","); json_buf_key(b, "valuesAt");
    if (g_values_at) json_buf_str(b, g_values_at); else json_buf_raw(b, "null");
    json_buf_raw(b, "}");
    return !b->lost;
}
