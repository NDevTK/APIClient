/* solver/witness_verify.c — the session's witness verification queue (see witness_verify.h). */
#include "solver/witness_verify.h"
#include "solver/hash_index.h"
#include "solver/delivery_compose.h"
#include "solver/concolic.h"
#include "solver/engine.h"
#include "solver/fire_target.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "solver/endpoint.h"   /* an aliased verification's witnesses raised with its run's */
#include "check.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"

#define VFY_TAG "witness-verify"
#define VFY_GATES_TAG "witness-verify-gates"
#define VFY_DELIVERY_TAG "witness-verify-delivery"

/* One verification: the key it watches for and the substitution and further sources (`gsrc`/`gval`/`ghead`,
   `ng` of them, a head NULL for none) that try it. `seeded` is set once a flow carries it, whether minted here or
   rebuilt from the cold tier, so a key is tried by one run per session. `composed` is clear while its payload
   and heads are still to compose: `vc` holds the compositions until the seed hands them to the flow, in the slots
   VFY_WHOLE, VFY_HEAD (composed only where the whole value composed none) and VFY_GATE + i. `observe` is what
   its run observes beside the request (the marked piece), and `dident` what it observes and delivers once composed
   (delivered_ident), both owned and NULL where it was not queued composed in this session; `alias` the index of
   the entry whose run is its own, -1 for none. */
enum { VFY_WHOLE, VFY_HEAD, VFY_GATE };
typedef struct {
    char *key; char *src; char *payload; char *head;
    char **gsrc, **gval, **ghead; int ng, gcap;
    int seeded, composed, observed;   /* `observed`: witness_verify_observed was told */
    DeliveryCompose *vc;
    char *observe, *dident;
    int alias;
    char *dl; uint64_t *hash; uint32_t *doc; unsigned char *again; int nact;   /* WitnessVerifyActs, owned */
    struct FlowAcct *acct;   /* the queuing flow's account, held until the seed (flow_route_hold) */
} Verify;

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

static HashIndex g_vfy_index = HASH_INDEX_INIT;   /* by key */

static Verify *find(const char *key) {
    const uint64_t h = hash_mix_text(HASH_SEED, key);

    for (int i = hash_index_first(&g_vfy_index, h); i; i = hash_index_next(&g_vfy_index, i))
        if (!strcmp(g_vfy[i - 1].key, key)) return &g_vfy[i - 1];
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
    hash_index_add(&g_vfy_index, hash_mix_text(HASH_SEED, key));
    /* The array's grown room holds no bytes of ours, so an entry is stated whole: a field not named here is zero. */
    *v = (Verify){ .key = reclaim_strdup(key), .src = src ? reclaim_strdup(src) : NULL,
                   .payload = payload ? reclaim_strdup(payload) : NULL, .head = head ? reclaim_strdup(head) : NULL,
                   .composed = 1, .alias = -1 };
    if (src) v->acct = flow_route_hold(flow_running());   /* not a key rebuilt from the cold tier, whose run stands */
    CHECK(v->key && (!src || v->src) && (!payload || v->payload) && (!head || v->head),
          "witness_verify: OOM queueing a verification");
    return v;
}

