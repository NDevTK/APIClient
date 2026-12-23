/* The data an attacker document posts, composed from what the running flow's path decided about a message's
 * unknown `data` (HTML §9.3.3's message, the attacker source `message.data:<id>`).
 *
 * The value is read off the unknown's constraint domain and its member structure, never off how a decision was
 * spelled: the member reads under the root (concolic_members_each) are the nodes, and each node's facets are what
 * the flow filed on it — a pinned literal (concolic_src_pin), the types still open (concolic_types), its
 * truthiness (concolic_value_truth), the tokens an equality proved it is not (concolic_excluded), the loose
 * equalities that held, an ordering bound, the string call predicates on either arm, and the languages a
 * component decided it is in or out of (concolic_lang_admits, drawn from concolic_lang_exemplars). A node with
 * members is an object, and one the path walked as a list an array of as many elements; a node handed to JSON.parse
 * is the String JSON.stringify writes for its ParseJSON node's value; the injection node holds the payload; any other
 * node holds the simplest JSON value its facets admit, and a node nothing constrained is left out. A facet it cannot
 * satisfy refuses, naming the facet and the node.
 *
 * The result is a candidate: the fire it is for ran with the data unknown, so only a fire with this value
 * delivered proves a sender reproduces it. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/json_buf.h"
#include "solver/concolic.h"
#include "solver/decide.h"
#include "solver/message_compose.h"
#include "solver/reclaim.h"
#include "core/url/url.h"

typedef struct { const char *src, *ident; const char *const *path; int n, parse; } Node;
typedef struct { Node *v; int n, cap; } Nodes;

static void nodes_add(const char *src, const char *ident, const char *const *path, int n, int parse, void *ud)
{
    Nodes *ns = ud;

    if (ns->n == ns->cap) {
        int nc = ns->cap ? ns->cap * 2 : 16;
        Node *g = realloc(ns->v, (size_t)nc * sizeof *g);
        CHECK(g, "message compose: OOM collecting a root's members");
        ns->v = g; ns->cap = nc;
    }
    ns->v[ns->n++] = (Node){ src, ident, path, n, parse };
}

typedef struct {
    Nodes ns;
    const char *inject, *payload;
    char *why;
} Compose;

static void refuse(Compose *c, const char *why, const char *at)
{
    size_t n;

    if (c->why) return;
    n = strlen(why) + strlen(at) + 4;
    c->why = reclaim_malloc(n);
    CHECK(c->why, "message compose: OOM stating a refusal");
    snprintf(c->why, n, "%s: %s", why, at);
}

/* Is `child` a member of `parent`: one step deeper with the same path prefix. */
static int is_child(const Node *parent, const Node *child)
{
    if (child->n != parent->n + 1) return 0;
    for (int i = 0; i < parent->n; i++) if (strcmp(parent->path[i], child->path[i])) return 0;
    return 1;
}

/* The domain rows filed on a node's value, by its identity: the tokens an equality excluded, an ordering bound,
   the loose equalities that held, and the string call predicates on either arm. Borrowed from the running
   flow's constraint; a node with no identity has none. */
typedef struct {
    const char *ident;
    const char *const *excl;
    int nexcl;
    int has_bound;
    ConcolicBound bound;
    const ConcolicLooseEq *leq;
    int nleq;
    const ConcolicPred *pred;
    int npred;
} Rows;

static void rows_read(Rows *r, const Node *node)
{
    memset(r, 0, sizeof *r);
    r->ident = node->ident;
    if (!r->ident) return;
    r->excl = concolic_excluded(r->ident, &r->nexcl);
    r->has_bound = concolic_bound_read(r->ident, &r->bound);
    r->leq = concolic_looseeq_read(r->ident, &r->nleq);
    r->pred = concolic_strpred_read(r->ident, &r->npred);
}

static int excluded(const Rows *r, const char *tok)
{
    for (int i = 0; i < r->nexcl; i++) if (!strcmp(r->excl[i], tok)) return 1;
    return 0;
}

/* Does `s` satisfy one string call predicate on the arm the path took? -1 for a predicate this composition
   cannot evaluate (a callee that is no builtin string test, or a position argument). */
