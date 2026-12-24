/* A layout job: the evaluator layout questions (core/layout/layout_question.h) are asked through. It owns
 * the stack of open questions, a memo of answered ones, core/layout/flow_placement.h's placement record,
 * core/css/css_cascade_pass.h's cascaded-value record, core/layout/line_box.h's line box record and
 * core/layout/intrinsic_size.h's intrinsic size record. It is the analogue of LayoutNG's layout-result cache,
 * scoped to one job rather than hung on a box, because layout here is per-flow state with no box tree to hang it
 * on. */

/* The stack replaces C frames. A question is pushed when asked, and its body runs from the drive loop alone. The
 * body either completes (the entry is popped and its answer memoized) or meets a question the memo does not hold:
 * that question is pushed and the body's run ends, its entry left suspended. The drive computes the stack from the
 * top down, each body running again from its start or from the step its walk staged (LayoutWalkCursor), with every
 * answer it already met served from the memo.
 *
 * A run ends early in one of two ways. An ask (a function named `*_ask`) answers "not yet" and its caller returns
 * it. A read (LAYOUT_READ, core/layout/block_flow.h) answers a value, so where the memo holds none it unwinds to
 * the drive loop (`layout_job_miss`): nothing runs after a miss and no value is made up for it. What a run holds
 * when a read misses is therefore one of: scratch (`layout_job_scratch_alloc`), which the drive loop frees; another
 * component's object, held for the unwind to release (`layout_job_hold_begin`); a record's step, whose writes are one commit (`layout_job_commit_begin`) taken after its last read; or nothing. A
 * dev build checks at every run's end that the C heap grew by what the commits kept and no more. */

/* Why a stack ends. A question is a kind, an element, a parameter and the context it was asked in. No DOM write happens
 * while a job is alive, so the elements are finitely many; a parameter is a bounded code; and a context is a
 * repetition-free sequence of the document's grid and flex containers, since entering one already in it changes
 * nothing. So the questions are finitely many, none is on the stack twice (an ask of one already there is a cycle and
 * is answered at once), and the stack is bounded by the document and not by a limit. */

/* Which job. A job its driver entered (`layout_job_enter`) is current for that activation, and every layout read
 * happens inside one: with none entered the read is refused (lj_current), and a computed value read with no
 * record held is refused (css_computed_style_require_record).
 *
 * Memo validity. An answer is a function of the document, the cascade and what layout_job_take lists. No DOM write may
 * happen while a job's activation holds the thread (asserted at solver/dom_cow.c's write entries). Between two
 * activations the job is a step's or its flow's: a write of that flow marks the boxes it reaches in the flow's
 * (layout_job_boxes_written), whose answers are then found to stand or computed again when they are asked
 * (core/layout/layout_cost.h), or frees it, and one a step made while it held the job is refused at the next
 * `layout_job_enter`; every other flow's writes stay in that flow's delta. A host-time baseline write while a job is alive
 * is refused at solver/dom_cow.c. */
/* NAMED RESIDUAL, the reads outside a body. Not covered: a read no body's run is beneath (a step machine's own frame,
 * after or beside its asks) drives its question in place, one drive above a step and never one above a body, and the
 * step cannot rest there. Next: those reads asked under the step's resting drive. How its absence shows: a flow's slice overrun inside a layout
 * member with `_layoutJobRests` flat. */

/* The resting drive. `scrollIntoView`'s step machine is the drive of its scrolling-area walk: a node's
 * border-box origin through CSS 2.1 §10.1's second case and through §9.4.2's line boxes (the establishing box,
 * its anonymous-box enumeration and its origin; core/layout/flow_position.h's and line_box.h's asks)
 * propagates "not yet" to the walk step, the questions it deferred stay suspended on the job across the rest,
 * and the next activation computes them before it retries the node. A resting drive also stops once its
 * activation has spent rest_unit_items(REST_UNIT_LAYOUT_WORK) of engine work, so a node whose derivation is wide
 * rests mid-node, and a body whose child list is long rests mid-walk, rather than only a deep one. */

/* NAMED RESIDUAL, the style of a query container. Not covered: an element's match reads its size containers' styles and
 * extents, and a question's formatter reads a style, so those functions call each other directly. The walk from the
 * root down (container_selector_extents_ask) answers each ancestor before its descendants, which keeps the nesting at
 * one style inside another; the call graph does not show that. Next: a settled style as a question kind. How its
 * absence shows: engine/recgate.mjs reports a cycle holding `cssom_style_ask`. */

/* NAMED RESIDUAL, a box's limits. Not covered: `uv_limit` derives a grid item's automatic minimum in its reader's frame,
 * so a run's measurement, the sizing rules and a static position call each other directly and may nest a frame for each
 * box a chain of them crosses. Next: a box's limits on one axis as a question kind, which cuts that cycle. How its
 * absence shows: engine/recgate.mjs reports a cycle holding `uv_limit`. */

