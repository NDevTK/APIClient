/* solver/witness_verify.c — the session's witness verification queue (see witness_verify.h). */
#include "solver/witness_verify.h"
#include "solver/concolic.h"
#include "solver/fire_target.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "check.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"
#include "solver/c_alloc.h"

#define VFY_TAG "witness-verify"
#define VFY_GATES_TAG "witness-verify-gates"

/* One verification: the key it watches for and the substitution and further sources (`gsrc`/`gval`/`ghead`,
   `ng` of them, a head NULL for none) that try it. `seeded` is set once a flow carries it, whether minted here or
   rebuilt from the cold tier, so a key is tried by one run per session. `composed` is clear while its payload
   and heads are still to compose: `vc` holds the compositions until the seed hands them to the flow. */
typedef struct {
    char *key; char *src; char *payload; char *head;
    char **gsrc, **gval, **ghead; int ng, gcap;
    int seeded, composed;
    WitnessVerifyCompose *vc;
} Verify;

/* A delivery being composed, in its order: the root member's whole value, else its head behind the marker, then
   each further source's head. Each stage's composition is freed once composed, its value kept. */
struct WitnessVerifyCompose {
    int stage;                   /* 0 the whole value, 1 the head, 2 + i further source i's head, 2 + ng composed */
    ConcolicCompose *whole, *head, **gc;   /* owned; NULL for none or once composed */
    int ng;
    char *payload, *vhead, **gh; /* the values composed so far, owned; NULL for none */
    /* Parked (witness_verify_compose_park): the state as witness_verify_compose_write spells it, owned, and every
       field above empty. */
    uint8_t *parked;
    size_t parked_n;
    /* The state before its first unit, owned: the recipe a rebuild by re-execution composes again from. */
    uint8_t *recipe;
    size_t recipe_n;
};
static long g_compose_parks, g_compose_unparks, g_compose_restarts;
static Verify *g_vfy;
static int g_vfy_n, g_vfy_cap;

/* `<length>:<bytes>` for `field` appended to `*out` (owned, grown). */
static void field_put(char **out, size_t *len, const char *field) {
    size_t n = strlen(field);
    char pre[24];
    int pn = snprintf(pre, sizeof pre, "%zu:", n);
    char *g = reclaim_realloc(*out, *len + (size_t)pn + n + 1);

    CHECK(g, "witness_verify: OOM spelling a verification's further sources");
    memcpy(g + *len, pre, (size_t)pn);
    memcpy(g + *len + pn, field, n);
    *len += (size_t)pn + n;
    g[*len] = 0;
    *out = g;
}

/* concolic_ident_compose's fields, spelled here because that composer digests a long spelling, which
   witness_verify_key_split could not read back. */
char *witness_verify_key(const char *method, const char *path, const char *witness_canon) {
    char *k = NULL;
    size_t len = 0;

    DCHECK(method && *method && path && witness_canon && *witness_canon,
           "a witness verification key was asked for with no method, path or witness");
    field_put(&k, &len, VFY_TAG);
    field_put(&k, &len, method);
    field_put(&k, &len, path);
    field_put(&k, &len, witness_canon);
    return k;
}

/* One `<length>:<bytes>` field at `*p`, copied; advances past it. */
static char *key_field(const char **p, const char *key) {
    char *end, *out;
    unsigned long n = strtoul(*p, &end, 10);

    CHECKF(end != *p && *end == ':' && strlen(end + 1) >= n,
           "witness_verify: `%s` is not a verification key this file composed", key);
    out = reclaim_malloc(n + 1);
    CHECK(out, "witness_verify: OOM splitting a verification key");
    memcpy(out, end + 1, n);
    out[n] = 0;
    *p = end + 1 + n;
    return out;
}

void witness_verify_key_split(const char *key, char **method, char **path, char **witness_canon) {
    const char *p = key;
    char *tag;

    CHECK(key != NULL, "witness_verify: a verification key was split that is not there");
    tag = key_field(&p, key);
    CHECKF(!strcmp(tag, VFY_TAG), "witness_verify: `%s` carries the tag `%s`, not this file's", key, tag);
    free(tag);
    *method = key_field(&p, key);
    *path = key_field(&p, key);
    *witness_canon = key_field(&p, key);
    CHECKF(*p == 0, "witness_verify: `%s` has bytes past its three fields", key);
}