static int pred_satisfied(const ConcolicPred *p, const char *s)
{
    size_t ls = strlen(s), la;
    int r;

    if (p->nargs != 1) return -1;
    la = strlen(p->args[0]);
    switch (p->test) {
    case JS_STRING_TEST_PREFIX: r = ls >= la && !memcmp(s, p->args[0], la); break;
    case JS_STRING_TEST_SUFFIX: r = ls >= la && !memcmp(s + ls - la, p->args[0], la); break;
    case JS_STRING_TEST_CONTAINS: r = strstr(s, p->args[0]) != NULL; break;
    case JS_STRING_TEST_NONE: return -1;
    default: DFAIL("a call predicate carries a string test outside JS_STRING_TEST_*"); return -1;
    }
    return r == (p->holds != 0);
}

/* A string the held call predicates build (each held startsWith's argument, then each held includes', then each
   held endsWith'), checked against every predicate and exclusion; malloc'd, or NULL with `*why` naming the
   predicate it cannot satisfy. */
static char *pred_string(const Rows *r, const char *src, int truth, const char **why)
{
    JsonBuf b = { 0 };
    char *s;
    static const int ORDER[3] = { JS_STRING_TEST_PREFIX, JS_STRING_TEST_CONTAINS, JS_STRING_TEST_SUFFIX };

    *why = NULL;
    for (int o = 0; o < 3; o++)
        for (int i = 0; i < r->npred; i++)
            if (r->pred[i].holds && r->pred[i].nargs == 1 && r->pred[i].test == ORDER[o])
                json_buf_raw(&b, r->pred[i].args[0]);
    if (truth == 1 && !b.n) json_buf_raw(&b, "x");
    s = json_buf_take(&b);
    if (!s) { s = reclaim_strdup(""); CHECK(s, "message compose: OOM spelling a string"); }
    for (int i = 0; i < r->npred && !*why; i++) {
        int ok = pred_satisfied(&r->pred[i], s);
        if (ok < 0) *why = "a call predicate this composition does not run";
        else if (!ok) *why = "call predicates no one string built from their arguments satisfies";
    }
    if (!*why && excluded(r, s)) *why = "the string the call predicates build is a token an equality excluded";
    if (*why) { free(s); return NULL; }
    return s;
}

/* A number in the ordering bound that avoids excluded tokens and has the truthiness the path decided, spelled
   with §6.1.6.1.20's shortest round-tripping digits; 0 when the bound admits none this tries. */
static int bound_number(const Rows *r, const char *src, int truth, char *out, size_t cap)
{
    double lo = r->bound.has_lo ? r->bound.lo : -1e9, hi = r->bound.has_hi ? r->bound.hi : 1e9;
    double tries[5];
    int nt = 0;

    tries[nt++] = 0;
    tries[nt++] = 1;
    if (r->bound.has_lo) tries[nt++] = r->bound.lo_incl ? lo : lo + 1;
    if (r->bound.has_hi) tries[nt++] = r->bound.hi_incl ? hi : hi - 1;
    tries[nt++] = (lo + hi) / 2;
    for (int i = 0; i < nt; i++) {
        double v = tries[i];

        if (r->bound.has_lo && (v < lo || (v == lo && !r->bound.lo_incl))) continue;
        if (r->bound.has_hi && (v > hi || (v == hi && !r->bound.hi_incl))) continue;
        if ((truth == 1 && v == 0) || (truth == 0 && v != 0)) continue;
        snprintf(out, cap, "%.17g", v);
        if (excluded(r, out)) continue;
        return 1;
    }
    return 0;
}

/* Does `s` satisfy every string facet on `src`: the truthiness the path decided, no excluded token, every call
   predicate on its arm, and every language the flow filed the source in or out of. */
static int string_admitted(const Rows *r, const char *src, int truth, const char *s)
{
    if ((truth == 1 && !*s) || (truth == 0 && *s)) return 0;
    if (excluded(r, s) || !concolic_lang_admits(src, s)) return 0;
    for (int i = 0; i < r->npred; i++) if (pred_satisfied(&r->pred[i], s) != 1) return 0;
    return 1;
}

/* `base`, a string the other facets built, where the language facet admits it, else the first exemplar of a
   filed language that every facet admits; NULL, refused naming the facet, where neither is. */
static const char *lang_choose(Compose *c, const Rows *r, const char *src, int truth, const char *base)
{
    const char *ex[16];
    int n = concolic_lang_exemplars(src, ex, 16);

    if (concolic_lang_admits(src, base)) return base;
    for (int i = 0; i < n; i++) if (string_admitted(r, src, truth, ex[i])) return ex[i];
    refuse(c, "a language facet no string this composition draws satisfies", src);
    return NULL;
}