#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_JOB_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_JOB_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs-step.h"

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/style_write_log.h"
#include "core/layout/control_text.h"
#include "core/layout/counters_attachment_context.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_marks.h"
#include "core/layout/sizing_context.h"
#include "core/dom/element_table.h"
#include "core/dom/selector_match.h"
#include "core/layout/flow_placement.h"
#include "core/layout/layout_question.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/line_box.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scrolling_area.h"
#include "core/paint/kept_paint.h"

typedef struct LayoutJob LayoutJob;

/* What LAYOUT_Q_BF_BOX answers: CSS 2.1 §9.4.1's contribution of one box to its parent's stack, with
   CSS 2.1 §8.3.1's two adjoining runs as their extrema and CSS 2.2 §10.8.1's baseline for the asked pass.
   LAYOUT_Q_BF_WALK answers the same shape for the stack of a box's own children, which the contribution's
   body asks for; the stack's body also writes what its other readers take from it into flow_placement.h's
   record. */
typedef struct {
    CssPx content_h, border_h;
    CssPx top_pos, top_neg, bottom_pos, bottom_neg;
    CssPx baseline;
    bool  collapse_through, is_table_wrapper, has_line_box;
} LayoutBfAnswer;

/* What a LAYOUT_Q_BF_WALK body stages at each step boundary: its §9.4.1 stack walk's loop state at the step its
   next run takes (core/layout/block_flow.c's BfWalk, with §8.3.1's runs as their extrema). The two nodes
   are the walk's enumeration cursor and stay valid across a rest by the memo validity argument above. */
typedef struct {
    lxb_dom_node_t *prev, *brk;
    size_t wi;
    bool   classified, ifc, at_run, run_inline, escaping, placed, clamped, has_line_box;
    CssPx  pos, clamp, run_pos, run_neg, esc_pos, esc_neg, baseline;
} LayoutBfCursor;

/* What a body whose question is a walk over many boxes stages at each step boundary: a stack's, or a scrolling area's. */
typedef union {
    LayoutBfCursor    bf;
    ScrollingAreaWalk area;
} LayoutWalkCursor;

/* What LAYOUT_Q_UV_SIZED answers: the used value of the final pass CSS 2.1 §10.4 "Minimum and maximum widths"
   ran, in the box css-sizing-3 §3.3 exposes, and, with `substituted`, the length that pass ran with in place of
   the computed one. */
typedef struct {
    CssPx used, len;
    bool  substituted;
} LayoutSized;

/* A length that may be absent: for LAYOUT_Q_BASELINE whether the container has a first baseline set, and its distance
   from the container's top content edge; for LAYOUT_Q_CB_EXTENT whether the extent is definite, and the extent. */
typedef struct {
    bool  has;
    CssPx px;
} LayoutMaybePx;

/* What a stacked question answers, one member per kind; a pointer is into the job's answer storage.
   `px` answers LAYOUT_Q_USED_VALUE_PX and LAYOUT_Q_SCROLLING_AREA (core/layout/used_value.h's used length), `sized`
   LAYOUT_Q_UV_SIZED and `content` LAYOUT_Q_CONTENT_BOX (its content extent), and `maybe` LAYOUT_Q_BASELINE
   (core/layout/box_baseline.h) and LAYOUT_Q_CB_EXTENT; `scroll_bar` LAYOUT_Q_SCROLL_BARS (core/layout/scroll_bars.h);
   `reach` LAYOUT_Q_OVERFLOW_REACH and `overflows` LAYOUT_Q_OVERFLOWS (core/layout/scrolling_area.h);
   `intrinsic` LAYOUT_Q_INTRINSIC_INLINE (css-sizing-3 §5.1's pair of content-box sizes); `origin` and `offset`
   LAYOUT_Q_ORIGIN and LAYOUT_Q_OFFSET (core/layout/flow_position.h's border-box origin, and where from); `bf` LAYOUT_Q_BF_BOX and LAYOUT_Q_BF_WALK; `grid`
   LAYOUT_Q_GRID_AXIS (core/layout/grid_track.c's sized axis); `flex_cross`, `flex_lines`, `flex_place` and
   `flex_main_block` the LAYOUT_Q_FLEX_ kinds of their names (core/layout/flex_line.c, flex_position.c and
   flex_intrinsic_size.h); `table_widths` and `table_heights` LAYOUT_Q_TABLE_WIDTHS and LAYOUT_Q_TABLE_HEIGHTS
   (core/layout/table_width.h, table_height.h); `float_box` LAYOUT_Q_FLOAT_PLACE's margin box
   (core/layout/float_placement.h); `percentage_height` LAYOUT_Q_PERCENTAGE_HEIGHT (core/layout/percentage_height.h). */
