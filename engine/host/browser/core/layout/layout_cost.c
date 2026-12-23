/* What a layout job's answers are computed from, what of it a path pays, and what of it stands — see layout_cost.h. */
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
#include "solver/metrics.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* `el` is what is asked again, by `kind`: LC_PART's is by its holder alone, LC_SCAN's by `scan`, and any other's is the question
   `kind - LC_QUESTION` of `code`, in memo slot `v`. `due` is what of `own` no path has paid. `edges` is the first of the node's
   edges, one past its index, 0 for none. `run` numbers its computation in the job, a new one at each restart, and `last` and `in`
   are the runs that read it and that took its outside last. `epoch` is the write it was found to stand after last, and `changed`
   the one its answer came out differently after. `items` and `nitem` are its outside, in room for a power of two. */
struct LcNode {
    uint64_t                 own, due;
    lxb_dom_element_t       *el;
    union {
        struct { unsigned code, v; } q;
        LayoutCostScan scan;
    } ask;
    uint32_t                 edges, last, in, run;
    LayoutMarkOf             about;
    uint32_t                 epoch, changed;
    uint32_t                 items, nitem;
    uint32_t                 check;    /* its place among those being found to stand, or those held, as LC_CHECK has it, 0 for none */
    uint8_t                  kind, room;   /* `room` one past the power, 0 for none */
    bool                     whole, paid;
    bool                     bars;     /* layout_cost_tells_of_bars */
#if APICLIENT_DEV
    uint32_t                 seen;     /* layout_cost_under's walk that met it last */
#endif
};
enum { LC_PART = 0, LC_SCAN, LC_QUESTION };
_Static_assert(LC_QUESTION + LAYOUT_Q__COUNT <= UINT8_MAX, "a cost node's kind does not hold every layout question's");

/* A fact is written in run `run` of `writer`, and is one while that is the writer's; written in no scope, it is one until the next
   write, and `run` is the last. `upto` is how much of its outside the writer had taken as it wrote it, which it is computed from,
   and `epoch` the write that much was found to stand after last. `in` and `changed` are as a node's. */
struct LcFact {
    LayoutCostNode writer;
    uint32_t       run, changed, in, upto, epoch;
};

/* What an answer was computed from outside its element: a name and which it is of. */
enum { LC_ITEM_NODE = 0, LC_ITEM_FACT, LC_ITEM_LOOK };
#define LC_ITEM(kind, name) ((name) << 2 | (uint32_t)(kind))
#define LC_ITEM_KIND(i) ((i) & 3u)
#define LC_ITEM_NAME(i) ((i) >> 2)
#define LC_CHECK(held, at) (((at) << 1 | (uint32_t)(held)) + 1)

/* A node being found to stand by `end` of its outside: `at` of it does, and `stale` is that it does not. `low` is the lowest of the check that its
   standing was found to rest on, its own place where it rests on none below it, and `held` how many were held as it began. `was`
   is the node's `check` before. */