/* A string the facets admit: empty unless truthy, not a token an equality excluded, and in the languages filed. */
static void emit_string(Compose *c, JsonBuf *b, const Rows *r, const char *src, int truth)
{
    char tok[16] = "";
    size_t len = truth == 1 ? 1 : 0;
    const char *s;

    for (;; len++) {
        memset(tok, 'x', len);
        tok[len] = 0;
        if (!excluded(r, tok)) break;
        CHECK(len < sizeof tok - 1, "message compose: every short string was excluded");
    }
    s = lang_choose(c, r, src, truth, tok);
    if (s) json_buf_str(b, s);
}

static void emit_node(Compose *c, JsonBuf *b, const Node *node, int *omitted);

static void emit_members(Compose *c, JsonBuf *b, const Node *node)
{
    int first = 1;

    json_buf_raw(b, "{");
    for (int i = 0; i < c->ns.n; i++) {
        const Node *ch = &c->ns.v[i];
        JsonBuf v = { 0 };
        int omitted = 0;
        char *txt;

        if (!is_child(node, ch) || ch->parse) continue;
        emit_node(c, &v, ch, &omitted);
        txt = json_buf_take(&v);
        if (!omitted && txt) {
            if (!first) json_buf_raw(b, ",");
            first = 0;
            json_buf_str(b, ch->path[ch->n - 1]);
            json_buf_raw(b, ":");
            json_buf_raw(b, txt);
        }
        free(txt);
    }
    json_buf_raw(b, "}");
}

static int has_children(const Compose *c, const Node *node)
{
    for (int i = 0; i < c->ns.n; i++) if (is_child(node, &c->ns.v[i]) && !c->ns.v[i].parse) return 1;
    return 0;
}

/* Whether the injection is a member of `node` at any depth. */
static int inject_under(const Compose *c, const Node *node)
{
    for (int i = 0; i < c->ns.n; i++) {
        const Node *d = &c->ns.v[i];
        int k;

        if (d->n <= node->n || strcmp(d->src, c->inject)) continue;
        for (k = 0; k < node->n && !strcmp(node->path[k], d->path[k]); k++) {}
        if (k == node->n) return 1;
    }
    return 0;
}

/* How many elements the path found in `node` where it walked it as a list: the length at which its unknown-length walk
   (quickjs's step_length_unknown) stopped, or has passed so far; -1 where it walked none. */
static int list_length(const Compose *c, const Node *node)
{
    for (int i = 0; i < c->ns.n; i++) {
        const Node *ch = &c->ns.v[i];

        if (ch->parse || !ch->ident || !is_child(node, ch) || strcmp(ch->path[ch->n - 1], "length")) continue;
        for (int k = 0;; k++) {
            char op[48], *key;
            int longer;

            snprintf(op, sizeof op, "LengthOfArrayLike>%d", k);
            key = solver_outcome_key_of(ch->ident, op, 1);
            longer = key ? concolic_branch_decided(key) : -1;
            free(key);
            if (longer != 1) return longer < 0 && k == 0 ? -1 : k;
        }
    }
    return -1;
}

/* The list of `n` elements `node` is: Web IDL §3.2.21 iterates a sequence's value, which no other JSON value answers. An
   element the path asked nothing of is null, as JSON.stringify writes one left out. */
static void emit_list(Compose *c, JsonBuf *b, const Node *node, int n)
{
    json_buf_raw(b, "[");
    for (int k = 0; k < n; k++) {
        const Node *at = NULL;
        char name[16];
        int omitted = 1;

        snprintf(name, sizeof name, "%d", k);
        for (int i = 0; i < c->ns.n && !at; i++)
            if (!c->ns.v[i].parse && is_child(node, &c->ns.v[i]) && !strcmp(c->ns.v[i].path[node->n], name))
                at = &c->ns.v[i];
        if (k) json_buf_raw(b, ",");
        if (at) emit_node(c, b, at, &omitted);
        if (omitted) json_buf_raw(b, "null");
    }
    json_buf_raw(b, "]");
}

/* The ParseJSON node filed under `node`, or NULL where the page never handed `node` to JSON.parse. */
static const Node *parse_child(const Compose *c, const Node *node)
{
    for (int i = 0; i < c->ns.n; i++) if (c->ns.v[i].parse && is_child(node, &c->ns.v[i])) return &c->ns.v[i];
    return NULL;
}

/* A JSON text node: ECMAScript §25.5.2 JSON.parse ( text [ , reviver ] ) step 1 takes ToString(text), and the
   one String whose ParseJSON is the composed value is the text JSON.stringify writes for it (§25.5.4.3
   QuoteJSONString makes it a JSON String inside the message). A value nothing constrained is `null`, the
   simplest text ParseJSON accepts. The String's own members (`length`, an index) are answered by that text,
   which the candidate's re-run checks. */