struct GridAxisAnswer;
struct TableUsedWidths;
struct TableUsedHeights;
struct FlexLinesAnswer;
struct FlexPlaceAnswer;
union LayoutAnswer {
    LayoutBfAnswer                bf;
    const struct GridAxisAnswer  *grid;
    CssPx                         flex_cross;
    const struct FlexLinesAnswer *flex_lines;
    const struct FlexPlaceAnswer *flex_place;
    IntrinsicInlineSizes          intrinsic;
    CssPx                         content;
    FlowPoint                     origin;
    FlowOffset                    offset;
    ScrollingAreaReach            reach;
    CssPx                         flex_main_block;
    CssPx                         px;
    const struct TableUsedWidths  *table_widths;
    const struct TableUsedHeights *table_heights;
    FlowFloatBox                  float_box;
    LayoutMaybePx                 maybe;
    LayoutSized                   sized;
    bool                          percentage_height;
    bool                          scroll_bar;
    bool                          overflows;
};

/* ---- driven jobs ---------------------------------------------------------------------------------------- */

/* The running flow's layout. A step takes it for its activations and releases it once it has read what it asked: the
   flow keeps it between, so the next step asks what the last one answered and pays for no more than the rest. `take`
   answers what the flow kept, and an empty job where nothing is; `release` keeps it, or frees it where it may not be kept. Both are the one door in every world, and layout_job.c's lj_outlives_task the one place
   that says how long it is kept. A step that takes one while another of its flow holds it gets an empty job, and the
   last released is kept. `release` asserts the job is not entered, no drive is open and no question is computing.
   Computing an answer moves no clock: the path pays for one, and for what it was computed from, when a step reads it
   (core/layout/layout_cost.h). What it has paid for is in the job, so it is a function of the path: a replay pays the
   same, and a flow holding one is re-executed and not written as a flow graph (solver/cold.c). */
/* What the layout's answers read, beside the tree and the cascade: the initial containing block, a style image's natural size, a
   font's face, a control's value and an option's selectedness, a shadow root and a slot's assigned nodes; and an image's natural
   size and an animation's effect at the timeline's time, whose writes mark the element they are of (layout_job_box_written). Each write of one is a visual update
   (core/rendering/visual_update.h) that is not `ink`, which calls layout_input_written.
   NAMED RESIDUAL. Not covered: any write of one, and one of the tree, drops the whole layout. Next: the boxes such a write
   reaches marked, as layout_job_boxes_written does for a style. How its absence shows: `_layoutStackedDeferred` rising by the
   page's boxes for a write to one of them. */
LayoutJob *layout_job_take(void);
void layout_job_release(LayoutJob *job);
/* `job`'s cascade record. BORROWED. */
CssCascadeRecord *layout_job_cascade_of(LayoutJob *job);
/* An empty job whose cascade record resolves CSS Transitions Level 1 §3's after-change style; never kept. */
LayoutJob *layout_job_take_after_change(void);
/* The same for a layout no page code asked for: the rendering step's own, for the picture and the observers. A selector's
   test of an attribute that holds an unknown is then no question of the path's: it is answered by the unknown's example,
   or as the empty string's where it has none, and the job is provisional from there. layout_job_take gives page code no
   provisional layout, so the first read by page code that rests on such a test asks it, and forks there. */
LayoutJob *layout_job_take_for_picture(void);
/* Whether the entered job answers for the picture; false where none is entered. */
bool layout_job_for_picture(void);
/* The entered job answered such a test; `supposed` where the unknown holds no example. */
void layout_job_provisional(bool supposed);
/* The rendering step tells page code something it read off the entered job: an observer's entry, an animation's or a
   transition's start. Where an answer the job rests on was supposed for an unknown with no example, the path is none the
   page is known to take from here (flow_mark_supposed).
   Named residual. Not covered: the arm whose attribute the test would have answered otherwise, whose callback never runs.
   Next diff builds: the test asked where the entry is queued, of the elements it is about. Absence shows as: an observer's
   callback that a stored class alone brings about, never run. */
void layout_job_told_page(void);
/* An input of layout was written that is no cascade input. */
void layout_input_written(void);
/* Whether the flow's kept layout names `el`, an element with no box: its styles, which any question of it reads, or a write that
   reached it. One it names is let go of with it, since the names are addresses. */
bool layout_job_kept_names(const lxb_dom_element_t *el);
/* Inputs of the styles were written that no answer of layout's is a function of, and `job` is what the flow keeps: the styles of
   `el` and of what is below it go, and its layout stays; and with those of each element the write reached let go, the job is of
   the inputs as they are now (solver/flow.c's flow_running_cascade_reach_written). */
