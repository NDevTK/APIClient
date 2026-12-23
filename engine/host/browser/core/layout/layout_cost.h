/* What the answers of a layout job cost, and what of it a path has paid. The work a job does once (a stacked question's body,
 * a part of a line box fill, an intrinsic measurement) is a node: the units charged while it was computed, and the nodes its
 * answer was computed from. An element's style is an account beside them, which the cascade's record keeps
 * (core/css/css_cascade_pass.h). Computing charges no path. A path pays when an answer reaches it: the units of every node
 * under that answer, and of the styles those are computed from, that it has not paid for. That is a sum over a set, so it does
 * not depend on who computed the answer, in what order, or where the computation rested.
 *
 * The scope is what is being computed: a charge (core/timing/thread_work.h) goes to it, an answer read in it is one it was
 * computed from, and the JS objects made in it are births on no path's clock. An answer read in no scope is the path's own. Scopes nest where a read computes what it asks in place; a
 * body's run that a miss unwinds closes the ones it left open (layout_job.c). What was whole once and is computed again,
 * because a shed released it, adds nothing.
 *
 * The styles an answer is computed from are stated by its computation and not read off it: caches (a box's children asked, a
 * search for floats) answer a second reader with no style read, so the reads would make a cost depend on who came first. A
 * question is computed from the style of its element, and a run's measurement from those of its characters. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

/* A node of the entered job's graph; 0 is none. */
typedef uint32_t LayoutCostNode;

/* A layout job's nodes, owned by it. A zeroed one is empty. */
struct LcNode;
struct LcEdge;
struct LcScope;
typedef struct {
    struct LcNode  *node;
    uint32_t        n, cap;
    struct LcEdge  *edge;
    uint32_t        nedge, edge_cap;
    struct LcScope *scope;      /* the open scopes, innermost last */
    uint32_t        nscope, scope_cap;
    LayoutCostNode *walk;       /* what a payment has still to visit */
    uint32_t        walk_cap;
    int             unpriced;   /* the unpriced spans open where the job is computed: 0, but for a dev build's check */
} LayoutCosts;
void layout_costs_release(LayoutCosts *c);

/* A new node of the entered job, not whole; `el`, where it is not NULL, is an element whose style it is computed from. */
LayoutCostNode layout_cost_new(lxb_dom_element_t *el);

/* Opens `k` as the scope, and closes it: `whole` when its answer is. Closed before that, it is opened again where the
   computation goes on. */
void layout_cost_open(LayoutCostNode k);
void layout_cost_close(LayoutCostNode k, bool whole);
/* The same round work that is in no answer's cost: what a style or a tree's sheets are made of, whose accounts state a price of
   their own, and what only the first of several readers would be found to have done. */
void layout_cost_open_none(void);
void layout_cost_close_none(void);
/* The node whose answer is being computed, 0 for none: what a record that a computation writes beside its answer is
   read under (layout_cost_read, which 0 leaves nothing to do). */
LayoutCostNode layout_cost_scope(void);
/* The scopes open now, and closing every one past `n`: a body's run that a miss unwound. */
uint32_t layout_cost_scopes(void);
void layout_cost_unwind(uint32_t n);

/* The answer of `k` is read: the open scope is computed from it, or, in none, the running path pays. */
void layout_cost_read(LayoutCostNode k);
/* The same, of an answer the open scope's was found to hold by and not computed from: which scroll bars a container has, whose
   finding computes that answer too. The path pays for both, and layout_cost_under tells the one. */
void layout_cost_read_aside(LayoutCostNode k);
/* The answer the open scope computes tells of the bars a container is tried with or was found to have. */
void layout_cost_tells_of_bars(void);
/* The open scope, a node's, is computed from `el`'s style. */
void layout_cost_from_style(lxb_dom_element_t *el);
/* `el`'s style, which is whole, is read. In no scope the running path pays for it. */
void layout_cost_read_style(lxb_dom_element_t *el);
/* The sheet set `sheets` is read for more than an element's style; the same. */
struct CssAuthorSheets;
void layout_cost_read_sheets(struct CssAuthorSheets *sheets);

/* thread_work_charge's question: takes `units` for the open scope, and answers whether it did. */
bool layout_cost_take(uint64_t units);

/* The units flows' steps computed in scopes, and the units paths paid, over this thread's lifetime: what the two accounts of
   solver/engine.h's engine_service_work differ by. What is computed outside a step, or in an analysis span, no flow is served
   for, and nothing read there is paid. */
int64_t layout_cost_computed(void);
int64_t layout_cost_paid(void);

/* The units under `k` in `c`, each node once, whatever was paid, without the styles', and in `*bars` whether an answer among
   them tells of a container's bars. For a dev build's comparison of two jobs. */
uint64_t layout_cost_under(LayoutCosts *c, LayoutCostNode k, bool *bars);

#endif