struct LcCheck {
    LayoutCostNode k;
    uint32_t       at, end, low, held, was;
    bool           stale;
};
/* A node that stands if the check at `low` does. */
struct LcHeld {
    LayoutCostNode k;
    uint32_t       low, was;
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
    free(c->fact);
    free(c->item);
    free(c->scope);
    free(c->walk);
    free(c->check);
    free(c->held);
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

static struct LcFact *lc_fact(LayoutCosts *c, LayoutCostFact f)
{
    DCHECKF(f != 0 && f <= c->nfact, "a layout cost names fact %u of %u", (unsigned)f, (unsigned)c->nfact);
    return &c->fact[f - 1];
}

static void lc_edge(LayoutCosts *c, LayoutCostNode from, LayoutCostNode to, lxb_dom_element_t *style, bool aside)
{
    uint32_t e = c->edge_free;

    if (e != 0) {
        c->edge_free = c->edge[e - 1].next;
    } else {
        c->edge = lc_grow(c->edge, c->nedge, &c->edge_cap, sizeof *c->edge);
        e = ++c->nedge;
    }
    c->edge[e - 1] = (struct LcEdge){ to, lc_node(c, from)->edges, style, aside };
    lc_node(c, from)->edges = e;
}

/* The state of a node that is begun. */
static void lc_begin(LayoutCosts *c, LayoutCostNode k)
{
    struct LcNode *v = lc_node(c, k);

    CHECK(c->runs < UINT32_MAX, "a layout job computed more answers than it can number");
    v->run = ++c->runs;
    v->epoch = layout_marks_now();
    if (v->kind != LC_SCAN) lc_edge(c, k, 0, v->el, false);
}

static LayoutCostNode lc_new(unsigned kind, lxb_dom_element_t *el, const lxb_dom_element_t *about)
{
    LayoutCosts *c = lc_held();
    const LayoutMarkOf mark = layout_mark_of(about);

    DCHECK(el != NULL, "a layout cost's node is about no element");
    CHECK(c->n < UINT32_MAX >> 2, "a layout job's cost nodes ran out of names");
    c->node = lc_grow(c->node, c->n, &c->cap, sizeof *c->node);
    c->node[c->n++] = (struct LcNode){ .kind = (uint8_t)kind, .el = el, .about = mark };
    lc_begin(c, c->n);
    return c->n;
}

LayoutCostNode layout_cost_new(lxb_dom_element_t *el) { return lc_new(LC_PART, el, el); }

LayoutCostNode layout_cost_question(LayoutQuestion q, unsigned v, lxb_dom_element_t *about)
{
    const LayoutCostNode k = lc_new(LC_QUESTION + q.kind, q.element, about);
    struct LcNode *n = lc_node(lc_held(), k);

    n->ask.q.code = q.code;
    n->ask.q.v = v;
    return k;
}

LayoutCostNode layout_cost_scan(lxb_dom_element_t *el, LayoutCostScan ask)
{
    const LayoutCostNode k = lc_new(LC_SCAN, el, el);

    lc_node(lc_held(), k)->ask.scan = ask;
    return k;
}

void layout_cost_restart(LayoutCostNode k)
{
    LayoutCosts *c = lc_held();
    struct LcNode *v = lc_node(c, k);
    uint32_t e = v->edges;

    if (e != 0) {
        while (c->edge[e - 1].next != 0) e = c->edge[e - 1].next;
        c->edge[e - 1].next = c->edge_free;
        c->edge_free = v->edges;
    }
    v->own = v->due = 0;
    v->edges = v->nitem = v->last = v->in = 0;
    v->whole = v->paid = v->bars = false;
    lc_begin(c, k);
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
    if (whole && !lc_node(c, k)->whole) {
        lc_node(c, k)->whole = true;
        lc_node(c, k)->changed = layout_marks_now();
    }
}

uint32_t layout_cost_changed(LayoutCostNode k) { return lc_node(lc_held(), k)->changed; }

void layout_cost_same(LayoutCostNode k, uint32_t since)
{
    struct LcNode *v = lc_node(lc_held(), k);

    DCHECK(v->whole && since <= v->changed, "an answer was found to be as it was that is not whole, or was to change later");
    v->changed = since;
}

void layout_cost_close_none(void) { lc_pop(lc_held(), 0); }

LayoutCostNode layout_cost_scope(void)
{
    const LayoutCosts *c = lc_held();

    return c->nscope != 0 ? c->scope[c->nscope - 1].k : 0;
}

LayoutCostDepth layout_cost_depth(void)
{
    const LayoutCosts *c = lc_held();

    return (LayoutCostDepth){ c->nscope, c->ncheck, c->nheld };
}

/* Ends every check past `ncheck` and what is held past `nheld`. */
static void lc_checks_end(LayoutCosts *c, uint32_t ncheck, uint32_t nheld)
{
    while (c->ncheck > ncheck) {
        c->ncheck--;
        lc_node(c, c->check[c->ncheck].k)->check = c->check[c->ncheck].was;
    }
    while (c->nheld > nheld) {
        c->nheld--;
        lc_node(c, c->held[c->nheld].k)->check = c->held[c->nheld].was;
    }
}

void layout_cost_unwind(LayoutCostDepth to)
{
    LayoutCosts *c = lc_held();

    DCHECK(to.scopes <= c->nscope && to.checks <= c->ncheck, "a layout cost's scopes were unwound to more than are open");
    if (to.scopes == 0 && c->nscope != 0) JS_FlowAnalysisEnd();
    c->nscope = to.scopes;
    lc_checks_end(c, to.checks, to.held);
}

static void lc_settle(uint64_t owed)
{
    g_paid += (int64_t)owed;
    thread_work_pay(owed);
}

/* Adds node `k` to the `n` still to visit. */
static uint32_t lc_visit(LayoutCosts *c, uint32_t n, LayoutCostNode k)
{
    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n] = k;
    return n + 1;
}