void layout_job_restyled(LayoutJob *job, lxb_dom_element_t *el);
void layout_job_inputs_moved(LayoutJob *job);
/* Styles were written that layout reads, those of the `reached` elements and of what is below them alone: `job`'s answers are marked
   (core/layout/layout_marks.h), and those the marks reach are computed again when they are asked. The paint goes, unless the write
   moved planes alone (`reach`, core/css/css_property_consumer.h). False where the write may reach another answer, and the job is to
   be dropped.
   NAMED RESIDUAL, counters. Not covered: a job that numbered boxes, since the walk that does it reads every box before the one it
   numbers. Next: that walk a node (core/layout/layout_cost.h) its readers' answers are computed from. How its absence shows:
   `_layoutJobsKept` standing for a layout write on a page with an ordered list. */
bool layout_job_boxes_written(LayoutJob *job, const ElementTable *reached, CssPropertyReach reach);
/* The same of one element, whose box is otherwise than it was: a value of its effect stack, or the picture it shows. */
bool layout_job_box_written(LayoutJob *job, lxb_dom_element_t *el, CssPropertyReach reach);
/* The paint kept with `job` (core/paint/kept_paint.h), of a document its answers are of. A shed keeps it. */
KeptPaint *layout_job_kept_paint(LayoutJob *job);
/* The log of the writes that kept `job` (core/css/style_write_log.h). */
StyleWriteLog *layout_job_style_writes(LayoutJob *job);
/* The same of the job whose activation holds the thread. */
KeptPaint *layout_job_entered_paint(void);
/* Whether the running flow keeps a layout the next step would take. */
bool layout_job_kept(void);
/* Frees `job` whatever it holds: a flow's kept one at a write or the flow's teardown (solver/flow.c). */
void layout_job_discard(LayoutJob *job);

/* Make `job` current for one activation, and give the thread back. `enter` asserts no job's activation
   holds the thread; `leave` asserts no drive is open and every entry left is suspended, which is what makes a
   rest point taken after it carry nothing but the memo and questions not yet asked of a body. */
void layout_job_enter(LayoutJob *job);
void layout_job_leave(LayoutJob *job);

/* The driver takes a rest point with `job` alive: called inside the running step machine's step, which then returns
   JS_STEP_YIELD. The step is marked rested (JS_FlowStepRest), so its next entry is not counted again and where the
   rest fell moves no work. Answers memoized before it and served after it are what the census counts as served
   across a rest. */
void layout_job_rested(LayoutJob *job);

/* A driven job held in a step state. The clone answers a job with an empty memo, empty records and no
   suspended questions: all are re-derivable, so a forked arm re-derives them rather than sharing or copying
   them, and re-asks the node its walk's cursor still names. A job has no interior
   pointers a machine holds, so a declarer passes no cursors. */
/* NAMED RESIDUAL, the cold park of a resting job. Not covered: the ops have no `writes`/`write`/`read`, so a
   flow graph cannot write a member whose step holds a job, and a park rebuilds that member by re-executing its
   recipe. Next: the job written in its shed form (layout_job_shed's paid keys, suspended entries with their
   staged walks, sizing contexts and the records' parts in progress) and read back so a paid key re-derives in a
   residency span. How its absence shows: a `stepField tree` gap on a member parked inside a layout step. */
extern const JSStepTreeOps layout_job_step_ops;

/* Whether a job's activation holds the thread (a job is entered), and how many driven jobs are alive. Read by
   solver/dom_cow.c's write entries, which assert against both; nothing branches on them. */
bool layout_job_holds_thread(void);
size_t layout_job_alive(void);

/* What the driven jobs alive hold: how many, and the C heap bytes (solver/c_alloc.h's chunk bytes) their own
   allocation and their activations left live. A job's activations allocate only for its stack, memo and records,
   up to what the member a machine computes allocates for its answer, so the sum is the jobs' share of `cLiveKiB`
   to within those answers. A gauge. */
typedef struct {
    size_t  jobs;
    int64_t bytes;
    long    sheds;        /* lifetime: the jobs layout_job_shed emptied */
    int64_t shed_bytes;   /* lifetime: the bytes those sheds gave back, measured */
    int64_t shed_placement_bytes;   /* lifetime: the bytes the placement records held at those sheds, asked */
} LayoutJobHeld;
void layout_job_held(LayoutJobHeld *out);

/* A driven job resting between its machine's activations, which RAM pressure may shed: the flow whose step
   entered it last (NULL before its first activation) and the bytes it holds. layout_job_resting answers every
   driven job that holds no unanswered decline and holds at least twice what it held when it was last shed, in a
   malloc'd array of `*n` the caller frees (NULL with `*n` 0 when there is none); asserts no job's activation
   holds the thread. A shed job re-derives what it held before it goes further, so the doubling keeps the bytes
   a job re-derives within the bytes of its walk's own progress, and a walk whose working set does not fit is
   sold rather than re-derived for ever. */
typedef struct {
    LayoutJob  *job;
    const void *flow;
    int64_t     bytes;
} LayoutJobResting;
LayoutJobResting *layout_job_resting(size_t *n);

