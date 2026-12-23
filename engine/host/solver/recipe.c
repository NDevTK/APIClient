/* solver/recipe.c — the one recipe format's values, canonical writer and reader. See recipe.h for the grammar. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "core/crypto/secure_hash.h"
#include "core/dom/creation_name.h"
#include "check.h"
#include "solver/recipe.h"
#include "solver/reclaim.h"
#include "solver/reply_record.h"   /* reply_grants_well_formed, the grammar of an `R` entry's grants */
#include "solver/solve.h"

/* The kinds in recipe order, the one table the writer's order and the reader's refusal both read. */
static const char RECIPE_ORDER[] = { RECIPE_FINDING, RECIPE_PAYLOAD, RECIPE_WRITE, RECIPE_HEAD, RECIPE_LEAD, RECIPE_GATE,
                                     RECIPE_COSOURCE, RECIPE_DELIVERY, RECIPE_SERVE, RECIPE_DRIVE, RECIPE_ACT,
                                     RECIPE_ANSWER, RECIPE_REPLY, RECIPE_ENVIRONMENT };

static int recipe_rank(char kind) {
    for (int i = 0; i < (int)sizeof RECIPE_ORDER; i++)
        if (RECIPE_ORDER[i] == kind) return i;
    return -1;
}

static char *recipe_strdup(const char *s) {
    char *d = reclaim_strdup(s);

    CHECK(d != NULL, "recipe: OOM copying a field");
    return d;
}

/* Grows `*arr` (of `*n` members of `size` bytes) by one zeroed member and answers it. */
static void *recipe_grow(void *arr_p, int *n, size_t size) {
    void **arr = arr_p;
    char *g = realloc(*arr, (size_t)(*n + 1) * size);

    CHECK(g != NULL, "recipe: OOM growing an entry list");
    *arr = g;
    memset(g + (size_t)*n * size, 0, size);
    return g + (size_t)(*n)++ * size;
}

Recipe *recipe_new(void) {
    Recipe *r = reclaim_malloc(sizeof *r);

    CHECK(r != NULL, "recipe: OOM");
    memset(r, 0, sizeof *r);
    return r;
}

static void pieced_free(RecipePieced *v) {
    for (int i = 0; i < v->n; i++) free(v->p[i].lit);
    free(v->p);
    v->p = NULL; v->n = 0;
}

static void act_free(RecipeAct *a) {
    free(a->by); free(a->kind); free(a->doc); free(a->target); free(a->detail); free(a->after); free(a->readiness);
}

void recipe_free(Recipe *r) {
    if (!r) return;
    free(r->sink); free(r->src); free(r->root); free(r->chain); free(r->head);
    pieced_free(&r->payload);
    for (int i = 0; i < r->ngate; i++) { free(r->gate[i].src); free(r->gate[i].val); }
    free(r->gate);
    for (int i = 0; i < r->ncosrc; i++) free(r->cosrc[i]);
    free(r->cosrc);
    for (int i = 0; i < r->ndl; i++) { free(r->dl[i].src); pieced_free(&r->dl[i].val); }
    free(r->dl);
    for (int i = 0; i < r->nserve; i++) { free(r->serve[i].method); free(r->serve[i].url); free(r->serve[i].src); }
    free(r->serve);
    for (int i = 0; i < r->ndrive; i++) free(r->drive[i].doc);
    free(r->drive);
    for (int i = 0; i < r->nact; i++) act_free(&r->act[i]);
    free(r->act);
    for (int i = 0; i < r->nans; i++) free(r->ans[i].key);
    free(r->ans);
    for (int i = 0; i < r->nreply; i++) {
        RecipeReply *p = &r->reply[i];
        free(p->method); free(p->mode); free(p->policy); free(p->referrer); free(p->url); free(p->credentials);
        free(p->text); free(p->type); free(p->sniffed); free(p->urls); free(p->headers); free(p->grants);
    }
    free(r->reply);
    for (int i = 0; i < r->nenv; i++) { free(r->env[i].api); free(r->env[i].value); }
    free(r->env);
    free(r);
}

static void pieced_lit(RecipePieced *v, const char *at, size_t n) {
    RecipePiece *p;

    if (!n) return;
    p = recipe_grow(&v->p, &v->n, sizeof *v->p);
    p->lit = reclaim_malloc(n + 1);
    CHECK(p->lit != NULL, "recipe: OOM copying a piece");
    memcpy(p->lit, at, n);
    p->lit[n] = 0;
    p->len = n;
}