static Verify *find(const char *key) {
    for (int i = 0; i < g_vfy_n; i++) if (!strcmp(g_vfy[i].key, key)) return &g_vfy[i];
    return NULL;
}

static Verify *append(const char *key, const char *src, const char *payload, const char *head) {
    Verify *v;

    if (g_vfy_n >= g_vfy_cap) {
        int nc = g_vfy_cap ? g_vfy_cap * 2 : 8;
        Verify *nv = realloc(g_vfy, (size_t)nc * sizeof *nv);
        CHECK(nv, "witness_verify: OOM growing the verification queue");
        g_vfy = nv; g_vfy_cap = nc;
    }
    v = &g_vfy[g_vfy_n++];
    v->key = reclaim_strdup(key);
    v->src = src ? reclaim_strdup(src) : NULL;
    v->payload = payload ? reclaim_strdup(payload) : NULL;
    v->head = head ? reclaim_strdup(head) : NULL;
    v->gsrc = v->gval = v->ghead = NULL;
    v->ng = v->gcap = 0;
    v->seeded = 0;
    v->composed = 1;
    v->vc = NULL;
    CHECK(v->key && (!src || v->src) && (!payload || v->payload) && (!head || v->head),
          "witness_verify: OOM queueing a verification");
    return v;
}

/* One further source onto `v`, each field copied (`head` NULL for none). */
static void gate_append(Verify *v, const char *src, const char *val, const char *head) {
    DCHECK(src && *src && val && *val, "a verification's further source has no name or value");
    if (v->ng >= v->gcap) {
        int nc = v->gcap ? v->gcap * 2 : 2;
        char **s = realloc(v->gsrc, (size_t)nc * sizeof *s), **l, **h;

        CHECK(s, "witness_verify: OOM growing a verification's further sources");
        v->gsrc = s;
        l = realloc(v->gval, (size_t)nc * sizeof *l);
        CHECK(l, "witness_verify: OOM growing a verification's further sources");
        v->gval = l;
        h = realloc(v->ghead, (size_t)nc * sizeof *h);
        CHECK(h, "witness_verify: OOM growing a verification's further sources");
        v->ghead = h;
        v->gcap = nc;
    }
    v->gsrc[v->ng] = reclaim_strdup(src);
    v->gval[v->ng] = reclaim_strdup(val);
    v->ghead[v->ng] = head ? reclaim_strdup(head) : NULL;
    CHECK(v->gsrc[v->ng] && v->gval[v->ng] && (!head || v->ghead[v->ng]),
          "witness_verify: OOM queueing a verification's further source");
    v->ng++;
}

void witness_verify_queue(const char *key, const char *src, const char *payload, const char *head,
                          const WitnessVerifyGate *gates, int ngate) {
    Verify *v;

    DCHECK(key && src && *src && payload && *payload && ngate >= 0 && (ngate == 0 || gates),
           "a witness verification was queued without its key, source or payload — concolic_deliver refuses an "
           "empty payload, so the eligibility test must have declined it");
    if (find(key)) return;
    v = append(key, src, payload, head);
    for (int i = 0; i < ngate; i++) gate_append(v, gates[i].src, gates[i].val, gates[i].head);
}

/* What `vc` holds of its progress, given back; its recipe is kept. */
static void compose_release(WitnessVerifyCompose *vc) {
    free(vc->parked);
    concolic_compose_free(vc->whole);
    concolic_compose_free(vc->head);
    for (int i = 0; i < vc->ng; i++) { concolic_compose_free(vc->gc[i]); free(vc->gh[i]); }
    free(vc->gc); free(vc->gh); free(vc->payload); free(vc->vhead);
    *vc = (WitnessVerifyCompose){ .recipe = vc->recipe, .recipe_n = vc->recipe_n };
}

void witness_verify_compose_free(WitnessVerifyCompose *vc) {
    if (!vc) return;
    compose_release(vc);
    free(vc->recipe);
    free(vc);
}

static WitnessVerifyCompose *compose_new(int ng) {
    WitnessVerifyCompose *vc = reclaim_calloc(1, sizeof *vc);

    CHECK(vc, "witness_verify: OOM holding a delivery to compose");
    vc->ng = ng;
    vc->gc = reclaim_calloc((size_t)(ng ? ng : 1), sizeof *vc->gc);
    vc->gh = reclaim_calloc((size_t)(ng ? ng : 1), sizeof *vc->gh);
    CHECK(vc->gc && vc->gh, "witness_verify: OOM holding a delivery to compose");
    return vc;
}