/* Releases a resting job's memoized answers, its cascade record's completed answers (css_cascade_record_shed), its
   line box records' complete fills (line_box_record_shed) and its intrinsic size records' answers
   (intrinsic_size_record_shed), the re-derivable state State isolation sheds, and keeps
   what its path paid for: each answered question's key, its suspended questions with their staged walks, its sizing
   contexts, the cascade's parked builds, the fills and walks in progress and its placement record. An ask of a paid key whose answer was released re-derives it in
   a residency span (core/timing/thread_work.h) and answers as the hit the job's no-pressure twin saw, so the
   job's control flow, allowances and rest points are the twin's. Asserts the job rests (not entered, no drive
   open, every entry suspended, no sizing context) and holds no decline. Returns the C heap bytes the release
   gave back, measured.
   Named residual. Not covered: the placement record is kept whole. Next: its entries a closed stack wrote
   released, and re-derived in a residency span by re-running that stack at the read that finds them paid.
   Absence shows as: `layoutShedKiB` per shed far below the `layoutJobKiB` per job it came out of. */
size_t layout_job_shed(LayoutJob *job);

/* The placement record (core/layout/flow_placement.h) of the job that holds it now: a driven job's while it
   is entered, and NULL otherwise. The record is the job's and is released with its memo. */
FlowPlacementRecord *layout_job_placement(void);
/* The same for css-cascade-5 §4.2's cascaded-value record (core/css/css_cascade_pass.h). */
CssCascadeRecord *layout_job_cascade(void);
/* What the held job's answers cost (core/layout/layout_cost.h), or NULL where no job is entered. */
LayoutCosts *layout_job_costs(void);
/* What the writes the held job was kept over reached (core/layout/layout_marks.h), or NULL where no job is entered. */
LayoutMarks *layout_job_marks(void);
/* The held job's counters walks (core/layout/counters_attachment_context.h), or NULL where no job is entered. */
CountersAttachmentRecord *layout_job_counters(void);
/* The texts the held job's form controls show (core/layout/control_text.h), or NULL where no job is entered. */
ControlTextRecord *layout_job_control_texts(void);
/* The same for CSS 2.2 §9.4.2's line box record (core/layout/line_box.h). */
LineBoxRecord *layout_job_line_boxes(void);
/* The same for css-sizing-3 §5.1's intrinsic size record (core/layout/intrinsic_size.h). */
IntrinsicSizeRecord *layout_job_intrinsic_sizes(void);
/* The held job's sizing contexts (core/layout/sizing_context.h), under which its memo and the records above are read, or NULL
   where no job is entered. */
SizingContexts *layout_job_sizing_contexts(void);
/* Whether the held job is one a dev build computes an answer afresh in, to compare with a served one. */
bool layout_job_is_checking(void);

/* ---- the drive ------------------------------------------------------------------------------------------ */

/* A drive is a frame that computes every question deferred beneath it before it returns. `begin` takes the current
   job and marks the stack; `next` hands back the topmost suspended question above the mark, now computing, or
   answers false when none is left; `end` asserts the stack is back at the mark. */
typedef struct LayoutJobDrive {
    LayoutJob  *job;
    size_t      base;
    unsigned    nest;
    bool        rests;      /* begun by `layout_job_drive_begin_resting` */
    const char *file;       /* the site that began it, and the job's innermost drive site it replaced */
    int         line;
    const char *outer_file;
    int         outer_line;
    struct apiclient_gap_site *gap;   /* the beginning site's record of `next`'s DFAIL */
} LayoutJobDrive;

/* `gap` is the caller's static record of the DFAIL `next` reaches when this drive computes a question in place beside
   a step's resting drive: that DFAIL names a capability of the caller, so it is stated at the caller. */
void layout_job_drive_begin_at(LayoutJobDrive *d, const char *file, int line, struct apiclient_gap_site *gap);
#define layout_job_drive_begin(d) do { \
    APICLIENT_GAP_CALLER_SITE(layout_job_drive_gap_, "this drive ran a question deferred under a resting layout " \
        "job to completion, so the step machine owning the job cannot rest there. BUILD this caller as an ask " \
        "that answers \"not yet\" to the resting drive"); \
    layout_job_drive_begin_at((d), __FILE__, __LINE__, &layout_job_drive_gap_); \
  } while (0)
bool layout_job_drive_next(LayoutJobDrive *d, LayoutQuestion *q, size_t *at);
void layout_job_drive_end(LayoutJobDrive *d);

