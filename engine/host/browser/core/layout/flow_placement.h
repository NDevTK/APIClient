/* What a layout job knows about a box's placement: two facts in one record, each an answer a walk already
 * computed. Where a box sits on CSS 2.1 §9.4.1 "Block formatting contexts"' stack, and where its border box is
 * (CSS 2 §8.1's origin, placed through CSS 2.1 §10.1's cases). A box's contribution to its parent's stack and its
 * containing block's extents are not here: they are layout questions (core/layout/layout_job.h). The two are functions of the same inputs, the tree and the cascade, so they share one table keyed by
 * element, one probe and one lifetime. */

/* The stack position is a record the walk writes, not a remembered return value. §9.4.1 lays boxes out "one
 * after the other, vertically, beginning at the top of a containing block", so a walk of one container
 * establishes every child's top; `block_flow_child_top_ask` asks about one child, and a memo of its return value
 * would still run one walk of N children per child asked. The walk reports every position it passes, so the
 * first ask about any child answers its siblings'. The origin is a recursion over ancestors, for
 * which remembering the return value is the collapse; its section below states that. */

/* The record's lifetime is its job's (layout_job_placement). An entry is an answer about the current tree where the computation
 * that wrote it stands after the last write to the document (core/layout/layout_cost.h), and else is none; its writer writes over
 * it when it is run again. Each served answer
 * is still checked against its own derivation where that is cheap: a position written twice must agree, and
 * core/layout/flow_position.c re-derives a recorded origin's equation at each hit.
 * RETIREMENT: this component goes when layout produces a box tree that paint reads, because a position is then
 * a field of the box rather than a function re-derived per ask. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_FLOW_PLACEMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_FLOW_PLACEMENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/block_flow.h"
#include "core/layout/flow_position.h"
#include "core/layout/layout_cost.h"
#include "core/layout/table_box.h"

/* The record's storage, owned by a layout job. `tab` is a power-of-two table, NULL with `cap` 0 before the
   first entry; `release` frees it and leaves the record empty. */
struct FpSlot;
typedef struct {
    struct FpSlot  *tab;
    size_t          cap, used;
    uint32_t        restyles;   /* flow_placement_record_restyled's calls */
} FlowPlacementRecord;
void flow_placement_record_release(FlowPlacementRecord *r);
/* The styles the record's boxes were laid out by were let go while its layout stands (layout_job_restyled): what it says
   of styles already asked holds no more. */
void flow_placement_record_restyled(FlowPlacementRecord *r);
/* The bytes the record's allocations asked for: its table, its entries and their anonymous box and float lists. */
size_t flow_placement_record_bytes(const FlowPlacementRecord *r);

/* Whether the current job holds a record. Read by assertions and by nothing that decides what to compute. */
bool flow_placement_is_held(void);

/* ONE BOX PLACED BY §9.4.1's WALK, at its TOP BORDER EDGE in the frame core/layout/block_flow.h's
   `block_flow_child_top_ask` answers in — the distance from the containing block's top CONTENT edge. Called for
   every in-flow child a walk passes, with no test of whether anybody will ask: the walk has the number in hand
   and deciding here who might want it is the throw-away this component exists to end.
   A no-op when no record is held, which keeps the walk's own code free of a mode.
   `el` is a box on the walked container's CSS 2.2 §9.2.1.1 "Anonymous block boxes" box list, which is not
   the same thing as a child of it: §9.2.1.1 makes a block-level box inside a broken inline box "a sibling of
   those anonymous boxes". The position is a distance down the stack of the box's own containing block, which
   §10.1's second case makes the container that recorded it; the caller asserts membership at the write. */
void flow_placement_record(const lxb_dom_element_t *el, CssPx top);

/* The ask, counted whether or not a record is held — the recording point is the question and never the
   outcome. Answers TRUE and
   writes `*out` when this record holds the box; FALSE means the caller owes §9.4.1's walk and must report it
   with `flow_placement_walked` so the census closes. */
bool flow_placement_ask(const lxb_dom_element_t *el, CssPx *out);

/* THE SAME LOOKUP WITH NO CENSUS ON IT — the entry an ASSERTION takes. §Offensive-programming requires an
   assertion's condition to be side-effect-free, and an ask counted from inside a `DCHECK` would make
   `asks == served + walks` false in a dev build and true in a release one, so the census would be a fact
   about which build took the measurement rather than about the render. */
bool flow_placement_peek(const lxb_dom_element_t *el, CssPx *out);

/* …AND THE WALK THAT ASK COST. Called by the one caller of `flow_placement_ask` on its FALSE arm, immediately,
   so that `asks == served + walks` holds at every instant and not merely at the end. */
void flow_placement_walked(void);