/* The node behind an item: itself, a fact's writer, or 0. */
static LayoutCostNode lc_item_node(LayoutCosts *c, uint32_t item)
{
    if (LC_ITEM_KIND(item) == LC_ITEM_NODE) return LC_ITEM_NAME(item);
    return LC_ITEM_KIND(item) == LC_ITEM_FACT ? lc_fact(c, LC_ITEM_NAME(item))->writer : 0;
}

/* The path pays for `k` and all under it that it has not. What a computation still under way wrote beside its answer (a box's
   place on a stack, which the box's own answers read) is that computation's, paid with it once it is whole. A node that stood
   over a write is met through its outside too: what was computed again there, nothing inside it read again. */
static void lc_pay(LayoutCosts *c, LayoutCostNode k)
{
    uint64_t owed = 0;
    uint32_t n = lc_visit(c, 0, k), e, i;

    DCHECK(lc_node(c, k)->whole, "a path reads an answer that is still being computed");
    lc_node(c, k)->paid = true;
    while (n > 0) {
        const LayoutCostNode at = c->walk[--n];

        owed += lc_node(c, at)->due;
        lc_node(c, at)->due = 0;
        for (e = lc_node(c, at)->edges; e != 0; e = c->edge[e - 1].next) {
            const struct LcEdge *x = &c->edge[e - 1];

            if (x->to == 0) {
                owed += css_cascade_pass_style_owed(x->style);
                continue;
            }
            if (lc_node(c, x->to)->paid || !lc_node(c, x->to)->whole) continue;
            lc_node(c, x->to)->paid = true;
            n = lc_visit(c, n, x->to);
        }
        for (i = 0; i < lc_node(c, at)->nitem; i++) {
            const LayoutCostNode to = lc_item_node(c, c->item[lc_node(c, at)->items + i]);

            if (to == 0 || lc_node(c, to)->paid || !lc_node(c, to)->whole) continue;
            lc_node(c, to)->paid = true;
            n = lc_visit(c, n, to);
        }
    }
    lc_settle(owed);
}

/* ---- the outside ------------------------------------------------------------------------------------------ */

static void lc_outside_add(LayoutCosts *c, LayoutCostNode k, uint32_t item)
{
    struct LcNode *v = lc_node(c, k);
    uint32_t i;

    for (i = 0; i < v->nitem; i++)
        if (c->item[v->items + i] == item) return;
    if (v->room == 0 || v->nitem == 1u << (v->room - 1)) {
        const uint32_t room = v->room == 0 ? 2u : 1u << v->room, from = v->items;
        LayoutJobCommit commit;

        if (c->item_cap - c->nitem < room) {
            CHECK(c->item_cap <= UINT32_MAX / 4 && room <= UINT32_MAX / 4, "a layout job's cost nodes read more than it can name");
            layout_job_commit_begin(&commit, NULL, NULL);
            c->item_cap = c->item_cap * 2 + room + 64;
            c->item = lexbor_realloc(c->item, c->item_cap * sizeof *c->item);
            layout_job_commit_end(&commit);
            CHECK(c->item != NULL, "a layout job's costs could not grow");
        }
        v->items = c->nitem;
        v->room = (uint8_t)(v->room == 0 ? 2 : v->room + 1);
        c->nitem += room;
        memcpy(&c->item[v->items], &c->item[from], v->nitem * sizeof *c->item);
    }
    c->item[v->items + v->nitem++] = item;
}