/* A drive whose driver rests (a step machine's, on its entered job). `begin_resting` asserts it is the job's
   outermost drive, takes every suspended entry the last activation left as its own and computes them first, and asks the
   styles a restyle let go, so the step asks again over their answers; it answers false when an allowance was spent computing them, and the
   step then rests asking nothing, since an ask could meet one of them still suspended
   (a driver whose loop drives first may discard the answer, which that drive repeats). `spent` answers whether
   this activation has spent rest_unit_items(REST_UNIT_LAYOUT_WORK) of engine work, tested its
   rest_unit_items(REST_UNIT_CASCADE_RULES) style rules or emitted its rest_unit_items(REST_UNIT_CASCADE_EMITS)
   rules, or holds a declined match; `end` on a resting drive first computes the questions left suspended (block_flow_drive_deferred) until
   none is left or an allowance is spent, leaves the rest in place for the next activation, and asserts none is
   computing. So an ask under a resting drive answers "not yet" by suspending a question or by spending an
   allowance, and its step rests either way. */
bool layout_job_drive_begin_resting(LayoutJobDrive *d);
/* One activation of a step's layout: `run` under a resting drive on `job`, which the step owns. `run` asks, then
   reads what its asks answered, and answers false ("not yet") where one of them did, holding its place in `arg`. A
   fork or a shed empties the job, so what `run` reads it asks in the same activation. Returns 0 once `run` answered
   true, with the job kept for the caller to run again or free, or a step code the machine returns unchanged, after
   which it calls again. */
typedef bool (*LayoutJobRun)(JSContext *ctx, void *arg, LayoutJobDrive *d);
int layout_job_activate(JSContext *ctx, JSStepHdr *hdr, LayoutJob *job, LayoutJobRun run, void *arg);
bool layout_job_drive_spent(const LayoutJobDrive *d);
/* Whether the innermost drive is a resting one whose allowance is spent: the one condition, besides a suspended
   question (layout_job_deferred), under which an ask under it answers "not yet". A walk over a page-grown sequence
   (a line box fill's items, a scan of a box's descendants for CSS 2.2 §9.5's floats or §9.4.2's establishing
   condition) reads it before each step and holds its place where it answers true. */
bool layout_job_allowance_spent(void);
/* Whether a question is left suspended above the drive's mark: what an ask that answered "not yet" leaves
   when the drive's allowances are not what stopped it. */
bool layout_job_drive_pending(const LayoutJobDrive *d);

/* Whether an ask under the innermost open drive deferred a question: the top of the current job's stack, above
   that drive's mark, is suspended. A body's own entry computes until it returns, so this reads the asks made
   since. */
bool layout_job_deferred(void);

/* Whether a resting drive is innermost, the one condition under which the allowances above are spent. */
bool layout_job_rests_innermost(void);
/* The items and box metrics a step of a line box fill (core/layout/line_box.h) took, charged as
   core/timing/thread_work.h's line work, a metric as THREAD_WORK_LINE_ITEMS_PER_METRIC items. */
void layout_job_line_items_charge(size_t n);
void layout_job_line_metrics_charge(size_t n);

/* ---- the stacked questions --------------------------------------------------------------------------------- */

/* True with `*out` written when the current job's memo holds stacked question `q`'s answer in the current sizing
   context; it pushes nothing and re-derives nothing, so a dev check may call it inside an unpriced span. */
bool layout_job_peek(LayoutQuestion q, LayoutAnswer *out);
/* The bars container `of`, an element or a document's node, had as the job first asked since the last write it was kept over, which
   `read` then tells: one pair for all the job computes, whatever scroll_bars_keep has written since. */
int layout_job_last_bars(const lxb_dom_node_t *of, int (*read)(const lxb_dom_node_t *of));
/* What the job has answered LAYOUT_Q_SCROLL_BARS question `q` in the current sizing context, for the context's own answers, which
   no computation has asked; false where it has not. It outlives a shed of the answers, since which of them hold turns on it.
   Two containers' answers may hold on each other's, one's found while the other was tried: they do where each has the bars the
   other was found with. `rest_on` gives its reads and its cost, beside the answer's own, to who reads an answer that holds
   on it. */
bool layout_job_found_bar(LayoutQuestion q, bool *out);
void layout_job_rest_on_bar(LayoutQuestion q);

/* Ask a question. Asserts a drive is open: every ask has one
   beneath it on the C stack. True with `*out` written when the memo holds the answer; otherwise the question is
   pushed suspended and the caller answers "not yet" (an ask) or ends its run (a read). No body runs inside its
   asker's frame: the drive loop is the one caller of a body, so the C stack a body uses does not grow with the depth
   of the box tree, and a question is answered once per job however many readers ask it. A contribution's body takes
   one box; a stack counts its steps, and a grid axis or a flex container's cross size counts what its own asks take.
   An ask of a question already on the stack is its own input: a DFAIL, whose release arm answers zero (no storage),
   so a kind answered through a pointer has readers that take NULL there. */
bool layout_job_ask(LayoutQuestion q, LayoutAnswer *out);
/* Asks `q`, answered in memo slot `v`, again for an answer computed from it that is checked in the current context
   (layout_cost_stands), there where the slot is `q`'s in it and else in the slot's own: through its kind's own ask where that asks
   another question first. */
