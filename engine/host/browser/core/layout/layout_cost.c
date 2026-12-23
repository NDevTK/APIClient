/* What a layout job's answers cost and what a path pays — see layout_cost.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/timing/thread_work.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* `edges` is the first of the node's edges, one past its index, 0 for none. `last` is the scope that read the node last,
   which a body that reads one answer again and again adds one edge for. */
struct LcNode {
    uint64_t       own;
    uint32_t       edges;
    LayoutCostNode last;
    LayoutCostPay  pay;
    void          *what;
    bool           answered, paid;
    uint32_t       seen;     /* layout_cost_under's walk that met it last */
};
struct LcEdge {
    LayoutCostNode to;
    uint32_t       next;   /* as `edges` */
};

STATIC_INSTRUMENT static int64_t g_ahead;

int64_t layout_cost_ahead(void) { return g_ahead; }

void layout_costs_release(LayoutCosts *c)
{
    free(c->node);
    free(c->edge);
    free(c->scope);
    free(c->walk);
    memset(c, 0, sizeof *c);
}

static LayoutCosts *lc_held(void)
{
    LayoutCosts *c = layout_job_costs();

    CHECK(c != NULL, "a layout cost was asked for with no layout job entered");
    return c;
}

/* The table grown to hold one more; what it leaves live is the job's. */
static void *lc_grow(void *v, uint32_t n, uint32_t *cap, size_t size)
{
    LayoutJobCommit commit;

    if (n < *cap) return v;
    CHECK(*cap <= UINT32_MAX / 4, "a layout job's cost nodes ran out of names");
    *cap = *cap != 0 ? *cap * 2 : 64;
    layout_job_commit_begin(&commit, NULL, NULL);
    v = lexbor_realloc(v, *cap * size);
    layout_job_commit_end(&commit);
    CHECK(v != NULL, "a layout job's costs could not grow");
    return v;
}

static struct LcNode *lc_node(LayoutCosts *c, LayoutCostNode k)
{
    DCHECKF(k != 0 && k <= c->n, "a layout cost names node %u of %u", (unsigned)k, (unsigned)c->n);
    return &c->node[k - 1];
}

LayoutCostNode layout_cost_new_paid_by(LayoutCostPay pay, void *what)
{
    LayoutCosts *c = lc_held();

    c->node = lc_grow(c->node, c->n, &c->cap, sizeof *c->node);
    memset(&c->node[c->n], 0, sizeof *c->node);
    c->node[c->n].pay = pay;
    c->node[c->n].what = what;
    return ++c->n;
}

LayoutCostNode layout_cost_new(void) { return layout_cost_new_paid_by(NULL, NULL); }

/* Nothing is added to a node while work the path has paid for is computed again, or in a dev build's check. */
static bool lc_muted(const LayoutCosts *c)
{
    return thread_work_residency_open() || APICLIENT_UNPRICED_DEPTH() != c->unpriced;
}

void layout_cost_open(LayoutCostNode k)
{
    LayoutCosts *c = lc_held();
    const bool again = lc_node(c, k)->answered, muted = lc_muted(c);

    DCHECK(!again || muted, "a layout cost's scope was opened for an answer that is whole, outside a residency span; its "
                            "asker serves it");
    c->scope = lc_grow(c->scope, c->nscope, &c->scope_cap, sizeof *c->scope);
    c->scope[c->nscope++] = k;
}

void layout_cost_close(LayoutCostNode k, bool answered)
{
    LayoutCosts *c = lc_held();

    DCHECK(c->nscope > 0 && c->scope[c->nscope - 1] == k, "a layout cost's scope was closed that is not the innermost");
    c->nscope--;
    if (answered) lc_node(c, k)->answered = true;
}

uint32_t layout_cost_scopes(void) { return lc_held()->nscope; }

void layout_cost_unwind(uint32_t n)
{
    LayoutCosts *c = lc_held();

    DCHECK(n <= c->nscope, "a layout cost's scopes were unwound to more than are open");
    c->nscope = n;
}

/* The path pays for `k` and every node under it that it has not. */
static void lc_pay(LayoutCosts *c, LayoutCostNode k)
{
    uint64_t owed = 0;
    uint32_t n = 0, e;

    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n++] = k;
    lc_node(c, k)->paid = true;
    while (n > 0) {
        struct LcNode *v = lc_node(c, c->walk[--n]);

        DCHECK(v->answered, "a path pays for an answer that read one still being computed: the reader's scope was closed as "
                            "answered with a question of its own open");
        if (v->pay != NULL) v->pay(v->what);
        else owed += v->own;
        for (e = v->edges; e != 0; e = c->edge[e - 1].next) {
            struct LcNode *to = lc_node(c, c->edge[e - 1].to);

            if (to->paid) continue;
            to->paid = true;
            c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
            c->walk[n++] = c->edge[e - 1].to;
        }
    }
    g_ahead -= (int64_t)owed;
    thread_work_pay(owed);
}

void layout_cost_read(LayoutCostNode k)
{
    LayoutCosts *c = lc_held();
    struct LcNode *v = lc_node(c, k), *from;
    LayoutCostNode scope;

    if (c->nscope == 0) {
        if (!v->paid && !lc_muted(c)) lc_pay(c, k);
        return;
    }
    scope = c->scope[c->nscope - 1];
    if (v->last == scope || scope == k || lc_muted(c)) return;
    v->last = scope;
    c->edge = lc_grow(c->edge, c->nedge, &c->edge_cap, sizeof *c->edge);
    from = lc_node(c, scope);
    c->edge[c->nedge].to = k;
    c->edge[c->nedge].next = from->edges;
    from->edges = ++c->nedge;
}

bool layout_cost_take(uint64_t units)
{
    LayoutCosts *c = layout_job_costs();

    if (c == NULL || c->nscope == 0 || lc_muted(c)) return false;
    lc_node(c, c->scope[c->nscope - 1])->own += units;
    if (c->unpriced == 0) g_ahead += (int64_t)units;
    return true;
}

uint64_t layout_cost_under(LayoutCosts *c, LayoutCostNode k)
{
    STATIC_INSTRUMENT static uint32_t g_walk;
    uint64_t sum = 0;
    uint32_t n = 0, e;

    g_walk++;
    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n++] = k;
    lc_node(c, k)->seen = g_walk;
    while (n > 0) {
        struct LcNode *v = lc_node(c, c->walk[--n]);

        sum += v->own;
        for (e = v->edges; e != 0; e = c->edge[e - 1].next) {
            struct LcNode *to = lc_node(c, c->edge[e - 1].to);

            if (to->seen == g_walk) continue;
            to->seen = g_walk;
            c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
            c->walk[n++] = c->edge[e - 1].to;
        }
    }
    return sum;
}
