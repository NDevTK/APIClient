/* What the answers of a layout job cost, and what of it a path has paid. The work a job does once (a stacked question's body,
 * an element's author match, a phase of a line box fill, an intrinsic measurement, a tree's sheets) is a node: the units
 * charged while it was computed, and the nodes it read. Computing charges no path. A path pays when an answer reaches it:
 * the units of every node under that answer it has not paid for, a sum over a set, so it does not depend on who computed the
 * answer, in what order, or where the computation rested.
 *
 * The scope is the node being computed: a charge (core/timing/thread_work.h) goes to it, and a read made in it is one of its
 * edges. A read made in no scope is the path's own. Scopes nest where a read computes what it asks in place; a body's run
 * that a miss unwinds closes the ones it left open (layout_job.c). A node that was answered once and whose answer was
 * released is computed again in a residency span, which adds nothing to it. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* A node of the entered job's graph; 0 is none. */
typedef uint32_t LayoutCostNode;

/* A layout job's nodes, owned by it. A zeroed one is empty. */
struct LcNode;
struct LcEdge;
typedef struct {
    struct LcNode  *node;
    uint32_t        n, cap;
    struct LcEdge  *edge;
    uint32_t        nedge, edge_cap;
    LayoutCostNode *scope;      /* the open scopes, innermost last */
    uint32_t        nscope, scope_cap;
    LayoutCostNode *walk;       /* what a payment has still to visit */
    uint32_t        walk_cap;
    int             unpriced;   /* the unpriced spans open where the job is computed: 0, but for a dev build's check */
} LayoutCosts;
void layout_costs_release(LayoutCosts *c);

/* Work whose payment is not the job's alone: `pay` charges the running flow what its path owes for `what`, once a job. */
typedef void (*LayoutCostPay)(void *what);

/* A new node of the entered job, unanswered. */
LayoutCostNode layout_cost_new(void);
LayoutCostNode layout_cost_new_paid_by(LayoutCostPay pay, void *what);

/* Opens `k` as the scope, and closes it: `answered` when what it stands for is whole. Closed unanswered, it is opened again
   where the computation goes on. */
void layout_cost_open(LayoutCostNode k);
void layout_cost_close(LayoutCostNode k, bool answered);
/* The scopes open now, and closing every one past `n`, unanswered: a body's run that a miss unwound. */
uint32_t layout_cost_scopes(void);
void layout_cost_unwind(uint32_t n);

/* An answer of `k` is read: an edge of the open scope, or, in none, what the running path pays. */
void layout_cost_read(LayoutCostNode k);

/* thread_work_charge's question: takes `units` for the open scope, and answers whether it did. */
bool layout_cost_take(uint64_t units);

/* The units computed for scopes less the units paid, over this thread's lifetime. Added to the work a flow retired it is the
   work the thread did, which a rest is measured by. */
int64_t layout_cost_ahead(void);

/* The units under `k`, each node once, whatever was paid. For a dev build's comparison of two jobs. */
uint64_t layout_cost_under(LayoutCosts *c, LayoutCostNode k);

#endif