bool layout_job_reask(LayoutQuestion q, unsigned v);
/* Whether `q` is being computed in that context, so asking it again would be asking it of itself. */
bool layout_job_reask_is_open(LayoutQuestion q, unsigned v);

/* A stacked question's body. True with `*a`, zeroed at its call, written, or false when an ask of its answered "not
   yet"; a read that misses does not return. */
typedef bool (*LayoutBody)(LayoutQuestion q, LayoutAnswer *a);

/* The drive loop's one call of a body, for the question `layout_job_drive_next` handed it: one thread-work span,
   then the answer memoized, or the entry suspended under what the run deferred. A body suspends with a deferred
   question above it, or with nothing above it when its drive's allowance is spent. */
void layout_job_body_run(LayoutQuestion q, size_t at, LayoutBody body);

/* Whether a body's run is the innermost driver, so a read that misses unwinds to it. False in a frame that opened a
   drive of its own inside a body (a residency span's), which computes what it reads in place. */
bool layout_job_body_open(void);
/* Ends the innermost body's run at a read of a question just deferred. Asserts one is open, a question is deferred or
   the allowance is spent, and no commit is open. */
_Noreturn void layout_job_miss_at(const char *file, int line);
#define layout_job_miss() layout_job_miss_at(__FILE__, __LINE__)

/* A block of a layout temporary. The frame that holds it frees it, and an unwind past that frame frees it instead. One
   allocated outside a body's run, or inside a commit, is no run's: it lives until its owner (a step machine, the
   record the commit writes) frees it. OWNED, never NULL; `calloc` zeroes, `realloc` takes NULL. */
void *layout_job_scratch_alloc_at(size_t bytes, const char *file, int line);
void *layout_job_scratch_calloc_at(size_t n, size_t size, const char *file, int line);
void *layout_job_scratch_realloc_at(void *p, size_t bytes, const char *file, int line);
#define layout_job_scratch_alloc(bytes) layout_job_scratch_alloc_at((bytes), __FILE__, __LINE__)
#define layout_job_scratch_calloc(n, size) layout_job_scratch_calloc_at((n), (size), __FILE__, __LINE__)
#define layout_job_scratch_realloc(p, bytes) layout_job_scratch_realloc_at((p), (bytes), __FILE__, __LINE__)
void  layout_job_scratch_free(void *p);

/* An object of another component's (a parsed value) a body's frame holds across a read: an unwind past the frame calls
   `release` on it, and `end` leaves it to the frame. Holds end in the frame that began them, innermost first. */
typedef struct LayoutJobHold {
    struct LayoutJobHold *outer;
    void                (*release)(void *held);
    void                 *held;
} LayoutJobHold;
void layout_job_hold_begin(LayoutJobHold *h, void (*release)(void *held), void *held);
void layout_job_hold_end(LayoutJobHold *h);

/* A commit: the writes one step of a held pass makes to a record, after its last read. No read may miss inside it
   (asserted at the miss, which names it), and what it leaves live on the C heap is the record's. `restart` empties
   the half-written `held` back to its pass's start, which a release build's miss inside the commit does before it
   unwinds; NULL where the commit makes one write, which a miss before it leaves unmade. Commits nest and end in the
   frame that began them. A table that outlives the job (an intern table a layout read fills) grows inside a commit
   too, which with no job entered does nothing. */
typedef struct LayoutJobCommit {
    struct LayoutJobCommit *outer;
    void      (*restart)(void *held);
    void       *held;
    const char *file;
    int         line;
    int64_t     live, kept;
    bool        entered;   /* a job was entered as it began */
} LayoutJobCommit;
void layout_job_commit_begin_at(LayoutJobCommit *c, void (*restart)(void *held), void *held, const char *file,
                                int line);
#define layout_job_commit_begin(c, restart, held) \
    layout_job_commit_begin_at((c), (restart), (held), __FILE__, __LINE__)
void layout_job_commit_end(LayoutJobCommit *c);

/* `bytes` of storage for the running body's answer's out-of-line parts, released with that answer; a run that ends without one
   releases what it took since the walk was last staged. */
void *layout_job_answer_storage(size_t bytes);

/* The running body, whose question is `kind`'s about `el`, stages its walk at each step boundary, and on its next run
   takes the staged walk back: `resume` answers whether one was staged and copies it out, so the walk continues at the
   step it stopped at instead of at its first box. */
void layout_job_walk_stage(LayoutQuestionKind kind, const lxb_dom_element_t *el, const LayoutWalkCursor *c);
bool layout_job_walk_resume(LayoutQuestionKind kind, const lxb_dom_element_t *el, LayoutWalkCursor *c);

/* The running body's walk is about to take a step that asks no question which would count it. It answers false when a
   resting drive is innermost and has spent its allowance, and the body then stages and answers "not yet". */
bool layout_job_walk_step(void);

