/* What the answers of a layout job are computed from: what they cost, what of it a path has paid, and whether they stand after a
 * write. The work a job does once (a stacked question's body, a part of a line box fill, an intrinsic measurement) is a node: the
 * units charged while it was computed, and the nodes its answer was computed from. An element's style is an account beside them,
 * which the cascade's record keeps (core/css/css_cascade_pass.h).
 *
 * The scope is what is being computed: a charge (core/timing/thread_work.h) goes to it, an answer read in it is one it was
 * computed from, and the JS objects made in it are births on no path's clock. An answer read in no scope is the path's own.
 * Scopes nest where a read computes what it asks in place; a body's run that a miss unwinds closes the ones it left open
 * (layout_job.c). What a shed released and is computed again adds nothing. */

/* What a path pays. Computing charges no path. A path pays when an answer reaches it: the units of every node under that answer,
 * and of the styles those are computed from, that it has not paid for. That is a sum over a set, so it does not depend on who
 * computed the answer, in what order, or where the computation rested. A node computed again after a write is paid for again.
 *
 * The styles an answer is computed from are stated by its computation and not read off it: caches (a box's children asked, a
 * search for floats) answer a second reader with no style read, so the reads would make a cost depend on who came first. A
 * question is computed from the style of its element, and a run's measurement from those of its characters. */

/* What stands after a write: LayoutNG's reuse of a fragment whose box is clean and whose constraint space is the same. A node is
 * about an element. What it was computed from is on either side of that element's subtree: inside it, a write marks the element
 * itself (core/layout/layout_marks.h); outside it is this node's constraint space, the node's `outside`, in the order it was read:
 * other nodes, facts another computation wrote beside its answer, and elements whose styles were read. So a node stands where its
 * element is unmarked since it was last found to, and nothing outside has come out differently since, and nothing inside it is
 * looked at. A node read that is inside another's subtree gives that one its own outside, as far as it is outside there too. A
 * computation states what it read alone; its outside is made of that when a write is first asked about, so a layout no write is kept
 * over pays for none.
 * The outside is checked in the order it was read, up to the first that differs: what a computation would not have gone on to ask
 * is not asked. A node that comes out as it was before ends the matter for what is computed from it.
 *
 * Two nodes may each be computed from what the other wrote beside its answer while both were under way (a run of line boxes and a
 * float beside it, whose place the run's first line decides): what is outside of all such nodes together decides whether they
 * stand together. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_COST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/layout/layout_marks.h"
#include "core/layout/layout_question.h"

/* A node of the entered job's graph; 0 is none. */
typedef uint32_t LayoutCostNode;
/* A fact a node's computation wrote beside its answer for others to read (core/layout/flow_placement.h); 0 is none. */
typedef uint32_t LayoutCostFact;

/* A layout job's nodes, owned by it. A zeroed one is empty. */
struct LcNode;
struct LcStyle;
struct LcOutside;
struct LcScope;
struct LcFact;
struct LcCheck;
typedef struct {
    struct LcNode  *node;
    uint32_t        n, cap;
    struct LcStyle *style;
    uint32_t        nstyle, style_cap;
    uint32_t        style_free;  /* the first style of a node computed again, as LcNode.styles */
    struct LcFact  *fact;
    uint32_t        nfact, fact_cap;
    uint32_t       *item;       /* every node's reads */
    uint32_t        nitem, item_cap;
    struct LcOutside *out;      /* and outside */
    uint32_t        nout, out_cap;
    uint32_t        closes;     /* how many nodes' outsides were made, */
    uint32_t       *looked;     /* the last of them that met each element, by its mark, */
    uint32_t        looked_cap;
    LayoutCostNode *closing;    /* and those still to be, innermost last */
    uint32_t        nclosing, closing_cap;
    uint32_t        runs;       /* how many times a node was begun */
    struct LcScope *scope;      /* the open scopes, innermost last */
    uint32_t        nscope, scope_cap;
    LayoutCostNode *walk;       /* what a payment, or a closing, has still to visit */
    uint32_t        walk_cap;
    struct LcCheck *check;      /* the nodes being found to stand, innermost last */
    uint32_t        ncheck, check_cap;
    struct LcHeld  *held;       /* those that do where one still being found to does */
    uint32_t        nheld, held_cap;
    uint32_t        style_run;  /* the run that stated a style last, and which */
    const lxb_dom_element_t *style_el;
    int             unpriced;   /* the unpriced spans open where the job is computed: 0, but for a dev build's check */
} LayoutCosts;
void layout_costs_release(LayoutCosts *c);

/* A new node of the entered job, not whole. `el` is the element it is about and whose style it is computed from. `question` is a
   stacked question's (core/layout/layout_job.h), in memo slot `v`, about `about`, whose box a question may name by its first part. */
LayoutCostNode layout_cost_new(lxb_dom_element_t *el);
LayoutCostNode layout_cost_question(LayoutQuestion q, unsigned v, lxb_dom_element_t *about);
/* A new node of a search of `el`'s content that asks no layout question, which `ask` makes again after a write: true once it has
   answered, or false ("not yet"). It is computed from no style that is charged. */