/* What the open scope's node `k` read, `item`, is of its outside, or, where that is inside `k`'s element, what of it is. A fact of
   a computation still under way is its reader's outside wherever it is: that computation has none to give yet. */
static void lc_outside_take(LayoutCosts *c, LayoutCostNode k, uint32_t item)
{
    const LayoutMarkOf about = lc_node(c, k)->about;
    const uint32_t run = lc_node(c, k)->run;
    uint32_t n = lc_visit(c, 0, item);

    while (n > 0) {
        const uint32_t it = c->walk[--n], kind = LC_ITEM_KIND(it), name = LC_ITEM_NAME(it);
        LayoutCostNode m = name;

        if (kind == LC_ITEM_LOOK) {
            if (!layout_mark_holds(about, name) && !layout_mark_holds(name, about)) lc_outside_add(c, k, it);
            continue;
        }
        if (kind == LC_ITEM_FACT) {
            struct LcFact *f = lc_fact(c, name);

            if (f->in == run) continue;
            f->in = run;
            if (f->writer == k) continue;
            m = f->writer;
        }
        if (m == 0 || !lc_node(c, m)->whole || !layout_mark_holds(about, lc_node(c, m)->about)) {
            if (kind == LC_ITEM_NODE) {
                if (lc_node(c, m)->in == run) continue;
                lc_node(c, m)->in = run;
            }
            lc_outside_add(c, k, it);
            continue;
        }
        if (lc_node(c, m)->in == run) continue;
        lc_node(c, m)->in = run;
        for (uint32_t i = lc_node(c, m)->nitem; i > 0; i--) n = lc_visit(c, n, c->item[lc_node(c, m)->items + i - 1]);
    }
}

/* The node of the open scope that states what it reads: 0 in none, in one whose answer was whole before, and in work of no
   account. */
static LayoutCostNode lc_reader(const LayoutCosts *c)
{
    const struct LcScope *s = c->nscope != 0 ? &c->scope[c->nscope - 1] : NULL;

    return s == NULL || s->again || lc_muted(c) ? 0 : s->k;
}

/* `k` is read: node `by` is computed from it, or, in no scope, the path pays. */
static void lc_read(LayoutCosts *c, LayoutCostNode by, LayoutCostNode k, bool aside)
{
    struct LcNode *v = lc_node(c, k);

    if (c->nscope == 0) {
        if (v->whole && !v->paid && lc_reaches_path(c)) lc_pay(c, k);
        return;
    }
    /* What a computation reads back of what it wrote beside its answer is its own. */
    if (by == 0 || by == k || v->last == lc_node(c, by)->run) return;
    v->last = lc_node(c, by)->run;
    lc_edge(c, by, k, NULL, aside);
}

static void lc_answer_read(LayoutCostNode k, bool aside)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode by = lc_reader(c);
    const struct LcNode *v;

    if (k == 0) return;
    v = lc_node(c, k);
    DCHECK(v->whole && (v->epoch == layout_marks_now() || lc_muted(c)),
           "an answer was read that is not whole, or was not found to stand after the last write (layout_cost_stands)");
    if (by != 0 && by != k && v->in != lc_node(c, by)->run) lc_outside_take(c, by, LC_ITEM(LC_ITEM_NODE, k));
    lc_read(c, by, k, aside);
}

void layout_cost_read(LayoutCostNode k) { lc_answer_read(k, false); }
void layout_cost_read_aside(LayoutCostNode k) { lc_answer_read(k, true); }

void layout_cost_look(const lxb_dom_element_t *el)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode by = lc_reader(c);

    if (by == 0 || (c->look_el == el && c->look_run == lc_node(c, by)->run)) return;
    c->look_el = el;
    c->look_run = lc_node(c, by)->run;
    lc_outside_take(c, by, LC_ITEM(LC_ITEM_LOOK, layout_mark_of(el)));
}