/* Named residual. Not covered: two keys whose captures differ and compose one delivery are two runs of it. Next
   diff builds: a composed delivery aliased to an earlier verification of the same request delivering the same
   bytes, its witnesses raised with that one's. Absence shows as: more compose-a-delivery steps than distinct
   deliveries in a document's verified attacks. */
void witness_verify_queue_composed(const char *key, const char *src, ConcolicCompose *whole, ConcolicCompose *head,
                                   const WitnessVerifyGate *gates, ConcolicCompose **gheads, int ngate) {
    WitnessVerifyCompose *vc;
    Verify *v;

    DCHECK(key && src && *src && ngate >= 0 && (ngate == 0 || (gates && gheads)),
           "a composed verification was queued without its key or source, or with further sources unnamed");
    vc = compose_new(ngate);
    vc->whole = whole;
    vc->head = head;
    for (int i = 0; i < ngate; i++) vc->gc[i] = gheads[i];
    if (find(key)) { witness_verify_compose_free(vc); return; }
    witness_verify_compose_write(vc, &vc->recipe, &vc->recipe_n);
    v = append(key, src, NULL, NULL);
    for (int i = 0; i < ngate; i++) gate_append(v, gates[i].src, gates[i].val, NULL);
    v->composed = 0;
    v->vc = vc;
}

/* The composition stage `vc` stands at, or NULL once every stage is composed. */
static ConcolicCompose **compose_at(WitnessVerifyCompose *vc) {
    return vc->stage == 0 ? &vc->whole : vc->stage == 1 ? &vc->head
         : vc->stage < 2 + vc->ng ? &vc->gc[vc->stage - 2] : NULL;
}

static void compose_unpark(WitnessVerifyCompose *vc);

int witness_verify_compose_step(Flow *f) {
    WitnessVerifyCompose *vc = f->vcompose;
    ConcolicCompose **at;
    Verify *v;

    DCHECK(vc && f == flow_running() && f->cand_src && !f->cand_payload && f->fire.kind == FIRE_REQUEST,
           "a delivery was composed for no switched-in verification flow, or for one that has its payload");
    if (vc->parked) compose_unpark(vc);
    while ((at = compose_at(vc)) != NULL) {
        char *val;

        if (*at && !concolic_compose_done(*at) && !concolic_compose_step(*at)) return 0;
        val = concolic_compose_delivered(*at);
        concolic_compose_free(*at);
        *at = NULL;
        if (vc->stage == 0) {
            /* A whole value is delivered as it is; the marker behind a head is the other delivery. */
            vc->payload = val;
            vc->stage = val ? 2 : 1;
        } else if (vc->stage == 1) {
            vc->vhead = val;
            vc->stage = 2;
        } else {
            vc->gh[vc->stage - 2] = val;
            vc->stage++;
        }
    }
    v = find(fire_target_key(&f->fire));
    DCHECKF(v != NULL && !v->composed && v->seeded && v->ng == vc->ng,
            "a verification flow composed a delivery its queue entry does not await: entry %s, %d further sources "
            "against the composition's %d", v ? (v->composed ? "composed" : "awaiting") : "absent", v ? v->ng : -1,
            vc->ng);
    f->cand_payload = vc->payload ? vc->payload : reclaim_strdup(WITNESS_VERIFY_MARKER);
    CHECK(f->cand_payload, "witness_verify: OOM installing a composed delivery");
    vc->payload = NULL;
    v->head = vc->vhead;
    vc->vhead = NULL;
    for (int i = 0; i < vc->ng; i++) { v->ghead[i] = vc->gh[i]; vc->gh[i] = NULL; }
    v->composed = 1;
    witness_verify_compose_free(vc);
    f->vcompose = NULL;
    return 1;
}

/* ---- The composition's state as bytes. */

static void wv_put(uint8_t **b, size_t *n, const void *p, size_t k) {
    uint8_t *g = reclaim_realloc(*b, *n + k + 1);

    CHECK(g, "witness_verify: OOM writing a delivery's composition");
    memcpy(g + *n, p, k);
    *n += k;
    *b = g;
}