static int witness_marker_at(const char *m) {
    return strspn(m, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS && m[0] != '0' &&
           !strncmp(m + SOLVE_WITNESS_MARKER_DIGITS, WITNESS_TAIL, sizeof WITNESS_TAIL - 1);
}

void recipe_pieced_of(RecipePieced *out, const char *bytes) {
    const size_t h = sizeof WITNESS_HEAD - 1;
    const char *from = bytes, *at = bytes;

    DCHECK(out->n == 0 && bytes != NULL, "a pieced value was composed into a non-empty one, or of no bytes");
    while ((at = strstr(at, WITNESS_HEAD))) {
        if (!witness_marker_at(at + h)) { at += h; continue; }
        pieced_lit(out, from, (size_t)(at + h - from));
        ((RecipePiece *)recipe_grow(&out->p, &out->n, sizeof *out->p))->slot = RECIPE_SLOT_WITNESS;
        from = at = at + h + SOLVE_WITNESS_MARKER_DIGITS;
    }
    pieced_lit(out, from, strlen(from));
}

char *recipe_pieced_fill(const RecipePieced *v, const char *marker) {
    size_t n = 0, at = 0;
    char *out;

    CHECK(strlen(marker) == SOLVE_WITNESS_MARKER_DIGITS && strspn(marker, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS &&
          marker[0] != '0', "a recipe's witness slot was filled with a marker outside the witness class");
    for (int i = 0; i < v->n; i++) n += v->p[i].lit ? v->p[i].len : SOLVE_WITNESS_MARKER_DIGITS;
    out = reclaim_malloc(n + 1);
    CHECK(out != NULL, "recipe: OOM filling a pieced value");
    for (int i = 0; i < v->n; i++) {
        const char *s = v->p[i].lit ? v->p[i].lit : marker;
        size_t k = v->p[i].lit ? v->p[i].len : SOLVE_WITNESS_MARKER_DIGITS;

        DCHECK(v->p[i].lit || v->p[i].slot == RECIPE_SLOT_WITNESS, "a recipe slot of a class with no filler");
        memcpy(out + at, s, k);
        at += k;
    }
    out[at] = 0;
    return out;
}

void recipe_add_gate(Recipe *r, const char *src, const char *val) {
    RecipeGate *g = recipe_grow(&r->gate, &r->ngate, sizeof *r->gate);

    g->src = recipe_strdup(src);
    g->val = recipe_strdup(val);
}

void recipe_add_serve(Recipe *r, const char *method, const char *url, const char *src) {
    RecipeServe *v = recipe_grow(&r->serve, &r->nserve, sizeof *r->serve);

    v->method = recipe_strdup(method);
    v->url = recipe_strdup(url);
    v->src = recipe_strdup(src);
}

void recipe_add_cosource(Recipe *r, const char *src) {
    *(char **)recipe_grow(&r->cosrc, &r->ncosrc, sizeof *r->cosrc) = recipe_strdup(src);
}

void recipe_add_delivery(Recipe *r, const char *src, const char *val) {
    RecipeDelivery *d = recipe_grow(&r->dl, &r->ndl, sizeof *r->dl);

    d->src = recipe_strdup(src);
    recipe_pieced_of(&d->val, val);
}

void recipe_add_drive(Recipe *r, uint64_t locator, const char *doc, bool again) {
    RecipeDrive *d = recipe_grow(&r->drive, &r->ndrive, sizeof *r->drive);

    DCHECK(doc != NULL, "a drive was recorded with no document");
    d->locator = locator;
    d->doc = recipe_strdup(doc);
    d->again = again;
}

static int is_seed_path(const char *s);
static int is_hex(const char *s, size_t n);
static int dec_of(const char *s, long max, long *v);

/* Whether `word` is one of the space-separated words of `list`. */
static int word_in(const char *word, const char *list) {
    size_t n = strlen(word);

    for (const char *p = list; n && (p = strstr(p, word)) != NULL; p += n)
        if ((p == list || p[-1] == ' ') && (p[n] == ' ' || p[n] == 0)) return 1;
    return 0;
}

/* The fields of each act kind's detail (recipe.h's `A` entry), each `name:type`: `n` a JSON number, `u` a
   non-negative integer, `p` a positive integer, `z` a non-zero integer, `b` true or false, `s` a string. A detail
   holds exactly its kind's fields, in any order, since the zone's JSON writer orders members by name and the
   engine's by the act's own order. */
#define ACT_POINTER "clientX:n clientY:n screenX:n screenY:n movementX:n movementY:n button:u buttons:u modifiers:u " \
                    "clicks:u act:p"
static const struct { const char *kind, *fields; } ACT_DETAIL[] = {
    { "move", ACT_POINTER },
    { "press", ACT_POINTER },
    { "release", ACT_POINTER },
    { "pointer-leave", ACT_POINTER },
    { "wheel", "clientX:n clientY:n screenX:n screenY:n deltaX:n deltaY:n modifiers:u" },
    { "key", "pressed:b repeat:b key:s code:s text:s location:u keyCode:u modifiers:u" },
    { "command", "command:s" },
    { "traverse", "delta:z" },
    { "fragment", "url:s" },
    { "navigate", "" },
    { "quit", "" },
    { "resize", "displayCall:p" },
    { "leave", "closed:b" },
    { "view-state", "records:s" },
    { "scroll", "" },
    { "click", "" },
    { "close-request", "" },
    { "activation", "" },
    { "open", "" },
    { "open-page", "address:s sameWindow:b" },
    { "unload-prompt", "confirmed:b" },
};

/* Skips JSON whitespace (RFC 8259 §2 JSON Grammar) at `p`. */
static const char *json_ws(const char *p) {
    while (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r') p++;
    return p;
}

/* The end of the JSON string (RFC 8259 §7 Strings) beginning at `p` (its opening quote), past its closing quote,
   or NULL when it is no string. */
static const char *json_string_end(const char *p) {
    if (*p++ != '"') return NULL;
    for (;;) {
        unsigned char c = (unsigned char)*p++;

        if (c == '"') return p;
        if (c < 0x20) return NULL;
        if (c != '\\') continue;
        c = (unsigned char)*p++;
        if (c == 'u') {
            for (int i = 0; i < 4; i++)
                if (!strchr("0123456789abcdefABCDEF", *p) || !*p++) return NULL;
        } else if (!c || !strchr("\"\\/bfnrt", c)) {
            return NULL;
        }
    }
}

/* The end of the JSON number (RFC 8259 §6 Numbers) beginning at `p`, or NULL; `*integral` whether it has no
   fraction and no exponent. */
static const char *json_number_end(const char *p, int *integral) {
    *integral = 1;
    if (*p == '-') p++;
    if (*p == '0') p++;
    else if (*p >= '1' && *p <= '9') while (*p >= '0' && *p <= '9') p++;
    else return NULL;
    if (*p == '.') {
        *integral = 0;
        if (!(*++p >= '0' && *p <= '9')) return NULL;
        while (*p >= '0' && *p <= '9') p++;
    }
    if (*p == 'e' || *p == 'E') {
        *integral = 0;
        if (*++p == '+' || *p == '-') p++;
        if (!(*p >= '0' && *p <= '9')) return NULL;
        while (*p >= '0' && *p <= '9') p++;
    }
    return p;
}

/* Why `detail` is not a JSON object holding exactly the fields `fields` (ACT_DETAIL's spelling) names, each once, or
   NULL. An integer field holds an integer of its range: `u` and `p` a uint32, `z` an int32. */
static const char *act_detail_refusal(const char *detail, const char *fields) {
    unsigned seen = 0, want = 0;
    const char *p = json_ws(detail);

    for (const char *f = fields; *f; f++) want = *f == ':' ? want << 1 | 1 : want;
    if (*p++ != '{') return "an act's detail is not a JSON object";
    p = json_ws(p);
    while (*p != '}') {
        const char *name = p, *end = json_string_end(p), *f = fields;
        size_t n;
        unsigned bit = 1;
        char type;
        int integral;

        if (seen && *p++ != ',') return "an act's detail is not a JSON object";
        if (seen) {
            p = json_ws(p);
            name = p;
            end = json_string_end(p);
        }
        if (!end) return "an act's detail names a member by no JSON string";
        n = (size_t)(end - name) - 2;
        while (*f) {
            const char *colon = strchr(f, ':');

            if ((size_t)(colon - f) == n && !memcmp(f, name + 1, n)) break;
            f = colon[2] ? colon + 3 : colon + 2;
            bit <<= 1;
        }
        if (!*f) return "an act's detail holds a member its kind does not name";
        if (seen & bit) return "an act's detail holds a member twice";
        seen |= bit;
        type = f[n + 1];
        p = json_ws(end);
        if (*p++ != ':') return "an act's detail is not a JSON object";
        p = json_ws(p);
        if (type == 's') {
            end = json_string_end(p);
        } else if (type == 'b') {
            end = !strncmp(p, "true", 4) ? p + 4 : !strncmp(p, "false", 5) ? p + 5 : NULL;
        } else if ((end = json_number_end(p, &integral)) != NULL && type != 'n') {
            long long v = integral && end - p <= 12 ? strtoll(p, NULL, 10) : -1LL - UINT32_MAX;

            if (type == 'z' ? v == 0 || v < INT32_MIN || v > INT32_MAX : v < (type == 'p') || v > UINT32_MAX)
                return "an act's detail holds a member outside its kind's integer range";
        }
        if (!end) return "an act's detail holds a member of another type than its kind's";
        p = json_ws(end);
    }
    if (*json_ws(p + 1)) return "an act's detail holds text after its object";
    return seen == want ? NULL : "an act's detail lacks a field of its kind";
}

const char *recipe_act_refusal(const RecipeAct *a, int index) {
    long v;

    if (strcmp(a->by, "person") && strcmp(a->by, "tool") && strcmp(a->by, "attacker"))
        return "an act performed by none of the person, the tool and the attacker";
    if (!word_in(a->kind, RECIPE_ACT_KINDS)) return "an act of a kind this format does not name";
    if (!is_seed_path(a->doc)) return "an act's document is not a creation path below the seed document";
    if (strcmp(a->target, "document") && strcmp(a->target, "window") && !element_creation_name_well_formed(a->target))
        return "an act's target is neither the document, the window nor an element's creation name";
    for (size_t i = 0; i < sizeof ACT_DETAIL / sizeof ACT_DETAIL[0]; i++)
        if (!strcmp(ACT_DETAIL[i].kind, a->kind)) {
            const char *why = act_detail_refusal(a->detail, ACT_DETAIL[i].fields);

            if (why) return why;
        }
    if (a->after[0] == 'A') {
        if (a->after[1] != ' ' || !dec_of(a->after + 2, 1L << 30, &v) || v >= index)
            return "an act is due after an act that does not come before it";
    } else if (a->after[0] == 'R') {
        const char *occ = a->after + 2, *method, *url, *body;
        char num[16];
        size_t on;

        if (a->after[1] != ' ' || (on = strcspn(occ, " ")) == 0 || on >= sizeof num || !occ[on])
            return "an act's due reply names no occurrence";
        memcpy(num, occ, on);
        num[on] = 0;
        method = occ + on + 1;
        url = strchr(method, ' ');
        if (!dec_of(num, 1L << 30, &v) || url == NULL || url == method || !url[1] || url[1] == ' ')
            return "an act's due reply is not an occurrence, a method and a URL";
        body = strchr(url + 1, ' ');
        if (body && !is_hex(body + 1, 64)) return "an act's due reply names a request body that is not SHA-256 hex";
    } else if (a->after[0]) {
        return "an act's due point names neither a reply nor an act";
    }
    if (strcmp(a->readiness, "loading") && strcmp(a->readiness, "interactive") && strcmp(a->readiness, "complete"))
        return "an act's readiness is not one of HTML's three";
    return NULL;
}

void recipe_add_act(Recipe *r, const RecipeAct *a) {
    RecipeAct *p = recipe_grow(&r->act, &r->nact, sizeof *r->act);

    p->by = recipe_strdup(a->by); p->kind = recipe_strdup(a->kind); p->doc = recipe_strdup(a->doc);
    p->target = recipe_strdup(a->target); p->detail = recipe_strdup(a->detail); p->after = recipe_strdup(a->after);
    p->readiness = recipe_strdup(a->readiness);
    DCHECK(recipe_act_refusal(p, r->nact - 1) == NULL, "a recorded act is not an `A` entry recipe.h's grammar states");
}

void recipe_drop_drive(Recipe *r, int i) {
    DCHECKF(i >= 0 && i < r->ndrive, "drive %d of a recipe that states %d was left out", i, r->ndrive);
    /* The next event of a listener whose first is left out is its first. */
    for (int k = i + 1; k < r->ndrive && !r->drive[i].again; k++)
        if (r->drive[k].locator == r->drive[i].locator && !strcmp(r->drive[k].doc, r->drive[i].doc)) {
            r->drive[k].again = false;
            break;
        }
    free(r->drive[i].doc);
    memmove(r->drive + i, r->drive + i + 1, (size_t)(--r->ndrive - i) * sizeof *r->drive);
}

void recipe_drop_act(Recipe *r, int i) {
    DCHECKF(i >= 0 && i < r->nact, "act %d of a recipe that states %d was left out", i, r->nact);
    for (int k = i + 1; k < r->nact; k++) {
        RecipeAct *a = &r->act[k];
        char after[32];
        long due;

        if (a->after[0] != 'A' || (due = strtol(a->after + 2, NULL, 10)) < i) continue;
        snprintf(after, sizeof after, "A %ld", due - 1);
        free(a->after);
        a->after = recipe_strdup(due == i ? r->act[i].after : after);
    }
    act_free(&r->act[i]);
    memmove(r->act + i, r->act + i + 1, (size_t)(--r->nact - i) * sizeof *r->act);
}

void recipe_set_write(Recipe *r, int frames, uint64_t path, uint32_t end) {
    DCHECK(frames > 0, "a sink write was recorded at host time, which no page frame names");
    DCHECK(r->write.frames == 0, "a recipe was given a second sink write");
    r->write = (RecipeWrite){ frames, path, end };
}

void recipe_add_answer(Recipe *r, const char *key, int arm) {
    RecipeAnswer *a = recipe_grow(&r->ans, &r->nans, sizeof *r->ans);

    DCHECK(key && *key && (arm == 0 || arm == 1), "a forced arm was recorded with no question or no arm");
    a->key = recipe_strdup(key);
    a->arm = arm;
}

void recipe_add_reply(Recipe *r, const RecipeReply *rep) {
    RecipeReply *p = recipe_grow(&r->reply, &r->nreply, sizeof *r->reply);

    *p = *rep;
    p->method = recipe_strdup(rep->method); p->mode = recipe_strdup(rep->mode);
    p->policy = recipe_strdup(rep->policy); p->referrer = recipe_strdup(rep->referrer);
    p->url = recipe_strdup(rep->url); p->credentials = recipe_strdup(rep->credentials);
    p->text = recipe_strdup(rep->text); p->type = recipe_strdup(rep->type);
    p->sniffed = recipe_strdup(rep->sniffed); p->urls = recipe_strdup(rep->urls);
    p->headers = recipe_strdup(rep->headers);
    p->grants = recipe_strdup(rep->grants);
    DCHECK(reply_grants_well_formed(rep->grants), "a recorded reply's grants text is not the zone's grammar");
    DCHECK((rep->status < 0) == !*rep->digest && (rep->status < 0) == !*rep->type && (rep->status < 0) == !*rep->urls &&
           (rep->status >= 0 || (!*rep->headers && !*rep->text && !*rep->sniffed)),
           "a recorded reply states a body digest, a type or a URL list without a status, or a network error with a "
           "part of a response");
}

void recipe_add_env(Recipe *r, const char *api, uint32_t call, const char *value) {
    RecipeEnv *e = recipe_grow(&r->env, &r->nenv, sizeof *r->env);

    DCHECK(api && *api && value, "an environment value was recorded with no API or no value");
    e->api = recipe_strdup(api);
    e->call = call;
    e->value = recipe_strdup(value);
}

/* The writer's buffer. */
typedef struct { char *b; size_t n, cap; } RecipeBuf;

static void buf_put(RecipeBuf *w, const char *s, size_t n) {
    if (w->n + n + 1 > w->cap) {
        size_t cap = w->cap ? w->cap : 256;
        char *g;

        while (cap < w->n + n + 1) cap *= 2;
        g = realloc(w->b, cap);
        CHECK(g != NULL, "recipe: OOM writing");
        w->b = g; w->cap = cap;
    }
    memcpy(w->b + w->n, s, n);
    w->n += n;
    w->b[w->n] = 0;
}

static void put_lit(RecipeBuf *w, const char *s, size_t n) {
    char len[24];

    snprintf(len, sizeof len, "%zu:", n);
    buf_put(w, len, strlen(len));
    buf_put(w, s, n);
}

static void put_str(RecipeBuf *w, const char *s) { put_lit(w, s, strlen(s)); }
static void put_kind(RecipeBuf *w, char kind) { buf_put(w, &kind, 1); }
static void put_end(RecipeBuf *w) { buf_put(w, "\n", 1); }

static void put_pieced(RecipeBuf *w, const RecipePieced *v) {
    DCHECK(v->n > 0, "a pieced value with no piece was written — a payload and a delivery are never empty");
    for (int i = 0; i < v->n; i++) {
        if (v->p[i].lit) { put_lit(w, v->p[i].lit, v->p[i].len); continue; }
        buf_put(w, "@", 1);
        buf_put(w, &v->p[i].slot, 1);
    }
}

static int gate_cmp(const void *a, const void *b) {
    return strcmp(((const RecipeGate *)a)->src, ((const RecipeGate *)b)->src);
}
static int str_cmp(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }
static int dl_cmp(const void *a, const void *b) {
    return strcmp(((const RecipeDelivery *)a)->src, ((const RecipeDelivery *)b)->src);
}
/* A serve act's order: by its request, URL then method, then by its source. */
static int serve_cmp(const void *a, const void *b) {
    const RecipeServe *x = a, *y = b;
    int c = strcmp(x->url, y->url);

    if (!c) c = strcmp(x->method, y->method);
    return c ? c : strcmp(x->src, y->src);
}
static int ans_cmp(const void *a, const void *b) {
    return strcmp(((const RecipeAnswer *)a)->key, ((const RecipeAnswer *)b)->key);
}
static int env_cmp(const void *pa, const void *pb) {
    const RecipeEnv *a = pa, *b = pb;
    int c = strcmp(a->api, b->api);

    return c ? c : a->call < b->call ? -1 : a->call > b->call;
}
static int reply_cmp(const void *pa, const void *pb) {
    const RecipeReply *a = pa, *b = pb;
    int c;

    if ((c = strcmp(a->method, b->method)) || (c = strcmp(a->mode, b->mode)) || (c = strcmp(a->policy, b->policy)) ||
        (c = strcmp(a->referrer, b->referrer)) || (c = strcmp(a->url, b->url)) ||
        (c = strcmp(a->credentials, b->credentials)) || (c = strcmp(a->body, b->body)))
        return c;
    if (a->occurrence != b->occurrence) return a->occurrence < b->occurrence ? -1 : 1;
    return 0;
}

/* `n` members of `size` sorted into a copy by `cmp`, malloc'd; asserts no two compare equal. */
static void *sorted_copy(const void *arr, int n, size_t size, int (*cmp)(const void *, const void *)) {
    char *c = malloc(n ? (size_t)n * size : 1);

    CHECK(c != NULL, "recipe: OOM sorting a set");
    if (n) memcpy(c, arr, (size_t)n * size);
    qsort(c, (size_t)n, size, cmp);
    for (int i = 1; i < n; i++)
        DCHECK(cmp(c + (size_t)(i - 1) * size, c + (size_t)i * size) < 0,
               "a recipe set holds one member twice — each kind's members are unique on the fields it sorts by");
    return c;
}

char *recipe_write(const Recipe *r, size_t *len) {
    RecipeBuf w = { 0 };
    char num[24];

    CHECK(r->sink && r->src && r->root && r->payload.n > 0, "a recipe was written with no finding or no payload");
    buf_put(&w, RECIPE_MAGIC, sizeof RECIPE_MAGIC - 1);
    put_kind(&w, RECIPE_FINDING);
    put_str(&w, r->sink); put_str(&w, r->src); put_str(&w, r->root); put_str(&w, r->chain ? r->chain : "");
    put_end(&w);
    put_kind(&w, RECIPE_PAYLOAD); put_pieced(&w, &r->payload); put_end(&w);
    if (r->write.frames) {
        put_kind(&w, RECIPE_WRITE);
        snprintf(num, sizeof num, "%d", r->write.frames);
        put_str(&w, num);
        snprintf(num, sizeof num, "%016llx", (unsigned long long)r->write.path);
        put_str(&w, num);
        snprintf(num, sizeof num, "%u", (unsigned)r->write.end);
        put_str(&w, num);
        put_end(&w);
    }
    if (r->head) { put_kind(&w, RECIPE_HEAD); put_str(&w, r->head); put_end(&w); }
    if (r->lead) {
        DCHECK(r->lead > 0, "a recipe's lead is negative");
        snprintf(num, sizeof num, "%d", r->lead);
        put_kind(&w, RECIPE_LEAD); put_str(&w, num); put_end(&w);
    }
    {
        RecipeGate *g = sorted_copy(r->gate, r->ngate, sizeof *r->gate, gate_cmp);

        for (int i = 0; i < r->ngate; i++) {
            put_kind(&w, RECIPE_GATE); put_str(&w, g[i].src); put_str(&w, g[i].val); put_end(&w);
        }
        free(g);
    }
    {
        char **c = sorted_copy(r->cosrc, r->ncosrc, sizeof *r->cosrc, str_cmp);

        for (int i = 0; i < r->ncosrc; i++) { put_kind(&w, RECIPE_COSOURCE); put_str(&w, c[i]); put_end(&w); }
        free(c);
    }
    {
        RecipeDelivery *d = sorted_copy(r->dl, r->ndl, sizeof *r->dl, dl_cmp);

        for (int i = 0; i < r->ndl; i++) {
            put_kind(&w, RECIPE_DELIVERY); put_str(&w, d[i].src); put_pieced(&w, &d[i].val); put_end(&w);
        }
        free(d);
    }
    {
        RecipeServe *v = sorted_copy(r->serve, r->nserve, sizeof *r->serve, serve_cmp);

        for (int i = 0; i < r->nserve; i++) {
            put_kind(&w, RECIPE_SERVE); put_str(&w, v[i].method); put_str(&w, v[i].url); put_str(&w, v[i].src);
            put_end(&w);
        }
        free(v);
    }
    for (int i = 0; i < r->ndrive; i++) {
        put_kind(&w, RECIPE_DRIVE);
        snprintf(num, sizeof num, "%016llx", (unsigned long long)r->drive[i].locator);
        put_str(&w, num);
        put_str(&w, r->drive[i].doc);
        put_str(&w, r->drive[i].again ? "later" : "first");
        put_end(&w);
    }
    for (int i = 0; i < r->nact; i++) {
        const RecipeAct *a = &r->act[i];

        put_kind(&w, RECIPE_ACT);
        put_str(&w, a->by); put_str(&w, a->kind); put_str(&w, a->doc); put_str(&w, a->target);
        put_str(&w, a->detail); put_str(&w, a->after); put_str(&w, a->readiness);
        put_end(&w);
    }
    {
        RecipeAnswer *a = sorted_copy(r->ans, r->nans, sizeof *r->ans, ans_cmp);

        for (int i = 0; i < r->nans; i++) {
            put_kind(&w, RECIPE_ANSWER); put_str(&w, a[i].key); put_str(&w, a[i].arm ? "1" : "0"); put_end(&w);
        }
        free(a);
    }
    {
        RecipeReply *p = sorted_copy(r->reply, r->nreply, sizeof *r->reply, reply_cmp);

        for (int i = 0; i < r->nreply; i++) {
            put_kind(&w, RECIPE_REPLY);
            put_str(&w, p[i].method); put_str(&w, p[i].mode); put_str(&w, p[i].policy);
            put_str(&w, p[i].referrer); put_str(&w, p[i].url); put_str(&w, p[i].credentials);
            put_str(&w, p[i].body);
            snprintf(num, sizeof num, "%ld", p[i].occurrence);
            put_str(&w, num);
            if (p[i].status < 0) put_str(&w, "");
            else { snprintf(num, sizeof num, "%d", p[i].status); put_str(&w, num); }
            put_str(&w, p[i].text); put_str(&w, p[i].type); put_str(&w, p[i].sniffed); put_str(&w, p[i].urls);
            put_str(&w, p[i].headers);
            put_str(&w, p[i].digest);
            put_str(&w, p[i].grants);
            put_end(&w);
        }
        free(p);
    }
    {
        RecipeEnv *e = sorted_copy(r->env, r->nenv, sizeof *r->env, env_cmp);

        for (int i = 0; i < r->nenv; i++) {
            put_kind(&w, RECIPE_ENVIRONMENT); put_str(&w, e[i].api);
            snprintf(num, sizeof num, "%u", e[i].call);
            put_str(&w, num); put_str(&w, e[i].value);
            put_end(&w);
        }
        free(e);
    }
    *len = w.n;
    return w.b;
}

/* The reader's cursor over input text. */
typedef struct { const char *p, *end; const char *why; } RecipeIn;

/* One literal field into an owned NUL-terminated copy, or NULL with `in->why` set. */
static char *take_lit(RecipeIn *in, size_t *len_out) {
    size_t n = 0;
    const char *d = in->p;
    char *s;

    if (in->p >= in->end || *in->p < '0' || *in->p > '9') { in->why = "a field is not a length-prefixed literal"; return NULL; }
    if (*in->p == '0' && in->p + 1 < in->end && in->p[1] != ':') { in->why = "a field's length has a leading zero"; return NULL; }
    while (in->p < in->end && *in->p >= '0' && *in->p <= '9') {
        if (n > (size_t)(in->end - d)) { in->why = "a field's length runs past the text"; return NULL; }
        n = n * 10 + (size_t)(*in->p++ - '0');
    }
    if (in->p >= in->end || *in->p++ != ':') { in->why = "a field's length is not followed by `:`"; return NULL; }
    if (n > (size_t)(in->end - in->p)) { in->why = "a field's length runs past the text"; return NULL; }
    if (memchr(in->p, 0, n)) { in->why = "a field holds a NUL octet"; return NULL; }
    s = reclaim_malloc(n + 1);
    CHECK(s != NULL, "recipe: OOM reading a field");
    memcpy(s, in->p, n);
    s[n] = 0;
    in->p += n;
    if (len_out) *len_out = n;
    return s;
}

static int at_end(const RecipeIn *in) { return in->p < in->end && *in->p == '\n'; }

/* A pieced value: at least one piece, no empty literal, no two literals side by side, slots of known class. */
static int take_pieced(RecipeIn *in, RecipePieced *v) {
    int last_lit = 0;

    while (in->p < in->end && !at_end(in)) {
        if (*in->p == '@') {
            if (in->p + 1 >= in->end || in->p[1] != RECIPE_SLOT_WITNESS) { in->why = "a slot of no known class"; return 0; }
            ((RecipePiece *)recipe_grow(&v->p, &v->n, sizeof *v->p))->slot = RECIPE_SLOT_WITNESS;
            in->p += 2;
            last_lit = 0;
            continue;
        }
        {
            size_t n;
            char *s = take_lit(in, &n);
            RecipePiece *p;

            if (!s) return 0;
            if (!n || last_lit) { free(s); in->why = "a pieced value holds an empty literal or two literals side by side"; return 0; }
            p = recipe_grow(&v->p, &v->n, sizeof *v->p);
            p->lit = s; p->len = n;
            last_lit = 1;
        }
    }
    if (!v->n) { in->why = "a pieced value has no piece"; return 0; }
    return 1;
}

static int is_hex(const char *s, size_t n) {
    return strlen(s) == n && strspn(s, "0123456789abcdef") == n;
}

/* Whether `s` is a creation path below a seed document (solver/world.h's world_doc_seed_path): zero or more
   `.<ordinal>-<history>` steps, the ordinal a decimal from 1 with no leading zero and the history sixteen lower-case
   hex digits, as world_mint_doc spells each. */
static int is_seed_path(const char *s) {
    while (*s) {
        size_t n;

        if (*s++ != '.' || *s < '1' || *s > '9') return 0;
        n = strspn(s, "0123456789");
        if (n > 10 || s[n] != '-') return 0;
        s += n + 1;
        if (strspn(s, "0123456789abcdef") < 16) return 0;
        s += 16;
    }
    return 1;
}

/* A decimal with no sign and no leading zero, into `*v`; 0 when `s` is not one or overflows `max`. */
static int dec_of(const char *s, long max, long *v) {
    long x = 0;

    if (!*s || (s[0] == '0' && s[1]) || strspn(s, "0123456789") != strlen(s)) return 0;
    for (; *s; s++) {
        if (x > (max - (*s - '0')) / 10) return 0;
        x = x * 10 + (*s - '0');
    }
    *v = x;
    return 1;
}

Recipe *recipe_read(const char *text, size_t len, const char **why) {
    RecipeIn in = { text, text + len, NULL };
    Recipe *r = recipe_new();
    int last = -1, seen_f = 0, seen_p = 0;
    char *prev = NULL;   /* the previous set member's sort text, for the order refusal */
    RecipeReply prev_reply;
    int have_prev_reply = 0;

#define REFUSE(msg) do { in.why = (msg); goto refused; } while (0)
#define LIT(dst) do { if (!((dst) = take_lit(&in, NULL))) goto refused; } while (0)
    if (len < sizeof RECIPE_MAGIC - 1 || memcmp(text, RECIPE_MAGIC, sizeof RECIPE_MAGIC - 1))
        REFUSE("the text does not begin with this format's magic and version");
    in.p += sizeof RECIPE_MAGIC - 1;
    while (in.p < in.end) {
        char kind = *in.p++;
        int rank = recipe_rank(kind);

        if (rank < 0) REFUSE("an entry of a kind this format does not have");
        if (rank < last) REFUSE("an entry out of the format's kind order");
        if (rank == last && (kind == RECIPE_FINDING || kind == RECIPE_PAYLOAD || kind == RECIPE_WRITE ||
                             kind == RECIPE_HEAD || kind == RECIPE_LEAD))
            REFUSE("a kind that occurs once occurs twice");
        if (rank != last) { free(prev); prev = NULL; have_prev_reply = 0; }
        last = rank;
        switch (kind) {
        case RECIPE_FINDING:
            LIT(r->sink); LIT(r->src); LIT(r->root); LIT(r->chain);
            if (!*r->sink || !*r->src || !*r->root) REFUSE("a finding entry with an empty sink, source or root");
            if (!*r->chain) { free(r->chain); r->chain = NULL; }
            seen_f = 1;
            break;
        case RECIPE_PAYLOAD:
            if (!take_pieced(&in, &r->payload)) goto refused;
            seen_p = 1;
            break;
        case RECIPE_WRITE: {
            char *fr, *path, *end;
            long v;

            LIT(fr);
            if (!dec_of(fr, 1 << 30, &v) || v == 0) { free(fr); REFUSE("a sink write's frame count is not a positive decimal"); }
            free(fr);
            r->write.frames = (int)v;
            LIT(path);
            if (!is_hex(path, 16)) { free(path); REFUSE("a sink write's path is not sixteen lower-case hex digits"); }
            r->write.path = strtoull(path, NULL, 16);
            free(path);
            LIT(end);
            if (!dec_of(end, INT32_MAX, &v)) { free(end); REFUSE("a sink write's end is not a decimal"); }
            free(end);
            r->write.end = (uint32_t)v;
            break;
        }
        case RECIPE_HEAD:
            LIT(r->head);
            break;
        case RECIPE_LEAD: {
            char *s;
            long v;

            LIT(s);
            if (!dec_of(s, 1 << 30, &v) || v == 0) { free(s); REFUSE("a lead that is not a positive decimal"); }
            free(s);
            r->lead = (int)v;
            break;
        }
        case RECIPE_GATE: {
            RecipeGate *g = recipe_grow(&r->gate, &r->ngate, sizeof *r->gate);

            LIT(g->src); LIT(g->val);
            if (prev && strcmp(prev, g->src) >= 0) REFUSE("gate entries out of order or repeated");
            free(prev); prev = recipe_strdup(g->src);
            break;
        }
        case RECIPE_COSOURCE: {
            char **c = recipe_grow(&r->cosrc, &r->ncosrc, sizeof *r->cosrc);

            LIT(*c);
            if (prev && strcmp(prev, *c) >= 0) REFUSE("co-source entries out of order or repeated");
            free(prev); prev = recipe_strdup(*c);
            break;
        }
        case RECIPE_DELIVERY: {
            RecipeDelivery *d = recipe_grow(&r->dl, &r->ndl, sizeof *r->dl);

            LIT(d->src);
            if (!take_pieced(&in, &d->val)) goto refused;
            if (prev && strcmp(prev, d->src) >= 0) REFUSE("delivery entries out of order or repeated");
            free(prev); prev = recipe_strdup(d->src);
            break;
        }
        case RECIPE_SERVE: {
            RecipeServe *v = recipe_grow(&r->serve, &r->nserve, sizeof *r->serve);

            LIT(v->method); LIT(v->url); LIT(v->src);
            if (!*v->method || !*v->url || !*v->src) REFUSE("a serve act with an empty method, URL or source");
            if (r->nserve > 1 && serve_cmp(&r->serve[r->nserve - 2], v) >= 0)
                REFUSE("serve entries out of order or repeated");
            break;
        }
        case RECIPE_DRIVE: {
            char *loc, *again;
            bool held = false;
            RecipeDrive *d = recipe_grow(&r->drive, &r->ndrive, sizeof *r->drive);

            LIT(loc);
            if (!is_hex(loc, 16)) { free(loc); REFUSE("a drive's locator is not sixteen lower-case hex digits"); }
            d->locator = strtoull(loc, NULL, 16);
            free(loc);
            LIT(d->doc);
            if (!is_seed_path(d->doc)) REFUSE("a drive's document is not a creation path below the seed document");
            LIT(again);
            d->again = !strcmp(again, "later");
            if (!d->again && strcmp(again, "first")) {
                free(again);
                REFUSE("a drive that is neither its body's first nor a later event of it");
            }
            free(again);
            for (int i = 0; i + 1 < r->ndrive; i++)
                held = held || (r->drive[i].locator == d->locator && !strcmp(r->drive[i].doc, d->doc));
            if (d->again && !held) REFUSE("a drive that is a later event of a body no earlier drive calls");
            break;
        }
        case RECIPE_ACT: {
            RecipeAct *a = recipe_grow(&r->act, &r->nact, sizeof *r->act);
            const char *no;

            LIT(a->by); LIT(a->kind); LIT(a->doc); LIT(a->target); LIT(a->detail); LIT(a->after); LIT(a->readiness);
            if ((no = recipe_act_refusal(a, r->nact - 1)) != NULL) REFUSE(no);
            break;
        }
        case RECIPE_ANSWER: {
            char *arm;
            RecipeAnswer *a = recipe_grow(&r->ans, &r->nans, sizeof *r->ans);

            LIT(a->key);
            if (!*a->key) REFUSE("a forced arm with no question");
            LIT(arm);
            if (strcmp(arm, "0") && strcmp(arm, "1")) { free(arm); REFUSE("a forced arm that is neither 0 nor 1"); }
            a->arm = arm[0] == '1';
            free(arm);
            if (prev && strcmp(prev, a->key) >= 0) REFUSE("forced arms out of order or repeated");
            free(prev); prev = recipe_strdup(a->key);
            break;
        }
        case RECIPE_REPLY: {
            char *body, *occ, *status, *digest;
            long v;
            RecipeReply *p = recipe_grow(&r->reply, &r->nreply, sizeof *r->reply);

            LIT(p->method); LIT(p->mode); LIT(p->policy); LIT(p->referrer); LIT(p->url); LIT(p->credentials);
            LIT(body);
            if (*body && !is_hex(body, 64)) { free(body); REFUSE("a reply's request body digest is not SHA-256 hex"); }
            memcpy(p->body, body, strlen(body) + 1);
            free(body);
            LIT(occ);
            if (!dec_of(occ, 1L << 30, &v)) { free(occ); REFUSE("a reply's occurrence is not a decimal"); }
            free(occ);
            p->occurrence = v;
            LIT(status);
            if (!*status) p->status = -1;
            else if (!dec_of(status, 999, &v)) { free(status); REFUSE("a reply's status is not a decimal"); }
            else p->status = (int)v;
            free(status);
            LIT(p->text); LIT(p->type); LIT(p->sniffed); LIT(p->urls);
            LIT(p->headers);
            LIT(digest);
            if (*digest && !is_hex(digest, 64)) { free(digest); REFUSE("a reply's body digest is not SHA-256 hex"); }
            memcpy(p->digest, digest, strlen(digest) + 1);
            free(digest);
            LIT(p->grants);
            if (!reply_grants_well_formed(p->grants))
                REFUSE("a reply's grants are not origin and signal=value lines in canonical order");
            if ((p->status < 0) != !*p->digest || (p->status < 0) != !*p->urls ||
                (p->status < 0 && (*p->headers || *p->text || *p->type || *p->sniffed)))
                REFUSE("a reply states a body without a status, or a network error with a part of a response");
            if (p->status >= 0 && strcmp(p->type, "basic") && strcmp(p->type, "cors") && strcmp(p->type, "opaque"))
                REFUSE("a reply's filtered type is none of basic, cors and opaque");
            if (have_prev_reply && reply_cmp(&prev_reply, p) >= 0)
                REFUSE("reply entries out of order, or two replies to one asking");
            prev_reply = *p;
            have_prev_reply = 1;
            break;
        }
        case RECIPE_ENVIRONMENT: {
            char *call;
            long v;
            RecipeEnv *e = recipe_grow(&r->env, &r->nenv, sizeof *r->env);

            LIT(e->api);
            if (!*e->api) REFUSE("an environment value with no API");
            LIT(call);
            if (!dec_of(call, (long)UINT32_MAX, &v)) { free(call); REFUSE("an environment value's call is not a decimal"); }
            free(call);
            e->call = (uint32_t)v;
            LIT(e->value);
            if (r->nenv > 1 && env_cmp(&r->env[r->nenv - 2], e) >= 0)
                REFUSE("environment values out of order, or two values of one call");
            break;
        }
        }
        if (!at_end(&in)) REFUSE("an entry holds more fields than its kind has");
        in.p++;
    }
    if (!seen_f || !seen_p) REFUSE("a recipe with no finding or no payload");
    free(prev);
    return r;
refused:
    free(prev);
    recipe_free(r);
    *why = in.why;
    return NULL;
#undef LIT
#undef REFUSE
}

void recipe_digest_hex(const char *text, size_t len, char out[65]) {
    SecureHash h;
    uint8_t d[32];

    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, (const uint8_t *)text, len);
    secure_hash_finish(&h, d, sizeof d);
    for (int i = 0; i < 32; i++) snprintf(out + 2 * i, 3, "%02x", d[i]);
}
