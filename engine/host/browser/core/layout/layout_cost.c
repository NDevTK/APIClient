/* What a layout job's answers cost and what a path pays — see layout_cost.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"   /* JS_FlowAnalysisBegin */
#include "core/css/css_author_sheets.h"
#include "core/css/css_cascade_pass.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/timing/thread_work.h"
#include "solver/engine.h"   /* engine_in_step */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* `edges` is the first of the node's edges, one past its index, 0 for none. `last` is the scope that read the node last,
   which a body that reads one answer again and again adds one edge for, and `last_style` the element of the style edge added
   last. */
struct LcNode {
    uint64_t                 own;
    uint32_t                 edges;
    LayoutCostNode           last;
    const lxb_dom_element_t *last_style;
    bool                     whole, paid;
    bool                     bars;     /* layout_cost_tells_of_bars */
    uint32_t                 seen;     /* layout_cost_under's walk that met it last */
};

/* An answer the node is computed from, or one whose computation wrote what it read (layout_cost_scope), so
   a cycle is no error: a node, or, where `to` is 0, an element's style. */
struct LcEdge {
    LayoutCostNode     to;
    uint32_t           next;   /* as `edges` */
    lxb_dom_element_t *style;
    bool               aside;  /* layout_cost_read_aside's */
};

/* What is computed, 0 for no answer's work; `again` where the node was whole before, which adds nothing to it. */
struct LcScope {
    LayoutCostNode k;
    bool           again;
};

STATIC_INSTRUMENT static int64_t g_computed, g_paid;

int64_t layout_cost_computed(void) { return g_computed; }
int64_t layout_cost_paid(void) { return g_paid; }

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

static void lc_edge(LayoutCosts *c, LayoutCostNode from, LayoutCostNode to, lxb_dom_element_t *style, bool aside)
{
    struct LcNode *v = lc_node(c, from);

    c->edge = lc_grow(c->edge, c->nedge, &c->edge_cap, sizeof *c->edge);
    c->edge[c->nedge] = (struct LcEdge){ to, v->edges, style, aside };
    v->edges = ++c->nedge;
}

LayoutCostNode layout_cost_new(lxb_dom_element_t *el)
{
    LayoutCosts *c = lc_held();

    c->node = lc_grow(c->node, c->n, &c->cap, sizeof *c->node);
    memset(&c->node[c->n++], 0, sizeof *c->node);
    if (el != NULL) lc_edge(c, c->n, 0, el, false);
    return c->n;
}

/* Whether what is done now is no work of an account: a paid answer computed again in a residency span, or a dev build's
   check. */
static bool lc_muted(const LayoutCosts *c)
{
    return thread_work_residency_open() || APICLIENT_UNPRICED_DEPTH() != c->unpriced;
}

/* Whether what is computed now serves a flow and an answer read now reaches its path. A dev build's check does neither. */
static bool lc_for_a_path(const LayoutCosts *c)
{
    return c->unpriced == 0 && !thread_work_analysis_open() && engine_in_step();
}

static bool lc_reaches_path(const LayoutCosts *c)
{
    return c->nscope == 0 && !lc_muted(c) && lc_for_a_path(c);
}

static void lc_push(LayoutCosts *c, struct LcScope s)
{
    c->scope = lc_grow(c->scope, c->nscope, &c->scope_cap, sizeof *c->scope);
    c->scope[c->nscope++] = s;
    /* The JS objects a computation makes (a wrapper, a sheet list) are its own as its units are: how often it was taken up
       again decides how many there are, so they are births on no path's clock and take no ordinal. */
    if (c->nscope == 1) JS_FlowAnalysisBegin();
}

void layout_cost_open(LayoutCostNode k)
{
    LayoutCosts *c = lc_held();

    lc_push(c, (struct LcScope){ .k = k, .again = lc_node(c, k)->whole });
}

void layout_cost_open_none(void) { lc_push(lc_held(), (struct LcScope){ 0 }); }

static void lc_pop(LayoutCosts *c, LayoutCostNode k)
{
    DCHECK(c->nscope > 0 && c->scope[c->nscope - 1].k == k,
           "a layout cost's scope was closed that is not the innermost");
    if (--c->nscope == 0) JS_FlowAnalysisEnd();
}

void layout_cost_close(LayoutCostNode k, bool whole)
{
    LayoutCosts *c = lc_held();

    lc_pop(c, k);
    if (whole) lc_node(c, k)->whole = true;
}

void layout_cost_close_none(void) { lc_pop(lc_held(), 0); }

LayoutCostNode layout_cost_scope(void)
{
    const LayoutCosts *c = lc_held();

    return c->nscope != 0 ? c->scope[c->nscope - 1].k : 0;
}

uint32_t layout_cost_scopes(void) { return lc_held()->nscope; }