/* ---- facts ------------------------------------------------------------------------------------------------ */

LayoutCostFact layout_cost_fact(void)
{
    LayoutCosts *c = lc_held();

    CHECK(c->nfact < UINT32_MAX >> 2, "a layout job's facts ran out of names");
    c->fact = lc_grow(c->fact, c->nfact, &c->fact_cap, sizeof *c->fact);
    c->fact[c->nfact++] = (struct LcFact){ 0 };
    return c->nfact;
}

void layout_cost_fact_wrote(LayoutCostFact f, bool same)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode by = layout_cost_scope();
    struct LcFact *x = lc_fact(c, f);

    if (!same) x->changed = layout_marks_now();
    x->writer = by;
    x->upto = by != 0 ? lc_node(c, by)->nitem : 0;
    x->epoch = 0;
    x->run = by != 0 ? lc_node(c, by)->run : layout_marks_now();
}

bool layout_cost_fact_is(LayoutCostFact f)
{
    LayoutCosts *c = lc_held();
    const struct LcFact *x = lc_fact(c, f);

    return x->run == (x->writer != 0 ? lc_node(c, x->writer)->run : layout_marks_now());
}

LayoutCostNode layout_cost_fact_writer(LayoutCostFact f) { return lc_fact(lc_held(), f)->writer; }

void layout_cost_look_fact(LayoutCostFact f)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode by = lc_reader(c);

    if (by != 0 && lc_fact(c, f)->in != lc_node(c, by)->run) lc_outside_take(c, by, LC_ITEM(LC_ITEM_FACT, f));
}

void layout_cost_read_fact(LayoutCostFact f)
{
    LayoutCosts *c = lc_held();

    const LayoutCostNode by = lc_reader(c), of = lc_fact(c, f)->writer;

    layout_cost_look_fact(f);
    /* Two questions of one kind about one element that differ in what else they answer write the same facts, each those it reads:
       which was asked first is no cost of the other. */
    if (of == 0 || (by != 0 && lc_node(c, by)->kind >= LC_QUESTION && lc_node(c, by)->kind == lc_node(c, of)->kind &&
                    lc_node(c, by)->el == lc_node(c, of)->el))
        return;
    lc_read(c, by, of, false);
}

bool layout_cost_is_open(LayoutCostNode k) { return !lc_node(lc_held(), k)->whole; }

/* ---- what stands ------------------------------------------------------------------------------------------ */

/* `end` below the whole of its outside tells what the node had done by then alone, and nothing that is computed from its answer
   rests on it. */
static void lc_check_push(LayoutCosts *c, LayoutCostNode k, uint32_t end)
{
    c->check = lc_grow(c->check, c->ncheck, &c->check_cap, sizeof *c->check);
    c->check[c->ncheck] = (struct LcCheck){ .k = k, .end = end, .low = c->ncheck, .held = c->nheld, .was = lc_node(c, k)->check };
    lc_node(c, k)->check = end == lc_node(c, k)->nitem ? LC_CHECK(0, c->ncheck) : 0;
    c->ncheck++;
}

/* Whether node `k` is told to stand to the innermost check, of those from `base`: it was found to, or it does if one of them
   does, which that check rests on then. */
static bool lc_check_has(LayoutCosts *c, LayoutCostNode k, uint32_t base, uint32_t now)
{
    const uint32_t at = lc_node(c, k)->check;
    uint32_t low;

    if (lc_node(c, k)->epoch == now) return true;
    if (at == 0) return false;
    low = (at - 1 & 1) != 0 ? c->held[(at - 1) >> 1].low : (at - 1) >> 1;
    if (low < base) return false;   /* another check's, which this one is made to end */
    if (low < c->check[c->ncheck - 1].low) c->check[c->ncheck - 1].low = low;
    return true;
}