static void emit_text(Compose *c, JsonBuf *b, const Node *node, const Node *pj, unsigned types, int truth)
{
    JsonBuf t = { 0 };
    int omitted = 0;
    char *txt;

    if (!(types & CONCOLIC_TYF_STRING) || truth == 0) {
        refuse(c, "a JSON text whose facets admit no non-empty String", node->src);
        return;
    }
    emit_node(c, &t, pj, &omitted);
    if (omitted) json_buf_raw(&t, "null");
    txt = json_buf_take(&t);
    json_buf_str(b, txt);
    free(txt);
}

/* One node's value into `b`, or `*omitted` for a member the value leaves out (it reads undefined). */
static void emit_node(Compose *c, JsonBuf *b, const Node *node, int *omitted)
{
    unsigned types = concolic_types(node->src);
    int truth = concolic_value_truth(node->ident);
    ConcolicLit kind;
    const char *val, *lang;
    Rows dr;

    *omitted = 0;
    rows_read(&dr, node);
    if (!strcmp(node->src, c->inject)) {
        if (!(types & CONCOLIC_TYF_STRING) || (truth == 0 && *c->payload)) {
            refuse(c, "the injection member's facets admit no string the payload is", node->src);
            goto done;
        }
        json_buf_str(b, c->payload);
        goto done;
    }
    if (concolic_src_pin(node->src, &kind, &val)) {
        switch (kind) {
        case CONCOLIC_LIT_STRING:
            if (!concolic_lang_admits(node->src, val)) refuse(c, "a pinned string its language facet excludes", node->src);
            else json_buf_str(b, val);
            goto done;
        case CONCOLIC_LIT_BOOL: case CONCOLIC_LIT_NULL: json_buf_raw(b, val); goto done;
        case CONCOLIC_LIT_NUMBER:
            if (strcmp(val, "NaN") && !strstr(val, "Infinity")) { json_buf_raw(b, val); goto done; }
            break;
        case CONCOLIC_LIT_UNDEFINED: *omitted = 1; goto done;
        default: break;
        }
        refuse(c, "a pinned value a message carries but JSON does not spell", node->src);
        goto done;
    }
    if (parse_child(c, node)) {
        emit_text(c, b, node, parse_child(c, node), types, truth);
        goto done;
    }
    if ((types & CONCOLIC_TYF_OBJECT) && truth != 0 && list_length(c, node) >= 0) {
        emit_list(c, b, node, list_length(c, node));
        goto done;
    }
    /* The member structure is session-wide (concolic.c's member table is a fact about naming, not a world), so
       members another world read say nothing of this one: a value whose facets admit no object is composed by
       those facets below, and re-execution answers any member this world reads of it. Only the payload cannot
       ride under such a value. */
    if (has_children(c, node)) {
        if ((types & CONCOLIC_TYF_OBJECT) && truth != 0) {
            emit_members(c, b, node);
            goto done;
        }
        if (inject_under(c, node)) {
            refuse(c, "the injection is a member of a value whose facets admit no object", node->src);
            goto done;
        }
    }
    /* A loose equality that held (§7.2.13 IsLooselyEqual ( x, y )) is answered by its own operand, which step 1
       makes equal whenever its type is still open; every other one that held must spell the same operand.
       Named residual. Not covered: holding loose equalities over different operands, or one whose operand's own
       type the facet excludes (step 5 or 6's ToNumber would answer a Number). Next diff builds: candidates from each
       operand's conversions checked against every equality. Absence shows as `compositionRefused` naming a
       loose equality. */
    if (dr.nleq) {
        for (int i = 1; i < dr.nleq; i++)
            if (dr.leq[i].kind != dr.leq[0].kind || strcmp(dr.leq[i].tok, dr.leq[0].tok)) {
                refuse(c, "loose equalities that held with different operands", node->src);
                goto done;
            }
        if (!(types & (dr.leq[0].kind == CONCOLIC_LIT_STRING ? CONCOLIC_TYF_STRING
                      : dr.leq[0].kind == CONCOLIC_LIT_NUMBER ? CONCOLIC_TYF_NUMBER
                      : dr.leq[0].kind == CONCOLIC_LIT_BOOL ? CONCOLIC_TYF_BOOLEAN
                      : dr.leq[0].kind == CONCOLIC_LIT_NULL ? CONCOLIC_TYF_NULL
                      : dr.leq[0].kind == CONCOLIC_LIT_UNDEFINED ? CONCOLIC_TYF_UNDEFINED : 0u))) {
            refuse(c, "a loose equality whose operand's type the facet excludes", node->src);
            goto done;
        }
        switch ((ConcolicLit)dr.leq[0].kind) {
        case CONCOLIC_LIT_STRING:
            if (!concolic_lang_admits(node->src, dr.leq[0].tok))
                refuse(c, "a loose equality's string its language facet excludes", node->src);
            else json_buf_str(b, dr.leq[0].tok);
            goto done;
        case CONCOLIC_LIT_NUMBER: case CONCOLIC_LIT_BOOL: case CONCOLIC_LIT_NULL: json_buf_raw(b, dr.leq[0].tok); goto done;
        case CONCOLIC_LIT_UNDEFINED: *omitted = 1; goto done;
        default: refuse(c, "a loose equality whose operand JSON does not spell", node->src); goto done;
        }
    }
    if (dr.npred) {
        const char *why;
        char *str;

        if (!(types & CONCOLIC_TYF_STRING)) { refuse(c, "call predicates on a value whose facets admit no string", node->src); goto done; }
        str = pred_string(&dr, node->src, truth, &why);
        if (!str) { refuse(c, why, node->src); goto done; }
        lang = lang_choose(c, &dr, node->src, truth, str);
        if (lang) json_buf_str(b, lang);
        free(str);
        goto done;
    }
    if (dr.has_bound) {
        char num[40];

        if (!(types & CONCOLIC_TYF_NUMBER) || !bound_number(&dr, node->src, truth, num, sizeof num)) {
            refuse(c, "an ordering bound no number this composition tries satisfies", node->src);
            goto done;
        }
        json_buf_raw(b, num);
        goto done;
    }
    /* nothing constrained it */
    if (types == CONCOLIC_TYF_ALL && truth < 0 && !concolic_lang_exemplars(node->src, &lang, 1)) {
        *omitted = 1;
        goto done;
    }
    if (types & CONCOLIC_TYF_STRING) { emit_string(c, b, &dr, node->src, truth); goto done; }
    if ((types & CONCOLIC_TYF_NUMBER) && !excluded(&dr, truth == 1 ? "1" : "0")) {
        json_buf_raw(b, truth == 1 ? "1" : "0");
        goto done;
    }
    if (types & CONCOLIC_TYF_BOOLEAN) { json_buf_raw(b, truth == 1 ? "true" : "false"); goto done; }
    if ((types & CONCOLIC_TYF_OBJECT) && truth != 0) { json_buf_raw(b, "{}"); goto done; }
    if ((types & CONCOLIC_TYF_NULL) && truth != 1) { json_buf_raw(b, "null"); goto done; }
    if ((types & CONCOLIC_TYF_UNDEFINED) && truth != 1) { *omitted = 1; goto done; }
    refuse(c, "the facets admit only types a structured-clone message or JSON cannot carry", node->src);
done:
    return;
}