void layout_cost_unwind(uint32_t n)
{
    LayoutCosts *c = lc_held();

    DCHECK(n <= c->nscope, "a layout cost's scopes were unwound to more than are open");
    if (n == 0 && c->nscope != 0) JS_FlowAnalysisEnd();
    c->nscope = n;
}

static void lc_settle(uint64_t owed)
{
    g_paid += (int64_t)owed;
    thread_work_pay(owed);
}

/* The path pays for `k` and all under it that it has not. What a computation still under way wrote beside its answer (a box's
   place on a stack, which the box's own answers read) is that computation's, paid with it once it is whole. */
static void lc_pay(LayoutCosts *c, LayoutCostNode k)
{
    uint64_t owed = 0;
    uint32_t n = 0, e;

    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n++] = k;
    DCHECK(lc_node(c, k)->whole, "a path reads an answer that is still being computed");
    lc_node(c, k)->paid = true;
    while (n > 0) {
        struct LcNode *v = lc_node(c, c->walk[--n]);

        owed += v->own;
        for (e = v->edges; e != 0; e = c->edge[e - 1].next) {
            const struct LcEdge *x = &c->edge[e - 1];

            if (x->to == 0) {
                owed += css_cascade_pass_style_owed(x->style);
                continue;
            }
            if (lc_node(c, x->to)->paid || !lc_node(c, x->to)->whole) continue;
            lc_node(c, x->to)->paid = true;
            c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
            c->walk[n++] = x->to;
        }
    }
    lc_settle(owed);
}

static void lc_read(LayoutCostNode k, bool aside)
{
    LayoutCosts *c = lc_held();
    const struct LcScope *s;
    struct LcNode *v;

    if (k == 0) return;
    v = lc_node(c, k);
    if (c->nscope == 0) {
        if (v->whole && !v->paid && lc_reaches_path(c)) lc_pay(c, k);
        return;
    }
    s = &c->scope[c->nscope - 1];
    /* What a computation reads back of what it wrote beside its answer is its own. */
    if (s->k == 0 || s->k == k || s->again || v->last == s->k || lc_muted(c)) return;
    v->last = s->k;
    lc_edge(c, s->k, k, NULL, aside);
}

void layout_cost_read(LayoutCostNode k) { lc_read(k, false); }
void layout_cost_read_aside(LayoutCostNode k) { lc_read(k, true); }

void layout_cost_tells_of_bars(void)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode k = c->nscope != 0 ? c->scope[c->nscope - 1].k : 0;

    if (k != 0) lc_node(c, k)->bars = true;
}

void layout_cost_from_style(lxb_dom_element_t *el)
{
    LayoutCosts *c = lc_held();
    const struct LcScope *s;

    DCHECK(c->nscope > 0 && c->scope[c->nscope - 1].k != 0, "a style was stated as what an answer is computed from with no "
                                                            "node's scope open");
    s = &c->scope[c->nscope - 1];
    if (s->again || lc_muted(c) || lc_node(c, s->k)->last_style == el) return;
    lc_node(c, s->k)->last_style = el;
    lc_edge(c, s->k, 0, el, false);
}

void layout_cost_read_style(lxb_dom_element_t *el)
{
    LayoutCosts *c = lc_held();

    if (lc_reaches_path(c)) lc_settle(css_cascade_pass_style_owed(el));
}

void layout_cost_read_sheets(struct CssAuthorSheets *sheets)
{
    LayoutCosts *c = lc_held();

    if (lc_reaches_path(c)) lc_settle(css_author_sheets_owed(sheets, false));
}

bool layout_cost_take(uint64_t units)
{
    LayoutCosts *c = layout_job_costs();
    const struct LcScope *s;

    if (c == NULL || c->nscope == 0 || lc_muted(c)) return false;
    s = &c->scope[c->nscope - 1];
    if (!s->again && s->k != 0) lc_node(c, s->k)->own += units;
    if (lc_for_a_path(c)) g_computed += (int64_t)units;
    return true;
}

uint64_t layout_cost_under(LayoutCosts *c, LayoutCostNode k, bool *bars)
{
    STATIC_INSTRUMENT static uint32_t g_walk;
    uint64_t sum = 0;
    uint32_t n = 0, e;

    g_walk++;
    *bars = false;
    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n++] = k;
    lc_node(c, k)->seen = g_walk;
    while (n > 0) {
        struct LcNode *v = lc_node(c, c->walk[--n]);

        sum += v->own;
        *bars = *bars || v->bars;
        for (e = v->edges; e != 0; e = c->edge[e - 1].next) {
            const LayoutCostNode to = c->edge[e - 1].to;

            if (to == 0 || c->edge[e - 1].aside || lc_node(c, to)->seen == g_walk) continue;
            lc_node(c, to)->seen = g_walk;
            c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
            c->walk[n++] = to;
        }
    }
    return sum;
}