/* ---- CSS 2 §8.1 "Box dimensions"' border-box origin, placed through CSS 2.1 §10.1's cases ------------
 * A memo of a return value, because the origin is a recursion over ancestors: §10.1's second case derives a
 * box's point from its containing block's, so an element whose ancestors are answered costs one equation,
 * and a tree of N boxes derives N points rather than one chain per ask.
 * core/layout/flow_position.c re-derives the second-case equation at every answer this record serves, out of
 * the cascade, reading the containing block's point from this record rather than through the entry, so the
 * check is O(1) and cannot trigger a check. `derived_from` is the containing block when the second case
 * produced the point and NULL on every other arm (the root, the out-of-flow arms, CSS 2.1 §17.5 "Visual
 * layout of table contents"'), which have no second route to check. */
bool flow_placement_origin_ask(const lxb_dom_element_t *el, FlowPoint *out, const lxb_dom_element_t **cb_out);
bool flow_placement_origin_peek(const lxb_dom_element_t *el, FlowPoint *out, const lxb_dom_element_t **cb_out);
void flow_placement_origin_record(const lxb_dom_element_t *el, FlowPoint origin,
                                  const lxb_dom_element_t *derived_from);

/* ---- What a container's §9.4.1 stack writes for its other readers ----------------------------------------
 * The stack (core/layout/layout_job.h's LAYOUT_Q_BF_WALK, run once per job and resumed where it stopped) writes
 * these as it passes them, so a reader asks the stack and then reads the record. A second write of one fact
 * must agree (asserted), because a stack staged mid-step writes that step again when it resumes. */

/* CSS 2.2 §9.2.1.1 "Anonymous block boxes" of one container, appended as the stack lays each out and closed
   when it answers, so `peek` sees a container's boxes only once all of them are there. `peek` counts nothing;
   `ask` counts an ask and, when held, a serve; a reader whose ask missed reports the stack it then asks with
   `anon_derived`. The census `asks == served + derived` is asserted in `flow_placement_census`. */
bool flow_placement_anon_peek(const lxb_dom_element_t *el, const BlockFlowAnonBox **v, size_t *n);
bool flow_placement_anon_ask(const lxb_dom_element_t *el, const BlockFlowAnonBox **v, size_t *n);
void flow_placement_anon_derived(void);
void flow_placement_anon_append(const lxb_dom_element_t *el, BlockFlowAnonBox box);
void flow_placement_anon_close(const lxb_dom_element_t *el);

/* The stack's state where one of §9.2.1.1's runs starts: the running position, the open margin run's extrema
   and whether that run still escapes through the container's top edge, which is what CSS 2.1 §10.3.7's and
   §10.6.4's static position reads at the run its hypothetical box falls in. `after` is the block-level box the
   run follows, NULL for the container's first run. */
typedef struct {
    CssPx pos, run_pos, run_neg;
    bool  escaping;
} FlowRunStart;
void flow_placement_run_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                               FlowRunStart s);
bool flow_placement_run_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                             FlowRunStart *out);

/* Where the line boxes of one of §9.2.1.1's runs start in the context root's content-box frame: the top content
   edge of the box that establishes their inline formatting context (the anonymous block box, or the container
   when the run is its whole content), keyed as the run start is. The fill reads it to shorten the line boxes
   beside the context's floats. */
void flow_placement_run_top_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx top);
bool flow_placement_run_top_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx *out);

/* CSS 2.1 §17.4's table box on its wrapper box's stack: the distance from the wrapper's top content edge to the
   table box's top border edge, keyed by the table element. */
void flow_placement_table_box_record(const lxb_dom_element_t *table, CssPx top);
bool flow_placement_table_box_peek(const lxb_dom_element_t *table, CssPx *out);

/* CSS 2.1 §17.2.1's anonymous table `table` on its container's stack: the distance from the container's top
   content edge to its wrapper box's top border edge, keyed by the run's first part. */
void flow_placement_anon_table_record(TableRef table, CssPx top);
bool flow_placement_anon_table_peek(TableRef table, CssPx *out);

/* CSS 2.2 §9.5's floats in the block formatting context `root` establishes, in document order, as
   block_flow_context_floats_ask gathers them; keyed by the context root. `begin` answers the search's cost node
   (core/layout/layout_cost.h), whose scope an activation of it runs in, and in `*at` the node it examines next, NULL for the
   first: a search a write moved starts again. The list is appended while the search runs and closed when it ends, which answers
   whether it is the one before the write; `hold` keeps its place when a resting drive stops it. A peek answers only a closed list
   that stands, which the record owns. */
LayoutCostNode flow_placement_floats_begin(lxb_dom_element_t *root, LayoutCostScan ask, lxb_dom_node_t **at);
void flow_placement_floats_append(const lxb_dom_element_t *root, lxb_dom_element_t *f);
void flow_placement_floats_hold(const lxb_dom_element_t *root, lxb_dom_node_t *next);
bool flow_placement_floats_close(const lxb_dom_element_t *root);
bool flow_placement_floats_peek(const lxb_dom_element_t *root, lxb_dom_element_t *const **v, size_t *n);