/* A read its caller states is served: everything it reads was answered by an ask `asker` made earlier in the
   job. `end` asserts the read laid out no box, took no line item and tested no style rule (the census kinds
   core/timing/thread_work.h charges for that work), naming `asker` and the read's site. Dev-only; the record is
   empty in release. */
typedef struct {
    const char *asker;
    unsigned long long box, line, rules;
} LayoutJobServed;
void layout_job_served_begin(LayoutJobServed *s, const char *asker);
void layout_job_served_end_at(const LayoutJobServed *s, const char *file, int line);
#define layout_job_served_end(s) layout_job_served_end_at((s), __FILE__, __LINE__)

/* A resting build of an author match (core/css/css_style_declaration.h's cssom_style_ask) is about to test one
   style rule. Asserts a resting drive is innermost; answers false when it has spent its items, and the build
   then parks its position and answers "not yet"; otherwise it takes one rule. */
bool layout_job_rule_take(void);

/* The same for one rule a resting emission of the author origin (core/css/css_author_sheets.h) is about to
   write: false when the drive has spent its items, and the walk then parks; otherwise it takes one. */
bool layout_job_emit_take(void);

/* Whether a resting build may run one more step of a style sheet's parse (core/css/css_sheet_parse.h), a rest
   unit of bytes whose work the drive's work allowance counts: false when any allowance is spent, and the
   build then parks; it takes no count of its own. */
bool layout_job_parse_take(void);

/* ---- forks over the cascade ---------------------------------------------------------------------------- */

/* Selectors 4 §17.3 answered UNKNOWN for a rule a resting author match tested (core/dom/selector_match.h),
   and the arm is kept by the step machine that owns the job, which is the resume point a fork needs. `decline`
   records the forkable predicate, borrowed until the next match, and stops the drive: every allowance reads
   spent until it is answered, and the match parks at the untested rule. Asserts a resting drive is innermost. */
void layout_job_decline(const SelectorUndet *u);
/* Whether `job` holds an unanswered decline. */
bool layout_job_declined(const LayoutJob *job);
/* The owning step machine's ask: with a decline held, keeps its predicate (SelectorPred, owned, carried by the
   job's fork clone) and forks the flow over it (step_fork_run, two completions, "does not hold" first), and on
   the answered entry settles the arm (selector_pred_settle) and empties the job, so every arm and a replay
   re-derive from the state the sibling's clone starts in; the match reads the arm back from the flow's
   constraint when it runs again. Returns step_fork_run's nonzero code for the machine to return, or 0 when
   nothing was held or the arm is settled. Called with the job left, before the machine yields, at the stage the
   decline was taken in, and first on every entry, since a held decline is consumed before the drive runs
   again. */
int layout_job_fork(JSContext *ctx, JSStepHdr *hdr, LayoutJob *job);

/* ---- the cycle test ------------------------------------------------------------------------------------- */

/* How many entries down the identical question is already on the current job's stack, 1 for the top, 0 for
   none; and the stack rendered top first, stopping after `frames` entries. Both are total: a DFAILF message
   reaches them. A question with no element is never a repeat, because its own entry asserts its operands. */
unsigned layout_question_repeat(LayoutQuestion q);
const char *layout_question_chain(unsigned frames, char *buf, size_t cap, bool *cut);

/* The cycle test, expanded at each asking site so the DFAILF names that site. `remedy` is the kind's own
   sentence about what to do with a cycle in it. */
#if APICLIENT_DEV
#define LAYOUT_QUESTION_REPEAT_CHECK(question, remedy) do {                                                  \
    LayoutQuestion lq_q_ = (question);                                                                       \
    unsigned lq_up_ = layout_question_repeat(lq_q_);                                                         \
                                                                                                             \
    if (lq_up_ != 0) {                                                                                       \
        char lq_ask_[LAYOUT_QUESTION_ASK_CAP];                                                               \
        char lq_chain_[LAYOUT_QUESTION_CHAIN_CAP];                                                           \
        bool lq_cut_ = false;                                                                                \
        const char *lq_at_ = layout_question_ask(lq_q_, lq_ask_, sizeof lq_ask_);                            \
        const char *lq_c_ = layout_question_chain(lq_up_, lq_chain_, sizeof lq_chain_, &lq_cut_);            \
                                                                                                             \
        DFAILF("%s is its own input: the identical question is already open %u entries down the job's "     \
               "stack, so there is no fixed point to reach. The stack, top first: %s%s. %s A depth cap "     \
               "would answer nothing: a deep box tree passes this check, and the repetition is the defect",  \
               lq_at_, lq_up_, lq_c_, lq_cut_ ? " <- …" : "", (remedy));                                     \
    }                                                                                                        \
} while (0)
#else
#define LAYOUT_QUESTION_REPEAT_CHECK(question, remedy) ((void) 0)
#endif

#endif