static void wv_put32(uint8_t **b, size_t *n, uint32_t v) {
    uint8_t w[4] = { (uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24) };

    wv_put(b, n, w, 4);
}

static void wv_put_str(uint8_t **b, size_t *n, const char *s) {
    wv_put32(b, n, s ? (uint32_t)strlen(s) : UINT32_MAX);
    if (s) wv_put(b, n, s, strlen(s));
}

static void wv_put_compose(uint8_t **b, size_t *n, const ConcolicCompose *c) {
    wv_put32(b, n, c != NULL);
    if (c) concolic_compose_write(c, b, n);
}

void witness_verify_compose_write(const WitnessVerifyCompose *vc, uint8_t **buf, size_t *len) {
    DCHECK(vc != NULL, "a delivery's composition was written from no composition");
    if (vc->parked) { wv_put(buf, len, vc->parked, vc->parked_n); return; }
    wv_put32(buf, len, 0x31435657u);   /* "WVC1" */
    wv_put32(buf, len, (uint32_t)vc->stage);
    wv_put32(buf, len, (uint32_t)vc->ng);
    wv_put_str(buf, len, vc->payload);
    wv_put_str(buf, len, vc->vhead);
    for (int i = 0; i < vc->ng; i++) wv_put_str(buf, len, vc->gh[i]);
    wv_put_compose(buf, len, vc->whole);
    wv_put_compose(buf, len, vc->head);
    for (int i = 0; i < vc->ng; i++) wv_put_compose(buf, len, vc->gc[i]);
}

/* The bytes are the host's own record of a composition: bytes this file did not write are a corrupted record. */
static uint32_t wv_get32(const uint8_t **p, const uint8_t *end) {
    uint32_t v;

    CHECK(end - *p >= 4, "witness_verify: a delivery's composition ends inside a field");
    v = (uint32_t)(*p)[0] | (uint32_t)(*p)[1] << 8 | (uint32_t)(*p)[2] << 16 | (uint32_t)(*p)[3] << 24;
    *p += 4;
    return v;
}

static char *wv_get_str(const uint8_t **p, const uint8_t *end) {
    uint32_t n = wv_get32(p, end);
    char *s;

    if (n == UINT32_MAX) return NULL;
    CHECK((size_t)(end - *p) >= n, "witness_verify: a delivery's composition ends inside a string");
    s = reclaim_malloc((size_t)n + 1);
    CHECK(s, "witness_verify: OOM reading a delivery's composition");
    memcpy(s, *p, n);
    s[n] = 0;
    *p += n;
    return s;
}

static ConcolicCompose *wv_get_compose(const uint8_t **p, const uint8_t *end) {
    return wv_get32(p, end) ? concolic_compose_read(p, end) : NULL;
}

WitnessVerifyCompose *witness_verify_compose_read(const uint8_t *b, size_t n) {
    const uint8_t *p = b, *end = b + n;
    WitnessVerifyCompose *vc;
    uint32_t stage, ng;

    CHECK(wv_get32(&p, end) == 0x31435657u, "witness_verify: bytes read as a delivery's composition are not one");
    stage = wv_get32(&p, end);
    ng = wv_get32(&p, end);
    CHECK(ng <= n / 4 && stage < 2 + ng, "witness_verify: a delivery's composition stands at no stage it has");
    vc = compose_new((int)ng);
    vc->stage = (int)stage;
    vc->payload = wv_get_str(&p, end);
    vc->vhead = wv_get_str(&p, end);
    for (uint32_t i = 0; i < ng; i++) vc->gh[i] = wv_get_str(&p, end);
    vc->whole = wv_get_compose(&p, end);
    vc->head = wv_get_compose(&p, end);
    for (uint32_t i = 0; i < ng; i++) vc->gc[i] = wv_get_compose(&p, end);
    CHECK(p == end, "witness_verify: a delivery's composition has bytes past its last field");
    return vc;
}

WitnessVerifyCompose *witness_verify_compose_from_recipe(const uint8_t *b, size_t n) {
    WitnessVerifyCompose *vc = witness_verify_compose_read(b, n);

    CHECK(vc->stage == 0 && !vc->payload && !vc->vhead,
          "witness_verify: a verification's recorded recipe stands past its first unit");
    vc->recipe = reclaim_malloc(n);
    CHECK(vc->recipe, "witness_verify: OOM reading a delivery's recipe");
    memcpy(vc->recipe, b, n);
    vc->recipe_n = n;
    return vc;
}