/* One further source onto `v`, each field copied (`head` NULL for none). */
static void gate_append(Verify *v, const char *src, const char *val, const char *head) {
    DCHECK(src && *src && val && *val, "a verification's further source has no name or value");
    for (int i = 0; i < v->ng; i++)
        DCHECKF(!concolic_same_gate(v->gsrc[i], src), "a verification sets one value twice, at `%s` and at `%s`", v->gsrc[i], src);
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

void witness_verify_queue_composed(const char *key, const char *observe, const char *src, ConcolicCompose *whole,
                                   ConcolicCompose *head, const WitnessVerifyGate *gates, ConcolicCompose **gheads,
                                   int ngate) {
    DeliveryCompose *vc;
    Verify *v;

    DCHECK(key && observe && src && *src && ngate >= 0 && (ngate == 0 || (gates && gheads)),
           "a composed verification was queued without its key, piece or source, or with further sources unnamed");
    vc = delivery_compose_new(VFY_GATE + ngate);
    delivery_compose_set(vc, VFY_WHOLE, whole, NULL, 0);
    delivery_compose_set(vc, VFY_HEAD, head, NULL, 1);
    for (int i = 0; i < ngate; i++) delivery_compose_set(vc, VFY_GATE + i, gheads[i], NULL, 0);
    if (find(key)) { delivery_compose_free(vc); return; }
    delivery_compose_seal(vc);
    v = append(key, src, NULL, NULL);
    for (int i = 0; i < ngate; i++) gate_append(v, gates[i].src, gates[i].val, NULL);
    v->composed = 0;
    v->vc = vc;
    v->observe = reclaim_strdup(observe);
    CHECK(v->observe, "witness_verify: OOM queueing a verification");
}

void witness_verify_perform(const char *key, const WitnessVerifyActs *acts) {
    Verify *v = find(key);

    CHECK(v != NULL, "witness_verify: acts were handed to a verification that is not queued");
    DCHECK(acts->n >= 0 && (!acts->n || (acts->hash && acts->doc && acts->again)), "a verification's drives are half stated");
    if (v->seeded || v->dl || v->nact) return;
    v->dl = acts->dl ? reclaim_strdup(acts->dl) : NULL;
    CHECK(!acts->dl || v->dl, "witness_verify: OOM copying a verification's messages");
    if (!acts->n) return;
    v->hash = reclaim_malloc((size_t)acts->n * sizeof *v->hash);
    v->doc = reclaim_malloc((size_t)acts->n * sizeof *v->doc);
    v->again = reclaim_malloc((size_t)acts->n * sizeof *v->again);
    CHECK(v->hash && v->doc && v->again, "witness_verify: OOM copying a verification's drives");
    memcpy(v->hash, acts->hash, (size_t)acts->n * sizeof *v->hash);
    memcpy(v->doc, acts->doc, (size_t)acts->n * sizeof *v->doc);
    memcpy(v->again, acts->again, (size_t)acts->n * sizeof *v->again);
    v->nact = acts->n;
}

/* What composed entry `v`'s run observes and delivers: the request's method and path and the piece it observes,
   then every value its delivery sets at each source and the acts it performs. A verification's observation is a
   function of its run, and its run of these inputs alone (it re-runs the document from the baseline on no recorded
   path), so two entries of one identity are one run, whatever their captures were. The request and the piece are in the identity
   although the run does not read them: an alias is raised from the earlier entry's verdict
   (endpoint_verify_alias), which answers that entry's request and piece only. Owned. */
static char *delivered_ident(const Verify *v, const char *payload) {
    char *m, *p, *c, *out = NULL;
    size_t len = 0;

    witness_verify_key_split(v->key, &m, &p, &c);
    field_put(&out, &len, VFY_DELIVERY_TAG);
    field_put(&out, &len, m);
    field_put(&out, &len, p);
    field_put(&out, &len, v->observe);
    field_put(&out, &len, v->src);
    field_put(&out, &len, payload);
    field_put(&out, &len, v->head ? v->head : "");
    for (int i = 0; i < v->ng; i++) {
        field_put(&out, &len, v->gsrc[i]);
        field_put(&out, &len, v->gval[i]);
        field_put(&out, &len, v->ghead[i] ? v->ghead[i] : "");
    }
    field_put(&out, &len, v->dl ? v->dl : "");
    for (int i = 0; i < v->nact; i++) {
        char act[48];

        snprintf(act, sizeof act, "%016llx.%u.%u", (unsigned long long)v->hash[i], (unsigned)v->doc[i], (unsigned)v->again[i]);
        field_put(&out, &len, act);
    }
    free(m); free(p); free(c);
    return out;
}

void witness_verify_composed(Flow *f) {
    DeliveryCompose *vc = f->compose;
    Verify *v;

    DCHECK(vc && f == flow_running() && f->cand_src && !f->cand_payload && f->fire.kind == FIRE_REQUEST,
           "a delivery was composed for no switched-in verification flow, or for one that has its payload");
    v = find(fire_target_key(&f->fire));
    DCHECKF(v != NULL && !v->composed && v->seeded && VFY_GATE + v->ng == delivery_compose_slots(vc),
            "a verification flow composed a delivery its queue entry does not await: entry %s, %d further sources "
            "against the composition's %d slots", v ? (v->composed ? "composed" : "awaiting") : "absent",
            v ? v->ng : -1, delivery_compose_slots(vc));
    /* A whole value is delivered as it is; the marker behind a head is the other delivery. */
    f->cand_payload = delivery_compose_take(vc, VFY_WHOLE, 1);
    if (!f->cand_payload) f->cand_payload = reclaim_strdup(WITNESS_VERIFY_MARKER);
    CHECK(f->cand_payload, "witness_verify: OOM installing a composed delivery");
    v->head = delivery_compose_take(vc, VFY_HEAD, 1);
    for (int i = 0; i < v->ng; i++) v->ghead[i] = delivery_compose_take(vc, VFY_GATE + i, 1);
    v->composed = 1;
    /* An entry whose run is an earlier one's (delivered_ident) is that run: the flow retires before any page code,
       its composition being its measurement, and its witnesses are raised with that run's. */
    if (!v->observe) return;
    v->dident = delivered_ident(v, f->cand_payload);
    {
        int self = (int)(v - g_vfy);

        for (int j = 0; j < g_vfy_n && v->alias < 0; j++)
            if (j != self && g_vfy[j].dident && g_vfy[j].alias < 0 && !strcmp(g_vfy[j].dident, v->dident))
                v->alias = j;
        if (v->alias >= 0) {
            f->cand_measured = 1;
            endpoint_verify_alias(g_vfy[self].key, g_vfy[g_vfy[self].alias].key);
        }
    }
}

void witness_verify_observed(const char *key) {
    Verify *v = find(key);
    Flow *f = flow_running();

    DCHECK(v != NULL && f != NULL && f->fire.kind == FIRE_REQUEST && !strcmp(g_vfy[f->fire.vfy1 - 1].key, key),
           "a verification was observed by a flow that is not one of its runs");
    v->observed = 1;
    if (f->cand_measured) return;
    f->cand_measured = 1;
    JS_RequestFlowYield();
}

bool witness_verify_over(const Flow *f) {
    if (f->fire.kind != FIRE_REQUEST) return false;
    DCHECK(f->fire.vfy1 >= 1 && f->fire.vfy1 <= g_vfy_n, "a verification's run names no entry of the session's queue");
    return g_vfy[f->fire.vfy1 - 1].observed != 0;
}

int witness_verify_aliases_each(const char *key, void (*cb)(void *ud, const char *alias), void *ud) {
    const Verify *v = find(key);
    int n = 0, at;

    DCHECK(v != NULL, "the aliases of a verification this session never queued or resumed were asked for");
    at = v ? (int)(v - g_vfy) : -1;
    for (int i = 0; at >= 0 && i < g_vfy_n; i++)
        if (g_vfy[i].alias == at) { n++; cb(ud, g_vfy[i].key); }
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
   a delivered head never is). */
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

char *witness_verify_chain(const char *key, const char *src) {
    const Verify *v = find(key);

    DCHECK(v != NULL, "the rows of a verification this session never queued or resumed were asked for");
    return concolic_source_chain(src, v ? v->gsrc : NULL, v ? v->ng : 0);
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
        /* From the baseline, with the one source substituted and any messages and drives of its own waiting for their
           listeners. No recorded path is installed, because the claim under test is that the value alone reaches the
           request; a path would carry the assumptions being checked. Its work is the account's whose flow made the
           sighting, as a search's candidate's is: on an account of its own it would run the document's whole load
           ahead of a candidate standing before its sink. */
        f = flow_add_on_route(ctx, v->acct);
        flow_route_drop(v->acct);
        v->acct = NULL;
        f->cand_src = reclaim_strdup(v->src);
        CHECK(f->cand_src, "witness_verify: OOM minting a verification flow");
        /* A delivery still to compose is the flow's own first work (delivery_compose_step). */
        if (v->vc) {
            f->compose = v->vc;
            v->vc = NULL;
        } else {
            f->cand_payload = reclaim_strdup(v->payload);
            CHECK(f->cand_payload, "witness_verify: OOM minting a verification flow");
        }
        flow_observed_class_moved(f);
        fire_target_request(&f->fire, i);
        if (v->dl) flow_deliveries_parse(f, v->dl);
        flow_seed(f);   /* named first: its seed's parks are this tool's act */
        if (v->nact) engine_orphan_wait_seat(f, v->hash, v->doc, v->again, v->nact);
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
        delivery_compose_free(g_vfy[i].vc);
        if (g_vfy[i].acct) flow_route_drop(g_vfy[i].acct);
        free(g_vfy[i].observe); free(g_vfy[i].dident);
        free(g_vfy[i].dl); free(g_vfy[i].hash); free(g_vfy[i].doc); free(g_vfy[i].again);
    }
    free(g_vfy);
    g_vfy = NULL; g_vfy_n = g_vfy_cap = 0;
    hash_index_free(&g_vfy_index);
}