char *message_compose(const char *root, const char *inject, const char *payload, char **why)
{
    Compose c = { { 0 }, inject, payload, NULL };
    const Node *top = NULL;
    Node bare = { root, NULL, NULL, 0 };
    JsonBuf b = { 0 };
    int omitted = 0;

    DCHECK(root && inject && payload && why, "a message composition was asked with no root, injection or payload");
    concolic_members_each(root, nodes_add, &c.ns);
    for (int i = 0; i < c.ns.n && !top; i++) if (c.ns.v[i].n == 0) top = &c.ns.v[i];
    emit_node(&c, &b, top ? top : &bare, &omitted);
    if (!c.why && omitted) json_buf_raw(&b, "null");   /* a message whose data the path never constrained */
    free(c.ns.v);
    *why = c.why;
    if (c.why) { json_buf_free(&b); return NULL; }
    return json_buf_take(&b);
}

/* The constants the page compared an origin with, each taken as a host fragment only where it spells one: a
   serialized origin `http(s)://<host>` or a bare `<host>`, optionally led by one label separator, whose host is
   letter-digit-hyphen labels (concolic_host_ldh). Anything else (userinfo, a port, a path, a fragment, an empty
   label, an uppercase letter no serialized origin holds) is refused and contributes no label, because the page
   controls these bytes and a repaired one would compose a host its check never named. `dotted` says the
   constant began with a label separator, so a host ending in it is a subdomain of the site it names. */