void witness_verify_compose_park(WitnessVerifyCompose *vc) {
    uint8_t *b = NULL;
    size_t n = 0;

    DCHECK(vc != NULL, "no composition was parked");
    if (vc->parked) return;
    witness_verify_compose_write(vc, &b, &n);
    compose_release(vc);
    vc->parked = b;
    vc->parked_n = n;
    g_compose_parks++;
}

void witness_verify_compose_restart(WitnessVerifyCompose *vc) {
    uint8_t *b;

    DCHECK(vc != NULL && vc->recipe != NULL && vc->recipe_n > 0, "a composition was restarted that holds no recipe");
    b = reclaim_malloc(vc->recipe_n);
    CHECK(b, "witness_verify: OOM restarting a delivery's composition");
    memcpy(b, vc->recipe, vc->recipe_n);
    compose_release(vc);
    vc->parked = b;
    vc->parked_n = vc->recipe_n;
    g_compose_restarts++;
}

void witness_verify_compose_recipe(const WitnessVerifyCompose *vc, uint8_t **buf, size_t *len) {
    DCHECK(vc != NULL && vc->recipe != NULL, "a composition's recipe was asked of one that holds none");
    wv_put(buf, len, vc->recipe, vc->recipe_n);
}

/* The parked state read back in place. A resume continues at the unit the park stood at, so the state read
   spells the bytes it was read from. */
static void compose_unpark(WitnessVerifyCompose *vc) {
    WitnessVerifyCompose *live = witness_verify_compose_read(vc->parked, vc->parked_n);
    uint8_t *b = vc->parked;
    size_t n = vc->parked_n;

    (void)n;   /* read by the dev build's statement below */
#if APICLIENT_DEV
    {
        uint8_t *again = NULL;
        size_t an = 0;

        witness_verify_compose_write(live, &again, &an);
        DCHECKF(an == n && !memcmp(again, b, n),
                "a parked composition read back spells %zu bytes other than the %zu it was read from — a field "
                "a step reads did not cross the park", an, n);
        free(again);
    }
#endif
    live->recipe = vc->recipe;
    live->recipe_n = vc->recipe_n;
    *vc = *live;
    free(live);
    free(b);
    g_compose_unparks++;
}

void witness_verify_compose_census(long *parks, long *unparks, long *restarts) {
    *parks = g_compose_parks;
    *unparks = g_compose_unparks;
    *restarts = g_compose_restarts;
}

size_t witness_verify_compose_bytes(const WitnessVerifyCompose *vc) {
    size_t n;

    if (!vc) return 0;
    if (vc->parked) return c_alloc_block(vc) + c_alloc_block(vc->parked);
    n = c_alloc_block(vc) + c_alloc_block(vc->gc) + c_alloc_block(vc->gh) + c_alloc_block(vc->payload) +
        c_alloc_block(vc->vhead);
    if (vc->whole) n += concolic_compose_bytes(vc->whole);
    if (vc->head) n += concolic_compose_bytes(vc->head);
    for (int i = 0; i < vc->ng; i++) {
        n += c_alloc_block(vc->gh[i]);
        if (vc->gc[i]) n += concolic_compose_bytes(vc->gc[i]);
    }
    return n;
}

int witness_verify_gates(const char *key, char *const **srcs, char *const **vals, char *const **heads) {
    const Verify *v = find(key);

    DCHECK(v != NULL, "the further sources of a verification this session never queued or resumed were asked for");
    DCHECK(!v || v->composed, "the further sources of a verification were asked for before its delivery composed");
    *srcs = v ? v->gsrc : NULL;
    *vals = v ? v->gval : NULL;
    *heads = v ? v->ghead : NULL;
    return v ? v->ng : 0;
}

/* key_field's fields, never digested: the tag, then each source, its value and its head (empty for none, which
   concolic_url_head never composes). */
char *witness_verify_gates_text(const char *key) {
    const Verify *v = find(key);
    char *out = NULL;
    size_t len = 0;

    DCHECK(v != NULL, "the further sources of a verification this session never queued or resumed were spelled");
    field_put(&out, &len, VFY_GATES_TAG);
    for (int i = 0; v && i < v->ng; i++) {
        field_put(&out, &len, v->gsrc[i]);
        field_put(&out, &len, v->gval[i]);
        field_put(&out, &len, v->ghead[i] ? v->ghead[i] : "");
    }
    return out;
}