/* Takes the innermost check on until it is told, true, or one it waits for is pushed, false. */
static bool lc_check_step(LayoutCosts *c, uint32_t base, uint32_t now)
{
    const uint32_t top = c->ncheck - 1;
    const struct LcNode *const v = lc_node(c, c->check[top].k);

    if (c->check[top].stale || v->epoch == now) return true;
    if (c->check[top].at == 0 && layout_mark_written(v->about) > v->epoch) c->check[top].stale = true;
    for (; !c->check[top].stale && c->check[top].at < c->check[top].end; c->check[top].at++) {
        const uint32_t item = c->item[v->items + c->check[top].at], name = LC_ITEM_NAME(item);
        const LayoutCostNode m = lc_item_node(c, item);

        switch (LC_ITEM_KIND(item)) {
        case LC_ITEM_LOOK:
            c->check[top].stale = layout_mark_written(name) > v->epoch;
            continue;
        case LC_ITEM_FACT:
            c->check[top].stale = !layout_cost_fact_is(name);
            /* One its writer has written since it was begun again says what it does now. */
            if (!c->check[top].stale && m != 0 && lc_node(c, m)->whole && !lc_check_has(c, m, base, now)) {
                lc_check_push(c, m, lc_node(c, m)->nitem);
                return false;
            }
            c->check[top].stale = c->check[top].stale || lc_fact(c, name)->changed > v->epoch;
            continue;
        default:
            c->check[top].stale = !lc_node(c, m)->whole;
            if (!c->check[top].stale && !lc_check_has(c, m, base, now)) {
                lc_check_push(c, m, lc_node(c, m)->nitem);
                return false;
            }
            c->check[top].stale = c->check[top].stale || lc_node(c, m)->changed > v->epoch;
            continue;
        }
    }
    return true;
}

/* Node `k` stands after write `now`. False where something outside it was computed again and is not paid for, and so is not it. */
static bool lc_stood(LayoutCosts *c, LayoutCostNode k, uint32_t now)
{
    struct LcNode *v = lc_node(c, k);

    for (uint32_t i = 0; i < v->nitem && v->paid; i++) {
        const LayoutCostNode to = lc_item_node(c, c->item[v->items + i]);

        if (to != 0 && lc_node(c, to)->whole && !lc_node(c, to)->paid) v->paid = false;
    }
    v->epoch = now;
    METRIC_ADD(answers_stood, 1);
    return v->paid;
}

/* The innermost check, which stands, ends: with all that were held for it, or held itself for one below it. */
static void lc_check_stands(LayoutCosts *c, uint32_t now)
{
    const struct LcCheck t = c->check[c->ncheck - 1];
    const LayoutCostNode k = t.k;

    if (t.low < c->ncheck - 1) {
        c->held = lc_grow(c->held, c->nheld, &c->held_cap, sizeof *c->held);
        c->held[c->nheld] = (struct LcHeld){ k, t.low, t.was };
        lc_node(c, k)->check = LC_CHECK(1, c->nheld);
        c->nheld++;
        c->ncheck--;
        if (t.low < c->check[c->ncheck - 1].low) c->check[c->ncheck - 1].low = t.low;
        return;
    }
    if (lc_node(c, k)->epoch != now) {
        bool paid = lc_stood(c, k, now);

        for (uint32_t i = t.held; i < c->nheld; i++) paid = lc_stood(c, c->held[i].k, now) && paid;
        for (uint32_t i = t.held; i < c->nheld && !paid; i++) lc_node(c, c->held[i].k)->paid = false;
        if (!paid) lc_node(c, k)->paid = false;
    }
    lc_checks_end(c, c->ncheck - 1, t.held);
}

