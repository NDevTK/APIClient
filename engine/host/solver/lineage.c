/* Lineage request witness — see lineage.h. */
#include "solver/lineage.h"
#include "solver/decide.h"
#include "solver/paged.h"
#include "solver/fire_target.h"
#include "check.h"
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint64_t identity; char **reqs; int n, cap, sorted; } Lineage;
/* Tag `i + 1` is lineage `i`, held in pages (solver/paged.h), so tagging a member never asks for a block sized by
   the members tagged before it. */
PAGED_DEFINE(Lineages, Lineage)
static Lineages g_lin = { PAGED_INIT(Lineage, calloc) };
static int g_lin_n;
#define LIN_AT(i) Lineages_at(&g_lin, (size_t)(i))

/* FNV-1a 64 over `s`'s length and bytes, folded onto `h`, so adjacent fields cannot trade bytes. */
static uint64_t fold_text(uint64_t h, const char *s) {
    size_t n = s ? strlen(s) + 1 : 0;

    for (size_t i = 0; i < sizeof n; i++) h = (h ^ (uint8_t)(n >> (8 * i))) * 1099511628211ULL;
    for (size_t i = 0; i + 1 < n; i++) h = (h ^ (uint8_t)s[i]) * 1099511628211ULL;
    return h;
}

/* The member's identity: its decision state, and the deliveries and fire target its recipe carries beside it.
   An @S arm cut off a held snapshot stands on the snapshot's decision state until it decides, so the snapshot and
   every candidate forked off it share that digest and differ only in what they deliver. */
static uint64_t member_identity(const Flow *f, uint64_t decided) {
    uint64_t h = decided;
    char *dl;

    h = (h ^ (uint64_t)f->fire.kind) * 1099511628211ULL;
    h = fold_text(h, f->cand_src);
    h = fold_text(h, f->cand_payload);
    h = fold_text(h, f->fire.kind == FIRE_SINK      ? fire_target_sink(&f->fire)
                     : f->fire.kind == FIRE_REQUEST ? fire_target_key(&f->fire)
                                                    : NULL);
    dl = flow_deliveries_text(f);
    h = fold_text(h, dl);
    free(dl);
    return h;
}

uint32_t lineage_tag(Flow *f) {
    const bool running = f == flow_running();

    DCHECK(f != NULL && f->started && (running ? f->dec_blob == NULL : f->dec_blob != NULL) && f->lineage == 0,
           "a member was tagged that never ran or is already tagged, or whose decision state is neither parked nor "
           "live — a flow holding the thread has its state in decide.c and every other started member a blob");
    CHECK(Lineages_grow(&g_lin, (size_t)g_lin_n + 1), "lineage: OOM growing the tagged members");
    *LIN_AT(g_lin_n) = (Lineage){
        member_identity(f, running ? decide_running_digest() : decide_blob_digest(f->dec_blob)), NULL, 0, 0, 1 };
    f->lineage = (uint32_t)++g_lin_n;
    return f->lineage;
}

void lineage_request(const Flow *f, const char *method, const char *url) {
    Lineage *l;
    size_t mn, un;
    char *s;

    DCHECK(f != NULL && method != NULL && url != NULL, "a parked request was witnessed with no flow or no identity");
    if (f->lineage == 0) return;
    DCHECK((int)f->lineage <= g_lin_n, "a member carries a lineage no tag minted");
    l = LIN_AT(f->lineage - 1);
    if (l->n == l->cap) {
        char **grown = realloc(l->reqs, sizeof *grown * (size_t)(l->cap = l->cap ? 2 * l->cap : 8));
        CHECK(grown != NULL, "lineage: OOM growing a lineage's requests");
        l->reqs = grown;
    }
    mn = strlen(method);
    un = strlen(url);
    s = malloc(mn + un + 2);
    CHECK(s != NULL, "lineage: OOM copying a request's identity");
    memcpy(s, method, mn);
    s[mn] = ' ';
    memcpy(s + mn + 1, url, un + 1);
    l->reqs[l->n++] = s;
    l->sorted = 0;
}

int lineage_count(void) { return g_lin_n; }

uint64_t lineage_identity(int i) {
    DCHECK(i >= 0 && i < g_lin_n, "a lineage was read that no tag minted");
    return LIN_AT(i)->identity;
}

static int req_cmp(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }

int lineage_requests(int i, const char *const **reqs) {
    Lineage *l;

    DCHECK(i >= 0 && i < g_lin_n && reqs != NULL, "a lineage's requests were read that no tag minted");
    l = LIN_AT(i);
    if (!l->sorted && l->n > 1) qsort(l->reqs, (size_t)l->n, sizeof *l->reqs, req_cmp);
    l->sorted = 1;
    *reqs = (const char *const *)l->reqs;
    return l->n;
}

void lineage_free(void) {
    for (int i = 0; i < g_lin_n; i++) {
        for (int k = 0; k < LIN_AT(i)->n; k++) free(LIN_AT(i)->reqs[k]);
        free(LIN_AT(i)->reqs);
    }
    Lineages_free(&g_lin);
    g_lin_n = 0;
}