const char *witness_verify_head(const char *key) {
    const Verify *v = find(key);

    DCHECK(v != NULL, "the head of a verification this session never queued or resumed was asked for");
    DCHECK(!v || v->composed, "the head of a verification was asked for before its delivery composed");
    return v ? v->head : NULL;
}

int witness_verify_seeds_owed(void) {
    for (int i = 0; i < g_vfy_n; i++)
        if (!g_vfy[i].seeded) return 1;
    return 0;
}

int witness_verify_seed(JSContext *ctx) {
    int added = 0;

    for (int i = 0; i < g_vfy_n; i++) {
        Verify *v = &g_vfy[i];
        Flow *f;

        if (v->seeded) continue;
        /* A fresh member from the baseline: it is entered like any new flow and explores like one, with the one
           source substituted. No recorded path is installed, because the claim under test is that the value
           alone reaches the request; a path would carry the assumptions being checked. */
        f = flow_add_unseeded(ctx, JS_UNDEFINED, WORLD_NONE);
        f->cand_src = reclaim_strdup(v->src);
        CHECK(f->cand_src, "witness_verify: OOM minting a verification flow");
        /* A delivery still to compose is the flow's own first work (witness_verify_compose_step). */
        if (v->vc) {
            f->vcompose = v->vc;
            v->vc = NULL;
        } else {
            f->cand_payload = reclaim_strdup(v->payload);
            CHECK(f->cand_payload, "witness_verify: OOM minting a verification flow");
        }
        flow_observed_class_moved(f);
        fire_target_request(&f->fire, i);
        flow_seed(f);   /* named first: its seed's parks are this tool's act */
        v->seeded = 1;
        added++;
    }
    return added;
}

const char *witness_verify_key_at(int i) {
    DCHECKF(i >= 0 && i < g_vfy_n, "a fire target names verification %d of a queue holding %d", i, g_vfy_n);
    return g_vfy[i].key;
}

int witness_verify_resumed(const char *key, const char *head, const char *gates_text, int composing) {
    Verify *v = find(key);
    const char *p = gates_text;
    char *tag;

    CHECK(gates_text != NULL, "witness_verify: a rebuilt verification carried no further-sources text");
    CHECK(!composing || !head, "witness_verify: a rebuilt verification still composing carried a composed head");
    if (v) {
        /* A second record of one key is a fork's, and a flow composing its delivery has run nothing to fork. */
        DCHECK(v->composed && !composing,
               "two rebuilt records of one verification, one of them still composing its delivery — a composing "
               "flow runs no page code, so nothing forked it");
        v->seeded = 1;
        return (int)(v - g_vfy);
    }
    v = append(key, NULL, NULL, head);
    v->seeded = 1;
    v->composed = !composing;
    tag = key_field(&p, gates_text);
    CHECKF(!strcmp(tag, VFY_GATES_TAG), "witness_verify: `%s` is not a further-sources text this file spelled",
           gates_text);
    free(tag);
    while (*p) {
        char *src = key_field(&p, gates_text), *val = key_field(&p, gates_text), *h = key_field(&p, gates_text);

        CHECK(!composing || !*h, "witness_verify: a rebuilt verification still composing carried a composed head");
        gate_append(v, src, val, *h ? h : NULL);
        free(src); free(val); free(h);
    }
    return (int)(v - g_vfy);
}

void witness_verify_free(void) {
    for (int i = 0; i < g_vfy_n; i++) {
        free(g_vfy[i].key); free(g_vfy[i].src); free(g_vfy[i].payload); free(g_vfy[i].head);
        for (int k = 0; k < g_vfy[i].ng; k++) { free(g_vfy[i].gsrc[k]); free(g_vfy[i].gval[k]); free(g_vfy[i].ghead[k]); }
        free(g_vfy[i].gsrc); free(g_vfy[i].gval); free(g_vfy[i].ghead);
        witness_verify_compose_free(g_vfy[i].vc);
    }
    free(g_vfy);
    g_vfy = NULL; g_vfy_n = g_vfy_cap = 0;
}