typedef bool (*LayoutCostScan)(lxb_dom_element_t *el);
LayoutCostNode layout_cost_scan(lxb_dom_element_t *el, LayoutCostScan ask);
/* `k`'s answer does not stand: it is as a new one, and what it wrote is no fact. */
void layout_cost_restart(LayoutCostNode k);

/* Opens `k` as the scope, and closes it: `whole` when its answer is. Closed before that, it is opened again where the
   computation goes on. */
void layout_cost_open(LayoutCostNode k);
void layout_cost_close(LayoutCostNode k, bool whole);
/* The same round work that is in no answer's cost: what a style or a tree's sheets are made of, whose accounts state a price of
   their own, and what only the first of several readers would be found to have done. */
void layout_cost_open_none(void);
void layout_cost_close_none(void);
/* The node whose answer is being computed, 0 for none. */
LayoutCostNode layout_cost_scope(void);
/* What is open now, and ending all that was opened since: a body's run that a miss unwound. */
typedef struct { uint32_t scopes, checks, held; } LayoutCostDepth;
LayoutCostDepth layout_cost_depth(void);
void layout_cost_unwind(LayoutCostDepth to);

/* The write `k`'s answer last came out differently after; and that the one it has just come to, computed again, is what it was
   when that was `since`. */
uint32_t layout_cost_changed(LayoutCostNode k);
void layout_cost_same(LayoutCostNode k, uint32_t since);

/* Whether `k`'s answer, or as much of it as there is, stands after the writes since it was last found to. `ask` is whether a
   question outside it that does not stand is asked again: LAYOUT_COST_NOT_YET then leaves one deferred for the caller's drive, as
   an ask's "not yet" does, and otherwise says that it cannot be told. */
typedef enum { LAYOUT_COST_STANDS, LAYOUT_COST_STALE, LAYOUT_COST_NOT_YET } LayoutCostStanding;
LayoutCostStanding layout_cost_stands(LayoutCostNode k, bool ask);
/* The same of fact `f`, which stands with what its writer had read when it wrote it, whether or not the rest of its writer's answer
   does: a float is placed from the edge the lines beside it state before they ask where it is. */
LayoutCostStanding layout_cost_fact_stands(LayoutCostFact f, bool ask);

/* The answer of `k` is read: the open scope is computed from it, or, in none, the running path pays. */
void layout_cost_read(LayoutCostNode k);
/* The same, of an answer the open scope's was found to hold by and not computed from: which scroll bars a container has, whose
   finding computes that answer too. The path pays for both, and layout_cost_under tells the one. */
void layout_cost_read_aside(LayoutCostNode k);
/* The answer the open scope computes tells of the bars a container is tried with or was found to have. */
void layout_cost_tells_of_bars(void);
/* The open scope, a node's, is computed from `el`'s style. */
void layout_cost_from_style(lxb_dom_element_t *el);
/* The open scope looks at `el`'s style, whose record (core/css/css_cascade_pass.h) holds in `seen` which scope did last and `el`'s
   mark; zeroed before the first. */
typedef struct { uint32_t run; LayoutMarkOf mark; } LayoutCostLook;
void layout_cost_look(const lxb_dom_element_t *el, LayoutCostLook *seen);
/* `el`'s style, which is whole, is read. In no scope the running path pays for it. */
void layout_cost_read_style(lxb_dom_element_t *el);
/* The sheet set `sheets` is read for more than an element's style; the same. */
struct CssAuthorSheets;
void layout_cost_read_sheets(struct CssAuthorSheets *sheets);

/* A new fact, written by none; that the open scope wrote it, `same` being whether it was the same before; whether it is one still:
   its writer has written it since it was begun last; its writer; and that it is read. One that is looked at alone says that there
   is nothing its reader could read, which a reader its writer has not run for finds as well: that reader's answer is computed from
   it and does not cost what its writer did. */
LayoutCostFact layout_cost_fact(void);
void layout_cost_fact_wrote(LayoutCostFact f, bool same);
bool layout_cost_fact_is(LayoutCostFact f);
LayoutCostNode layout_cost_fact_writer(LayoutCostFact f);
void layout_cost_read_fact(LayoutCostFact f);
void layout_cost_look_fact(LayoutCostFact f);
/* Whether `k` is being computed: begun, and not whole. */
bool layout_cost_is_open(LayoutCostNode k);

/* thread_work_charge's question: takes `units` for the open scope, and answers whether it did. */
bool layout_cost_take(uint64_t units);

/* The units flows' steps computed in scopes, and the units paths paid, over this thread's lifetime: what the two accounts of
   solver/engine.h's engine_service_work differ by. What is computed outside a step, or in an analysis span, no flow is served
   for, and nothing read there is paid. */
int64_t layout_cost_computed(void);
int64_t layout_cost_paid(void);

#if APICLIENT_DEV
/* The units under `k` in `c`, each node once, whatever was paid, without the styles', into `*sum`, and into `*bars` whether an
   answer among them tells of a container's bars; false where one of them is still being computed. For a dev build's comparison of
   two jobs. */
bool layout_cost_under(LayoutCosts *c, LayoutCostNode k, uint64_t *sum, bool *bars);
#endif

#endif