typedef struct { char **frag; int *dotted; int n; } OriginFrags;

static void origin_frag(void *ud, const char *tok)
{
    OriginFrags *o = ud;
    const char *p = tok;
    int dotted = 0;

    if (!strncmp(p, "https://", 8)) p += 8;
    else if (!strncmp(p, "http://", 7)) p += 7;
    else if (*p == '.') { p++; dotted = 1; }
    if (!concolic_host_ldh(p, strlen(p))) return;
    o->frag = realloc(o->frag, (size_t)(o->n + 1) * sizeof *o->frag);
    o->dotted = realloc(o->dotted, (size_t)(o->n + 1) * sizeof *o->dotted);
    CHECK(o->frag && o->dotted, "message compose: OOM collecting an origin's constants");
    o->frag[o->n] = reclaim_strdup(p);
    CHECK(o->frag[o->n], "message compose: OOM collecting an origin's constants");
    o->dotted[o->n++] = dotted;
}

/* The pins the running flow made on the origin, as constants like the call operands. */
typedef struct { const char *src; OriginFrags *o; } OriginPins;

static void origin_pins(void *user, const char *src, const ConcolicPrincipalPin *pin, int n)
{
    const OriginPins *op = user;

    if (strcmp(src, op->src)) return;
    for (int i = 0; i < n; i++) origin_frag(op->o, pin[i].tok);
}

/* The origin `https://<host>` built by the URL parser (WHATWG URL §4.4 basic URL parser) from a host that
   passed concolic_host_domain, its serialization taken from the parsed record: such a host parses to itself, so
   the parsed domain equal to `host` is asserted. Malloc'd. */
static char *origin_of_host(const char *host)
{
    size_t n = strlen(host) + sizeof "https:///";
    char *in = reclaim_malloc(n), *out;
    UrlRecord u;
    bool ok;

    CHECK(in, "message compose: OOM spelling an origin");
    DCHECK(concolic_host_domain(host), "an origin was composed over a name that is no domain");
    snprintf(in, n, "https://%s/", host);
    url_record_init(&u);
    ok = url_parse(&u, in, strlen(in), NULL);
    DCHECK(ok && u.host.kind == URL_HOST_DOMAIN && !strcmp(u.host.domain, host),
           "a host of letter-digit-hyphen labels did not parse to itself — the composed origin would name a "
           "host other than the one its labels spell");
    out = reclaim_malloc(strlen(u.host.domain) + sizeof "https://");
    CHECK(out, "message compose: OOM spelling an origin");
    sprintf(out, "https://%s", u.host.domain);
    url_record_free(&u);
    free(in);
    return out;
}

int message_compose_origins(const char *origin_src, char ***out)
{
    OriginFrags o = { NULL, NULL, 0 };
    OriginPins op = { origin_src, &o };
    JsonBuf sub = { 0 };
    char **c;
    char *host;
    int n = 0;

    DCHECK(origin_src && *origin_src && out, "origins were composed for no source");
    concolic_principal_tokens_each(origin_src, origin_frag, &o);
    concolic_principal_pins(origin_pins, &op);
    c = reclaim_malloc((size_t)(o.n + 1) * sizeof *c);
    CHECK(c, "message compose: OOM listing an origin's candidates");
    for (int i = 0; i < o.n; i++) { json_buf_raw(&sub, o.frag[i]); json_buf_raw(&sub, "."); }
    json_buf_raw(&sub, concolic_attacker_site());
    host = json_buf_take(&sub);
    CHECK(host, "message compose: OOM spelling an origin");
    /* Every constant under the site, or the site alone where that name is too long to be a host. */
    c[n++] = origin_of_host(concolic_host_domain(host) ? host : concolic_attacker_site());
    free(host);
    for (int i = 0; i < o.n; i++) {
        /* A registrable domain of the attacker's own that ends in the constant: a fresh label prefixed to it, a
           different name and so a different site. A constant that begins with a separator names subdomains of
           its site, and one with no separator is no domain to end in. */
        if (!o.dotted[i] && strchr(o.frag[i], '.')) {
            size_t len = strlen(o.frag[i]) + 2;
            char *own = reclaim_malloc(len);

            CHECK(own, "message compose: OOM spelling an origin");
            snprintf(own, len, "x%s", o.frag[i]);
            if (concolic_host_domain(own)) c[n++] = origin_of_host(own);
            free(own);
        }
        free(o.frag[i]);
    }
    free(o.frag);
    free(o.dotted);
    *out = c;
    return n;
}