/* CSS 2.2 §9.5.1's placement of one float: its MARGIN box in its context root's content-box frame (x from that
   box's left content edge, y from its top content edge), and which side it floats to. */
typedef struct {
    CssPx left, top, width, height;
    bool  right;
} FlowFloatBox;
void flow_placement_float_box_record(const lxb_dom_element_t *f, FlowFloatBox b);
bool flow_placement_float_box_peek(const lxb_dom_element_t *f, FlowFloatBox *out);
/* The same, a read: where a question decides whether the placement stands after a write, it is asked again. */
bool flow_placement_float_box_read(const lxb_dom_element_t *f, FlowFloatBox *out);

/* Where a box's block formatting context puts it, written by its parent's walk before the box is asked, so the
   box's own walk can place its contents against the context while that parent walk is still open. In the context
   root's content-box frame, the box's top border edge is `base` plus CSS 2.1 §8.3.1's collapse of the run
   `run_pos`/`run_neg` (the margins met and not yet resolved) with the box's own top run. A `cleared`
   box has CSS 2.2 §9.5.2 clearance: its top border edge is `base`, and its own top run is spent (the run is empty). */
typedef struct {
    CssPx base, run_pos, run_neg;
    bool  cleared;
} FlowBfcEntry;
void flow_placement_bfc_entry_record(const lxb_dom_element_t *el, FlowBfcEntry e);
bool flow_placement_bfc_entry_peek(const lxb_dom_element_t *el, FlowBfcEntry *out);
/* A block container's top content edge in its context root's content-box frame, recorded by its own walk once
   its top margin is resolved, or by a run of line boxes its margins escape to; a context root's own is zero. A walk under way
   peeks at whether it is resolved yet. */
void flow_placement_bfc_frame_record(const lxb_dom_element_t *el, CssPx top);
bool flow_placement_bfc_frame_peek(const lxb_dom_element_t *el, CssPx *top);
bool flow_placement_bfc_frame_read(const lxb_dom_element_t *el, CssPx *top);
/* Asks the walk that recorded it again where it may not stand, so that a question the walk asks too can read it: false ("not
   yet") with that suspended. */
bool flow_placement_bfc_frame_settle_ask(const lxb_dom_element_t *el);

/* CSS 2.2 §9.5's placement of a box that must not overlap the context's floats, written by its parent's walk
   before the box is asked: the band its border box takes, between the floats and its non-`auto` horizontal
   margins, as a left edge in its containing block's content-box frame and a width, which is the border box's
   when its `width` is `auto`; or, NULL, that no float is beside it. The answer, false for that and where its parent's walk has not
   written it, is a read, as flow_placement_float_box_read is. */
typedef struct {
    CssPx left, width;
} FlowFloatAvoid;
void flow_placement_float_avoid_record(const lxb_dom_element_t *el, const FlowFloatAvoid *a);
bool flow_placement_float_avoid_read(const lxb_dom_element_t *el, FlowFloatAvoid *out);

/* CSS 2.2 §9.4.2's establishing condition over block container `el`'s content (core/layout/block_flow.h's ask): a search as the
   floats' is, `*begun` whether it has a place, `*at`, to go on from, and `record` answers whether the condition is what it was. */
LayoutCostNode flow_placement_inline_context_begin(lxb_dom_element_t *el, LayoutCostScan ask, bool *begun,
                                                   BlockFlowInlineScan *at);
void flow_placement_inline_context_hold(const lxb_dom_element_t *el, const BlockFlowInlineScan *at);
bool flow_placement_inline_context_record(const lxb_dom_element_t *el, bool establishes);
bool flow_placement_inline_context_peek(const lxb_dom_element_t *el, bool *out);

/* core/layout/box_tree.h's children style ask over `box`: the last member it asked, which the next ask steps on
   from, or the end once every member is asked. One held before the record was restyled is none. */
void flow_placement_children_style_hold(const lxb_dom_element_t *box, BoxTreeChild asked);
bool flow_placement_children_style_peek(const lxb_dom_element_t *box, BoxTreeChild *out);

/* The census, in solver/result.c's vocabulary. Every field is a lifetime counter of this agent, so each
   may be differenced across two samples. `asks` counts §9.4.1 stack positions asked, `served` those this
   record answered, `walks` those that ran the walk; `asks == served + walks` is asserted. `placements`
   counts positions the walks reported; `placements / walks` is the amortization the record buys.
   `origin_*` is that recursion's asks, answers and derivations, closing the same way; the shortfall is `derived` because a missed ask runs one equation over an answered ancestor. A
   derivation made with no record held is still counted, so a run that holds none has `*_asks ==
   *_derived` and nothing served. */
typedef struct {
    long long asks;
    long long served;
    long long walks;
    long long placements;
    long long origin_asks;
    long long origin_served;
    long long origin_derived;
} FlowPlacementCensus;
void flow_placement_census(FlowPlacementCensus *out);

#endif /* ENGINE_HOST_BROWSER_CORE_LAYOUT_FLOW_PLACEMENT_H */