static LayoutCostStanding lc_stands(LayoutCostNode k, uint32_t end, bool ask)
{
    LayoutCosts *c = lc_held();
    const uint32_t now = layout_marks_now(), base = c->ncheck, held = c->nheld;

    if (lc_node(c, k)->epoch == now) return LAYOUT_COST_STANDS;
    lc_check_push(c, k, end);
    while (c->ncheck > base) {
        const uint32_t top = c->ncheck - 1;
        const struct LcNode *v;
        LayoutCostNode m;

        if (!lc_check_step(c, base, now)) continue;
        if (!c->check[top].stale && top == base && end != lc_node(c, k)->nitem) {
            lc_checks_end(c, base, held);
            return LAYOUT_COST_STANDS;
        }
        if (!c->check[top].stale) {
            lc_check_stands(c, now);
            continue;
        }
        if (top == base) {
            lc_checks_end(c, base, held);
            return LAYOUT_COST_STALE;
        }
        m = c->check[top].k;
        v = lc_node(c, m);
        if (v->kind >= LC_QUESTION && v->whole &&
            layout_job_reask_is_open(layout_question((LayoutQuestionKind)(v->kind - LC_QUESTION), v->el, v->ask.q.code), v->ask.q.v)) {
            /* What is being computed is not found to be what it was before it is whole. */
        } else if (v->kind != LC_PART && v->whole) {
            /* It is asked where a computation of the node the check is of would ask it: what was read before it stands. */
            if (!ask || !(v->kind == LC_SCAN ? v->ask.scan(v->el)
                                             : layout_job_reask(layout_question((LayoutQuestionKind)(v->kind - LC_QUESTION), v->el,
                                                                                v->ask.q.code), v->ask.q.v))) {
                lc_checks_end(c, base, held);
                return LAYOUT_COST_NOT_YET;
            }
        }
        lc_checks_end(c, top, c->check[top].held);
        if (!lc_node(c, m)->whole || lc_node(c, m)->epoch != now) c->check[top - 1].stale = true;
    }
    return LAYOUT_COST_STANDS;
}

LayoutCostStanding layout_cost_stands(LayoutCostNode k, bool ask) { return lc_stands(k, lc_node(lc_held(), k)->nitem, ask); }

LayoutCostStanding layout_cost_fact_stands(LayoutCostFact f, bool ask)
{
    LayoutCosts *c = lc_held();
    const LayoutCostNode by = lc_fact(c, f)->writer;
    LayoutCostStanding is;

    if (!layout_cost_fact_is(f)) return LAYOUT_COST_STALE;
    if (by == 0 || !lc_node(c, by)->whole || lc_fact(c, f)->epoch == layout_marks_now()) return LAYOUT_COST_STANDS;
    is = lc_stands(by, lc_fact(c, f)->upto, ask);
    if (is == LAYOUT_COST_STANDS && layout_cost_fact_is(f)) lc_fact(c, f)->epoch = layout_marks_now();
    return is;
}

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
    if (s->again || lc_muted(c) || (c->style_el == el && c->style_run == lc_node(c, s->k)->run)) return;
    c->style_el = el;
    c->style_run = lc_node(c, s->k)->run;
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
    if (!s->again && s->k != 0) {
        lc_node(c, s->k)->own += units;
        lc_node(c, s->k)->due += units;
    }
    if (lc_for_a_path(c)) g_computed += (int64_t)units;
    return true;
}

#if APICLIENT_DEV
bool layout_cost_under(LayoutCosts *c, LayoutCostNode k, uint64_t *sum, bool *bars)
{
    STATIC_INSTRUMENT static uint32_t g_walk;
    uint32_t n = 0, e;

    g_walk++;
    *sum = 0;
    *bars = false;
    c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
    c->walk[n++] = k;
    lc_node(c, k)->seen = g_walk;
    while (n > 0) {
        struct LcNode *v = lc_node(c, c->walk[--n]);

        if (!v->whole) return false;
        *sum += v->own;
        *bars = *bars || v->bars;
        for (e = v->edges; e != 0; e = c->edge[e - 1].next) {
            const LayoutCostNode to = c->edge[e - 1].to;

            if (to == 0 || c->edge[e - 1].aside || lc_node(c, to)->seen == g_walk) continue;
            lc_node(c, to)->seen = g_walk;
            c->walk = lc_grow(c->walk, n, &c->walk_cap, sizeof *c->walk);
            c->walk[n++] = to;
        }
    }
    return true;
}
#endif
