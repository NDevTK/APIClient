/* Flow and WFQ: the scheduler's unit of work and the order it is served in.
 *
 * A flow is a code flow through the program: a decision vector over the shared pre-boot baseline, so its state
 * is replay(baseline, decision vector). A fork appends an arm to a decision vector, which is the same operation
 * whether the branch was a bytecode OP_if or a native builtin loop-back, so a flow is (fn, decision vector) and
 * frame-agnostic by construction.
 *
 * The WFQ orders flows by an anytime-bandit priority: accumulated emitted value, plus a UCB optimism bonus
 * 1/(1 + pulls) over the service the flow's code site has received, so a never-served site is never starved, minus
 * work aging so a flow that spends work
 * without emitting sinks below productive and unrun flows. It orders only and never drops a work item. A
 * monopolizer is a fork chain rather than one flow, so the reward and the family half of the aging live on the
 * fork family's account (`family` below, flow.c's FlowAcct). */
#ifndef ENGINE_HOST_SOLVER_FLOW_H
#define ENGINE_HOST_SOLVER_FLOW_H

#include <stdint.h>   /* int64_t: lifetime counts are 64-bit because `long` is 32 bits in wasm */
#include <lexbor/dom/dom.h>

#include "solver/person_gesture.h"
#include "core/css/css_property_consumer.h"
#include "core/dom/element_table.h"
#include "quickjs.h"
#include "solver/world.h"
#include "solver/fire_target.h"   /* what a candidate flow's fire proves */
#include "solver/pending.h"   /* the replies the host still owes a flow (a JS Array, not a malloc'd list) */
#include "solver/journal.h"
#include "solver/dyn_body.h"  /* the program text a flow's sequence holds; shared, because no flow writes it */
#include "solver/step_unit.h" /* the named arm of flow_step a flow last returned through */
#include "solver/cow.h"       /* CowWait: a written stub set aside by the pager's chain index */

/* A node of the fork tree, and the only part of a flow that outlives it: the work a departing flow burned
   must reach the flow that forked it, because the aging term prices a fork chain as one monopolizer. Opaque so
   that flow.c's flow_weight is its only rank reader. Refcounting and the charge are in flow.c. */
typedef struct FlowAcct FlowAcct;
typedef struct FlowSite FlowSite;

/* The @S fitness ladder; flow_distance composes the comparator from it, so the rung count is arithmetic.
   Rung 0 is the runway: the fraction of its recorded path a candidate has replayed, observed at dec_replay,
   strictly before the source read. Rung 1 is the survival fraction of the payload at a sink. Above them sit
   three booleans held as one count (Flow.cand_rung): delivered (substituted at a source read), then arrived and
   escaped (both observed at a sink write).
   The fire is not a rung: it is the outcome, a finding paid by the ledger, and the comparator orders the
   candidates that have not fired.
   At the delivery the runway fraction is pinned to 1.0 by definition, so the bands are disjoint and ordered:
   undelivered [0, 0.2], delivered [0.4, 0.6], arrived [0.6, 0.8], escaped [0.8, 1.0]. A survival fraction below
   the delivery is unreachable, because survival is measured only on delivered bytes; flow_observe_survival
   asserts it. The range is exactly 1.0, and it is the weight of the member's share of its code site's service
   (flow.c's site_optimism), so a promise is spent like the optimism it weights and never outweighs a finding. */
#define FLOW_RUNG_DELIVERED 1 /* this flow's payload was substituted into the page's own program (a source read) */
#define FLOW_RUNG_ARRIVED   2 /* this flow's breakout reached the sink its own search is for */
#define FLOW_RUNG_ESCAPED   3 /* …and stood there in a position the sink's own language executes */
#define FLOW_RUNGS_N        5 /* the two fractional rungs plus the three above: the comparator's denominator */

/* What one step of a flow answered. OWED is the same flow reporting that the work it has left belongs to the
   host, so the scheduler can tell an exhausted frontier from a waiting one without any member leaving. */
#define FLOW_STEP_MORE  0
#define FLOW_STEP_DONE  1
#define FLOW_STEP_OWED  2
/* The flow is a timeline that does not exist (a peer request no timeline will answer): it leaves unfinished. */
#define FLOW_STEP_RETIRED 3

/* One member's weight as its operands, in the order flow_order_key composes them (solver/flow.c's
   flow_weight_operands): `w = (reward - coord_notch*Q) + 1/(1 + max(site_served/(1 + D), (assumed + against_env)*W)
   / pull_work + orphan_seen)` with D = (replay + surv + rung)/FLOW_RUNGS_N, Q = FLOW_AGE_QUANTUM and
   W = FLOW_PRICED_WORK. `coord_notch` is the family notch; `own_notch` is the member's turn, which orders it only
   among members level on the weight and is no summand. `site_served` is the work the member's code site has
   received in its family and `pull_work` the quantum it is counted in (ENGINE_PULL_WORK).
   `visits` and `picks` are observations no term reads; `host_owed`, `running` and `picks` say whether the
   member could take the thread. `unit` is where its next quantum resumes, a FlowUnitAt no term reads; it is a
   number because a census row carries numbers only. */
typedef enum {
    FLOW_UNIT_BETWEEN = 0,      /* a unit ended and the next has not begun (or none has) */
    FLOW_UNIT_PROGRAM = 1,      /* a suspended program frame */
    FLOW_UNIT_PARKED = 2,       /* a parked job continuation */
    FLOW_UNIT_CHECKPOINT = 3,   /* a microtask is owed */
    FLOW_UNIT_RUNNING = 4       /* the switched-in member, whose parks are the runtime's */
} FlowUnitAt;
typedef struct {
    int present;
    double reward;
    int64_t coord_notch, own_notch, site_served, pull_work, visits, orphan_seen, picks;
    double replay, surv;
    int rung;
    double w;
    double age_quantum;   /* FLOW_AGE_QUANTUM, which the family notch is priced at */
    int64_t assumed;      /* flow_assumed */
    int64_t against_env;  /* flow_against_env */
    int64_t priced_work;  /* FLOW_PRICED_WORK, the service floor in work per assumption and per against_env */
    int host_owed, running;
    FlowUnitAt unit;
    int next_arm;               /* Flow.next_arm1 - 1 (-1: no step has ended) */
    int64_t site_served_elsewhere;  /* the same code site's service in every other family's ledger; no term reads it */
    int site_kind;                  /* the kind of that code site (FLOW_SITE_*, 0 keyless); no term reads it */
} FlowWeightOperands;

/* What a fork costs, in engine work (docs/scheduler-policy.md states how it was read). It is on no path's clock: a path
   that replays the decision makes no world. */
#define FLOW_FORK_WORK 64
/* A member's date, as the order's last word reads it: its path's length at the last fork that made it or that it made
   above, and the count of births below, which makes it one member's. The length is the path's work and FLOW_FORK_WORK a
   decision, since a loop inside the engine runs in a unit or two a pass and makes several worlds in each. So of two
   members the order ranks level the one a shorter path reaches goes first, whichever share ran its parent sooner, and
   the two arms of a fork are dated alike: a loop over an unknown length forks at every pass, and the arm that goes round
   again would otherwise keep the date it entered the loop at and run every pass before a shorter path's first step. */
__extension__ typedef unsigned __int128 FlowBirth __attribute__((aligned(8)));

/* A node of one of the order's leftist max-heaps (flow.c's flow_ix_* banner), embedded in the record it orders so
   the index allocates nothing. It carries a copy of the order's key (flow.c's FlowOrderKey: `key` the weight, then
   the partial sums `x` and `ikey`, then the turn, then the birth sequence `seq`), and every heap is ordered by it.
   `s` is the null-path length; `off`, the family's coordinate, and `kind` are used only by a query's queue. */
typedef struct FlowIxNode {
    struct FlowIxNode *l, *r, *up;
    double key, x, ikey, off;
    int64_t turn;
    FlowBirth seq;
    int s;
    unsigned char kind;
} FlowIxNode;

/* A member's operand tuple and, while it represents its class, its node in its branch bucket's treap (flow.c's
   flow_ix_* banner). A class is the members of one site with one tuple (turn, the three fitness fields, and
   `exempt`, whether the pager may not sell its members: flow.c's flow_sale_exempt), which weigh the same to the bit
   and take one turn; the treap
   holds one node per class, in search order by the tuple and heap order by `prio`, carrying the class's key and,
   over its subtree, the largest key (`max`), the least turn among the classes at it (`maxturn`), the lowest birth
   sequence among the classes at both (`floor`), the largest key of a class holding a never-dispatched member
   (`nmax`, -INFINITY when none) and the smallest key of a class the pager may sell (`min`, INFINITY when none).
   `cls` is the
   class's members in a heap by birth sequence, `ncls` and `nnever` how many there are and how many were never
   dispatched; all of these are read off the representative, the class's oldest member, only. */
typedef struct FlowIxTreap {
    struct FlowIxTreap *l, *r, *up;
    double key, max, min, nmax;
    int64_t notch, maxturn;
    double replay, surv;
    int rung;
    unsigned char exempt;
    FlowBirth seq, floor;
    uint64_t prio;
    struct FlowIxNode *cls;
    long ncls, nnever;
} FlowIxTreap;

/* One agent's execution context stack inside a flow. `frame` is that agent's live preemptible base, NULL when
 * it has none. It holds one of three kinds: a program of the row at `script_i` (JS_FlowNew), a call this host
 * built (JS_FlowNewCall: a driven orphan's, an HTML §8.1.4.4 step 8 report, a §6.10.1 task), or a clone of an
 * activation this host never created (JS_FlowClone at a concolic branch inside a module body). Ask the kind with
 * JS_FlowIsProgram / JS_FlowIsCall; never infer it from the slot being occupied. `agent` is the runtime's
 * record, borrowed, and every realm the base runs in names it. */
typedef struct FlowAgent {
    JSAgentRecord *agent;
    void *frame;
    /* This agent's queued microtasks and tasks (HTML §8.1.7.1 Definitions: "Each agent has an associated event
       loop"), run under the flow's live COW so a reaction runs in the timeline that enqueued it. A job goes to its
       enqueuing realm's agent's queue and runs when that agent is selected. A microtask runs at the checkpoint
       HTML §8.1.4.4 "Calling scripts" owes once the program that queued it has left the stack; a task runs on any
       step that does not start a program of the sequence (flow_step's `else if (flow_job_pending(f) > 0)` arm),
       §8.1.7.3 "Processing model" step 2's one task per iteration. One array keeps both in arrival order and
       flow_job_take applies the checkpoint rule (flow_checkpoint_due is the microtask arm).
       Not covered: §8.1.7.1 "Definitions" puts each task source in one queue, but the timer source is in both of
       a flow's carriers (a Function handler here via JS_EnqueueCallTask, a string handler in `dyn` via
       core/timing/timer.c), so the order between them partitions by carrier; engine.c's arm states the rest.
       A JS Array of immutable job records, so the leak walk sees the values, it parks and forks, and a fork shares
       entries at one refcount each. JS_UNDEFINED until the first enqueue. */
    JSValue jobs;
    /* This agent's parked continuations while another agent of the flow is selected; NULL while it is selected,
       when its set rides Flow::parked (switched out) or the runtime (switched in). */
    void *parked;
    /* The realm a non-window agent runs its program and its jobs in, a reference this flow holds: a dedicated
       worker agent has one realm (HTML §8.1.2.1, "Contains a single DedicatedWorkerGlobalScope"). NULL for the
       window agent, whose rows each name their document's realm. */
    JSContext *realm;
    /* Engine work retired while this agent was selected, which flow_select_agent charges it. */
    uint64_t work;
    /* A worker's program not yet run: [url, source text] (HTML §10.2.4 run a worker: the classic script, or the
       module worker script graph's root when `program_module`), compiled when the agent is next selected;
       JS_UNDEFINED otherwise. Owned. `program_compile` is its parse in flight across the rests it takes (a
       FlowAgentCompile, a cache over `program`: a fork sheds it, flow_agent_compile_drop releases it). */
    JSValue program;
    uint8_t program_module;
    void *program_compile;
    /* `frame` is HTML §8.1.4.4 run a classic script step 8's report of the program's abrupt completion rather
       than the program; the program's steps after it run when the report ends. */
    uint8_t reporting;
} FlowAgent;

/* Flow's `reporting`: 1 while its frame is the row's §8.1.4.4 step 8 report (or an import map's registration),
   FLOW_REPORTING_LOAD while it is the row's §4.12.1.1 step 8 `load`, FLOW_REPORTING_ERROR while it is step 4's
   `error` at a row whose result is null, FLOW_REPORTING_JAVASCRIPT_NAV while it is a `javascript:` navigation's
   checks (core/frame/javascript_url.h), 0 otherwise. The last two stand at a row no compile has seen. */
enum { FLOW_REPORTING_LOAD = 2, FLOW_REPORTING_ERROR = 3, FLOW_REPORTING_JAVASCRIPT_NAV = 4 };
/* Flow's `module_run`: where the row at the cursor stands in HTML §4.12.1.1 "execute the script element"'s module
   arm. RUNNING from the row's start until §8.1.4.4 run a module script has returned, RETURNED until step 8 runs
   (engine.c's NEXT_MODULE_LOAD), NONE otherwise. */
enum { FLOW_MODULE_RUN_NONE = 0, FLOW_MODULE_RUN_RUNNING = 1, FLOW_MODULE_RUN_RETURNED = 2 };

/* An arm's re-ask (engine.c's engine_arm_reask): a fork's clone resumes in front of the question its fork asked and
   re-dispatches what precedes it, so the arm is placed on its path where it asks that question again.
   reask_slot: one past the decision slot the arm re-asks (the decision cursor there), 0 for a member owing none.
   reask_path, reask_framed, reask_share: its parent's path work, framed work and birth share at the fork's ask.
   reask_agent: its parent's running agent's work there, with what it had retired and not banked.
   reask_clock: the event loop's clock as its parent's step read it last before the ask, or at the ask when it read
     none: what the arm reads while it re-dispatches (engine.h's engine_loop_clock).
   rereach_path: an arm re-reaching its ask from a step's top (engine.c's engine_arm_rereaches): its parent's path
     work at the branch, which its own climbs back to; 0 once reached (flow.c's step charge) or for any other member.
   A replay asks no question twice, so a path it re-executes holds 0 in all seven. */
#define FLOW_REASK_COUNTERS(X) X(int64_t, reask_slot) X(int64_t, reask_path) X(int64_t, reask_framed) \
    X(int64_t, reask_share) X(int64_t, reask_agent) X(int64_t, reask_clock) \
    X(int64_t, rereach_path)
/* The counters a path carries, each a function of the path, so a replay reaches each value where its recording
   did: inherited whole at a fork and at an arrival on a snapshot, and written whole by cold.c's 'k' record.
   path_work: the work retired on the path since the baseline, charged with every step (flow_age_running).
   framed_work: the part of it retired under a page frame (the service the path has given, wherever it stood).
   stand_next: the `framed_work` of the next re-read of the code it executes, every ENGINE_QUANTUM_WORK (engine_stand_rest).
   stand_digest, stand_moves, work_digest: the stand series, folded at every move to a different code site over
     the move's `framed_work` and the site (flow_stand_at), the move count, and the work series, folded at the
     same moves over `path_work` and `birth_share`, which frameless work or a birth on the move's other side moves.
   reply_skip: what an idle flow's reply clock moved to reach a due point or a deadline (engine.h's engine_reply_wait).
   task_at: the reply clock where the member's current unit began (engine.h's engine_task_begins).
   birth_share: the births' share of collector work not yet a whole unit, in 1024ths (JS_FlowBirthShareRead).
   replies_taken: the replies taken (flow_deliver_one_reply), which name the arrival slots a replay takes them at.
   entries_pushed: register entries pushed (flow_entry_next); an ordinal names the arrival a deadline races.
   cascade_inputs: the cascade inputs written (core/css/css_cascade_pass.h), a layout record's stamp and a Document's
     style change event's (document_animations_style_stale). layout_inputs: layout's (layout_job.h). */
#define FLOW_PATH_COUNTERS(X) \
    X(int64_t, path_work) X(int64_t, framed_work) X(int64_t, stand_next) X(uint64_t, stand_digest) \
    X(int64_t, stand_moves) X(uint64_t, work_digest) X(int64_t, reply_skip) X(int64_t, task_at) X(int64_t, birth_share) X(uint32_t, replies_taken) \
    X(uint32_t, entries_pushed) X(uint64_t, cascade_inputs) X(uint64_t, layout_inputs) X(uint64_t, ink_writes) X(uint64_t, bar_moves) X(uint64_t, sheet_writes) X(uint64_t, tree_writes) X(uint32_t, sink_writes) X(int64_t, forced_at) X(int64_t, pinned_at) X(int64_t, driven_at) \
    X(int64_t, owed_move_due) FLOW_REASK_COUNTERS(X)
/* owed_move_due: the due point of the answer whose clock move a member rests before, the host not having paid it
   and every rung above that move having answered no (engine.c's owed rest); its next step resumes at the move.
   0 for a member resting nowhere.
   sheet_writes: the writes to a style sheet, a rule or a tree's list of sheets (flow_running_sheets_written), which the
     payment for an author sheet set is stamped with.
   tree_writes: the nodes linked and unlinked, which a live collection's memo is stamped with.
   ink_writes: the writes to what a document looks like (visual_update.h), which its kept paint is stamped with.
   bar_moves: the scroll bars a layout found there that the one before had not, or the reverse (scroll_bars.h's scroll_bars_keep):
     every box may stand elsewhere, so the kept paint is stamped with them too.
   sink_writes: the strings handed to an eval, markup or navigation sink (solve.c), which places a candidate's
     route's end among the writes of one call path.
   forced_at, pinned_at, driven_at: one past the path work at which the path first held each mark a request is judged
     by (flow_path_forced, flow_path_pinned and the acts and peers' drives of flow_path_driven), 0 while it holds none.
     Marks only rise, so a rebuilt path holds each from there on, whatever its replay raised (flow_mark_held). */
/* What the thread is shared between (flow.c's flow_share_dispatch): the observed class, whose paths the page's own
   run takes; the proof searches, the members that replay a path to a sink an attacker value reached with a payload in
   its place; and every other world. */
typedef enum { FLOW_SHARE_OBSERVED, FLOW_SHARE_PROOF, FLOW_SHARE_EXPLORED, FLOW_SHARES_N } FlowShare;

#define FLOW_PATH_COUNTER_FIELD(type, name) type name;
typedef struct { FLOW_PATH_COUNTERS(FLOW_PATH_COUNTER_FIELD) } FlowPathCounters;
#undef FLOW_PATH_COUNTER_FIELD
/* The scalars of a member's flow record that no other record carries, written whole by the cold tier (cold.c's 'u'
   record) as (type, field, least, greatest): its event loop's unit and step, its replies' and timers' readings,
   its compile, report and close-request state, its host-owed and paint marks, the provenance of its path, what a
   candidate's own writes said, its visits and address parks, its first agent's work, its drive's claim, call and product count (its chain is
   the 'o' records) and its page epoch. A Flow scalar a same-build restore installs and no other record writes is a line here;
   the bounds are the values the field takes, so a record outside them is refused. */
/* What a drive row (Flow's `row`) still holds: the acts of the listeners its world holds, the uncalled bodies born
   since its path last left a row, every uncalled body, whether its next choice is a body where both stand, and
   whether the row is a flow with nothing else to run, which ends after its last choice. */
enum { FLOW_ROW_ACTS = 1, FLOW_ROW_FRESH = 2, FLOW_ROW_PAST = 4, FLOW_ROW_SEED_NEXT = 8, FLOW_ROW_ENDS = 16,
       FLOW_ROW_ALL = 31 };
#define FLOW_RECORD_SCALARS(X) \
    X(int64_t, visits, 0, INT64_MAX) X(int64_t, park_slots, 0, INT64_MAX) X(uint64_t, unit_seq, 0, INT64_MAX) \
    X(StepUnit, step_unit, 0, STEP_UNIT_N - 1) X(int, cur_agent, 0, INT32_MAX) X(int, agent_rest, 0, 1) X(int, land_wait, 0, 1) X(int, in_compile, 0, 1) \
    X(int, reporting, 0, FLOW_REPORTING_JAVASCRIPT_NAV) X(int, module_run, 0, FLOW_MODULE_RUN_RETURNED) X(int, close_req, 0, 1) X(int, handler_compile, 0, 1) X(int, close_req_asked, 0, 1) X(int, persist_wrote, 0, 1) \
    X(unsigned char, owed, 0, 1) X(int, paint_owed, 0, 1) X(int, delivery_contradicted, 0, 1) \
    X(int, cand_measured, 0, 1) X(int, path_forced, 0, 1) X(int, forced_by, 0, FLOW_FORCED_BY_N - 1) \
    X(int, path_supposed, 0, 3) X(int, path_beside, 0, 1) X(int, path_pinned, 0, 1) X(int, cand_eval_owned, 0, 1) X(int, cand_at_write, 0, 1) \
    X(int, cand_markup_exec, 0, 1) X(int, cand_escaped, 0, 1) \
    X(int, path_peer_driven, 0, 1) X(int, path_peer_pinned, 0, 1) \
    X(uint32_t, replies_landed, 0, UINT32_MAX) X(uint32_t, answers_landed, 0, UINT32_MAX) X(int, timers_at_step_end, -1, INT32_MAX) \
    X(uint64_t, agents[0].work, 0, INT64_MAX) \
    X(int, route_slots_end, 0, INT32_MAX) \
    X(int, orphan_claim_at, 0, INT32_MAX) X(int, orphan_want, 0, 1) X(int, orphan_seated, 0, 1) \
    X(int, orphan_argc, 0, INT32_MAX) X(int, dispatch_due, 0, 1) X(int, call_pos, 0, INT32_MAX) \
    X(int64_t, orphan_seen, 0, INT64_MAX) X(int64_t, page_epoch, 0, INT64_MAX - 1) \
    X(int64_t, orphan_news, 0, INT64_MAX - 1) X(int64_t, orphan_walked, 0, INT64_MAX) \
    X(int, row, 0, FLOW_ROW_ALL) X(int64_t, page_units, 0, INT64_MAX - 1) \
    X(int64_t, row_acts_at, 0, INT64_MAX) X(int64_t, row_seeds_at, 0, INT64_MAX) \
    X(int64_t, row_news_at, 0, INT64_MAX) X(int64_t, row_since, 0, INT64_MAX)

/* Every field and handle cold_park_flow reads off a flow, as its pointers and counts, zero-filled before
   assignment so two compare with memcmp. flow_release_bulk records it, and the sale asserts the flow still reads
   so once its bulk is back (flow_sale_end), which keeps a release moved into the bulk from freeing what a record
   reads. */
typedef struct {
    const void *dec_blob, *perform_q, *deliver_q, *deliver_world_q, *fn, *agents, *dyn_token;
    const void *cand_src, *cand_payload, *cand_dsrc, *cand_dval, *cand_gsrc, *cand_gval, *cand_co, *cand_head, *cand_serve_url;
    const void *orphan_chain;
    const void *family, *acct;
    int n_agents, dyn_n, cand_dn, cand_gn, cand_lead, cand_con, orphan_chain_n;
} FlowParkReads;

/* A sold member written for its return within the session (engine.c's sale): its private graph (its function,
   register, jobs, frame and the values of its delta's head, JS_FlowGraphWriteFlow), its head's entries around
   those values (cow_delta_head_write), and each register record's standing in the outstanding set at the sale
   (pending_track_states), with a counted reference on each closure cell the head names (`cells`, in the order
   it names them), and its DOM head and the top `dom_segs` segments of its DOM chain no other holder reaches
   (dom_cow.h's dom_cow_sold_write, `dom`), and the list of the creations those bytes own (`dom_made`),
   which stays resident so a release frees them reading nothing. Owned by the stub; the restore (engine.c) reads
   and frees it, flow_release frees it unread. At the RAM floor its bytes (the graph's, the head, the track, the
   held arrays and the DOM bytes) move to the disk tier under `spill_key` (engine.h's EngineSpillStore) and come
   back at its restore; the graph keeps its anchors, cells and holds, which name objects of this process. */
typedef struct FlowSold {
    struct JSFlowGraph *g;
    uint8_t *head;
    size_t head_n;
    uint8_t *track;
    int track_n;
    int n_vals;   /* the graph's value roots */
    int framed;   /* the one agent held a frame, the graph's one base */
    int parked;   /* the flow held a ring of parked bases, the graph's one ring (Flow::parked) */
    void **cells;   /* the head's closure cells (JSVarRef), one counted reference each */
    int n_cells;
    int n_acts;     /* the graph's activation roots, the head's activation swaps in the order it names them */
    uint8_t *dom;   /* the DOM delta's bytes while they are resident, NULL on the disk tier */
    size_t dom_len;
    int dom_segs;
    void *dom_made;
    int dom_made_n;
    uint64_t spill_key;   /* the disk tier's key while the bytes are there, 0 while they are resident */
    size_t g_n;           /* the graph's byte length while they are there */
    size_t held_n;        /* its held arrays' (JS_FlowGraphTakeHeld), written after the track */
} FlowSold;

/* Where a path's take of a cross-agent operation stands against the peer that asked it (Flow's `op_state`). */
typedef enum {
    FLOW_OP_SETTLED = 0,   /* answered, or a replay's re-take, which owes nobody */
    FLOW_OP_OPEN,          /* its program's row holds the asker's token and owes the answer */
    FLOW_OP_HANDED_BACK    /* a park handed its question back; a replay re-performs it and a restored run's row
                              answers at completion, under a re-ask's token or to nobody */
} FlowOpState;

/* What a path performed of the person's acts it re-executes (solver/act_replay.c): the list they are of (0 for the one
   relayed to this instance, else a resumed park's), the points it took them at, shared with every path that took the
   same ones, `n` of them this path's, and how many this run has performed. A rebuild by re-execution sets `done` to 0
   and performs each at its point. `hold` is the hold of answers for the first act it has not taken
   (act_replay_holds_answers), and `yielded` one more than the act this run gave a hold up for, 0 for none: a fact of
   the run, which a fork carries and a path taken over does not. */
/* A point of a path: the work it retired up to there, its reply clock and its decision cursor. Each only climbs, and the
   clock and the cursor can move while the work stands still, so a point is reached once all three are. */
typedef struct PathPoint { int64_t work, clock; int cursor; } PathPoint;
/* Where a path held back the answers not landed on it for an act: from the point it began at, `landed` one more than the
   answers on it then (0 for no hold), to where it gave that up with the act not taken, a point of work -1 where it did
   not. */
typedef struct ActHold { int64_t landed; PathPoint from, until; } ActHold;
typedef struct PersonPath { struct ActTakes *takes; int n, list, done, yielded; ActHold hold; } PersonPath;

/* The write a sink candidate's route ends at (solve.c's Cand): its search's write by the call path the page stood on
   there (solve.h's SolveWriteSite), its search's ordinal among those of one source, class and call path, and `end`,
   the path's sink writes before the write its route was frozen at. The candidate reads every write of its search's
   call path up to that one. `search` is the search's index in this session plus one, 0 for no sink candidate, and
   `taken` which of the paths the search has replayed is this one's (Cand's `taken`), 0 for a resumed one. `probes`: some
   gate of it is the probe, which its world reads as an example (cand_install). */
typedef struct FlowCandWrite { int frames; uint64_t path; int route; uint32_t end; int search, taken; bool probes; } FlowCandWrite;

/* A member of the frontier. Its fields stand in four classes, by what a rebuild by re-execution (flow_rebuild_begin)
   does with them; a new field is placed in the class that is true of it, and no code lists a class by name.
     member's own    who it is, its account and its place in the scheduler's lists: kept;
     recipe          the inputs its path is re-executed from: kept;
     bulk            what its execution holds, which a sale has given back: empty at a rebuild;
     path            what its path computes: a fresh member's again, for the replay to compute. */
typedef struct Flow {
    /* The member's own. */
    struct {
    /* This flow's slot in the frontier's array, so locating a member is a load rather than a walk. It names a
       slot, never a rank: the array is in arrival order and the order is by weight, so no term of flow_weight
       may read it. Exactly two writers keep it exact: flow_new's append and flow_remove's swap-remove, which
       re-keys only the member moved from the end into the vacated slot. No Flow is ever copied, and the
       registry's realloc moves the pointer array, not members. flow_pick_walk asserts the field against its index at
       every member of every scan; flow_is_member cannot use it, because it must answer for a dangling pointer. */
    int reg_i;
    uint64_t serial;   /* this member's name in this session: the flows created before it, plus one */
    struct Flow *member_next;   /* the next member of its chain in the frontier's address table (flow_is_member) */
    /* This flow's world: its name in the one timeline it owns, valid in every document it touches
       (solver/world.h). `delta` is only this instance's segment of that world; a flow that scripts an iframe or
       a popup writes in another WASM instance, which keys its segment by this id, because a delta names live
       heap pointers and cannot travel. It changes at every branch: a fork retires the world it branched at and
       mints a child for both arms, so a world a peer holds a segment for is never written again. */
    WorldId world;
    /* The decision vector is not a field here. It is `dec_blob` below, the shared frozen chain, whether it was
       frozen by a suspend or a fork or rebuilt by the cold tier from a recipe, so a resumed flow and a forked
       one are the same kind of thing downstream. A flat per-flow array would multiply the sharing back out. */
    /* What this member has emitted (new @H and @S), one point per emission. A census quantity, never a rank: the
       WFQ's reward is the fork family's (FlowAcct `val`, read through flow_reward), kept at the same accounting
       unit as the aging that cancels it. This field says which members are producing.
       Never copied, never inherited, never read by flow_weight; flow_fork_inherit asserts it is still zero,
       because a value copied at a fork differs between two arms by birth order rather than merit. */
    double val;
    /* The member's own silence: the work this flow retired since its fork family last emitted, never a step or
       opcode count. Its whole quanta are the member's turn (flow.c's flow_service_notch), which rotates the thread
       among members level on every term of the weight; the aging itself is the family's (`fam_work`). int64_t
       because a 32-bit wasm `long` overflows after about two billion units, and a negative value would give a
       monopolizer the first turn. It is a reading only while `work_gen` matches the account's `emit_gen`, so every
       reader goes through flow.c's flow_own_silence and never reads it raw. Written only for the flow holding the
       thread; inherited at a fork. Reset at an emission credited to the account. */
    int64_t work;
    /* Which window `work` is a reading of: this flow's copy of its account's `emit_gen`. An emission restarts every
       member's turn with one increment of `emit_gen` rather than a walk, because flow_weight is O(1)
       and is evaluated inside DCHECK conditions. Inherited at a fork together with `work`; flow_fork_inherit's
       rank-neutrality equality fails if only one is copied. flow.c's flow_age_running normalises a stale value
       where the flow is charged. */
    uint64_t work_gen;
    /* A member the cold tier rebuilt: the counters its parked path had reached (cold.c's 'k' record), which its
       replay re-derives, and whether the replay's stand series has passed through the parked one
       (flow_stand_at). `resume_armed` is 0 for every other member. */
    FlowPathCounters resume_pc;
    int resume_armed, resume_met, resume_restored;
    unsigned char resume_moot;       /* the member ended because another run settled what it asks (flow_settled) */
    unsigned char resume_past;       /* the steps closed since the series met, at most 2: the second opened past the
                                        parked point and is the first whose work is new (flow_resume_step_closed) */
    unsigned char resume_observed;   /* whether it was of the observed class when its rebuild began, its class until
                                        its replay ends */
    /* The lineage a host tagged this member or an ancestor it was assembled from with (solver/lineage.h), 0 for
       none. An observation: read by no weight term, copied to every arm. */
    uint32_t lineage;
    /* How many times the scheduler has switched this member in (engine_sched_step's `best != cur` block). A slice
       whose pick keeps the member already switched in adds nothing, so a member holding the thread for many
       slices reads one; whether slices end at the quantum is @COLD's `slices` against `stepWork`, not this.
       A census quantity, never a rank: not read
       by flow_weight, not inherited at a fork (flow_fork_inherit asserts it is zero, which also keeps it out of
       the weight), never reset. It names the starved population, which no weight term can, because an emission
       resets the silence half of every term. It separates two diagnoses that take opposite work: a world missing
       because its flow was never picked is an ordering defect, while one whose flow was picked and made no
       progress is a resume-seam defect (`vis_zero` counts members that finished nothing, which covers both). */
    int64_t picks;
    /* The family half of the aging term: a direct pointer at the root of this flow's fork family, shared by every
       arm, holding the work the family burned since any arm last emitted. A from-baseline flow founds one
       (its own `acct`); a fork joins its parent's (flow.c's flow_acct_edge), so a reward stated once per family is
       cancelled by aging charged once per family. It is not the ancestry (`acct` is); it is direct so
       flow_weight costs one indirection, as it must inside DCHECK conditions. */
    FlowAcct *family;
    /* This flow's node in the fork tree, refcounted so `family` stays addressable while any descendant can read
       it. A flow founding a family, and one standing under a family root (an arm forked off the root, a rebuild on
       a route), are minted one with the flow; any other arm is minted one at its first dispatch or its first fork
       (flow.c's flow_acct_own), and until then holds a reference on the node it will stand under, `acct_up`, its
       fork parent's. Exactly one of the two is set on a member. See flow.c. */
    FlowAcct *acct;
    FlowAcct *acct_up;
    /* The class this member stands in at a code site of its family's ledger (flow.c's FlowSite): the optimism term
       reads the service that code site has received, beside the member's own drive count and priced decisions.
       Moved by flow_stand_at, flow_set_orphan_seen and a change of the priced count, set at a fork, NULL only
       outside the frontier. Owned by the family root. */
    FlowSite *at;
    /* An observation no term reads: one plus the ladder rung (engine.c's NextArm) flow_next_unit answered at this
       member's last step end, 0 before its first. A fork's arm is born with it at 0. */
    int next_arm1;
    /* The part of the running step's work already charged to sites it moved off (flow_site_bank_running), which
       flow_age_running leaves out of the site the step ends at. Zero between steps. */
    int64_t site_banked;
    int cand_verifying;    /* this flow is a candidate run: the sink takes the concrete arg */
    /* Where this candidate's payload came from: a park record it was rebuilt from (1), or this session's search
       list (0). solve.c's arrival check reads it to tell a resumed candidate, whose payload legitimately has no
       row in this session's list, from one assembled outside both doors. Set only by the cold tier's rebuild
       arm, never parked (a re-park writes a 'c' record and comes back through the same arm); carried by a fork. */
    int cand_resumed;      /* this candidate was rebuilt from a park record, so its payload has no row here */
    /* This member's birth raised its search's `tried` (a seed or a resume, never a fork) and no switch-in has
       served it yet: solve.c's drain record counts it unserved until solve_flow_begin clears it. */
    int cand_unserved;
    /* How far this candidate's own bytes have got: the @S fitness read as a comparator, a different quantity from
       the reward. A reward is a ledger, paid at most once per observation; a fitness states where an item stands
       now and must be readable off every item, including ones standing where an earlier item stood. So the
       distance is never accumulated and never paid: each rung below is overwritten upward, flow_distance
       composes them in [0,1], and the pick reads it as the weight of the member's share of its site's service, so
       it is spent with that service and priced against the same aging.
       The fire is not a rung (FLOW_RUNG_* says why). Carried by a fork, because an arm of a candidate continues
       the same payload to the same sink and must not improve its rank by branching; flow_fork_inherit's
       rank-neutrality assertion over the whole weight enforces it. It does not cross the cold tier: a distance
       is an observation of a re-execution, so a parked candidate comes back at zero and re-earns it. */
    /* Rung 0: the fraction of its own recorded path this candidate has replayed, in [0,1], the only rung observed
       strictly before the source read. It counts replayed arms, not the raw cursor, because `g_c` also advances
       on appends; dec_replay samples it only past the key comparison, where the branch re-asked the recorded
       question. A divergence ends the vector at the cursor and dec_replay asserts `g_c < dec_total()`, so no
       reading is taken after a truncation.
       Monotone within a run: the recorded path is fixed, so a lower reading is another sample, not a demotion.
       Pinned to 1.0 at the delivery by flow_observe_rung. Not parked. */
    double cand_replay;
    /* The two halves `cand_replay` was computed from, for the report: its thousandths round to 0 on a long path
       with few arms consumed, so the report needs the raw counts. Written at the one sample that set the
       fraction, so `cand_replay == arms/of` exactly; flow_observe_replay asserts it, and `of == 0` if and only if
       `cand_replay == 0.0`. Not pinned at the delivery (the pin is a definition, not an observation), so past the
       delivery the pair says what was last observed while the fraction says where the comparator stands.
       Not a weight term: flow_distance reads only `cand_replay + cand_surv + cand_rung`. Carried by a fork anyway,
       because a sibling holding the fraction without the pair would fail the identity at its next replayed arm.
       It passes the two-instants test by construction: a flow that forks has stopped replaying (decide.c forks
       only past the recorded path), so a parent consumes no arm between two of its forks. Not parked. */
    long cand_replay_arms;   /* `consumed` at the sample that set `cand_replay` */
    long cand_replay_of;     /* `total` at that same sample; 0 = no reading has ever been taken */
    /* Rung 1: the best fraction of this flow's own payload any re-execution has delivered to a code-execution
       sink, in [0,1]. A fraction because how much of the payload survives has degrees. */
    double cand_surv;
    /* The boolean rungs as one count, so their order is arithmetic: 0 = this flow's bytes are not in the program,
       FLOW_RUNG_DELIVERED = substituted at a source read, FLOW_RUNG_ARRIVED = the breakout reached the sink its
       search is for, FLOW_RUNG_ESCAPED = it stood in an executable position there. A flow cannot hold a rung
       without its predecessor (each escape site in solve.c runs downstream of the arrival site on the same
       string, and a candidate arm returns at the sink's door unless its substitution happened);
       flow_observe_rung asserts it. 0 is a positive statement: it separates a flow never served, or killed on the
       runway, from one whose bytes are in the program and were eaten by a filter. */
    int cand_rung;
    /* Whether this candidate's ladder is retired (flow_retire_fitness): its search has fired, or it is a probe whose
       measurement is taken. Its ladder is zero and stays zero, because its distance promises nothing more. Carried
       by a fork. */
    int cand_retired;
    /* How many drives of this body's identity (solver/novelty.h's NOVELTY_DRIVE: quickjs's content locator)
       were explored when this drive was seeded: the product's, from every other document and session of this
       cluster, and this instance's own dispatched drives of it, a second compile of the same bytes included. A
       term of the optimism denominator, `1/(1 + pulls + orphan_seen + ...)`, and part of the standing class's
       identity, so members of one class read one denominator: explored code is lowered and never removed. Written
       once, at the seed (flow_set_orphan_seen), before the drive is dispatched, and copied by a fork; 0 for every
       flow that is not a seeded drive, a resumed one included (its own recorded drive is the drive it resumes). */
    int64_t orphan_seen;
    /* Has this flow's recipe been written to the park document? A per-flow fact because a partial self-park
       writes and releases the lowest-value tail while the engine keeps running. flow_release reads it (a
       continuation on a written flow is replayed next session; one on an unwritten flow is dropped), and
       cold_park_flow sets it and refuses a flow that already carries it. */
    int paged;
    /* Did the session's park leave this member out, for the store's room (cold_park_set_room)? */
    bool park_left;
    /* Has flow_release_bulk run? Set once, by the pager's sale or by flow_release, which then releases only the
       remainder. */
    int bulk_released;
    /* Is this member cold-resident: sold under memory pressure (flow_sale_begin to flow_sale_end) and standing in
       the registry as a stub? A stub keeps its family, its site standing and its own operands, so the order still
       ranks it, and its recipe: the decision blob, the candidate, drive and commitment fields, the routed records
       it has not delivered, the log of those it has, and its reply trail. What a replay of that recipe re-derives
       is given back, and its register holds only stand-ins for the parks the host can still answer
       (pending_stand_ins), and an unwritten one's also the answers its trail has not rowed (pending_stand_ins_take). It is out of the host-owed list and out of the pager's tail, so no query sells it.
       A stub whose sale wrote it (`sold`) keeps its host-owed mark and stands on the written list; while it is not
       host-owed it stands in the order's index in a class of its own (FlowIxTreap's `stub`), so the pick reads it
       as it reads a resident member, and its pick restores it in place (engine.c). An unwritten stub stands in the
       index in a stub class too, and its pick rebuilds it from its recipe (engine.c's engine_sale_rebuild). */
    int cold;
    FlowSold *sold;
    /* Is the fork assembling this sibling (flow_assembly_begin to flow_assembly_end)? It is then out of the order's
       index and the host-owed list, so no sale can pick it while its fields are being written. */
    int assembling;
#if APICLIENT_DEV
    /* What cold_park_flow reads, as flow_release_bulk found it (flow_park_reads_unchanged). */
    FlowParkReads bulk_reads;
#endif
    /* Is this flow a timeline that does not exist: one waiting at a cross-instance read no peer timeline will
       answer (engine.c's FLOW_STEP_RETIRED arm sets it)? Its work items belong to no timeline, so flow_release
       frees them as it frees a paged flow's. */
    int retired;
    /* Has this flow told the scheduler it can make no progress? A flow answers FLOW_STEP_OWED when all it has
       left belongs to the host (an unanswered fetch, a document script whose text has not arrived, an
       unresolved synchronous cross-instance read), and it must not get the thread again until something could
       have changed. Recorded per flow, because the WFQ re-picks the same top flow and a count of consecutive owed
       answers would declare the frontier stalled while runnable siblings were never asked. Cleared only by an
       event on this member's own register or timeline (flow_clear_host_owed, flow_wake_owed_holding). */
    unsigned char owed;
    /* The moment of this timeline's clock, in milliseconds, whose timer or frame it waits for while it is host-owed
       in an instance whose clock is paced (engine.h's engine_pace_clock); 0 while it waits for no moment. Written at
       the rest and read by the host after the step, so it is no path state. */
    double paced_until;
    /* Does this member owe the host an image of its own world? Each flow is a distinct appearance of the
       document, and its pixels exist only while it is switched in with its deltas applied, so the host asks for
       the moment instead of rendering whichever timeline is standing at a slice boundary (main.c's `qjs_paint`).
       A plain flag laid deliberately, by the frontier walk or by the mint. With the
       every-world mode on, flow_new marks a newborn; a fork never inherits it (`reclaim_calloc` zeroes a Flow).
       The marked set grows with the frontier, which is the point; nothing waits for an ask to close, since a
       mark is spent at its member's end or at any yield it stands for, so the cost is one return per member.
       It decides nothing about the order: the scheduler hands the thread back only when its own pick has put
       that member in front, so it cannot forge a ranking record (flow_switch_in writes one). */
    int   paint_owed;
    /* Dev-only stamps for the assertion sub-linear ordering rests on: a member not holding the thread cannot
       change its own half of the order while the frontier generation stands still. flow_weight is the family's
       coordinate plus the site's optimism weighted by flow_index_key; the family's half is a common offset within a
       family.
       The walk stamps each member it weighs (it already holds the member and the key), and flow_age_running
       re-stamps the member it charges. Two operands are compared as one condition into one counter bucket,
       because key_checks_total() is asserted equal to the weighings one loop performed:
         - `ikey_last`: flow_index_key, the member half, which must stand still or the order's index holds a
           stale key;
         - `turn_last`: flow_service_notch, the member's turn, an operand of its class tuple.
       `key_stamped` rather than a sentinel generation, because `g_gen` starts at zero and flow_registry_init
       resets it. Dev-only in field and check, since stamping is a call per member per scan. */
#if APICLIENT_DEV
    unsigned key_gen;
    int      key_stamped;
    int64_t  turn_last;
    double   ikey_last;
#endif
    /* This member's place in the order's index (flow.c's flow_ix_* banner): its key and operand tuple, and its
       treap node while it represents its class; its two nodes in one query's best-first queue (its subtree, and
       its class); and whether it is in the index at all, which is exactly "a member neither host-owed nor held".
       Owned and read by flow.c alone. */
    FlowIxTreap ix_t;
    FlowIxNode ix_qt, ix_qs, ix_c;   /* …and its node in its class's heap, keyed on its birth sequence */
    unsigned char ix_in;
    /* While it is a written stub on the written list and no sale or restore is open on it: its node in its site's
       heap in each of the pager's indexes (flow.c's flow_sx_* banner: SX_BYTES while its bytes are here, SX_SHED
       while they are on the disk tier, both in the first node, and SX_CHAIN while it is not set aside), whether it
       stands in each, and its waiter while the chain index sets it aside (`cx_wait.filed`: its chain held no loose
       segment at an ask). Owned by flow.c. */
    FlowIxNode ix_sx[2];
    unsigned char sx_in[3];
    CowWait cx_wait;
    /* Held out of the pick for good (flow_set_held): a snapshot another flow forks from, never stepped itself. */
    unsigned char held;
    /* Where this member was born (FlowBorn): an arrival, or an arm forked while its parent still had a row of its
       program sequence to run (`script_i < dyn_n`) or after it had none. An observation for the census; no
       weight term reads it. Written once, by flow_fork_inherit. */
    unsigned char born;
    /* Whether a sale wrote this member and a restore read it back within the session at least once: an
       observation for the census (flow_credit_restored); no weight term reads it. Never inherited. */
    unsigned char restored;
    /* Whether an unwritten stub's pick rebuilt this member within the session at least once (flow_rebuild_begin):
       an observation for the census (flow_credit_rebuilt) and for the orphan claims' round trip (engine.c's
       engine_orphan_route); no weight term reads it. Never inherited. */
    unsigned char rebuilt;
    /* The history epoch this member's timeline begins at: 0 for a member whose history is its world's ancestry, and
       a fresh epoch for one rebuilt from the baseline (flow_rebuild_begin), whose replay re-creates what its earlier
       execution and its ancestors created, so their creations under those names are not its own
       (flow_running_continues). An arm inherits its parent's. */
    uint32_t history_floor;
    /* Whether this member entered the frontier as a resumed residue's unwritten stub (flow_resume_stub) and no pick
       has rebuilt it yet. Never inherited. */
    unsigned char resume_stub;
    /* A restoring member a resumed residue named, while it stands as its stub (flow_restore_stub): the records
       cold_resume read for it, installed when a pick reaches it (cold.c's cold_restore_install). Owned by cold.c;
       NULL otherwise. Never inherited. */
    struct ColdRestore *restore;
    /* Its links in two populations the index re-keys or re-admits as a whole: its family's away list (members
       whose own silence is non-zero in the current window, the ones an emission re-keys) and the host-owed list
       (members out of the index, re-admitted by flow_wake_owed_holding). NULL-linked, owned by flow.c. */
    struct Flow *away_prev, *away_next;
    struct Flow *owed_prev, *owed_next;
    /* …and the written list (stubs whose sale wrote them, flow.c's g_rest_head), which the disk tier reads. */
    struct Flow *rest_prev, *rest_next;
    /* While it is a written stub that is host-owed: its entries in the record index a wake asks (flow.c's
       FlowHold), one per record its register holds and one per record its bytes name, `holds_n` of them. Owned
       by flow.c. */
    struct FlowHold *holds;
    int holds_n;
    /* The path at this member's birth, its parent's at the branch: its coordinate (`pc.path_work`), its decision
       chain's length and its replies taken. What it ran since is `born_work` short of its coordinate, re-derived
       by re-executing from its parent's segment, and the inputs that re-execution reads are the decisions and
       replies since. Observations for the census; no weight term reads them. Written at the assembly; a replay
       that leaves its recorded path below the birth lowers `born_dec` and `born_replies` to the cut
       (flow_born_cut). */
    int64_t born_work;
    long born_dec;
    uint32_t born_replies;
    /* A clone's arm: its fork's ask, the parent's path work there and one past the decision's slot (0 for any other
       member). A replay of the member's path standing at that decision stands at that path work (engine.c's
       engine_stand_at_decision asserts it), since the path before it is the one the parent ran. Lowered with
       `born_dec` (flow_born_cut). */
    int64_t born_ask;
    long born_ask_slot;
    };
    /* The recipe. */
    struct {
    /* The reply records the path has taken, newest first (solver/reply_record.h), shared with the arms forked
       after each row. `trail_seen` is the newest record id the trail has been brought up to. */
    struct ReplyTrailRow *trail;
    uint64_t trail_seen;
    /* Interleaving state, kept while this flow is paused so the scheduler can run another flow and come back. A
       flow is preempted mid-execution (cooperative quantum) and resumed byte-identically; its COW delta,
       decision cursor and pins swap with it (engine.c). Zero-initialized by flow_add. */
    /* A candidate session: this flow re-runs the page with one attacker payload substituted for one source, to
       see whether it fires at the sink. It is an ordinary flow (same scripts, scheduler and preemption) that
       carries the substitution. NULL for an ordinary flow. */
    char *cand_src;        /* the source identity the payload replaces (owned) */
    char *cand_payload;    /* the breakout to try (owned); NULL while a verification's `compose` composes it */
    /* The delivery the flow composes as its first work (solver/delivery_compose.h), owned, NULL once composed: a
       witness verification's payload and heads, or an @S candidate's head and the gates its search's compositions
       set (solve.c). It runs no page code and delivers nothing until the delivery is composed. */
    struct DeliveryCompose *compose;
    /* What its fire proves (solver/fire_target.h): an @S sink's marker, or the request an endpoint witness
       names (a verification run records no endpoint and opens no @S search; it reports only whether it reached
       the witnessed request assuming nothing of its own, and crosses the cold tier as a 'v' record). FIRE_NONE
       exactly when `cand_src` is NULL. */
    FireTarget fire;
    /* The world's further deliveries beside `cand_src`'s (the candidate row, one value per source): each a
       declared source `cand_dsrc[i]` and the JSON text `cand_dval[i]` of the structured value an attacker
       document posts at it (message_compose's composition), owned. Crosses the cold tier in the 'c' record. */
    char **cand_dsrc, **cand_dval;
    int cand_dn;
    /* The gates a sink candidate delivers (solve.c's Cand `gate_src`/`gate_val`: each other attacker source its
       search's path pinned, with the String it is delivered as), copied from its search at its seed and fixed
       for its life, so every read of a source in its world answers one value; a gate the search learns later
       belongs to the candidates seeded after it. Owned; crosses the cold tier in the 'c' record. */
    char **cand_gsrc, **cand_gval;
    int cand_gn;
    /* The filler units delivered before its payload and the co-sources it reads as its world holds them (solve.c's
       Cand `lead` and `co_src`), copied from its search at its seed and fixed for its life as its gates are. Owned;
       crosses the cold tier in the 'c' record. */
    int cand_lead;
    char **cand_co;
    int cand_con;
    /* The bytes its delivery's base source begins with before the payload (solve.c's Cand `url_head`), NULL for
       none: fixed at its seed or at its composition, as its gates are. Owned; crosses the cold tier in the 'c'
       record. */
    char *cand_head;
    /* The request the attacker's server answers in its world (solve_attacker_serve), by method and URL, and the base
       source whose bytes it answers with, all NULL for a candidate no request carries: its search's link at its seed,
       fixed as its gates are. Owned; crosses the cold tier in the 'c' record. */
    char *cand_serve_method, *cand_serve_url, *cand_serve_src;
    /* The write its route ends at, fixed at its seed; crosses the cold tier in the 'c' record. */
    FlowCandWrite cand_write;
    /* The re-fire (solve.c's solve_recipe_member) this candidate is a member of, as its queue index plus one, or 0:
       a recipe's member is that re-fire whatever its payload carries, since a request finding's carries no
       witness. Set by its seeding, carried by a fork, and crossing the cold tier in the 'c' record. */
    int cand_refire;
    /* Whether this re-fire member has left its recipe's path (solve.c's solve_refire_left), naming the divergence
       rule's reason, or NULL. Static text; carried by a fork, and kept on a stub across the cold tier. */
    const char *cand_refire_left;
    struct SourceCut **cuts; int cuts_n;
    struct SourceCut *standby_of;
    /* The routed records this flow's history delivered, each with its sender origin, its due point and its
       occurrence (the same record from the same origin delivered before it), owned; a fork copies it, and the cold
       tier writes it with the member. On an arm of a snapshot, `hold` is the part of a frozen path's log after the
       snapshot, and on a stub rebuilt by re-execution the history's whole log (source_cut_rebuild_hold): each
       delivery waits for the arrival slot its take landed, named by the three (source_cut_delivery_ready), and
       `hold_end` is that path's length; owned, `hold_on` 0 on every other flow. */
    struct SourceCutLog *deliv_log;
    struct SourceCutLog *hold;
    int hold_end, hold_on;
    /* Is this flow a driven orphan: one whose frame is a call of a function the page defined and nothing called
       (engine.c's engine_orphan_seed)? To the scheduler it is an ordinary flow. Its one consequence is that its
       work is not in its recipe: re-running the document never calls the function, so the recipe also carries a
       function locator (`orphan_hash`) and a resumed flow drives the body it names. Inherited by a fork. */
    int orphan;
    /* Where the function `fn` is, in a form a later session can find: quickjs's JS_OrphanHash, the content of
       the script the body was compiled from and its position in that script. `fn` dies with the session; this is
       the name of the drive being run now, stamped when the call is built and carried by every arm. 0 for a flow
       that is not a driven orphan, and for a resumed drive that has built no call yet. */
    uint64_t orphan_hash;
    /* The drives this flow stands in, oldest first, each by its locator: a drive seeded by a flow that is itself
       driving extends that flow's chain, so a body called in the state another uncalled body left is named after
       it. malloc'd and owned (flow_orphan_chain_push); the park writes one 'o' record per member in this order and
       the rebuild reads them back into it. 0 and NULL for a flow that is not a drive. */
    uint64_t *orphan_chain;
    int orphan_chain_n;
    /* Beside each member, the document its body belongs to (document_environment_doc of the body's function
       realm) as this instance's world-registry handle; the park and the recipe write its name, which a replay of
       the creating history mints alike (solver/world.h). A replay hands a member only that document's body, since
       the same locator names a body in every document that compiles the script. Parallel to `orphan_chain`. */
    uint32_t *orphan_chain_doc;
    /* Beside each member, whether it is a listener's later event, calling a body an earlier member called
       (engine.c's engine_listener_act). Two bodies of one document may share a locator (one text compiled twice), so
       a repeated name alone does not say so. Parallel to `orphan_chain`. */
    unsigned char *orphan_again;
    /* Beside each chain member, the user act that runs its body as a listener (core/events/listener_act.h's
       envelope step, malloc'd), or NULL where no act a page user can perform calls it, or where a resumed drive
       has not yet built that member's call. A fire verified under the chain states these acts; one verified
       under a member with none is not a PoC. Parallel to `orphan_chain` and owned with it. */
    char **orphan_acts;
    /* How many members of the chain have had their call built in this session: all of them for a seeded drive,
       none yet for a resumed one, whose claim waits for member `orphan_claim_at` and advances as each call is
       built. */
    int orphan_claim_at;
    /* Does this resumed drive still have a chain member whose call it has not built? Set by the cold tier's
       rebuild, or by engine_orphan_wait_seat on a seeded @S candidate, and cleared when the last member's call is
       built. A resumed session's heap holds the closure only
       once the document's own replay creates it and some flow takes it as an orphan; until then this flow
       replays like any other. `orphan_claim_fn` tells the two states apart: undefined while waiting, the re-taken
       function once handed one. The flow then builds its own call frame in its own timeline, because the
       receiver and arguments are concolic objects owned by the minting flow. */
    int orphan_want;
    /* Whether the wait was seated this session on a seeded @S candidate (engine_orphan_wait_seat), not rebuilt
       from a park record. The act's record: a re-fire's member carries its payload on the flow
       (`cand_resumed`) and is seated all the same. */
    int orphan_seated;
    /* How many leading chain members a seat opened (engine_orphan_wait_seat), on this flow or the seated flow its
       chain was copied from. A route handed each to the path's recording, at its body's birth or take on that path;
       each later member was minted by the take that handed it (engine_drive_mint), which the recording reached
       holding the closure. A replay is handed each member the same way (engine.c's engine_claim_recorded). Copied
       with the chain and written per member by the 'o' record. */
    int orphan_seat_n;
    /* The person's acts this path performs as recorded inputs (solver/act_replay.h). */
    PersonPath person;
    /* Has this flow a recorded path to stand on? 0 = fresh: decide_enter gives it an empty vector and every
       branch is a new decision. 1 = it resumes from the blobs below: either a snapshot-forked sibling (a live
       frame plus its chain) or a flow the cold tier rebuilt from a recipe (no frame, cursor 0, replaying its
       arms from the first script). They are one state on purpose. */
    int   started;
    /* A candidate born on a route (flow_priced_take_route) holds the route's priced decisions before its replay
       re-meets them: one past the highest slot the route held, 0 for none, below which a replayed slot may arrive
       under the flow's last held slot. Fork-carried, and a cold-tier scalar (FLOW_RECORD_SCALARS). */
    int   route_slots_end;
    void *dec_blob;        /* suspended decision state while paused (decide_suspend) */
    /* Routed cross-document deliveries this timeline has been handed and not yet made: each the record the
       trusted zone routed here, paired with the sender's origin, which only that zone may stamp (SECURITY.md).
       A delivery is a work item on the one frontier, attached to every live flow of the receiving document,
       because the page's `message` listener lives in the delta of the flow that registered it; each flow
       delivers under its own delta when it next steps, onto its own task queue.
       A queue ordered by due point, not a slot: HTML §9.3.3 "Posting messages" queues a global task on the posted
       message task source, so two posts are two tasks observed in arrival order, and a record arrives at its due
       point (flow_queue_insert_due). Senders whose worlds contradict may not
       share a timeline; that is a fork, asserted at the arrival (engine_route).
       A JS Array of immutable [record, senderOrigin, due, sent] entries, so it parks (cold.c writes 'm' records) and a
       fork shares the entries at one refcount each. JS_UNDEFINED on a flow with nothing to deliver. */
    JSValue deliver_q;
    /* Which sending timelines this receiving timeline is in. A cross-document message carries the sending flow's
       world, and two arms of one sender branch carry contradicting vectors (world_vec_relate), so a timeline
       that received both would be one neither sender was in. Recording it on the timeline makes the verdict
       independent of whether the two arrive together or one after the other.
       Each entry is an immutable [vector, taken, arm, at] row, `at` being the point the record was emitted at, in
       the sender's clock (world.h's world_vec_relate):
         - taken = 1: a world this timeline received at `at`; nothing contradicting that point may be received here.
         - taken = 0: a world subtree this timeline foreclosed: it is the sibling minted where its parent took
           `vector` at `at`, so a message at or under that point is the parent's.
       `arm` (FlowCommitArm) says which mechanism minted the flow on the other side, which is what makes either
       refusal safe; only the producer knows it, at the push. Not a work item: it is this flow's identity as a
       receiver, carried by a fork and by the cold tier ('r' records). JS_UNDEFINED until a message arrives. */
    JSValue deliver_world_q;
    /* Cross-agent operations this instance was asked to perform: the record the asking instance wrote
       (core/frame/remote_op.h) and the trusted zone's rendezvous token for the waiting flow. Shaped like
       `deliver_q`, plus an answer: a document's state is its flows, so the record is attached to every live
       flow and each answers under its own delta. A queue ordered by due point (flow_queue_insert_due), because
       the asking side parks on each operation in turn, so a second arriving before the first started is an
       ordinary second question, and an operation arrives at its due point.
       An entry is consumed when the flow turns it into a program: the token moves to that row (`dyn_token`) and
       the document is the row's `dyn_doc`. A JS Array of immutable [record, token, due, sent] entries, per flow because each
       arm answers its own copy. JS_UNDEFINED on a flow with nothing outstanding. */
    JSValue perform_q;
    /* The cross-agent operations this path has taken, in take order, by record and never by token: an input of the
       path, which its take lands in the decision record as an arrival slot keyed by the record (engine.c's
       flow_perform) and the park writes as 'M' records. Entries below `op_done` this run has performed; a rebuild
       by re-execution sets it to 0 and re-performs each where its slot stands. `op_state` (FlowOpState) says whom
       each owes: a park's hand-back keeps an open entry as handed back, since its take is still the path's input,
       and a same-session re-ask of its record attaches its token there (`op_token`, owned, NULL otherwise), which
       the replay's re-take answers under. `op_at` is the reply clock each take stood at (engine_reply_clock), the
       arrival's point on the path: a replay takes the entry once its clock has reached it, since question order
       alone does not separate two boundaries no question stands between. `op_sent` is the asker's point each was
       accepted at (engine_perform), which a re-take commits this timeline to. Owned, copied at a fork. */
    char **op_log;
    unsigned char *op_state;
    char **op_token;
    int64_t *op_at, *op_sent;
    int op_log_n, op_done;
    /* The questions this path held queued, untaken, when a park handed them back (engine_retract_span), by record and
       in queue order: the zone's re-ask of one is this path's own question again, which engine_perform queues here
       and on no path that never held it. The park writes them as 'M3' records. Owned, copied at a fork. */
    char **op_back;
    int op_back_n;
    /* The inputs this path was handed (solver/journal.h), shared by the arms forked after each. */
    Journal journal;
    };
    /* The bulk (flow_release_bulk). */
    struct {
    JSValue fn;            /* the function this flow re-drives (JS_UNDEFINED for a boot/session flow) */
    char **cut_due; int cut_due_n;
    /* The body a resumed drive's open claim was handed (engine.c's engine_orphan_route), held until the flow runs
       out of work and builds its call; JS_UNDEFINED while the claim is open or none is. Owned. */
    JSValue orphan_claim_fn;
    /* The closures born on this flow's path whose body had not entered in its timeline, the first of each body
       (engine.c's engine_orphan_hold): a nested declaration's closure dies with its enclosing call's frame, and
       holding it lets a take hand it over with the cells that call computed. A list of immutable [closure, next,
       page epoch at its birth] Arrays, JS_UNDEFINED when empty, shared by a fork's arms and rebuilt without bodies that have since entered
       (engine_orphan_held_prune). Owned. */
    JSValue orphan_held;
    /* Those closures in the order a take hands them over (quickjs.h's JS_OrphanListExtend), read from the cells at an
       ask and extended by the cells born since; shared by a fork's arms. `orphan_taker` is this path's place in it. An
       ask makes either again from the cells alone, so a write drops both. Owned. */
    JSOrphanList *orphan_list;
    JSOrphanList *orphan_fresh;   /* a drive row's bodies born since its path last left one (`row_since`), likewise */
    JSOrphanTaker *orphan_taker;
    /* The orphan take this flow rests inside (quickjs.h's JS_OrphanWalkNew), owned, NULL when none is open, with the
       function-object generation it began at and the path coordinate its world's reach was fed at
       (engine_clock_coord), which a stint does not move. Rebuilt by the next
       ask rather than copied, so an arm and a cold rebuild start none; released with the bulk (flow.c's
       flow_release_bulk). */
    JSOrphanWalk *orphan_walk;
    /* A walk that answered an ask and may have more to hand over, kept for the next one while the flow runs nothing
       (`orphan_walk_coord` is then where that ask left the path). Dropped with the resting one. */
    JSOrphanWalk *orphan_kept;
    /* The listener act walk this flow rests inside (core/events/listener_act.h), owned, NULL when none is open:
       one resting between two stints, which flow_step resumes before anything else, or a done one recording that
       its realm's acts answered none at this boundary, which engine.c's engine_acts_offer consumes. Not copied to
       an arm, and released with the bulk (flow.c's flow_release_bulk). */
    struct ListenerActWalk *act_walk;
    /* The agents this flow runs, one execution context stack each (ECMA-262 §9.6 Agents), and the one the
     * scheduler selected at the flow's last rest point (flow_select_agent). Owned; never empty. Read and write
     * the selected agent's base through flow_frame(f). */
    FlowAgent *agents;
    int n_agents;
    /* The document's load stage is not here: a flow reaches several Documents in its agent cluster and each has
       its own readiness, so it lives on each Document (document.c's readiness slot), isolated per flow by the
       COW delta. */
    int   script_i;        /* position in this flow's one program sequence: a row of `dyn`, on [0, dyn_n) */
    /* This flow's own program rows (a lazily loaded chunk, a queued document script), or, while the row's kind
       is DYN_SCRIPT_SRC, the address of a script whose source has not arrived: one column, because it is one
       queue. The row is this flow's; the bytes are not. Source text is fixed once decoded, so every timeline
       holding a program holds the same buffer (solver/dyn_body.h) and a fork costs O(rows), not O(script
       bytes). The parallel `dyn_*` columns below are allocated, copied and freed together, so a field added to
       the queue is one obligation at every clone, free and finish site. */
    DynBody **dyn; int dyn_n, dyn_cap;
    /* The bodies of the parser-executed classic scripts this path compiled (flow_hold_nested_body), one reference
       each, so a world that reaches the same bytes later pays the record and takes the held parse. Every compile
       payment on the path names one of them, so a fork's arm holds its parent's (as it inherits the paid list), and
       a park writes each as a 'K' record (solver/cold.c). */
    DynBody **nested; int nested_n, nested_cap;
    /* Which document each program belongs to, which is where it is compiled: a program closes over the
       compiling realm's global (JS_FlowNew), and in an origin-keyed agent cluster a same-origin child's classic
       scripts are the creating flow's next programs (§7.4 step 14). A document handle rather than a JSContext*,
       because a queued program outlives the turn that queued it and a handle survives a park. It is also where
       a cross-agent operation's document lives. */
    uint32_t *dyn_doc;
    /* The serial (JS_GetContextSerial) of the realm the minting timeline presented `dyn_doc` through, or 0 where
       it presented none: a document handle names one realm per timeline (core/frame/window_proxy.c), so this is
       which of them the row compiles in. A serial and not a pointer, because a freed realm's address can be a
       later realm's. A fork copies it; the compile asserts it against doc_realm's answer. */
    uint64_t *dyn_realm;
    /* Each row's name: the one fact about a row that a shift cannot change. §7.5.10's destroy removes rows
       below others, so anything outside this table names
       a row by this id, never by position (flow_dyn_row_by_id searches by value). Minted from one global clock
       and never reused, because sibling arms mint independently and a register entry a fork shares
       (solver/pending.h) must resolve to the same row in each. A fork copies it. The park writes it as it
       stands (cold.c's 'l' record); a replay's rows take fresh names. Ids of one flow's rows are not contiguous. The row's
       arrival stamp is `dyn_run`, not this: the name is fixed at creation and may never move. */
    uint64_t *dyn_id;
    /* When the row became a runnable work item: the number flow_step's ladder hands flow_task_precedes. A
       script element's place in the document is fixed at parse, and its place in the event loop when its
       bytes made it ready. HTML §13.2.6.4.8 The "text" insertion mode blocks the tokenizer and spins the event
       loop, and §8.1.7.3 "Processing model" resumes the parse with a queued task, so a task queued while the
       bytes were in flight runs before the script. A separate column because `dyn_id` is an identity the
       pending register names rows by (PEND_SCRIPT_ROW).
       Two writers: engine_queue_into mints it equal to `dyn_id`, and the two lines that take a row out of
       DYN_SCRIPT_SRC (flow_deliver_one_reply's program arm and its null arm, §4.12.1.1 step 4's `error`)
       re-mint it, and so does §13.2.7's execute the deferred scripts step 1.1's spin (flow_step, once per row, `spin_row`), whose
       continuation is a new task. It is written once per readiness and never moved, so the set of items
       outranking a job is fixed at the job's birth: an order, not a bound. Zero is no stamp (flow.c's g_work_seq starts at 1), which
       lets the ladder DCHECK a live row's stamp. Parked as `dyn_id` is. */
    uint64_t *dyn_run;
    /* The rendezvous token of the peer parked on the row, for the one kind of row that owes an answer: a
       cross-agent operation's answer is its program's completion, so the token belongs to the row. Per row
       because a second operation may arrive before the first answers, and two operations differing only in the
       asking world are otherwise indistinguishable. NULL for every other kind and again once the answer is
       sent or handed back (its take's FLOW_OP_HANDED_BACK then names whom it answers), so the kind and the token
       are written together at the one queue entry allowed to create that kind. */
    char **dyn_token;
    /* What kind each program is (a DynKind, engine.h). A page script that does not compile asserts; the other
       kinds are ordinary when they do not. Most @S candidates do not compile in most sink contexts, which is a
       parked search rather than a @WHY, and a `javascript:` URL that does not compile is HTML §7.4.2.3.2's
       abrupt evaluation, which produces no Document. A separate column so the page-script assert stays armed
       inside a candidate flow, which still loads real chunks. */
    unsigned char *dyn_cand;
    /* Which of HTML §8.1.4.4 "Calling scripts"'s two algorithms runs the row (a ScriptType,
       core/loader/document_scripts.h): §4.12.1.1 "Processing model"'s "execute the script element" switches on
       the element's type. Classic is a statement about a row, not a default: a `setTimeout` string, a
       `javascript:` URL, a lazy chunk and a cross-agent operation's program are classic scripts. Only a row an
       element put there can say module, so engine_queue_element_script and engine_queue_docscript_url are the
       only entry points with the parameter. */
    unsigned char *dyn_type;
    /* The address the row's bytes came from: HTML §8.1.4.2 "Fetching scripts" creates the script with the
       response's URL. NULL for an inline row, whose base URL is the element's node document's base URL
       (§4.12.1.1 "Processing model"), read from the document at compile. Not the body column: a DYN_SCRIPT_SRC
       row holds its URL in `dyn` only until flow_deliver_one_reply replaces it with the source, and the address
       is needed after that, to resolve a nested `import()` and, for a module, as the module map key. */
    char **dyn_url;
    /* The `script` element the row is the program of, or NULL for a row no element put there. §4.12.1.1
       "Processing model"'s "execute the script element" sets `currentScript` (§3.1.7) to that element for the
       whole run, and the run is a work item spanning scheduler steps, so the element travels with the row. NULL
       is the spec's own answer for a program no element caused (a string handler, a chunk reply, a
       `javascript:` URL, an @S candidate, a cross-agent operation).
       A borrowed node pointer, which the park writes as the seal's name for the node (cold.c's 'l' record). A
       snapshot fork copies it, sound because the sibling holds a reference on the node's DOM segment. */
    lxb_dom_element_t **dyn_el;
    /* Whether the columns above are shared: NULL while this flow owns them alone, else the count every flow
       naming the same columns holds one of (a fork's arm takes its parent's table this way, so a member that has
       not written its rows since its birth costs no row of its own). Every write to the table goes through
       flow_rows_own first, which gives the writer columns of its own. Owned by flow.c. */
    struct FlowRowsShare *dyn_share;
    void *delta;           /* this flow's isolated heap COW delta (CowDelta*), applied while running */
    void *dom; int dom_n, dom_cap;   /* this flow's isolated DOM COW delta head buffer (dom_cow), swapped with the
                                        heap delta at every context switch, so each flow sees its own document and a
                                        rewind restores it exactly. Held here only while parked: switched in, the
                                        head is dom_cow's (dom_buf_current) and these are NULL and 0. */
    void *dom_base;        /* the shared immutable base-segment chain below the head (dom_cow_fork): a snapshot-
                              forked sibling references the parent's O(N) DOM delta in O(1). NULL until a fork,
                              and NULL while switched in, when dom_cow holds it. */
    void *pin_blob;        /* suspended pin state while paused (concolic_pins_suspend) */
    /* This flow's own live fetches and the synchronous requests it is blocked on, resolved when its scripts and
       microtasks stall. A JS Array of plain records (solver/pending.h), because it must park to the cold tier,
       resume byte-identically and fork per flow. JS_UNDEFINED for a flow that never parked on anything. */
    JSValue pending;
    /* The parked continuations, swapped with everything else on a context switch. A forced preempt inside
       job-driven code parks a suspended async activation on the runtime's pump queue; it belongs to this flow's
       timeline and must resume under this flow's delta. NULL for a flow with nothing parked.
       One opaque handle for the whole set, because a step can park several bases (a settle nested inside a
       reaction; an async body completing while the reaction that resumed it is on the C stack) and each park's
       record lives on its base (quickjs's JSAsyncFunctionState), so what crosses the switch is their FIFO order.
       The flow owns the references: each continuation is kept alive by a reference its park took and only its
       resume returns, so a flow torn down or paged out returns them via JS_FreeParkedFlows at flow_release. */
    void *parked;
    /* The layout this flow keeps between two steps (core/layout/layout_job.h), owned; NULL while it keeps none or a
       step holds it. An arm starts with none. */
    struct LayoutJob *layout;
    };
    /* The path, last in the record: flow.c's flow_path_restart empties it from `path_at` to the end. */
    struct {
    char path_at[0];
    /* How many of the journal's joins this path has taken (engine.c's flow_join_take), the oldest first. */
    int joins_taken;
    /* Units of work completed on this flow's prefix: an observation the census publishes (`visMin`/`visMax`,
       how deep a lineage has run), read by no weight term. flow_credit_visit, its only raiser, credits one when a
       step leaves the flow between units, holding neither a program nor a parked continuation (HTML §8.1.4.4
       "Calling scripts", clean up after running script). Inherited at a fork, zero at an arrival, never reset. */
    int64_t visits;
    /* The path's counters (FlowPathCounters): its coordinate, its framed work and next rest, and its stand
       series. Never a weight term. */
    FlowPathCounters pc;
    /* Which state of the style sheets the path stands in (flow_running_sheets): 0 for the baseline's, and a number no other
       write gave from its last write on. An arm inherits its parent's; a member the cold tier restores takes a new one. */
    uint64_t sheets_state;
    /* How many address parks the path has made: the next park's slot is this plus one (engine.c's
       pending_park_request). Inherited at a fork. */
    int64_t park_slots;
    /* Per-flow because a candidate is preempted and resumed among other flows, so a global would record another
       flow's marker or leave the substitution live for the next one. They swap with the flow. */
    /* solve_flow_begin re-derives `cand_verifying` from `cand_src` at every switch-in. What the candidate's own
       writes said (`cand_eval_owned`, `cand_at_write`, `cand_escaped`, `cand_markup_exec`) crosses with a same-build
       snapshot (FLOW_RECORD_SCALARS), and a rebuilt candidate re-runs the writes. */
    /* Whether the last write this flow handed its marker to was an eval write candidate_write admitted, whose
       code the engine runs in place: js_x9's verdict for code no oracle queued (solve.c). Carried by a fork. */
    int cand_eval_owned;
    /* The URL parses (URL §4.4 URL parsing's basic URL parser) whose input held this candidate's payload, in the
       order they ran, three owned strings each in `cand_parse`: the base's serialization, the input, and the
       result's serialization (solve.c's solve_url_parsed). Carried by a fork; a rebuilt candidate re-runs the
       parses. */
    char **cand_parse;
    int cand_parse_n;
    /* This candidate's code has stood at a write of its search's call path (solve.c's cand_note_write), whatever
       its bytes there: decide.c's route-end test (solve_candidate_short_of_write) no longer applies. Carried by a
       fork; a rebuilt candidate re-runs the write. */
    int cand_at_write;
    /* Its breakout stood in an executable position at a write its search owns (solve.c's candidate_wrote), so the
       code that write queued is still to run and no later write retires it. Carried by a fork; a rebuilt candidate
       re-runs the write. */
    int cand_escaped;
    /* A write its own search's detection stood at handed this candidate's markup to a parse that makes an event
       handler holding its witness (solve.c's html_escape_rung): only then is a markup handler posting the witness
       this search's fire, since the same bytes reach every write the page derives from the root. Carried by a
       fork; a rebuilt candidate re-runs the write. */
    int cand_markup_exec;
    /* Time-travel points (solver/source_cut.h). `src_read` holds the declared attacker sources this flow's
       history has read, owned; a fork copies it and a replay re-derives it by reading again. `cuts` holds one
       reference to each snapshot of this history standing before the first read of a source; only a member that
       can still open a search carries them. `cut_due` holds the sources a read is parked to cut before
       (source_cut_ask), owned, NULL between asks. `standby_of` is set on the snapshot member itself, which is
       held out of the pick (flow_set_held) and never runs; the cut owns the member. */
    char **src_read; int src_read_n;
    /* The callee's declared formal parameter count, handed over by the take beside the function. Live state, not
       part of the recipe, since it is a fact about the body this session compiled. Meaningful while `orphan_want`
       is set (the call still to build). */
    int orphan_argc;
    int64_t orphan_kept_epoch;
    uint32_t orphan_walk_gen;
    int64_t orphan_walk_coord;
    /* Is the first dispatch of a minted drive still to come? A drive is a frameless sibling whose own timeline
       begins at that dispatch (engine.c's engine_drive_dispatch), which builds its call and performs a typing
       act once its substitution is installed, before the call's first opcode, and clears the flag. No fork is
       taken of a flow before it. `call_pos` is the minted member's chain position, which names its unknowns. */
    int dispatch_due;
    int call_pos;
    /* The modelled user acts performed on this flow (engine.c's engine_user_scroll and
       engine_close_request_fork), each an envelope step (malloc'd) beside the number of drive members called
       before it, in performance order. Copied by a fork, owned. A resumed flow re-performs each at the rung its
       replay re-reaches, so none is cold-tier state. `user_act_attacker[i]` marks an act the attacker performs
       (loading the page again) rather than one the tool performs for the victim. */
    char **user_acts;
    int   *user_act_at;
    unsigned char *user_act_attacker;
    int    user_acts_n;
    /* The acts this path performed that its recipe states as `A` entries (solver/act_record.h), in performed
       order: the person's, as the window relayed them, and the tool's for the victim. Copied by a fork, owned. A
       rebuild drops them, since its replay records each again at the rung it re-reaches. */
    struct FlowAct *recipe_acts;
    int             recipe_acts_n;
    PersonGestures  gestures;   /* the person's of them as an act list states them, in an exploring session; owned the same way */
    /* solver/act_replay.c's reading of this path's reply trail for relayed act `act_seen_for - 1` (0 for none): the
       trail head it read last, the record id it read last, and the observed replies matching the act's due input
       it counted, and the park the last one it needs answered. A cache over the path: zero in a new flow and reset by
       a rebuild, whose trail is read afresh. */
    const struct ReplyTrailRow *act_seen_row;
    uint64_t act_seen_last;
    int64_t  act_seen_slot;
    int      act_seen_n, act_seen_for;
    /* The acts another party performs this flow has been asked about since its page code last ran, whichever arm
       it took (engine.c's engine_user_scroll and engine_listener_act), each a key naming the act (malloc'd);
       copied by a fork, owned, and released when page code runs (flow_acts_asked_release), since what an act
       reaches is a function of the state that code writes. */
    char **acts_asked;
    int    acts_asked_n;
    /* The pages the attacker's page may open next (solver/state_chain.h), by their numbers there: each uses a piece of
       state this path stored an attacker's input in since it was last asked about that page. Copied by a fork, owned. */
    int   *readers_owed;
    int    readers_owed_n;
    /* How many times this flow's page code has begun to run on its path (a job, or a program's resume), copied by
       a fork: an orphan take marks the body it hands over at this epoch (quickjs.h's JS_OrphanWalkNew), so a body
       is handed over once per task boundary, and again at a later one once that code has written state the body
       may read, as an act is offered again (`acts_asked`). */
    int64_t page_epoch;
    /* What a walk of the heap for uncalled bodies (engine_orphan_seed) can find that this path's list does not hold
       comes only of a closure the path makes and of a first run of a body that declares functions. `orphan_news`
       counts both, and `orphan_walked` is one more than its value at the last walk that found nothing, 0 for none: a
       path with no news since walks no more. */
    int64_t orphan_news, orphan_walked;
    /* A drive row: the world as it stood at one task boundary, kept to make the drives that boundary offers, one each
       time the order picks it (FLOW_ROW_*, 0 for a world that runs). The world that left it goes on without them, so
       a page's own run waits for no drive, and a drive exists only once it is to run. A row runs no page code and
       lands no answer. Its two kinds of choice take turns while it holds both, which is a function of its path. It
       ranks as a drive explored once for every FLOW_ROW_WAITING drives that stand made and undispatched, so the order
       has a few drives to choose from, each at its own rank, and no more are made while those wait.
       `page_units`: the programs and calls that ended on this path and the jobs that began, a count no rest moves,
       since a replay leaves its rows where its record did (`page_epoch` counts a program's resumes, which the
       schedule places). `row_acts_at` and `row_seeds_at`: that count, plus one, where this path last left its acts
       and its bodies to a row, 0 for none; `row_news_at`: its `orphan_news` at the latter; `row_since`: a row's, the
       `row_news_at` before its own, which its fresh bodies are born past. */
    int row;
    int64_t page_units, row_acts_at, row_seeds_at, row_news_at, row_since;
    /* Has this candidate's delivery contradicted an arm its recorded path took (decide.c's dec_replay)? Its
       timeline does not exist from that branch on: the preempt policy parks it at the arm's first dispatch and
       its next step retires it by the FLOW_STEP_RETIRED arm. Never copied to a sibling, since it forks no more. */
    int delivery_contradicted;
    /* Has this candidate emitted the measurement its search asked of it at its own write (solve.c's
       candidate_measured), or has a run of its verification observed the request (witness_verify_over)? That output proves it done: the preempt policy parks it and its next step retires it
       by the FLOW_STEP_RETIRED arm. Never copied to a sibling, since it forks no more. */
    int cand_measured;
    /* Which arm of flow_step this member last returned through (solver/step_unit.h owns the list). The scheduler
       stamps it at the one point every step converges on. A pure record, read by the `@COLD` histogram and the
       seamless-stretch aborts; `STEP_UNIT_NONE` on a calloc'd member, the true answer for a flow never stepped.
       Not parked: it describes a step this session took. */
    StepUnit step_unit;
    int cur_agent;
    /* A task of the path asked for an answer whose due point the path has reached and the host still owes
       (engine_parser_script_take): the flow rests mid-task until it has landed. */
    int land_wait;
    int agent_rest;   /* the path has given the selected agent a quantum inside its unit, so the next step's start may
                         select another (flow_agent_next) */
    /* Whether this flow stands inside the compile of the row at `script_i`: a stint of it ran in this flow and
     * left the compile parked. The compile itself (its parse, then its code generation) rests on the row's body
     * and is advanced by every world standing at the row (solver/dyn_body.h's dyn_body_compile_stint), so the
     * flow holds only this mark. While it stands the row's program has not started, `frame` is NULL, the cursor
     * has not moved, and the flow is inside HTML §8.1.4.3 Creating scripts' task (flow_stack_empty).
     * Not cold-tier state: a recipe replays the document and reaches the row again. A fork never carries it,
     * because a branch is taken by running bytecode; asserted where a sibling is built. */
    int in_compile;
    /* Is that frame the row's program, or the report the row's program owes? HTML §8.1.4.4 "Calling scripts",
     * run a classic script step 8's third bullet reports an abrupt completion before step 8.3.2's clean up, so
     * the report is the flow's next work and takes the vacated frame slot as a continuation of the same row.
     * While set, `script_i` still names the script that threw, and the program's completion belongs to the
     * report's: the cursor advances once (advancing at the throw would skip the next script), §4.12.1.1
     * "Processing model" restores `document.currentScript` after the report (an `error` listener reads the
     * throwing element), and a report frame that throws is an engine defect (§8.1.4.6 step 6's
     * error-reporting-mode flag). JS_FlowIsCall cannot answer it, since a driven orphan also holds a call root.
     * An inline `importmap` row's registration frame (core/loader/import_map.h's import_map_register_flow) is
     * the row's remaining work in the same way, and reports its own error to rethrow. FLOW_REPORTING_LOAD is
     * the frame after either: §4.12.1.1 "execute the script element" step 8's `load` at an element whose
     * script came from an external file (core/html/html_script.h's html_script_load_flow); FLOW_REPORTING_ERROR is
     * step 4's `error` at an element whose result is null (html_script_error_flow), and
     * FLOW_REPORTING_JAVASCRIPT_NAV a `javascript:` navigation's checks, whose completion decides the row's program.
     * Carried by a fork; not cold-tier state (a replay throws and owes the report again). */
    int   reporting;
    /* The module arm of the row at `script_i` (FLOW_MODULE_RUN_*): its evaluation runs as this flow's jobs, so the
     * row has no frame while it stands, and the cursor stays on the row until step 8. Raised at the row's start;
     * RETURNED by engine.c's engine_module_evaluated (16.2.1.6.1.3 Evaluate ( ) returned) or by the rejection of a
     * graph that never reached Evaluate. Carried by a fork, so an arm forked inside a module body finishes the row. */
    int   module_run;
    /* Is this flow's live frame a modelled close request's task (HTML §6.10.1 "Close requests")? Asked for
     * `reporting`'s reason: the frame is a call root, so JS_FlowIsCall cannot tell it from an orphan's call or a
     * report. Its throw is an engine defect (a close action never throws, and DOM §2.9's inner invoke step 2.13
     * catches a listener's), and its normal completion is a value that has to be read.
     * Carried by a fork; not cold-tier state (a replay re-reaches its own exhaustion). */
    int   close_req;
    /* Is this flow's live frame the compile of an inline handler for an act (engine_listener_act)? It runs none of the
     * page's code, so the acts this timeline was asked stay asked. Not carried by a fork, which such a frame never
     * makes, and no cold-tier state. */
    int   handler_compile;
    /* Whether this timeline was asked the close request (engine_close_request_fork) and nothing since can change
     * its answer: raised on both arms at the ask, released when page code runs (a resumed frame other than the
     * request's, or a job), since only page code can establish a watcher or change a member's get enabled state,
     * and released by the request's task on every exit but HTML §6.10.1's step 9, "Otherwise, there was nothing
     * watching for a close request", so a flow that closed something is asked again (§6.10.2's process close
     * watchers takes one group at a time). Carried by a fork and by the cold record (FLOW_RECORD_SCALARS). */
    int   close_req_asked;
    /* Has this flow changed state that survives a load (engine_note_persistent_write) since the load-again act
     * was last asked? The act's precondition, cleared on both of its arms when it is asked. Carried by a fork
     * and by the cold record (FLOW_RECORD_SCALARS). */
    int   persist_wrote;
    /* Has this flow's path rested on something nothing observed? It is the derived/forced discriminator a
     * request this flow builds must declare: the value's bytes are the same either way, so the fact is recorded
     * where it happens. It is the contradiction, not the fork: forced execution forks both arms of nearly every
     * branch, while this marks an arm the concrete example disagrees with (an example-less branch marks nothing).
     * Two writers. flow_mark_forced_arm marks the running flow, reached by these acts:
     *   - a branch whose arm the concrete example contradicts (solver/decide.c);
     *   - a request the trusted zone declined, whose failure arm runs the page's `catch` over an outcome nobody
     *     sent (solver/engine.c's flow_decline_fork);
     *   - a witness verification delivering the value a pin chose (solver/concolic.c's concolic_deliver).
     * flow_take_peer_marks copies another instance's flow's marks. A new producer is a line in this list, not a
     * second bit. Monotone, never a weight term, fork-carried (flow_fork_inherit asserts it); not cold-tier
     * state, since a resumed flow re-observes each contradiction as its replay re-reaches it. */
    int   path_forced;
    /* Which producer set `path_forced` first (FlowForcedBy), and for a branch the class of its subject's root: an
     * observation for the pick ledger, which reads what a member's forcing rests on beside its price. Written with
     * the mark's first write, carried with it, read by no weight. FLOW_FORCED_NONE while the mark is clear. */
    int   forced_by;
    /* Whether this path took a decision the page is not known to take when an attacker visits it, that no priced slot
       (`assumed_slots`, `env_slots`) states, as FlowSupposed bits. Own: an arm over neither an attacker's source nor a
       priced subject that no observation picked (solver/decide.c), or a request nobody sent gone on over
       (solver/engine.c). Peer: a message or operation taken from another instance's flow whose own path was forced or
       this tool's act. An arm over an attacker's source raises `path_forced` alone, since the attacker chooses the
       value, and how this document was navigated to raises nothing, since an attacker opens its address itself.
       Read by attack_reaches (solver/attack.h); monotone and fork-carried, not cold-tier state, as `path_forced`.
       Named residual. Not covered: a peer's act whose path an attacker does reach, which this counts as supposed. Next
       diff builds: this mark and the peer's acts as words of the marks token (engine.c's flow_marks_token). Absence
       shows as: a sink a clicked frame's message reaches, kept as a search that states a `peer`. */
    int   path_supposed;
    /* Whether this path took the arm beside the page's own run at a question no example answers. A visit goes one way there
       and nothing says which, so the run keeps the first arm (decide.c) and the path of the other is an explored world.
       An order nobody fixed raises nothing: a visit could go either way. Read by the observed class alone; monotone and
       fork-carried, not cold-tier state, as `path_forced`. */
    int   path_beside;
    /* Whether this path pinned a value the fork chose rather than an example: a separate fact answering a
     * different question. `path_forced` says what a reply is worth; this says whether an address composed
     * afterwards may rest on bytes this engine chose, which decides whether fetching it may be spent. Set where
     * decide.c pins a source (concretize-on-pin) on the holding arm of an equality whose example contradicts
     * that arm or does not exist (REAL_ARM_UNOBSERVED: `location.hash`, server state read as a bare
     * identifier), where a witness verification delivers a pinned value (solver/concolic.c's
     * concolic_deliver), and where a source's string domain files the example it proposed
     * (concolic_propose_step).
     * It is not nested inside `path_forced`. A pin on an unobserved arm leaves the grade `derived`, since every
     * value is computed from inputs and the pinned one is a literal the page's own equality spelled, so the
     * pair (derived, pinned) is an offerable example whose request the person must widen to fire.
     * It cannot be read off the address: `pin_mint` (solver/concolic.c) returns a bare primitive and the
     * engine asks `concolic_add_hook` only of an unknown operand, so a URL built from a pinned value is a
     * plain string; recovering the link would need a taint tracker. Monotone, fork-carried, never a weight
     * term. */
    int   path_pinned;
    /* Marks taken from another instance's flow: the navigation that produced this flow's document
       (engine_set_arrival), or the sending flow of a routed delivery or operation this timeline took (engine.c's
       deliver_take_marks). `path_peer_driven`: that flow was this tool's act, so flow_path_driven reads it beside
       `orphan` and `cand_src`. `path_peer_pinned`: that flow's path rested on a pin held in the other instance's
       store, apart from `path_pinned`, whose pin this instance holds; flow_path_pinned answers either. Written
       by flow_take_peer_marks alone; monotone, fork-carried, not cold-tier state. */
    int   path_peer_driven;
    int   path_peer_pinned;
    /* The assumed application state this path rests on (decide.c's dec_subject_assumed): the decision slots whose arm
       took an absent global, member, stored key or cookie as present against its example (ascending slot indices,
       malloc'd and owned). Their count is flow_assumed, a weight term. Fork-carried; not cold-tier state, since a
       resumed flow's replay re-reaches each slot. Each `*_names` array is its count's names, index for index: the
       root a slot's subject names (flow_priced_name interns it, so the arrays are owned and the strings are not).
       They are what a record states (flow_priced_each) and no weight reads them. */
    int  *assumed_slots;
    const char **assumed_slot_names;
    int   assumed_slots_n;
    /* The decision slots whose arm went against the example of an environment unknown (decide.c's
       dec_subject_environment), in `assumed_slots`' form; their count is flow_against_env, priced as an
       assumption is. Fork-carried, not cold-tier state, for the same reason. */
    int  *env_slots;
    const char **env_slot_names;
    int   env_slots_n;
    /* The path's priced decisions as a set of the assumption log (flow_priced_log), over the first `slots` and `env`
       of the two lists above; a decision that lands under one it holds makes it over the empty prefix. `orders` is how
       many of `env_slots`' first are known to be orders (flow_against_env_chosen). A cache over the lists,
       fork-carried with them. */
    struct { int set, slots, env, orders; } priced_log;
    /* One sequence and one address space: the document's own scripts are seeded as rows of `dyn` at creation
       (flow_set_seed_hook), and every row takes the tail (engine.c's engine_queue_into). A position may be a script whose source has not arrived (engine.c's DYN_SCRIPT_SRC row
       holding the address), and the flow stops at it, which gives every document §4.12.1.1's order rather than
       reply order; one host fetch answers every flow parked on the address (engine_provide).
       Stopping at a row does not start its fetch: §4.12.1.1 "Processing model" step 33 fetches when the element
       is prepared, and step 35 only decides where the result executes. Every row owes its request from creation
       (engine.c's engine_queue_into); the cursor decides only which program runs. */
    /* The highest script index this flow has compiled, so that compiling one twice can be caught. A flow runs
       each program in its sequence once and a preempted flow resumes its suspended frame; recompiling would
       re-execute side effects against a delta that already holds them. */
    int   last_compiled;   /* -1 until the flow compiles its first program */
    /* The `dyn_id` of the row whose HTML §13.2.7's execute the deferred scripts step 1.1 spin of the event loop has run, so the row's own
       continuation is not spun again; 0 names no row. A fork carries it; a replay re-derives it. */
    uint64_t spin_row;
    /* How many arrivals this timeline has recorded as landed (decide_arrival_landed): `pc.replies_taken`, or one
       more while the next reply has landed and a deadline its race put first runs before the delivery. A fork
       carries it; a replay re-derives it. */
    uint32_t replies_landed;
    /* The entries of its register that landed on this path (pending_land_due), which names the point among them where
       the path took an act of another party (solver/act_replay.h). A fork carries it; a replay re-derives it. */
    uint32_t answers_landed;
    /* How many timers stood in the maps of active timers when this timeline's last step ended (the timer
       component's count through engine_set_timer_active_hook), or -1 while no step of it has ended in this
       session. A fork carries the parent's reading, which the arm's own first step replaces. */
    int timers_at_step_end;
    /* The unit this timeline is in: a work-clock stamp (flow_work_seq_next) minted when a job or a task of the
       ladder begins and kept across that unit's resumptions, so two equal readings are one run-to-completion
       stretch with no await, yield or task boundary between them (quickjs.h's JSConcolicHooks.unit_seq). A fork
       carries it: the arm continues the parent's unit. */
    uint64_t unit_seq;
    /* The example the deadline race first computed for each peer arrival it raced (engine_peer_arrival_example), by
       the digest of the arrival's name: an arrival is one moment, as a register entry's held example is
       (pending_arrival_example). Path state: copied at a fork, kept across a sale, and dropped at a rebuild, whose
       replay computes each again at the same ask. Owned. */
    uint64_t *arrival_key;
    double *arrival_ex;
    int arrival_n;
    /* The parses another flow may have run that this flow's path paid for (flow_running_paid): a fact about the
       executed prefix that a fork's arm inherits, so the arm names its parent's list until either writes
       (flow.c's FlowPaidList). NULL while the path has paid for none. */
    struct FlowPaidList *paid;
    };
} Flow;

/* The selected agent's entry in `f`'s agent list, asserted in range. The entry is the flow's own. */
FlowAgent *flow_agent_running(const Flow *f);
/* The selected agent's live preemptible base, as an lvalue. */
#define flow_frame(f) (flow_agent_running(f)->frame)
/* HTML §8.1.2.1's "the agent equivalent of the current realm": which of `f`'s agents runs next, chosen at a rest
   point where no agent's base is mid-step. `f` is switched in: the runtime holds the selected agent's parks. */
void flow_select_agent(JSContext *ctx, Flow *f);
/* The agent index flow_select_agent would select, as a read (0 is the window agent). */
int  flow_agent_next(JSContext *ctx, const Flow *f);
/* Why the selected agent of the switched-in `f` stands inside an operation the engine makes atomic, in its program
   frame or in the runtime's parks, or NULL. Such an agent keeps the thread, and no fork clones it until the
   operation ends; the definition says where each one ends. */
const char *flow_agent_atomic(JSContext *ctx, const Flow *f);
/* Selects a runnable agent other than the selected one, when the selected one has nothing to do this step;
   answers whether it switched. */
int flow_select_other_agent(JSContext *ctx, Flow *f);
/* Adds `agent`, whose one realm is `realm`, to `f`'s agents with no base, no queue and no parks; answers its index.
   A dedicated worker's agent joins the flow whose window constructed it. */
int flow_agent_add(Flow *f, JSAgentRecord *agent, JSContext *realm);
/* The entry of `f`'s agent list for `agent`, which must be one of the flow's. */
FlowAgent *flow_agent_of(Flow *f, JSAgentRecord *agent);
/* An agent's program parse in flight: the UTF-8 it borrows for its whole length and the parked carrier. */
typedef struct {
    void *carrier;
    const char *src, *url;
    size_t n;
} FlowAgentCompile;
/* The agent's compile record, made from `program` on first use. */
FlowAgentCompile *flow_agent_compile_of(FlowAgent *a);
void flow_agent_compile_drop(FlowAgent *a);
/* Gives a forked arm its parent's agent list: every agent the parent was not running gets a clone of its base and
   of its parks, and the arm selects the agent the parent was running, whose base and parks the fork's caller
   clones. The arm's own first agent is its root realm's, the parent's first. */
void flow_agents_fork(JSContext *ctx, Flow *sib, const Flow *parent);
/* Whether any agent of `f` holds parked continuations off the runtime (Flow::parked or an agent's own set). */
int flow_holds_parks(const Flow *f);
/* Whether any of `f`'s agents holds a live preemptible base. */
int flow_holds_frame(const Flow *f);

/* The references a flow holds from outside the heap graph, by field: the roots of its own that a walk of its world
   starts from beside its realm. Not among them: its COW delta, which holds the flow's writes while it is switched
   out and the values they displaced while it runs (cow_delta_head_census reads a parked head); the switched-in
   agent's parks, which are in the runtime; and its rows' bodies (`dyn_share`), which are code shared by every
   timeline. flow_remove asserts each is given back, so a JSValue field added to Flow gets a kind here. */
typedef enum {
    FLOW_ROOT_FN, FLOW_ROOT_PENDING, FLOW_ROOT_DELIVER_Q, FLOW_ROOT_DELIVER_WORLD_Q, FLOW_ROOT_PERFORM_Q,
    FLOW_ROOT_CLAIM_FN, FLOW_ROOT_HELD, FLOW_ROOT_PARKED, FLOW_ROOT_AGENT_JOBS, FLOW_ROOT_AGENT_PROGRAM, FLOW_ROOT_AGENT_FRAME,
    FLOW_ROOT_AGENT_PARKED, FLOW_ROOT_AGENT_REALM, FLOW_ROOT_KINDS
} FlowRootKind;
/* One visitor per holder shape; each is handed the field's kind and its holding, borrowed. A value is handed
   whatever it holds, JS_UNDEFINED included; a frame (a JS_FlowNew or JS_FlowClone handle), a parked ring and a
   realm only when present. */
typedef struct {
    void (*value)(FlowRootKind k, JSValueConst v, void *arg);
    void (*frame)(FlowRootKind k, void *frame, void *arg);
    void (*parked)(FlowRootKind k, void *ring, void *arg);
    void (*realm)(FlowRootKind k, JSContext *realm, void *arg);
} FlowRootVisit;
void flow_roots_each(const Flow *f, const FlowRootVisit *v, void *arg);
const char *flow_root_kind_name(FlowRootKind k);

/* `doc_name` is this instance's document identity, a parameter so a frontier cannot exist without one: every
   flow's world is named by it, and two instances sharing a name would hand each other's flows one segment. The
   host names the root document; every document below it is named by the one that created it. */
void  flow_registry_init(const char *doc_name);
void  flow_registry_free(JSContext *ctx);

/* Add a from-baseline flow to the frontier, with an empty decision vector. A flow with a recorded path has its
   `dec_blob` installed after the add (by the fork or the cold tier), because that path is a reference on a
   shared chain. Dups `fn`. Returns the stored Flow* (stable until removed). Never fails: OOM aborts via CHECK.
   flow_add seeds the flow with this agent's root document's programs as rows of its own queue
   (flow_set_seed_hook). flow_add_unseeded is for a creator whose flow must not start there: the fork, which
   inherits its parent's rows.
   flow_seed is flow_add's second half, for a creator that states who the flow is (an @S candidate, a witness
   verification, a cold-rebuilt member) before its seed parks requests graded by flow_path_driven. Asserts that
   no member is switched in. */
Flow *flow_add(JSContext *ctx, JSValueConst fn, WorldId parent);
Flow *flow_add_unseeded(JSContext *ctx, JSValueConst fn, WorldId parent);
/* The members standing with no fork-tree node of their own, an arm never dispatched nor forked (flow.c's
   flow_acct_own), and in `*minted` the arms minted their node after their fork, for the life of the instance. */
long  flow_arm_nodes(int64_t *minted);
/* A fork's arm of `parent`, unseeded, standing in its parent's family under a child world of `fork_point` branched
   at reply clock `at`; the fork's assembly then inherits the rest (flow_fork_inherit). */
Flow *flow_add_arm(JSContext *ctx, Flow *parent, WorldId fork_point, int64_t at);
/* A cold-rebuilt member a resume restores: unseeded, it arrives at the frontier's virtual time as a from-baseline
   flow does (it founds its own family), and its world is a child of `parked` (world_mint_parked), the parked
   session's world of the same member, so it continues the timeline the park recorded (world_mint_resumed). */
Flow *flow_add_restored(JSContext *ctx, WorldId parked);
/* A flow that rebuilds its state from the baseline and will stand on decisions another flow recorded (an @S
   candidate replaying the path its search froze, solve.c's seed_on_path) or reach what that flow reached (a
   verification, witness_verify.c): unseeded, its world a root, and its account a continuation of `route`'s, joined
   as a fork joins its parent's, because the arm it rebuilds is that flow's arm at the attacker source's read.
   `route` is an account held with flow_route_hold; the caller keeps its hold. */
Flow *flow_add_on_route(JSContext *ctx, FlowAcct *route);
/* A hold on `f`'s family account, the one a later flow standing on `f`'s decisions joins (flow_add_on_route); it
   keeps the account addressable after its last member departs. Released with flow_route_drop. */
FlowAcct *flow_route_hold(const Flow *f);
void  flow_route_drop(FlowAcct *route);
/* Whether `f`'s account has held the thread (flow.c's FlowAcct `placed`). */
int   flow_account_placed(const Flow *f);
void  flow_seed(Flow *f);
/* Install the hook that gives a new flow its program sequence (solver/engine.c owns the document's script
   inventory). Installed when a session opens and removed when it closes, so this layer does not depend on what a
   document's programs are. */
void flow_set_seed_hook(void (*fn)(Flow *f));
/* Lifetime count of flows this document created; beside the switch count it says whether the frontier or the
   work per flow grew. */
long flow_created_count(void);

/* Is this flow blocked on the host, holding an unanswered synchronous request? The preempt hook always yields
   it and a mid-frame yield reports it host-owed, so the scheduler does not re-enter it to spin on an answer that
   cannot arrive while it holds the thread. */
int flow_blocked(const Flow *f);

/* Is this flow's JavaScript execution context stack empty? HTML §8.1.4.4 "Calling scripts", clean up after
   running script step 3: "If the JavaScript execution context stack is now empty, perform a microtask
   checkpoint." It guards both the checkpoint arm and the reply-delivery arm of the scheduler's ladder; the
   derivation is at the definition in flow.c. Exported for the census too: `framed` answers only the live-frame
   half, so the members that can take a task are not `flows - framed`. */
int flow_stack_empty(const Flow *f);

/* Writes a take or a removal's new length `n` to one of a flow's engine queues (an agent's jobs, `deliver_q`,
   `perform_q`), inside the caller's engine write bracket; at 0 the Array is released and `*q` holds JS_UNDEFINED,
   the empty queue's one representation. */
void flow_queue_shrink(JSContext *ctx, JSValue *q, int n);
/* Inserts entry `e` (taken; its element 2 is its due point, its element 3 the sender's point) into a due-ordered queue `*q` of `n` entries
   (`deliver_q`, `perform_q`), after every entry due at or before it: the head is the earliest due point, and
   entries due at one point keep their arrival order, which a replay re-derives. Mints the Array for an empty
   queue. Inside the caller's engine write bracket. */
void flow_queue_insert_due(JSContext *ctx, JSValue *q, int n, JSValue e);

/* How many routed cross-document deliveries this flow holds: the length of `deliver_q`, with one reader of the
   queue's shape. 0 for an untouched flow's JS_UNDEFINED. */
int flow_deliver_pending(const Flow *f);

/* Where a routed record stands on the receiving path: its due point on the path's reply clock, the sender's reply clock
   at its emission, which the receiving edge accepted with the record's world vector (world.h's world_vec_point_ok),
   and where the path stood when it was handed the record: its reply clock and its decision cursor there. */
typedef struct FlowArrival { int64_t due, sent, came; int came_slot; } FlowArrival;

/* The three operations on `deliver_q`: insert by due point at arrival, take one at its delivery, and a fork that gives
 * an arm its own Array naming the same entries (entries are never edited). Declared here because engine.c routes
 * and delivers while cold.c writes and reads it back, and one owner keeps the shape assert. Every mutation runs
 * inside cow_engine_write_begin/end: this is the scheduler's record about a flow, written from outside any
 * flow's delta (engine_route walks every flow), and a delta that captured it would restore a delivered message
 * when a sibling switched in. flow_deliver_take and flow_deliver_entry return an entry the caller owns. */
void    flow_deliver_push(JSContext *ctx, Flow *f, const char *record, const char *sender_origin, FlowArrival at);
JSValue flow_deliver_take(JSContext *ctx, Flow *f, int i);
JSValue flow_deliver_entry(const Flow *f, int i);
/* Entry `i`'s due point on the flow's reply clock (engine.h's engine_route). */
int64_t flow_deliver_due(const Flow *f, int i);
/* The earliest-due entry that has reached `f`'s path (FlowArrival's `came`), or -1 for none. A replay holds from its
   start every record its recording was handed, and what its path asks before a record came is asked as the recording
   asked it, without the record; so whatever decides the path reads this entry, never the queue's length. */
int     flow_deliver_here(const Flow *f);
/* Whether an entry came to `f` where its reply clock stands now, at a decision after `from` and none after `to`. A replay
   alone finds one past the decision it stands at: its recorded path asked that far and rested there for the host. */
bool    flow_deliver_came(const Flow *f, int from, int to);
/* The point an arrival handed to `f` now came at, with `due` and `sent` as its edge stated them. */
FlowArrival flow_arrival_now(const Flow *f, int64_t due, int64_t sent);
/* Whether `f` stands below the ask its world was entered at, re-running toward it: an arm owing its re-ask or its
   re-reach (FLOW_REASK_COUNTERS). Its world's entry is then that ask's reply clock, flow_ask_clock(f). An unpicked
   resumed stub runs toward nothing: its counters are its parked path's, its replay's target, and its world is the
   root its replay is minted under (cold.c's park_flow_add). */
static inline int flow_ask_owed(const Flow *f)
{
    return !f->resume_stub && (f->pc.reask_slot != 0 || f->pc.rereach_path != 0);
}
static inline int64_t flow_ask_clock(const Flow *f)
{
    return (f->pc.reask_slot != 0 ? f->pc.reask_path : f->pc.rereach_path) + f->pc.reply_skip;
}
/* Element 3 of a delivery's or an operation's queue entry, the point its push wrote. */
int64_t flow_queue_entry_sent(JSValueConst e);
/* A delivery entry's points, as its push wrote them. */
FlowArrival flow_deliver_entry_at(JSValueConst e);
JSValue flow_deliver_fork(JSContext *ctx, const Flow *parent);

/* The same operations over the commitment record `deliver_world_q`, a separate list because it outlives every
 * queue entry: the queue is what this timeline still has to do, this is what it has become. Each entry is
 * [vector, taken, arm, at]: the sending world's wire vector, whether this timeline received (1) or foreclosed (0)
 * it, the FlowCommitArm below, and the received record's point. Entries are never edited, so a fork shares them;
 * the Array is per flow, so a slot may be replaced. flow_world_commit_at returns an entry the caller owns. What a
 * commitment means is engine.c's. */
/* Which mechanism minted the flow on the other side of the branch a commitment names. Both refusal kinds defer:
 * a received row leaves a contradicting record to the sibling arm minted where this timeline took that world,
 * and a foreclosed row leaves one at or under its subtree to the flow that took that world (the parent, or for
 * an issuer's row over a peer answer, the arm flow_answer_fork minted over it). Whether that flow exists is a fact
 * about the producing mechanism, stated at the push; a reader cannot re-derive it from the vector. A reader
 * that meets a value it has no arm for crashes.
 *
 * Named residual. Not covered: FLOW_COMMIT_ARM_ANSWER_OWED is an obligation flow_answer_fork discharges at the
 * peer's next answer, and a peer that answers once never discharges it, so the row cannot say whether its
 * refusal is held by an arm or lost. Next diff builds: the release criterion engine_host_take's residual names
 * (the peer stating every timeline holding a token has answered), splitting this member into the other two.
 * Absence shows as: the exhaustion assert over `_routedZeroDelivery` firing at session end after a timeline
 * refused a routed delivery on an answer commitment. */
typedef enum {
    /* No flow is on the other side; such a row's refusal is a message no timeline receives, so deliver_admits
       aborts on one. */
    FLOW_COMMIT_ARM_NONE = 0,
    /* The delivery-time fork (solver/engine.c's deliver_fork_arm) minted it, inheriting this flow's delivery
       queue at that instant, so it holds every record this flow consumes from there on. */
    FLOW_COMMIT_ARM_DELIVERY_FORK = 1,
    /* An arm is owed by another mechanism, later: flow_answer_fork mints it at the peer's next answer, which is
       not guaranteed. A reader may file it under neither neighbour: read as DELIVERY_FORK it asserts an arm that
       may not exist, read as NONE it aborts on a peer behaving correctly. Its refusals have their own census
       row (solver/step_unit.h). */
    FLOW_COMMIT_ARM_ANSWER_OWED = 2,
    /* Foreclosed rows only: one peer read split the asking family, and the member that took this world's answer
       is on the other side. On an issuer, the arm flow_answer_fork minted over that answer; on a standby, the
       parent whose take flow_answer_standby left it beside. That member exists by construction. */
    FLOW_COMMIT_ARM_ANSWER_TAKEN = 3
} FlowCommitArm;

/* Is `a` a member of FlowCommitArm? The enum's only statement of its membership, kept beside it so adding a
   member is one edit. The values are solver/cold.c's park wire digits and their order means nothing, so never
   test a member with a comparison. */
static inline int flow_commit_arm_is_member(FlowCommitArm a) {
    return a == FLOW_COMMIT_ARM_NONE || a == FLOW_COMMIT_ARM_DELIVERY_FORK ||
           a == FLOW_COMMIT_ARM_ANSWER_OWED || a == FLOW_COMMIT_ARM_ANSWER_TAKEN;
}

int     flow_world_commits(const Flow *f);
JSValue flow_world_commit_at(const Flow *f, int i);
/* Append a commitment at point `at`, or with `slot` >= 0 replace received row `slot` of the same world and arm at an
   earlier point, which the new row dominates: it refuses every record the old one did, by the same arm. The macros
   capture the caller's __FILE__/__LINE__ and thread it to the coherence check inside, so a failure names the
   producer rather than one line of flow.c; they expand at each call site, so a new producer cannot omit its
   address. The spelling `flow_world_commit_push(` is kept because the abort and solver/cold.c's row census cite
   it. */
void    flow_world_commit_push_at(JSContext *ctx, Flow *f, int slot, const char *vector, int taken,
                                  FlowCommitArm arm, int64_t at, const char *file, int line);
#define flow_world_commit_push(ctx, f, vector, taken, arm, at) \
    flow_world_commit_push_at((ctx), (f), -1, (vector), (taken), (arm), (at), __FILE__, __LINE__)
#define flow_world_commit_advance(ctx, f, slot, vector, arm, at) \
    flow_world_commit_push_at((ctx), (f), (slot), (vector), 1, (arm), (at), __FILE__, __LINE__)
/* Row `i`'s point (its element 3). */
int64_t flow_world_commit_point(JSValueConst row);
JSValue flow_world_commit_fork(JSContext *ctx, const Flow *parent);

/* Lifetime count of rows appended to any flow's commitment record since the frontier came up; it cannot fall,
 * so two readings may be differenced. flow_world_commits is a gauge over current members, so this is what
 * tells a document where no timeline ever received from one whose receivers departed. Raised only at the
 * append (a fork shares rows and raises nothing). Reset in flow_registry_free beside the ask census it is read
 * against, so the two always cover one document. */
long    flow_world_commit_rows_written(void);

/* This flow's job queue and every operation on it, declared beside the field because engine.c enqueues, picks
 * and drops while cold.c counts, and one owner keeps the shape assert. A record is never edited after it is
 * pushed, so a fork shares the entries and hands each arm its own Array. A record holds no pointer:
 *   - the callee, as its ordinal in flow.c's callee table, a name for every process of one build, because a
 *     JSJobFunc is a static of the interpreter (promise_reaction_job, js_dynamic_import_job, host_call_job, …);
 *   - the arguments, as ordinary elements, which the cold tier carries as it carries the member's heap;
 *   - the enqueuing realm's global object, the key of HTML §7.5.10 "Destroying documents" step 5 (a task whose
 *     document was destroyed is removed without running), held as a reference so a freed realm cannot dangle;
 *   - whether it is a task: the event loop performs a microtask checkpoint between tasks;
 *   - its JSTaskHandle, the runtime's name for it, held as a JS number (js_task_handle_new asserts < 2^53) so it
 *     matches an element's tracker slot exactly; JS_TASK_HANDLE_NONE names nothing;
 *   - its arrival stamp on the clock `dyn_run` shares (g_work_seq), as a checked JS number;
 *   - the routed delivery entry a task from outside the replayed program was made from, else undefined. */
/* Mutations run inside cow_engine_write_begin/end for pending.h's reason: this is the scheduler's record about a
 * flow, and a routed delivery pushes onto a queue that is not the running flow's, so a captured delta would
 * restore a dropped job or remove a pushed one at a switch. */
int  flow_job_pending(const Flow *f);
/* Every agent's queued jobs together: what the flow still owes, which a park writes and a removal must find zero.
   flow_job_pending and the readers below it answer for the selected agent's queue, the one a step drains. */
int  flow_jobs_held(const Flow *f);
/* Does it still hold a microtask? The checkpoint ends when it does not; a queued task is the next turn of the
   event loop, not part of this checkpoint. */
int  flow_job_microtask(const Flow *f);
/* How many of each kind. Both halves are returned, because deriving one by subtracting the other from
   flow_job_pending would make the partition identity unfalsifiable. See the census's `jobs_ready_task`. */
void flow_job_kinds(const Flow *f, int *task_out, int *micro_out);
/* The site the job the next pick takes (flow_job_take's: the first microtask, else the first task) enters,
   quickjs's JS_JobSiteHash over its callee. Answers 0 for an empty queue or a callee with no bytecode body. A
   read. */
int  flow_job_next_site(const Flow *f, uint64_t *out);
/* The running flow's unit (Flow.unit_seq), installed as JSConcolicHooks.unit_seq; 0 with no flow running. */
uint64_t flow_running_unit_seq(void);
/* The queue a park writes for the flow's one agent: its records less the routed deliveries' tasks, which every
   park hands back first (flow_job_retract_external). A new reference, JS_UNDEFINED when none is left. */
JSValue flow_jobs_parked(JSContext *ctx, const Flow *f);
/* A queue the cold tier read back, refused with CHECK unless every record's header is one flow_job_push writes
   (a callee the table holds, a handle no later than the runtime's last one, which the resume raised); answers
   the latest arrival stamp it holds, 0 for none. */
uint64_t flow_jobs_parked_check(JSContext *ctx, JSValueConst q);
/* Installs a checked queue on a restored member's one agent, which holds none; takes `q`. */
void flow_jobs_restore(Flow *f, JSValue q);
/* Names a job callee that is not the runtime's (JS_JobFuncs) after the runtime's, and answers its ordinal; again for
   one already named. A host registers its own before it queues one, in an order its source fixes. */
int  flow_job_fn_register(JSJobFunc *fn);
/* Append to the queue of `ctx`'s agent, which must be one of the flow's, with `argv` dup'd into the record. `task`
   picks which of HTML §8.1.7 "Event loops"' two queues. `handle` is the runtime's name for the callback, so the
   host that took the job can find it again. */
void flow_job_push(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv, int task,
                   JSTaskHandle handle);
/* The same for a task that arrived at `seq` (non-zero, already issued by flow_work_seq_next): it is placed
   before every queued task with a later stamp, so the queue's tasks stay in arrival order. */
void flow_job_push_arrived(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv,
                           JSTaskHandle handle, uint64_t seq);
/* The same for a microtask the flow runs before everything it holds: the rest of the job that just ended, as a
   report of its uncaught throw is ("report an exception" stands inside Web IDL's "invoke a callback function",
   ahead of the checkpoint that follows it). */
void flow_job_push_next(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv);
/* The realm of the function `entry` calls, `ctx` for a job that names none. */
JSContext *flow_job_call_realm(JSContext *ctx, JSValueConst entry);
/* The next arrival stamp: one monotone counter per instance, issued to both of a flow's task carriers (a `jobs`
   record at flow_job_push; a `dyn` row's `dyn_run`, and its `dyn_id` at creation). flow.c's g_work_seq says why
   the two share a clock: an order over arrival is the one §8.1.7.1 "Definitions" and §8.1.7.3 "Processing
   model" step 2.1 admit that no page can starve. Not a bound; only two stamps are ever compared. */
uint64_t flow_work_seq_next(void);
/* The stamp of a task put ahead of every arrival (HTML §8.1.7.3 step 2.1's choice of a queue, made for a starved
   source); no item is issued it by the clock, and one flow's queue holds one such task at a time. */
#define FLOW_WORK_SEQ_AHEAD ((uint64_t)1)
/* The clock moved past `stamp`, one a member the cold tier restores carries from the session that issued it, so
   every stamp issued after it is younger than all of that member's. */
void flow_work_seq_past(uint64_t stamp);
/* A member the cold tier restores (cold.c's 'a' record) takes its assumed slots and environment slots, ascending,
   holding none, and stands in the class of its priced count. */
void flow_priced_restore(Flow *f, int ns, const int *sl, const char *const *sn, int ne, const int *el,
                         const char *const *en);
/* Does this flow hold a task older than the row at its cursor? §8.1.7.3 step 2.1's choice, answered from the
   stamps. `row_seq` is the cursor row's `dyn_run` (its arrival as a runnable item, never its name); the caller
   passes it because only the caller has established that a row exists (`seq_compiles`). Answers 0 when no task
   may begin: a live frame or compile, an outstanding microtask, or an empty queue. */
int flow_task_precedes(const Flow *f, uint64_t row_seq);
/* The pick, which is HTML §8.1.7.3 "Processing model"'s microtask checkpoint and not a FIFO pop: the oldest
   microtask if there is one, else the oldest task. Removed from the queue and returned owned. */
JSValue flow_job_take(JSContext *ctx, Flow *f);
/* Run one entry: the callee called with its own arguments. The record's only reader, so callers hold an opaque
   entry. Returns the callee's result, owned. */
JSValue flow_job_run(JSContext *ctx, JSValueConst entry);
/* HTML §7.5.10 "Destroying documents", destroy a document step 5, for one flow: remove every job whose
   enqueuing realm is `realm`, without running it. Returns how many went. */
int  flow_job_drop_realm(JSContext *ctx, Flow *f, JSContext *realm);
/* Remove the job named `handle` from this flow's queue without running it; returns 0 or 1. This is quickjs.h's
   JSJobRemoveHook for a host that owns its jobs, used by HTML §4.11.4 "The dialog element"'s "Remove element's
   dialog toggle task tracker's task from its task queue". Finding nothing is ordinary: the task may have run, be
   running, or have gone with its document. Asked of one flow because after a fork each arm holds its own queued
   copy of one handle, and each arm's tracker names the copy in its own timeline. */
int  flow_job_remove(Flow *f, JSTaskHandle handle);
/* The arm's own queues, one per agent: each a new Array naming the parent's records, which are shared because none
   ever changes. The arm's agent list is the parent's, its queues not yet minted. */
void flow_job_fork(JSContext *ctx, Flow *sib, const Flow *parent);
/* How much of this flow's queue a replay would not re-cause. Read by the park, which may neither write it down
   nor silently drop it. */
int  flow_job_external(const Flow *f);
/* Hand every such task back as the delivery it was made from, before a park: the tasks leave the queue and their
   entries go to the front of `deliver_q`, in queue order and ahead of the deliveries still unmade (which arrived
   later), so the park writes each as an 'm' record and the resumed session delivers it again by the queue's own
   order. Each is counted as ROUTED_TASK_RETRACTED. Returns how many. */
int  flow_job_retract_external(JSContext *ctx, Flow *f);
/* Bracket marking work enqueued from outside the replayed program (engine.c's flow_deliver), naming the
   delivery entry (borrowed; the job takes its own reference) the work was made from. Never nested: a delivery
   is made from flow_step with no frame, which is asserted. */
void flow_job_external_begin(JSValueConst entry);
void flow_job_external_end(void);

/* How many cross-agent operations this flow has been asked and not yet started: the length of `perform_q`,
   with one reader of its shape. 0 for an untouched flow, so the scheduler's pick stays a tag test. */
int flow_perform_pending(const Flow *f);

/* Does this flow still owe a peer an answer? Asked of the queue, the program rows and the log together, because an
   operation is in one of them from arrival until its completion is sent: a queued entry is unperformed, a row
   holding a token is performed and unanswered, and a log entry holding one is a re-ask of a handed-back take its
   replay has not reached. Every site that ends a flow reads it, because a token
   that dies with the flow leaves a flow in another instance suspended forever. */
int flow_owes_answer(const Flow *f);

/* The WFQ priority of a flow (higher = run sooner). Pure function of the flow's reward/aging/visit state. */
double flow_weight(const Flow *f);
/* A fact flow.c's flow_observed_class reads was written on `f` (its drive mark, its candidate payload, an act, a mark
   on its path): stands it in the class of the share it now draws on. The order's index asserts a member's share where
   it enters. */
void flow_observed_class_moved(Flow *f);
/* Where the page's own run stands: the member of the observed class whose path is the longest, `paths` of them standing,
   and the work it reached, which a rebuild under way has not run again. `path` is NULL where none stands, `left` naming why
   the last one did not go on. `served` is the work the class was given, out of `of`. */
typedef struct { const Flow *path; int paths; int64_t work, served, of; const char *left; } FlowPageRun;
FlowPageRun flow_page_run(void);
/* Whether `f` is of the observed class: a member on a path the page's own run takes. */
int flow_observed(const Flow *f);

/* One member's ranking terms as flow_order_cmp_level and flow_weight read them, for the pick ledger
   (solver/pick_ledger.h). The order is `w = coord + x`, ties broken by `x`, then `ikey`, then the lesser `turn`, then
   the lesser `seq`; `coord` is `reward - fam_notch * FLOW_AGE_QUANTUM` and `x` the site optimism over `served`,
   `seen` and `assumed + against_env` weighted by `ikey` (the @S fitness, from `replay`, `surv` and `rung`). The other
   fields are observations no term reads: `on_ledger` (the account stands at its own reward rather than the
   frontier's virtual time), `indexed` (the member is in the pick's index), the code site, the family's founding
   birth sequence, the member's own silence, visits and dispatches so far, `forced_by` (FlowForcedBy) and `cls`,
   FLOW_PICK_CLS_* bits. */
#define FLOW_PICK_CLS_CANDIDATE 1u     /* an @S candidate or witness re-run (`cand_src`) */
#define FLOW_PICK_CLS_DRIVE     2u     /* a drive of uncalled code (`orphan`) */
#define FLOW_PICK_CLS_POST      4u     /* a drive whose chain posts an attacker message to a listener */
#define FLOW_PICK_CLS_VICTIM    8u     /* a victim act this tool performed stands on the path */
#define FLOW_PICK_CLS_ATTACKER  16u    /* an attacker act stands on the path (flow_attacker_act_push) */
#define FLOW_PICK_CLS_FORCED    32u    /* flow_path_forced */
#define FLOW_PICK_CLS_OBSERVED  64u    /* the observed class (flow.c's flow_observed_class) */
/* `obs_x` is the largest optimism among the indexed observed-class members of the member's family, a reading only
   while `obs_present`; no such member stands otherwise. */
typedef struct {
    double w, coord, reward, x, ikey, replay, surv, obs_x;
    int64_t fam_notch, served, seen, turn, own_silence, visits, picks;
    int assumed, against_env, rung, on_ledger, indexed, site_kind, obs_present, forced_by;
    uint64_t site_key, seq, family;
    unsigned cls;
} FlowPickTerms;
/* Fills `t` from `f`, a frontier member with a family and a site. A read: it asserts that no rank moved. */
void flow_pick_terms(const Flow *f, FlowPickTerms *t);

/* The reward term as the order reads it: this flow's fork family's accumulated emitted value, not the member's
 * own `val`. Exported because the family node is private to flow.c and two consumers must name the quantity
 * flow_weight depends on: the scheduler's ranked-state cache, which asserts that the value yield fires only
 * when a weight term moved, and the cold tier, whose recipe carries (path, reward). Departed flows read 0.0. */
double flow_reward(const Flow *f);

/* The cold tier's rebuild only: replace the account a from-baseline flow was placed at with the reward the
 * parking session wrote down, so a resumed member returns at its own coordinate rather than the frontier's
 * virtual time. Anyone else wanting to raise a reward wants flow_credit_emit, a ledger entry. */
void flow_restore_reward(Flow *f, double val);

/* This flow completed a unit of work (`visits`, an observation). Credited by the scheduler after flow_step
 * returns, the one point that sees whole steps, when the flow is left between units (the same boundary as
 * HTML §8.1.7.3 "Processing model"'s end-of-checkpoint steps). Asserts the flow is not inside a program. */
void flow_credit_visit(Flow *f);

/* The scheduler handed this member the thread: the one writer of `picks`, credited at the context switch every
 * dispatch converges on. A member keeping the thread across consecutive steps is credited once, so
 * `picks == 0` means never chosen. */
void flow_credit_pick(Flow *f);

/* The census of what the ordering is made of. flow_weight is reward + optimism - aging, and the optimism term's
 * whole range is 1.0 (one emission), so a member a point below another in reward is outranked however long it
 * waits, until aging (FLOW_AGE_RATE per unit of silent work) brings the top down. The reward spread therefore
 * decides whether the optimism term can still order anything; this struct measures it and the other terms.
 *
 * Read the populations precisely: `val_zero` (family reward exactly 0) is empty inside a busy period by
 * construction, because an unplaced from-baseline account's reward is the frontier's virtual time (flow.c's
 * FlowAcct `placed`) until it is first served. The members that earned none of their rank are
 * `members - self_emit`. Within one family that count describes the document's branching; with `families > 1`
 * and a reward spread it is one account outranking another whose members cannot act.
 * The weights themselves are reported (`w_top` and the gaps), since the order is their sum.
 *
 * Pure measurement: one scan, no reference taken, nothing mutated, safe between scheduler steps. It decides
 * nothing. A single sample characterises an instant, never a run. */
typedef struct {
    long members;      /* live members of the frontier — the denominator for every count below */
    /* The members held out of the order for good (flow_set_held: a source cut's standby, never stepped). The
       front, the floor, every gap's holder and `never_picked` are taken over the other `members - held_members`,
       the members a dispatch can reach. */
    long held_members;
    /* The family reward's range over the frontier, read per member. A spread above 1.0 means the optimism bonus
       can no longer reorder its ends. Aging is subtracted only from the flow being served and its family, so it
       cannot lift a member that consumes nothing: the ends meet only by the top coming down, after
       `(val_top - val_min + 1) / FLOW_AGE_QUANTUM` quanta of the top's family silence (flow_family_notch), which
       every emission of that family resets.
       flow.c's flow_nonreward bounds every other term, so the reward gap is the only quantity that can put a
       never-run member behind the pick's choice; read it against `self_emit`. A one-family frontier has a
       spread of exactly zero, so a non-zero spread is a statement about several accounts (documents, witness
       verifications, resumed recipes), read beside `families`. */
    double val_min;
    double val_max;
    double val_top;    /* …and flow_best's family's, so the top of the order is named rather than inferred */
    /* The frontier's virtual time at the census (flow.c's `g_vt`, SFQ's v(t)): the largest ledger any account has
       itself produced, and the coordinate of every never-served account. Assigned unconditionally, so an empty
       frontier reports the clock. `val_max - vt` is the largest lead a placed account has produced since its
       placement. */
    double vt;
    /* Members whose fork family's whole reward is zero: the population whose weight ceiling is 1.0. An arrived
       account has emitted nothing but holds the clock's coordinate, so it is outside this row (see
       `val_arrived`). */
    long val_zero;
    /* Members whose account has `earned == 0`: standing on the coordinate it arrived at, having produced nothing
       since. This is every from-baseline door (a witness verification and a cold-resumed recipe). With `val_unplaced` at zero, a large count at the reward floor is accounts served
       and out-earned (the bandit working); with `val_unplaced` large it is the placement relation failing.
       `self_emit` asks the same question of one member rather than its account. */
    long val_arrived;
    /* The subset of `val_arrived` never yet given the thread, whose coordinate is still a reading of the clock
       (flow.c's FlowAcct `placed`). An unplaced account's reward is `vt`, so `val_min` far below `vt` with a
       large count here is the order failing to reach members it holds at the clock. `val_arrived -
       val_unplaced` is accounts served that emitted nothing. */
    long val_unplaced;
    long self_emit;    /* members with val > 0: they emitted something themselves rather than standing on an
                          account an ancestor filled. Zero here while `finished` climbs is work that advances no
                          statement. */
    long unrun;        /* members at zero own silence (flow.c's flow_own_silence, never raw `Flow.work`): not
                          charged since their fork family last emitted, so it includes every arm of a family that
                          just produced (`never_picked` counts the never-dispatched). A superset of flow_pick's
                          `unrun`, which needs every non-reward term at zero; read against `vis_max` it separates
                          "nothing charged yet" from "nothing finished". */
    /* Members of the order never handed the thread (a held member is never handed it by design and is not one),
       and how far the best of them stands behind the front in the order's own points (the gap is 0.0 when the
       population is empty). `picks == 0` is the starved population: unlike
       `unrun`, `vis_zero` or `svc_min`, nothing the member did can move it.
       A gap of zero is not starvation: flow_pick's comparison is strict and the incumbent is the seed, so on a
       tied cohort (ordinary on a one-family page) the pick returns one of N tied maxima and the rest stand at the
       front with `picks == 0`. The tie is ended by strict demotion, not by a dispatch rule: flow_age_running
       lowers the optimism term of every member at a site each quantum that site is served, and raises the running
       flow's turn a notch per quantum. Relaxing the pick to `>=` would switch at every opcode.
       The finding is in the series: `never_picked` climbing across censuses while `members` grows is the tail
       not being reached (build.mjs reads the series). */
    long never_picked;
    double never_picked_gap;
    long assumed_members, assumed_sum, assumed_max;   /* flow_assumed over the members: above zero, sum, max */
    /* How many never-picked members stand exactly at the front (weight == `w_top`): the N of the tie above. A
       small N is a sweep in progress; a large N is an order whose within-family terms no longer separate
       anything, so `g_flows` position decides the pick. On a one-family frontier the reward and the family
       aging cancel, leaving the optimism bonus (the site's service, shared by every member standing there); the
       turn then orders the tie (restarted for the whole account at an emission). Read beside `jobs_framed`.
       A gauge, never differenced. flow_wfq_census asserts `never_picked_at_top <= never_picked`, and that it is
       non-zero exactly when `never_picked_gap` is 0.0. */
    long never_picked_at_top;
    /* How the dispatches that did happen were distributed. With P = `members - never_picked` (live members ever
       chosen) and T = `picks_live`:
         T/P ≈ 1         the thread reached a fresh member nearly every time: the frontier grows faster than
                         one thread serves it, a throughput fact no weight term reaches;
         cohort swept    a served cohort re-picked ahead of a never-served tail, an ordering defect. Read it
                         off `flow_starved_picks_idle`, never off T/P: T/P also counts re-picks that continue
                         a framed member's program, which the strict comparison requires;
         picks_max ≈ T   one member holds the thread: a monopolizer the aging term is failing to sink.
       `picks_live` and `picks_max` are gauges over the members standing now (they fall when a member departs),
       never differenced. `picks_max` is biased against its own maximum, since the most-dispatched member is
       nearest to finishing, so compare it across runs only with `picks_departed` and `departures`.
       `picks_lifetime` is the lifetime counter (flow.c's `g_picks_total`), reset by nothing; it should equal the
       result's `_switches`, because flow_credit_pick's one caller sits beside engine.c's switch count.
       flow_wfq_census asserts `picks_live + picks_departed == picks_lifetime` and, separately,
       `picks_live <= picks_lifetime` (the equality alone admits a negative departed total). */
    int64_t picks_live;       /* gauge: dispatches held by the members standing now */
    int64_t picks_max;        /* gauge: the most any one of them holds */
    int64_t picks_lifetime;   /* lifetime: every dispatch this instance has made, departed members included */
    /* lifetime: the dispatches departed members took with them (flow.c's `g_picks_departed`, raised at
       flow_remove), so `picks_lifetime` is a published partition. `departures` partitions into
       `finished + sold + teardown` (engine_frontier_census asserts it). A finish costs a dispatch (flow_finish is
       reached only from the switched-in member's FLOW_STEP_DONE arm), so `departures > 0` with
       `picks_departed == 0` proves nothing finished; the converse does not hold, since a sold member may also
       have been dispatched. */
    int64_t picks_departed;
    /* The frontier's arrival and departure processes: lifetime counters, raised once per event, so they may be
       differenced. `arrivals / picks_lifetime`, members minted per dispatch, decides what a
       `never_picked_at_top` plateau means: below 1 the frontier drains and a plateau is the order failing to
       separate reachable members; above 1 no ordering drains it, and separating two untouched members reorders
       nothing anyone consumes. `members / picks_lifetime` is a gauge over a counter and is not a rate.
       It is a report and licenses no bound. flow_wfq_census asserts `arrivals - departures == members`; each has
       one writer (flow_new's append, flow_remove's swap-remove). `rank_changes` is not this count: most
       frontier_rank_changed callers are not membership changes (grep that call for today's list). */
    int64_t arrivals;
    int64_t departures;
    /* Findings offered to the order and how they split. Lifetime counters, never reset, so they may be
       differenced; flow_wfq_census asserts `credit_calls == credit_paid + credit_dropped`:
         `credit_calls == 0`                          no detector fired: a reach question, not an ordering one;
         `credit_dropped > 0`, `credit_paid == 0`     every finding was detected on host time, with no flow to
                                                      pay (expected for the root document's markup; flow.c's
                                                      `g_credit_calls` says why), so the reward is zero;
         `credit_paid > 0` with `val_top` at zero     impossible: flow_wfq_census's `f->val <=
                                                      acct_family_val(f)` fires on it.
       solver/endpoint.h's surface census partitions endpoint records and cannot answer this. A report, never a
       bound: no weight term reads them. */
    int64_t credit_calls;
    int64_t credit_paid;
    int64_t credit_dropped;
    int64_t svc_max;   /* the largest service notch in the frontier — who is actually consuming the thread */
    /* The floor of the own-silence notch, the members' turns. `svc_max` alone reads the same for one monopolizer
       on an idle frontier and for a frontier whose members all burned alike; `svc_max - svc_min` is the spread the
       turns rotate over. A from-baseline family is born at zero service (flow_arrive_at_virtual_time copies no silence), so it
       enters at the floor. The weight extrema cannot answer this: a uniform rise in service moves `w_top`,
       `w_min` and `cand_w_max` by the same amount. */
    int64_t svc_min;
    /* Completed units (`visits`), an observation no thread-time row can stand in for: how deep a lineage has run.
       `vis_max == 0` on a large frontier means no member has finished a program, so no queued job can have run
       (engine.c's job arms are all under `frame == NULL`); the pair's spread says whether turns rotate. */
    int64_t vis_min;
    int64_t vis_max;
    /* The extremes of the optimism denominator in work (flow_optimism_den), which the census's own spread bound
       is taken over; published as `optDenMin`/`optDenMax`. */
    int64_t opt_den_min, opt_den_max;
    /* The family half of the aging in the same notches (flow.c's FlowAcct `fam_work`), which flow_weight reads.
       The reward lives on the same node, so a family presents it once however many arms it has. The ratio to
       `svc_max` is the widest family's fork factor, a fact about the document's branching;
       `svc_fam_max` far below `svc_max` cannot happen while every arm's charge lands on the family, which
       flow_age_running asserts. */
    int64_t svc_fam_max;
    /* The family half's floor. On a one-family frontier (a real page: every flow descends from boot) every
       member reads one `fam_work` (flow_fork_inherit joins the parent's account), so `svc_fam_max == svc_fam_min`
       is a common offset that orders nothing. A multi-family frontier with one chain monopolising shows the
       same maximum with a floor far below it. */
    int64_t svc_fam_min;
    /* How many families: the count of distinct family roots reached through the members (flow.c marks each
       root as the scan passes it), by identity, never by value. With the pair above: `families: 1` means the
       family half is structurally an offset; `families > 1` with equal extrema means level for now (a new
       family is born at zero on both halves and diverges at its first charge); `families > 1` with a floor far
       below the maximum means the family term is ordering. */
    long families;
    /* Members standing away from their family's epoch base, counted two ways. flow_own_silence is
       `work_gen == family->emit_gen ? work : 0`, and flow_credit_emit sends a whole family to its base by moving
       `emit_gen`, so an index over flow_index_key is rebuilt only for the members standing away.
       `epoch_away_live` is maintained incrementally at four sites, summed over distinct families;
       `epoch_away_walk` is this scan asking every member. flow_wfq_census asserts they are equal; both are
       published. Gauges: a sample lands anywhere between two emissions, so read one as how much of the
       frontier is off its base now. The cost question is `epochRebuildLifetime`, a lifetime counter. */
    long epoch_away_live;
    long epoch_away_walk;

    /* The third accounting scope, a fork subtree, which says what the two sides of a branch received. Within a
     * family the member and family scopes cannot see a branch, and a real page is one family. A bucket is a
     * top-level arm: the node forked directly off a family root, reached from every member of its subtree in
     * one indirection (flow.c's FlowAcct `branch`). A deeper branch is summed into its top-level arm; the
     * residual at FlowAcct `up` says why there is no per-node bucket, and the `br_fan_*` rows name the deep
     * minter.
     * Kinds: `branches`, `br_live_*` and `br_depth_max` are gauges. `sub_born` and `sub_work` are per-bucket
     * lifetime counters, but an extremum over the buckets moves as buckets open and depart, so `br_born_*`,
     * `br_work_max/min`, the crowd and minter triples are read as ratios at one instant, never differenced. Only
     * `br_retired_work` and `charged_work` only grow. Burn is in engine work, a function of the path, so a raw total and a
     * quotient of two burns are both host-independent.
     * Identities asserted in flow_wfq_census, every term published: `br_live_sum == members` (buckets partition
     * the frontier) and `br_held_work + br_empty_work + br_retired_work == charged_work`, via `br_work_sum`. */
    /* Reading them: `br_live_max / members` is how concentrated the frontier is on one side of one branch;
     * `br_work_max / charged_work` is how concentrated the thread is. The extrema can belong to different buckets
     * (the burn maximum is often a departed family root holding nobody), so a one-arm pair is read off the
     * crowd or minter triple. No weight term reads a bucket: these rows are observations of the fork tree. The
     * live and mint extrema fold only buckets holding a live member; the
     * `br_us_*` extrema do not, since receipt survives a departed subtree. `br_live_min` is 0 or 1 while a
     * family root's own bucket stands, since a root's bucket holds exactly that root.
     * Cost: a few adds per charge, fork, departure and node free, and per-member work inside the census's
     * existing walk; nothing per opcode and nothing that grows with fork depth. */
    /* Gauge: distinct top-level-arm buckets the walk took, empties included. branch_take raises it before its
       `live > 0` guard, and the family-root door takes a root's bucket after its flow departed to keep that
       burn in the identity, so it exceeds the live-bearing count by one per such family; it is not the fold
       width a per-bucket order would pay.
       Named residual. Not covered: the live-bearing bucket count is not published or derivable (`br_empty_work`
       misses a departed root that burned nothing). Next diff builds: that count, folded inside branch_take's
       live guard and emitted here, landing with `testing/live-wfq.js`, which throws on an unnamed branch-scope
       row. Absence shows as: `branches` quoted as a fold width, high by one per family whose root departed. */
    long branches;
    long br_live_max;   /* gauge: the most live members in one bucket — the fat side of a branch */
    long br_live_min;   /* gauge: the fewest; see above for why the root's bucket usually owns this */
    long br_live_sum;   /* gauge: their sum, published because `== members` is the partition identity */
    long br_born_max;   /* lifetime: the most members ever minted into one live bucket */
    long br_born_min;   /* lifetime: the fewest */
    /* The crowd: the fattest live bucket's own membership, mint and receipt, from one bucket. Its share of the
       members (`br_crowd_live / members`) against its share of the live buckets' thread
       (`br_crowd_work / br_held_work`) separates three states: at par, a branching arm converting fork factor into
       thread; near zero, the order demoting it while retention keeps the frontier from draining; above par, a
       monopolist. `br_crowd_work == br_work_max` says the crowd is the hungriest bucket; `br_crowd_born ==
       br_born_max` says it is the minter.
       flow_wfq_census asserts `br_crowd_live == br_live_max`, written by different writers (a dereference of the
       retained bucket after the walk; a running maximum during it). Folded inside the live guard: all three are
       zero only when no live bucket was reached, which cannot happen with members standing; a zero
       `br_crowd_work` with `br_crowd_live > 0` is a crowd never charged.
       Named residual. Not covered: what the hungriest bucket minted and shed. Next diff builds: nothing until a
       reading needs it. Absence shows as: `br_crowd_work`, `br_minter_work` and `br_work_max` all different with
       `br_work_max` inside `br_held_work`, a live arm holding the most thread that no triple names. */
    long br_crowd_live;    /* gauge: live members in the bucket that owns `br_live_max` */
    long br_crowd_born;    /* lifetime: that same bucket's own mint count */
    int64_t br_crowd_work;   /* lifetime work: that same bucket's own receipt */
    /* The minter: the same three numbers for the bucket that has minted the most, a different arm whenever an arm
       shed what it minted (`sub_born = live + sub_gone`). A walk over an unknown length forks a `stop at n` arm
       at every position and each arm finishes, so the minter stands narrow and is not the crowd.
       `br_minter_work / br_held_work` against `br_minter_live / members` says whether that arm holds the thread
       (the crowd's three states, asked of this arm).
       `br_minter_gone` is the shed count, published nowhere else. flow_wfq_census asserts
       `br_minter_live + br_minter_gone == br_born_max` (different writers, as for the crowd);
       `br_minter_work == br_crowd_work` says the two selectors name one arm. Zero semantics are the crowd's. */
    long br_minter_live;   /* gauge: live members in the bucket that owns `br_born_max` */
    long br_minter_gone;   /* lifetime: arms that same bucket has shed — published nowhere else */
    int64_t br_minter_work;  /* lifetime work: that same bucket's own receipt */
    int64_t br_work_max;  /* lifetime work: the most work one bucket's subtree ever received */
    int64_t br_work_min;  /* lifetime work: the least */
    int64_t br_work_sum;  /* lifetime work: their sum — one half of the burn identity */
    /* `br_work_sum` split by whether anyone stands in the bucket, so a live arm's share has a live denominator
       (`br_held_work`). Two accumulators in two arms of one condition, so `br_held_work + br_empty_work == br_work_sum`
       is a check; asserted in flow_wfq_census. These rows are gauges despite the per-bucket "lifetime" labels:
       a bucket whose subtree wholly departs is freed in `acct_unref` and its receipt moves into
       `br_retired_work`, so `br_work_sum`, `br_held_work` and `br_empty_work` fall then, and only `br_retired_work` and
       `charged_work` are monotone (solver/result.c files them the same way). */
    int64_t br_held_work;  /* lifetime work: received by buckets holding at least one live member */
    int64_t br_empty_work; /* lifetime work: received by buckets still taken and holding none */
    int64_t br_retired_work; /* lifetime work received by buckets whose subtree has wholly departed */
    int64_t charged_work; /* lifetime work the scheduler has charged at all — the identity's total */
    /* Lifetime: two shares of what the charged steps' paths retired, a compile's (the script tokenizer and codegen) and the
       part that ran with no page frame standing, and the work charged to code sites, which is all of `charged_work`. */
    int64_t compile_work, frameless_work, site_work;
    /* Gauge: how deep in the fork tree the deepest live member sits (0 at a root). It ranks nothing; it says
       whether the fork tree is a star (a root walk is O(1) amortised) or a chain (quadratic). Real bundles read
       a star, but the binding cost of a per-node bucket is retention, which depth cannot see (FlowAcct `up`). */
    int br_depth_max;

    /* Which fork inside a bucket did the minting, which the bucket rows cannot say because a deeper fork sums
     * into its top-level arm. A fan is the live members forked directly off one node, keyed on FlowAcct's
     * `up`, which for a live member is its true fork parent: `up` is written at the fork and moved only
     * by acct_compress_dead on a departing flow's own node. The parent may have departed and be retained by its
     * children, which is the shape these rows exist to name.
     * Over non-root parents only, gated by the predicate that decides the bucket (flow.c's flow_acct_edge,
     * whether the parent's node has an `up`), since a fork off a root already has a bucket. Gauges, never differenced.
     * `br_fan_max / br_fan_sum` is how concentrated deep forking is; `br_fan_depth` locates the minter (1 when
     * a top-level arm minted the crowd itself); `br_fan_max == 0` says every fork is top-level. They cannot say
     * what a deep fork's sides received.
     * flow_wfq_census asserts `br_fan_max <= br_live_max` (a fan lies inside one bucket; the sides come from
     * different writers). No identity over `br_fan_sum` is asserted, because both terms would count trips of
     * the same loop. */
    long br_fan_max;    /* gauge: the most live members forked directly off one non-root node */
    long br_fan_sum;    /* gauge: live members forked off a non-root at all — the maximum's denominator */
    int br_fan_depth;   /* gauge: the fork-tree depth of the node holding that maximum; 0 when there is none */

    /* The @S candidate sessions, asked directly (`cand_src` set). `cand_unrun` counts candidates at zero own
     * silence, the order's quantity (flow_own_silence), so it also counts a candidate of a family that just
     * emitted. `cand_dec_max` is the furthest replay cursor any candidate stands at, in recorded decisions
     * (gates, not statements), taken from decide_blob_cursor for a parked candidate and decide_cursor for the
     * running one, because `dec_blob` is NULL while a flow runs. Read it against `dec_max`, the deepest decision
     * vector of any member: the share of the document's gate sequence the search has replayed. */
    long cand_members;    /* members carrying a payload substitution — a candidate session or a fork of one,
                             because engine.c copies the substitution to the sibling: a candidate that branches
                             is two candidates. So this is the search's whole live population, and @PROGRESS's
                             `candidates` (the searches seeded) is its root count. */
    long cand_unrun;      /* …of those, how many stand at zero own silence */
    int64_t cand_svc_max; /* …and the most service any one of them has consumed */
    long cand_dec_max;
    long dec_max;         /* the deepest decision vector of any member — the gate sequence's own length, which
                             is what the row above is a fraction of */

    /* The order itself, in the pick's units. `w_top` holds the front of the queue and `cand_w_max` is the best
     * any candidate offers against it, so their gap is the ordering question directly. A candidate records no
     * endpoints (endpoint_suppress), so its reward stays at its arrival coordinate until it fires and each
     * charge is pure penalty: a served candidate ranks below an unserved one at the rate FLOW_AGE_RATE names.
     * Aging is absolute, while the scheduler's demotion of a monopolizer is comparative. flow.c's
     * flow_arrive_at_virtual_time applies SFQ's `max{v(t), F_prev}` to from-baseline entries as a continuing
     * relation, so a created document or candidate is not placed ahead of the backlog. These weights order one
     * document's flows only: Level 1 ranks documents in the trusted zone by value per unit of work served. Every field of this struct is emitted; flow_wfq_census's accounting assertion keeps that true. */
    /* The fitness's range (@S distance, the weight of a member's optimism in flow_weight). Its floor is the constant 0: a flow with no
       payload has no ladder and both fitness writers refuse to record one, so [0, dist_max] is the range. With
       `cands: 0` it is 0 by construction, which is a fact about the run's @S population. */
    double dist_max;
    double w_top;         /* flow_best's weight — what holds the front of the queue */
    double w_min;         /* the lowest weight in the frontier — the other end of the same order */
    double cand_w_max;    /* the best weight any @S candidate can offer against `w_top` */
    /* …and the operands of the front's weight and of that candidate's, so a reader recomposes `w_top - cand_w_max`
       and reads which term holds the best candidate behind. `present` is 0 where no candidate stands. */
    FlowWeightOperands cand_top_ops, cand_ops;

    /* The leader's aging and turn, read off the member flow_best returned, in notches like `svc_max`/`svc_fam_max`
       (multiply by FLOW_AGE_QUANTUM for points). `top_svc_fam` is all the work the leading account has been given, the
       debit its ledger `val_top` is weighed against. Reported separately: on a one-family frontier `top_svc_fam` is a
       common offset that cancels from every gap. `top_svc` is the leader's turn, no summand: a front holding the thread
       climbs in it, while a front refilled by fresh arms keeps it low or sawtoothing. Bounded by the extrema above (the
       leader is one of the members walked) and asserted. */
    int64_t top_svc;
    int64_t top_svc_fam;
    /* How many times the leading account's within-family order has been erased: its `emit_gen`, raised once per
       credited finding by flow_credit_emit and by nothing else. `val_top` cannot stand in for it, because a credit is
       any positive amount (the @S survival ratchet credits fractions). An emission zeroes every arm's turn at once,
       leaving arms in one visit tier exactly tied, so flow_pick returns the tied member with the lowest birth sequence
       and the tier is swept from its oldest member, one member per quantum of turn; the next emission restarts the
       sweep. If that holds, `picks_max` tracks this within a small factor and `picks_live / picks_max` is the mean
       sweep depth; `val_top / top_forgiven` says whether the leader earns findings or ratchets fractions. A per-account
       lifetime count whose series may fall at a leader change: both falling is a new leader, this falling while
       `val_top` rises is a generation going backwards. Read per sample, never differenced. */
    int64_t top_forgiven;
    /* The most every term of the order except the reward can lift one member: flow.c's FLOW_NONREWARD_MAX, the
       bound flow_nonreward asserts, emitted because it folds two terms (the optimism ceiling, which the fitness
       weights and does not raise, and the aging's zero) and a reader's re-derivation would go stale. A member's weight
       is its account's reward plus its non-reward sum, so `(val_top - val_min) + nonreward_max` is the largest
       gap a non-negative non-reward sum can produce; a gap above it means the trailing member's own terms are net
       negative. On a one-family frontier the reward difference is zero and the bound is this row alone. */
    double nonreward_max;

    /* The job backlog, split by what each job waits on, over the predicates flow_step and flow_pick already ask;
     * a job that never runs is a route that cannot reach it or an order that has not got to it. Disjoint and
     * exhaustive (two booleans over every member):
     *   `jobs_owed`   host-owed mark, so flow_pick refuses it (out of the order's index): it waits on the host.
     *   `jobs_framed` fails flow_stack_empty (HTML §8.1.4.4 "Calling scripts", clean up after running script
     *                 step 3), which every job arm of flow_step is under: a live frame or a compile in progress,
     *                 not `frame` alone. It waits on the member completing its unit of work, which
     *                 is benign only while frames end. A frame parked at a microtask checkpoint is the one
     *                 exception: its microtasks are `jobs_ready` (the checkpoint takes them) and its tasks here.
     *   `jobs_ready`  neither: it waits on rank alone. Its zero is two states, which `mem_unframed` separates: no
     *                 unframed member (frames are not ending), or unframed members holding no jobs.
     * Whether frames end is read from `stepUnitRuns`, summed against `steps`; no single arm is a rate, since
     * `resume-ended-its-frame` is the intersection of completions (`g_completed` also counts
     * `report-an-exception`) and frame clears (`flow_frame(f) == NULL` also follows `program-detached-its-base`). */
    /* `job_w_gap` is `w_top` minus the best weight any ready holder offers, in reward points: 0 means the top of
     * the order holds a runnable job; a figure on the scale of `val_max - val_min` is a backlog the aging cannot
     * reach in a session. Read beside `jobs_ready` (0 with no ready holder). `>= 0` by construction (`w_top` is
     * flow_best's maximum over the same members), and a DCHECK beside it catches the pick and census disagreeing.
     * `jobs_ready_task`/`jobs_ready_micro` split the ready row by which arm of flow_step can dispatch the job.
     * solver/engine.c's ladder puts the checkpoint arm (flow_checkpoint_due: `flow_job_microtask &&
     * flow_stack_empty`) above the program sequence and the task arm below it, as the `else` of the sequence
     * test. So a ready member's microtask is taken by the checkpoint arm outright, while its task waits for a
     * step that starts no program. All task and no micro measures the sequence arm's exclusion; any micro refutes
     * that diagnosis for those jobs (other arms above the checkpoint, or the pick, may still hold them).
     * Gauges. flow_wfq_census asserts `jobs_ready_task + jobs_ready_micro == jobs_ready` (the total sums queue
     * lengths, the halves walk records), and engine/build.mjs re-asserts it for release.
     * `vis_zero` counts members that completed no unit of work, the member-side twin of `jobs_framed`. */
    /* Named residual. Not covered: the pair is inferred from two gauges, not read off the decision. Next diff
     * builds: a census row stating which arm of flow_step declined a ready job when it declined it. Absence
     * shows as: a ready backlog attributed to the wrong arm of the ladder. */
    long jobs_ready;
    long jobs_framed;
    long jobs_owed;
    double job_w_gap;
    long jobs_ready_task;
    long jobs_ready_micro;
    long vis_zero;

    /* How many members are unframed: the denominator `jobs_ready` needs, taken on this walk so the pair is one
     * sample. Over members, as `vis_zero` beside `jobs_framed`: the question is whether anyone stands in the
     * state that could take a job. The scan asserts `<= members` and that `jobs_ready > 0` implies a member with
     * no frame. The converse is not asserted: `mem_unframed > 0` with `jobs_ready == 0` is the second silence. */
    long mem_unframed;

    /* How many dispatches the unframed population has received: raised in flow_credit_pick beside
     * `picks_lifetime` under the same flow_stack_empty the job and delivery splits use. A lifetime counter (a
     * decreasing series means it stopped being one), unlike the gauge `mem_unframed`. Read it beside
     * `picks_lifetime`, since 0 with no dispatches is silence:
     *   0 with dispatches made   the order never handed the thread to a member with an empty stack, which
     *                            includes every ready holder (the census asserts the ready arm implies
     *                            flow_stack_empty), so the defect is in the dispatch path, not the terms;
     *   above 0                  "ranked at the front and never taken" is refuted for the unframed population;
     *                            whether the dispatch compares `w_top` and the ready holder's weight stays open.
     * It is trustworthy while three checks hold: containment in `picks_lifetime` (asserted in flow_wfq_census and
     * re-asserted by engine/build.mjs), `picks_lifetime == _switches` across the document, and the raise and the
     * census arms both calling flow_stack_empty rather than restating it. A report, never a bound: no ordering
     * reads it, no fork carries it, nothing resets it. */
    int64_t unframed_picks_lifetime;

    /* How many of those unframed dispatches reached a member the ready arm would count: flow_credit_pick raises
     * it under `!flow_host_owed && flow_job_pending > 0` inside the `flow_stack_empty` arm, the job split's own
     * predicate. A lifetime counter (`jobs_ready` is the gauge), so it may be differenced. Read it beside
     * `unframedPicksLifetime` and `jobsRun`: `> 0` with `jobsRun` 0 means dispatches reach job holders and
     * flow_step declines the job at a higher arm (`jobsReadyTask`/`jobsReadyMicro` say which); 0 with
     * `picksLifetime` 0 is silence.
     * Its zero is not a verdict: flow_credit_pick's one caller is engine.c's `best != cur` block, so this counts
     * displacements, and an incumbent the pick retains on a tie is stepped without being credited. Read
     * `unframedStepsLifetime` and `stepUnitRuns`' `run-a-task` first. A positive count is a real refutation.
     * Named residual. Not covered: retained-incumbent steps. Next diff builds: the raise at the step entry
     * rather than at the switch credit. Absence shows as: a zero here beside a ready holder that held the
     * thread. Contained in `unframed_picks_lifetime` (asserted in flow_wfq_census, dev-only; engine/build.mjs
     * re-asserts the outer containment for release). A report, never a bound. */
    int64_t ready_picks_lifetime;

    /* The delivery backlog, split like the job backlog: where members holding an answered, untaken reply stand
     * in the order, which the cold census (`pendReady`, `canDeliver`) cannot say. Over members, because
     * pending_ready stops at the first deliverable entry while a full count is a walk cold_census already pays.
     * Disjoint and exhaustive over holders:
     *   `deliv_owed`   host-owed mark, so flow_pick refuses it. Zero when nothing is outstanding, since the mark's
     *                  assert admits only an entry the host can still be asked about (`pending_host_outstanding`)
     *                  or a referenced document; a declined entry is outstanding and owed by nobody.
     *   `deliv_framed` fails flow_stack_empty, and engine.c's task ladder is under `if (!flow_frame(f))`, so its steps
     *                  never reach the delivery arm. Benign only while frames end (see `jobs_framed`).
     *   `deliv_ready`  neither: the reply waits on rank alone; the whole population an ordering could serve.
     * `canDeliver - delivReady` is the members the arm could serve and the pick will not offer the thread to
     * (`canDeliver` is `flow_stack_empty && pending_ready`, without the host-owed mark). */
    /* `deliv_w_gap` is `w_top` minus the best weight a ready holder offers, in the order's own points; 0 means the
     * front of the queue itself holds an undelivered reply. One quantum of service at a site drops its optimism
     * from 1/(1+v) to 1/(2+v), half a point at v=0, while aging moves FLOW_AGE_QUANTUM per quantum. Read it beside
     * `deliv_ready` (both 0 with no ready holder). `>= 0` by construction, as for `job_w_gap`, and asserted beside
     * it. */
    long deliv_ready;
    long deliv_framed;
    long deliv_owed;
    double deliv_w_gap;
    /* The `visits` of the two members `deliv_w_gap` is between: how many units each lineage has completed, which
     * says whether the gap separates a deep holder from a shallow front. Gauges, read as a pair only where
     * `deliv_ready` is non-zero (else both 0). int64_t to match `Flow::visits`, since `long` is 32 bits in wasm. */
    int64_t deliv_w_gap_vis;  /* gauge: `visits` of the best ready holder — the member `deliv_w_gap` is from */
    int64_t w_top_vis;        /* gauge: `visits` of the member at `w_top` — the member `deliv_w_gap` is to */

    /* How far through the document's program table the deepest member has got, and what the order offers it.
     * `programCursors` (solver/cold.h) says where members stand and the rows above say what the order offers;
     * these join them. A gap of 0.0 means a member at the deepest row is at the front, so the members are
     * offered the thread in sequence and a stuck tail wants dispatches; a positive gap means the order ranks
     * shallower members ahead, which a term must fix. Same points as `never_picked_gap`.
     * Collected from weights the walk already computed, so `scanCensusWeights` is unchanged. Gauges: both may
     * fall, and `deepest`/`deepest_left` (solver/engine.h) are the monotone pair. `cur_deep` and
     * `cur_deep_live` repeat the top bucket of `programCursors`, a different walk; on one `schedEvents` they must
     * agree (a reading, not an assert, since nothing guarantees one instant).
     * A report, never a bound; a cursor term in the order would rank the youngest arm highest. */
    int  cur_deep;        /* gauge: the deepest `Flow.script_i` any live member stands at; 0 on an empty walk */
    long cur_deep_live;   /* gauge: how many live members stand there — the gap's own population */
    double cur_deep_w_gap; /* `w_top` minus the best weight offered by a member standing at `cur_deep` */
    /* And the operands of the weights at the gap's two ends (`w_top`'s member and the best one at `cur_deep`),
       in flow_order_key's composition, so a reader recomposes each weight and the gap bit for bit and reads
       which term holds the gap. `present` is 0 where `cur_deep_w_gap` was not computed. */
    FlowWeightOperands cur_deep_top_ops, cur_deep_ops;
    /* The same pair for `never_picked_gap`: the front's operands and the best never-dispatched member's, so a
       reader names the term that keeps the starved population behind. `present` is 0 where no member is
       never-dispatched. */
    FlowWeightOperands never_picked_top_ops, never_picked_ops;
    /* The observed world against the front: the observed class (flow.c's flow_observed_class), whose arms are
       the page's own run. `observed_members` counts them; `observed_w_gap` is `w_top` minus the best weight among
       them, and the pair of operands is that member's and the front's. `present` is 0 and the gap 0.0 where no
       such member stands. `observed_env_members` counts the members the class leaves out only for resting on an
       arm against an environment unknown's example. */
    long observed_members;
    long observed_env_members;
    /* The oldest observed-class member by birth sequence, indexed or not: the program row its cursor names, the
       work its agents retired, the arm its last step returned through, where it rests (FLOW_UNIT_*), whether
       it is host-owed and indexed, whether it is a stub (`cold`) and whether that stub holds written bytes its pick
       restores in this session (`written`); and its weight's operands, `ops.present` 0 where it is held or cold.
       `present` is 0 where no observed-class member stands. */
    struct {
        int present, cursor, host_owed, indexed, unit, cold, written;
        uint64_t seq;   /* its count of births (flow_birth_seq) */
        int64_t own_work, picks;
        StepUnit step_unit;
        FlowWeightOperands ops;
    } observed_oldest;
    /* Lifetime, by share (FlowShare): the work each received, the part of it received while another held a member
       that could run, and the observed class's dispatches. */
    int64_t share_work[FLOW_SHARES_N], share_contended_work[FLOW_SHARES_N];
    int64_t observed_picks;
    /* Lifetime: members whose first dispatch found them resting on a priced decision, and on an assumption. */
    int64_t priced_first_picks, assumed_first_picks;
    double observed_w_gap;
    FlowWeightOperands observed_top_ops, observed_ops;
    /* The same for the assumed worlds: the best weight among members resting on at least one assumption
       (flow_assumed), the front's operands and that member's, so a reader sees which term holds an assumed world
       behind the observed one. `present` 0 and gap 0.0 where no assumed member stands. */
    double assumed_w_gap;
    FlowWeightOperands assumed_top_ops, assumed_ops;
    /* Where the never-dispatched members stand: how many distinct standing classes (FlowSite, per family, code
       site, `seen` and priced count),
       how many distinct code identities (`kind`, `key`) across families, how many of those sites have received
       no service, and the five sites holding the most of them. The same two counts over every member beside. */
    long never_sites, never_codes, never_sites_unserved, all_sites, all_codes;
    struct { int kind; uint64_t key; int64_t seen, served; long members; } never_top[5];
    int never_top_n;
} WfqCensus;
void flow_wfq_census(WfqCensus *out);

/* What the order costs to ask (flow_weight itself is O(1), since the preempt hook reads it per opcode), so "the
 * tail is not reached" has two causes: too little thread for the members, or the thread spent asking the order. Entries are counted apart because their cadences differ:
 *   `next-to-run`: the dispatch loop's pick, one per step, so weights over steps is the frontier a step pays for;
 *   `rival-of-incumbent`: the preempt hook's rescan, one per miss of a key that is a disjunction
 *      (`flow_frontier_gen() != g_seen_gen || cur != g_seen_cur`), so a forking page pays per rank change and a
 *      dispatching one per switch; `rivalMissGen`/`rivalMissCur`/`rivalMissBoth` (solver/engine.h) partition it;
 *   `best-and-eviction-tail`: the host's best-weight read and the pager's tail, per report and at the RAM floor;
 *   `wfq-census-walk`: the census's own walk, one per sample (two samplers in a smoke: the result composer and
 *      the native fixture's probe table), so the instrument's cost is visible: compare `scanCensusWeights`
 *      against `scanNextWeights`.
 * A count, not a clock, so loaded runs stay comparable. It counts weight evaluations the ask performed, not a
 * DCHECK's: a walk (`best-and-eviction-tail`'s flow_best, the census) weighs every member, and the order's index
 * (the runnable asks, `next-to-run`, `rival-of-incumbent`, the host's best-weight read, and flow_worst's tail
 * query, plus the host-owed members it weighs one by one) weighs only the members whose bound reaches its answer, so per-ask weighings over `members`
 * is that index's narrowing. It decides nothing. */
#define FLOW_SCANS(X)                                                                     \
    /* the dispatch loop's pick — one per step */                                         \
    X(NEXT,  "next-to-run")                                                               \
    /* the preempt hook's rival rescan — one per miss of the generation-or-incumbent key;     \
       raises inside one C call collapse into one miss (see the banner above) */                \
    X(RIVAL, "rival-of-incumbent")                                                        \
    /* the host's best-weight read and the pager's tail, per report and at the RAM floor */\
    X(OTHER, "best-and-eviction-tail")                                                     \
    /* the census's own walk, one per sample; flow_wfq_census also calls flow_best, which   \
       weighs every member again under OTHER, so a sample costs two frontier weighings */    \
    X(CENSUS, "wfq-census-walk")
#define FLOW_SCAN_ENUM(id, name) FLOW_SCAN_##id,
typedef enum { FLOW_SCANS(FLOW_SCAN_ENUM) FLOW_SCAN_N } FlowScan;
#undef FLOW_SCAN_ENUM
#define FLOW_SCAN_CASE(id, name) case FLOW_SCAN_##id: return name;
static inline const char *flow_scan_name(FlowScan s)
{
    switch (s) { FLOW_SCANS(FLOW_SCAN_CASE) case FLOW_SCAN_N: break; }
    DFAIL("an order scan reported an entry that is not in solver/flow.h's list — the enum and the name are two "
          "expansions of ONE macro, so a value outside it did not come from an assignment at a flow_pick call "
          "site; it is a cast or an uninitialised read");
    return "(not a scan entry)";
}
#undef FLOW_SCAN_CASE

/* Lifetime scan count and weights evaluated per entry, per instance, never reset; their quotient is the
   frontier a scan walked. The weight count can be zero on a non-empty frontier: runnable-only scans skip a
   host-owed member before pricing it, so a frontier all waiting on the host prices nobody (engine.c's stall at
   `if (!best) break`). No floor is asserted between them. */
long flow_scan_runs(FlowScan s);
int64_t flow_scan_weights(FlowScan s);   /* per member per scan — 64-bit for FlowKeyChecks' reason */

/* What flow_pick_walk's member-key assertion did with the weights the scan rows count; disjoint from them, since
   FLOW_SCANS never counts a DCHECK's weighing. The invariant is a predicted absence, and its condition is a
   four-way disjunction whose first three arms exempt the member, so a clean run cannot tell an invariant that
   holds from one never compared:
     - `armed`: comparisons actually made, the only row that scores the prediction;
     - `stale_gen`: the frontier generation moved since the member was weighed; near the total, the invariant
       is vacuous rather than held;
     - `first_seen` (at most one per member ever) and `running` (at most one per scan).
   One struct and one call, because the four are a partition and a partition is read at one instant. Lifetime
   counts of comparisons, monotone, may be differenced, never read against `members`. Zero in a release build,
   where the check is compiled out (see `Flow.ikey_last`) while solver/result.c still publishes them: all four
   zero with any `scan<Entry>Weights` nonzero is a build that makes no check, and `armed: 0` with the four
   summing above zero is the walk comparing nothing. flow_pick_walk asserts their delta over one loop equals
   `g_scan_weights[why]`'s, which catches a `continue` inserted between the weighing and the block. They
   decide nothing. */
/* Counters raised once per member per scan grow as O(members × scans) and reach 2^31 within the hour on a real
   page, and `long` is 32 bits on wasm32 (the shipped host) while 64 on native, so a `long` here is a step cap
   only the vehicle has. They are int64_t, and the static assertion turns a narrower type into a compile error. */
typedef struct {
    int64_t armed;       /* comparisons the check actually made — the row that scores its predicted absence */
    int64_t stale_gen;   /* exempt: the frontier generation moved since this member was last weighed */
    int64_t first_seen;  /* exempt: this member had never been weighed, so there was nothing to compare against */
    int64_t running;     /* exempt: it held the thread, which is the one writer that may move its own half */
} FlowKeyChecks;
_Static_assert(sizeof(((FlowKeyChecks *)0)->armed) >= 8,
               "a per-member-per-scan lifetime counter is narrower than 64 bits — on the host where that is "
               "true it is a STEP CAP, which §NO BOUNDS forbids, and it fires as a wrapped comparison in "
               "solver/result.c rather than as anything a reader would connect to this declaration");
FlowKeyChecks flow_key_checks(void);

/* Lifetime count of queue entries the order's index took across every runnable ask (flow.c's flow_ix_query):
   the index's own work beside `scan<Entry>Weights`, the members it weighed. Never reset; may be differenced. */
int64_t flow_ix_entries(void);
int64_t flow_ix_asks(void);
/* What flow_pick's sampled oracle compared, in a dev build (zero in release, where it does not run): the asks
   compared with a walk of the order, the most written stubs in the order at one of them, and the digest of the
   index's answers (`walk` 0) and of the walk's (`walk` 1), low 52 bits. Lifetime, never reset. */
int64_t flow_pick_oracle_asks(void);
int64_t flow_pick_oracle_stubs_max(void);
int64_t flow_pick_oracle_digest(int walk);

/* Lifetime count of rank changes (raises of frontier_rank_changed): the denominator of the hook's rescan count.
 * The hook rescans when `flow_frontier_gen() != g_seen_gen || cur != g_seen_cur` (engine.c), so its cadence is
 * set by rank changes and incumbent switches, not steps: rescans per step is a cost, rescans per rank change is
 * the cache's hit rate. Counted at the raise rather than read from flow_frontier_gen, because
 * flow_registry_init resets the generation and none of the scan counters. Decides nothing. */
long flow_rank_changes(void);
/* Every dispatch this instance has made (flow_credit_pick), the lifetime counter @WFQ publishes as `picksLifetime`. */
int64_t flow_picks_lifetime(void);
/* Whether `f` stands in the order's index, the population a pick chooses from (host-owed members are out of it). */
int flow_in_index(const Flow *f);
/* Lifetime arrival and departure counts for this instance; see the census rows for the reading and identity. */
int64_t flow_arrivals(void);
/* One dispatch in 1024 read for what a nearer member of equal rank would have cost: `level` counts those whose
   order ranks some other member level with the one picked, its date apart; `cost` is the entries their switches
   touch (cow_install_cost) and `least` the fewest a switch to a level member touches. */
typedef struct { long picks, level, cost, least; } FlowTieSample;
FlowTieSample flow_tie_sample(void);
void flow_tie_sample_take(const Flow *best);
int64_t flow_departures(void);
/* The third arm of the departure total: members still standing when this instance's registry went down. The
   other arms (`finished`, `sold`) are engine.c's, so the partition is asserted in the frontier census, where a
   departure crediting no arm would show as a fourth exit. */
int64_t flow_departures_teardown(void);

/* Lifetime count of dispatch-loop picks that switched to a member already dispatched before while a
   never-dispatched member stood at exactly its weight. Read as a fraction of `picks_lifetime`: a handful is the
   strict comparison working; a share near the dispatches is the order no longer separating members, so registry
   position decides. It does not separate a framed flow re-picked to finish its program (the ordinary case on a
   forking page, since an arm is born at its parent's weight) from a pass over a starved member;
   flow_starved_picks_idle is that subset, and the remainder is what a forking frontier spends finishing
   programs. */
long flow_starved_picks(void);

/* Lifetime sum of the rebuild an epoch-keyed index over flow_index_key would pay (published as
   `epochRebuildLifetime`; flow.c holds the derivation). Its denominator is `scanNextWeights`, the walk an index
   would replace: well below it an index narrows, at or above it the walk is only moved. `epochResetsLifetime`
   gives the average rebuild per emission. Read a zero against the resets first: zero resets is a run that
   never emitted; zero rebuild over non-zero resets is the best result, reachable when nothing was charged
   since the last finding. Release-live: four O(1) maintenance statements. */
long flow_epoch_rebuild(void);

/* Lifetime count of emissions that reset a family's base (`epochResetsLifetime`), raised in the same statement
   group as the sum above, so the two describe one population. */
long flow_epoch_resets(void);

/* The subset of flow_starved_picks in which the re-dispatched member had nothing to continue: no frame, no
   parked continuation and no microtask owed, the unit boundary HTML §8.1.4.4 "Calling scripts" (clean up after
   running script step 3) draws and `visits` is credited at. Re-dispatching such a member past a level waiter
   is starvation with no necessity behind it. Raised under the superset's condition at one line, so
   `idle <= starved` by construction; a lifetime counter, read as a fraction of `picks_lifetime`.
   It asks all three clauses of engine.c's boundary (`!frame && !JS_HasParkedFlow(runtime) &&
   !flow_job_microtask`): flow_between_units asks the first and third, flow_holds_park the second. The raise
   requires `best != seed`, so the member counted is never the running one, whose park queue is in the
   runtime; flow_holds_park asserts that. */
long flow_starved_picks_idle(void);

/* How deep the tied plateau is: lifetime rows that separate the attention value yield (a top-ranked incumbent
   runs on at near-zero switch cost; a retention is that) from the never-starved guarantee (about a member
   ranked behind; a tied member is ranked behind nobody). Both can be wrong only about how long a retention
   lasts. The aging spec predicts a bound: flow_age_running's charges telescope across turns, so the
   incumbent's own silence outruns a level waiter's notch and it hands over (engine.c asserts that at the
   charge).
     `plateauHeld / plateauAsked`   how tied the frontier is at the dispatch line; not a defect by itself.
     `plateauHeld / plateauRuns`    the depth: bounded is the queue rotating; `plateauRuns` at 1 beside a large
                                    `plateauHeld` is one unbroken hold, the guarantee false.
   `plateauAsked` is the reachability witness; a zero ask beside non-zero `picksLifetime` is a frontier holding
   no never-dispatched member at any dispatch. Release-live, deciding nothing. `plateauHeldIdle` is an upper
   bound (two clauses of the unit boundary are not asked; its residual is at its counter in flow.c). */
/* Named residual. Not covered: engine/build.mjs's @WFQ verdict says nothing about plateau depth. Next diff
   builds: that verdict clause, with a band derived from the first measured depth. Absence shows as: a verdict
   naming a frontier advancing without retiring while `plateauRuns` is 1 and `plateauHeld` is in the thousands. */
long flow_plateau_asked(void);
long flow_plateau_held(void);
long flow_plateau_runs(void);
long flow_plateau_held_idle(void);

/* The highest-priority member of the order, or NULL if it has none: every member but the held ones (flow_set_held),
   whether or not it can currently make progress. It answers the census's question; the scheduler's own pick is
   flow_next_to_run below. Does not remove it. */
Flow *flow_best(void);

/* Which flow should hold the thread, given the one that holds it now (NULL when nobody does): the dispatch
 * loop's pick. Same comparator and order as flow_best, plus two scheduling rules:
 *   - a host-owed flow is not a candidate (it cannot use the thread), and
 *   - the incumbent keeps the thread unless a candidate is strictly better, the same comparison the preempt
 *     hook's value clause makes, so a tie never swaps two COW deltas.
 * NULL means nothing can run: the frontier is empty or every member waits on the host (the stall, decided by
 * asking each member). `why` names the asker, because the dispatch loop (per step) and the host's Level-1 poll
 * (engine_runnable) pass identical arguments at different cadences, and FLOW_SCANS counts them apart. */
Flow *flow_next_to_run(const Flow *incumbent, bool turn, FlowScan why);
/* Whether `held`, whose turn lasts, gives the thread to `rival` of its share: a member worth a finding more, as one
   whose family has just emitted is. The optimism of a site no path has run is at most 1 (flow.c's site_optimism), so
   standing at a new site ends no other's turn. A drive row has no turn: each choice it makes is a world, and those
   wait beside it. A replay not yet where its park took it gives way to none (flow_short_of_park). */
#define FLOW_TURN_MARGIN 1.0
bool  flow_turn_yields(const Flow *held, const Flow *rival);
/* …and by how much a rival has to stand above it, for a caller that holds both weights. */
double flow_turn_margin(const Flow *held);

/* The best flow that could use the thread other than `cur`: what the preempt hook compares the running flow
 * against, hence it excludes rather than seeds. The same scan, so the hook and the pick never disagree. */
Flow *flow_rival_of(const Flow *cur);

/* Whole quanta of work this flow has consumed since its family last emitted: the member's turn, which orders it
 * only among members level on every term of the weight (flow.c's flow_order_key). No summand of the weight. */
int64_t flow_service_notch(const Flow *f);
/* The family's notch, in the same unit: the aging term's quantity, priced at flow.c's FLOW_AGE_QUANTUM where it is
   summed. Public because it is half of a rank change: between two of these notches and two completed units, a
   weight moves only through an emission, which is the invariant engine.c's seam assertion holds the value yield
   to. The ratio of the two notches is the widest family's fork factor. */
int64_t flow_family_notch(const Flow *f);

/* The member's birth sequence, unique for the instance's life and assigned in birth order, so it names the same
   member on two runs that took the same path. */
uint64_t flow_birth_seq(const Flow *f);

/* The lowest-priority member other than `exclude`: the tail the cold tier gives up first at the RAM floor, the
 * same comparator as flow_best read the other way, so the flow paged out is the one the WFQ would run last.
 * Asserted where computed by re-deriving the minimum over the same candidate set. Every member, not only the
 * runnable ones: a host-waiting flow is the cheapest to page (its recipe re-issues the request).
 * `exclude` is the flow the scheduler is switched into, which can be neither written out nor released. */
Flow *flow_worst(const Flow *exclude);

/* This flow answered FLOW_STEP_OWED. It stays in the frontier at its own weight with every work item; it is not
   picked again until the host does something that could answer it. Asserts the flow was not already marked,
   since a marked flow is out of the pick and a second report means its mark was cleared without an event. */
void  flow_set_host_owed(Flow *f);

/* How many members have reported themselves host-owed. Beside the census's `blocked` (which asks the register),
   a gap means marks are cleared faster than the sweep lays them; equal numbers on a stalled frontier is
   healthy. */
int   flow_host_owed_count(void);

/* Is this one member out of the runnable order (flow_pick's own filter)? False for a live member means the scan
   weighed it, which a caller comparing its incumbent against the scan's maximum needs; published so that the
   mark keeps one writer rather than being inferred from the step code. */
int   flow_host_owed(const Flow *f);

/* The host answered this flow, so it is askable again. One clear per event, on the flow the event reached: a
 * reply provided into its register, an answer delivered, a record or operation attached to it. Tied to the
 * event rather than to the slice, because a slice that ended on its work quantum gave the host nothing to answer,
 * and clearing per slice would make "every member waits on the host" unreachable. */
void  flow_clear_host_owed(Flow *f);

/* A reply or a refusal was written onto the records `recs` (borrowed, at least one): re-admit exactly the host-owed
   members whose register holds one of them, and clear the mark of each written stub whose stand-ins do, which
   makes its restore's pick due. A record is shared by every register that forked while it was in flight, so the
   event names the records and the registers name their members; a member whose register holds none is owed
   nothing by this event and stays out of the pick. Asserts each record carries the answer or the refusal that
   wakes it. */
void  flow_wake_owed_holding(const PendRecs *recs);

/* Take a just-assembled member out of the pick for the rest of its life: a snapshot other flows are forked from
   (solver/source_cut.h), which no host event and no other flow re-admits. It keeps its weight and every work item
   for the arms forked off it, and leaves only by release. The pager does not offer it, since it is in neither the
   index nor the host-owed list; RAM pressure sheds it first instead (engine.c). */
void  flow_set_held(Flow *f);
int   flow_held(const Flow *f);
int   flow_held_count(void);

/* The image this member owes the host (`paint_owed`). Marked on two roads, the call sites of
 * `engine_request_paint_every_world`: `paint_mark_standing_members` marks the members alive at the ask, and
 * `flow_new` marks members born later; either alone misses a population (the walk misses later arms, the mint
 * misses the boot flow). A mark is discharged when the scheduler hands the thread back with that member
 * switched in. It is not a host-owed mark: that takes a member out of the pick, while this changes the pick not
 * at all, and folding them would stall an asked frontier. */
void  flow_set_paint_owed(Flow *f);
void  flow_clear_paint_owed(Flow *f);
int   flow_paint_owed(const Flow *f);
/* Every world minted from now on owes the host one image: a standing mode deciding what a member is born with,
   unlike flow_set_paint_owed. One-way, so a run's world-named images are a complete set of its worlds rather
   than a sample. Members alive at the ask are `engine_request_paint_every_world`'s walk. */
void  flow_paint_every_world(void);

/* A counter bumped at every rank change (frontier_rank_changed: membership changes, emissions, fitness
   observations, a completed unit, host-owed transitions). The value yield recomputes its rival only when this
   changes or the running flow switches, never per opcode; flow_age_running's charge deliberately does not bump
   it. */
unsigned flow_frontier_gen(void);

/* How many times flow_set_running has handed the thread over. "The running flow switches" is a change of this
   count and not of flow_running()'s identity: a member can hold the thread for a whole step that consults the
   value yield not once (a refused request's rest) and then hand it back to the flow it took it from. */
uint64_t flow_running_switches(void);

/* The running flow (scheduler-set). Detectors credit emitted value to it; the scheduler ages it. */
void  flow_set_running(Flow *f);
Flow *flow_running(void);
/* The running flow's world, or WORLD_NONE outside every flow. */
WorldId flow_running_world(void);
/* Which timeline a creation made now belongs to: the running flow's world, and the history epoch it was made at
   (flow_running_creation), which tells the creations a rebuilt member's replay makes from those its earlier
   execution and its ancestors made under the same names. */
typedef struct { WorldId world; uint32_t epoch; } FlowCreation;
FlowCreation flow_running_creation(void);
/* Whether something created as `c` exists in the asking timeline: made outside every flow, asked outside every
   flow, or made by a timeline the running flow continues (itself or an ancestor) at or after the epoch its
   history begins (Flow::history_floor). A sibling's creation is absent here although it is in the runtime, since
   objects a flow creates are not captured; so is one a rebuilt member's earlier execution or its ancestors made,
   since its replay re-creates every one from the baseline. */
bool    flow_running_continues(FlowCreation c);
/* The same two for a member other than the running one (the enqueue owner, a claimant): a creation made now in
   world `w`, and whether `f` continues `c` (NULL: asked outside every flow). */
FlowCreation flow_creation_in(WorldId w);
bool         flow_continues(const Flow *f, FlowCreation c);
/* A creation as a stamp a 32-bit field holds (a function object's `u.func.timeline`): one nonzero handle per world
   and epoch, interned for the process, never 0 or JS_TIMELINE_UNPLACED. flow_creation_at answers the creation a
   handle names; flow_continued_handles the handles `f` continues, nearest world first and newest first within one,
   borrowed until the next call, answering how many. */
uint32_t     flow_creation_handle(FlowCreation c);
FlowCreation flow_creation_at(uint32_t handle);
uint32_t     flow_continued_handles(const Flow *f, const uint32_t **out);
/* The running flow's cascade input generation (its path counter `cascade_inputs`): raised by a write to one,
   read with the flow it belongs to. With no flow running (host time: a parse before the first flow, a paint) the write raises
   nothing and the read answers NULL and 0, since no step's record spans host time. */
void  flow_running_cascade_written(void);
/* The same of an input that moves the styles of the `reached` elements and of what is below them, which inherits, and no other:
   those are let go, and the layout the flow keeps stays with the others, its answers let go where `reach` says that layout reads
   them. */
void  flow_running_cascade_reach_written(const ElementTable *reached, CssPropertyReach reach);
/* A value of `el`'s effect stack was written: a layout input, which starts no style change event. The layout the flow keeps stays,
   its answers let go where `reach` says that layout reads the value, and the styles of `el` and of what is below it in the flat
   tree are let go. */
void  flow_running_effect_written(lxb_dom_element_t *el, CssPropertyReach reach);
/* `el`'s box is otherwise than it was, by no style of it: the picture it shows arrived. */
void  flow_running_box_written(lxb_dom_element_t *el);
const Flow *flow_running_cascade_writes(uint64_t *gen);
/* The ink of `el` and of what is below it, or of anything where it is NULL, was written (core/rendering/visual_update.h): the
   paint kept with the running flow's layout is told. The second is the path's count of them, 0 with no flow running. */
void     flow_running_ink_written(lxb_dom_element_t *el);
uint64_t flow_running_ink_writes(void);
/* A scroll bar came or went; and the path's count of them. */
void     flow_running_bars_moved(void);
uint64_t flow_running_bar_moves(void);
/* The slot the running flow keeps its layout in, NULL with no flow running; its layout freed; and a write to what
   layout reads beside the cascade, which counts and frees it. A write to a cascade input frees it too. */
struct LayoutJob **flow_running_layout(void);
void  flow_running_layout_drop(void);
void  flow_running_layout_written(void);
/* The same of the style sheets: a write raises `sheet_writes` and `cascade_inputs`, and gives the path a new state. */
void  flow_running_sheets_written(void);
/* Which state of the style sheets the running flow reads, a name for sharing what is derived from them: two asks of one name
   read the same sheets, rules and lists, whichever flows make them. `*writes` is the path's own count, the same in every
   run of the path. With no flow running it answers false, as nothing tells the states of host time apart. */
bool  flow_running_sheets(uint64_t *state, uint64_t *writes);
/* `f` stands in a state of its own from here on (a member restored from the cold tier, whose sheets are built anew). */
void  flow_sheets_state_own(Flow *f);
/* The same of the tree's shape, its path counter `tree_writes`. */
void  flow_running_tree_written(void);
const Flow *flow_running_tree_writes(uint64_t *gen);
/* How much of a shared parse the running flow's path has charged, by kind: the work units of one style sheet
   emission's parse, named by its content digest and length (core/css/css_style_declaration.c's parse table), or
   the compile work of one program body, named by its id with `len` 0 (solver/engine.c's compile payment), or
   the reply bytes of one program body's decode, named likewise (solver/engine.c's row decode). 0 for
   none, and 0 with no flow running, whose charge is discarded. `pay` raises the amount, which only grows; with no
   flow running it records nothing. */
typedef enum { FLOW_PAID_SHEET_UNITS, FLOW_PAID_COMPILE_WORK, FLOW_PAID_DECODE_BYTES } FlowPaidKind;
uint64_t flow_running_paid(FlowPaidKind kind, uint64_t key, uint64_t len);
void     flow_running_pay(FlowPaidKind kind, uint64_t key, uint64_t len, uint64_t amount);
/* The cold tier's reads and writes of `f`'s paid parses (cold.c's 'P' record): how many it holds, the `i`th, and
   one added to a member being restored, which holds no entry of that kind, key and length yet. */
int      flow_paid_n(const Flow *f);
void     flow_paid_at(const Flow *f, int i, FlowPaidKind *kind, uint64_t *key, uint64_t *len, uint64_t *amount);
void     flow_paid_put(Flow *f, FlowPaidKind kind, uint64_t key, uint64_t len, uint64_t amount);
/* A just-seeded drive's product count (flow.h's `orphan_seen`), re-keyed and raised as a rank change. */
void  flow_set_orphan_seen(Flow *f, int64_t seen);
/* The drives made and not dispatched, and one more or one fewer of them as `f`'s `dispatch_due` is set or cleared. */
#define FLOW_ROW_WAITING 16
int64_t flow_drives_waiting(void);
void flow_dispatch_due_set(Flow *f, int due);
/* Ranks the drive row `f` by them (Flow's `row`), but for a replay's, which keeps the rank of the drive it is to be.
   Answers whether that lowered it. */
bool flow_row_rank(Flow *f);
/* …and a drive count a cold restore installed (cold.c's park_member_keep), re-keyed the same way. */
void  flow_orphan_seen_restored(Flow *f);
/* The member stands at a code site (FlowSite's identity): a code position named by quickjs's JS_RunningSiteHash
   (or a program's entry, by its content digest), a driven body named by its orphan hash, an act the engine
   forces named by its rung's step unit (solver/step_unit.h), or a program's compile, by its content digest. Moves
   it to its class at that code site in its family
   and raises a rank change; a move to a different code site is folded into the stand series at `coord`, the
   member's `framed_work` at the move (the running member's includes its open step's), and into the work series
   at `path` and `births`, its `path_work` and `birth_share` there. */
#define FLOW_SITE_CODE  1
#define FLOW_SITE_DRIVE 2
#define FLOW_SITE_ACT   3
#define FLOW_SITE_COMPILE 4
void  flow_stand_at(Flow *f, int kind, uint64_t key, int64_t coord, int64_t path, uint32_t births);
/* The stand series over every member this instance has held, departed and live: the sum of their digests and of
   their move counts. Both are functions of the members' paths, so two runs of one document whose slices end at
   different points read the same pair. */
void  flow_stand_series(uint64_t *digest, int64_t *moves);
/* A member the cold tier rebuilt takes the counters its parked path had reached: its stand series, restored or
   re-derived by replay, is counted and asserted to pass through the parked one. */
void  flow_resume_arm(Flow *f, const FlowPathCounters *parked, bool restored);
/* The members the cold tier restored, those standing (`live`) and those departed (`gone`, lifetime): how many, the
   path work their parked counters state, the work charged to them since, their parks, how many were picked, and
   how many emitted in this session. */
typedef struct { long members, parks, picked, emitters; int64_t prefix_work, charged_work; } FlowRestored;
void  flow_restored_census(FlowRestored *live, FlowRestored *gone);
/* Members handed parked counters, and of those whose series reached the parked move count, the ones that agreed
   and the ones that left it. Lifetime. */
void  flow_resume_stand(long *armed, long *met, long *left);
/* The replay of the running member goes off its recorded path below its parked coordinate: an input of that path is not
   answered as it was. No error for a residue another build or another baseline recorded (`journal.foreign`), whose requests
   are asked again and may be refused where they were answered; asserted of any other. From here the path is its own, and
   nothing waits for the parked coordinate any more: it stands parked where it stands now, keeping the parked path's marks,
   which a request it makes from here on states. */
void  flow_resume_leave(void);
/* `f`, a candidate or a verification, ends at its next step: another run settled what it asks. One the cold tier
   rebuilt may then depart before its series reaches the parked one, which flow_resume_moot counts. */
void  flow_settled(Flow *f);
long  flow_resume_moot(void);
/* Standing members of a resumed residue no pick has rebuilt or restored yet (`stubs`), and standing members handed
   parked counters whose stand series has not reached their move count (`unmet`). */
void  flow_resume_standing(long *stubs, long *unmet);
/* The member's optimism denominator in work, `Q*(1 + orphan_seen) + max(site_served, W*priced)` with
   Q = ENGINE_PULL_WORK and W = FLOW_PRICED_WORK: engine.c's rank assertions snapshot it. */
int64_t flow_optimism_den(const Flow *f);
/* The work the code site the member stands at has received in its family. */
int64_t flow_site_served(const Flow *f);
/* Does `f` stand at the code site (`kind`, `key`)? */
int     flow_stands_at(const Flow *f, int kind, uint64_t key);
/* A flow's chain of drives (`orphan_chain`): one more member, or an arm's copy of its parent's first `n`. */
/* Takes `act` (may be NULL); `doc` is the handle of the member's body's document, and `again` its `orphan_again`. */
void  flow_orphan_chain_push(Flow *f, uint64_t hash, char *act, uint32_t doc, int again);
/* Whether `f`'s chain holds a body of `doc` under the locator `hash` (flow.h's `orphan_again`). */
bool  flow_orphan_chain_holds(const Flow *f, uint64_t hash, uint32_t doc);
void  flow_orphan_chain_copy(Flow *dst, const Flow *src, int n);
/* Append a modelled user act (`act` consumed) performed after `at` called drive members; copy `src`'s acts. */
void  flow_user_act_push(Flow *f, char *act, int at);
/* …the same for an act the attacker performs: it is listed in a PoC and is the tool's act at egress, but no
   victim performed it (flow_path_victim_driven). */
void  flow_attacker_act_push(Flow *f, char *act, int at);
void  flow_user_acts_copy(Flow *dst, const Flow *src);
/* One act of a path's recipe (`recipe_acts`): who performed it (`person`, `tool` or `attacker`), its kind, the handle
   of the document it targets, its target (`document`, `window` or an element's creation name), its detail (a JSON
   object) and that document's readiness, all owned; how many replies the path had consumed before it, as
   reply_trail rows with consecutive repeats folded, which places its due point; and the truths its performance
   makes hold, each a constraint key and the arm it takes (`entail_key`/`entail_arm`, owned), which a recipe states
   by the act rather than as `Q` entries. */
typedef struct FlowAct {
    char *by, *kind, *target, *detail, *readiness;
    uint32_t doc;
    int replies;
    char **entail_key;
    unsigned char *entail_arm;
    int entail_n;
} FlowAct;
/* Appends one to `f`'s acts (every string copied), its replies counted from `f`'s trail now, entailing nothing. */
void  flow_recipe_act_push(Flow *f, const char *by, const char *kind, uint32_t doc, const char *target,
                           const char *detail, const char *readiness);
/* States that `f`'s newest act makes the question `key` (copied) take `arm`. */
void  flow_recipe_act_entail(Flow *f, const char *key, int arm);
/* Add the delivery of `val` (JSON text) at the source `src` to `f`'s candidate (both copied; one per source);
   the value `f` delivers at `src`, NULL for none; copy `src`'s deliveries onto `dst`, which has none. */
void  flow_delivery_add(Flow *f, const char *src, const char *val);
const char *flow_delivery_of(const Flow *f, const char *src);
/* `val` in place of what `f` delivers at `src`, which it asserts `f` does (both copied). */
void  flow_delivery_replace(Flow *f, const char *src, const char *val);
void  flow_deliveries_copy(Flow *dst, const Flow *src);
/* The deliveries as one length-prefixed text (`<n>:<src><n>:<val>…`, malloc'd; NULL for none), and back onto
   `f`, which has none: the cold tier's field for them. */
char *flow_deliveries_text(const Flow *f);
void  flow_deliveries_parse(Flow *f, const char *text);
/* The same four for a sink candidate's gates (`cand_gsrc`/`cand_gval`): add one (copied; one per source), copy
   `src`'s onto `dst`, which has none, and the length-prefixed text and back. */
void  flow_gate_add(Flow *f, const char *src, const char *val);
void  flow_gates_copy(Flow *dst, const Flow *src);
char *flow_gates_text(const Flow *f);
void  flow_gates_parse(Flow *f, const char *text);
/* The same four for its co-sources (`cand_co`), each `<n>:<src>` in the text; and its lead and head, set with
   them. */
void  flow_cosource_add(Flow *f, const char *src);
void  flow_cosources_copy(Flow *dst, const Flow *src);
/* Appends one parse to `f`'s `cand_parse`, taking the three strings; and copies `src`'s parses onto `dst`, which
   holds none. */
void  flow_parse_add(Flow *f, char *base, char *input, char *out);
void  flow_parses_copy(Flow *dst, const Flow *src);
char *flow_cosources_text(const Flow *f);
void  flow_cosources_parse(Flow *f, const char *text);
/* Gives the candidate `f`, which holds none, the request its server answers (`cand_serve_url`). */
void  flow_serve_set(Flow *f, const char *method, const char *url, const char *src);
/* Record that `f` was asked about the act `key` (consumed), whether it was, take one such record back, and release
   every one. */
void  flow_act_asked_push(Flow *f, char *key);
void  flow_act_asked_drop(Flow *f, const char *key);
bool  flow_act_asked(const Flow *f, const char *key);
void  flow_acts_asked_release(Flow *f);
/* Reader `k` is owed to `f`, once however often its piece is written; and the first owed one, taken off, or -1. */
void  flow_reader_owed(Flow *f, int k);
int   flow_reader_take(Flow *f);
/* Whether `f` re-executes below the coordinate its rebuild recorded (`resume_pc`): a replay of its own path. */
int   flow_in_prefix(const Flow *f);
/* Whether `f` has yet to stand where its parked path stood: below the parked coordinate, or at it with a move or a wait
   that path made there still to come. What its record does not hold (an act or an arrival after the park) waits for it. */
bool  flow_replays(const Flow *f);
/* Whether the rebuilt member `f` stands before the point its park or sale took it at: below its recorded work, or at it
   with moves of its stand still to make, which retire none. */
bool  flow_short_of_park(const Flow *f);
/* A new @H/@S from the running flow: raise reward, reset aging. Answers 1 when an account was paid and 0 on the
   dropped arm (no flow holds the thread). */
int   flow_credit_emit(double v);
/* The sum of the values flow_credit_emit paid to an account over this instance's lifetime: the document's novel
   value as Level 1 ranks it (the trusted zone divides it by engine_service_work). Raised on the paid arm only, so a
   credit made on host time with no flow to pay is not in it. Never falls. */
double flow_credit_paid_value(void);
/* Where this candidate's own bytes stand on the @S ladder: the fitness that weights its optimism in flow_weight,
   composed from the rung fields rather than stored, `(cand_replay + cand_surv + cand_rung) / FLOW_RUNGS_N` in [0,1], and exactly
   0 for a flow that is not a candidate (both fitness writers assert they are asked only of one). */
double flow_distance(const Flow *f);
/* A candidate has replayed part of its own recorded path: rung zero. `consumed` is the arms this run has
 * replayed and `total` the recorded path they prefix; the reading is their ratio, written, never accumulated.
 * Called from decide.c's dec_replay one arm at a time, strictly before the source read. */
void  flow_observe_replay(Flow *f, long consumed, long total);

/* The running candidate's own bytes survived this much of the page: rung one. `frac`, in [0,1], is the fraction
   of this flow's payload a re-execution delivered. It raises `cand_surv` and does nothing when the flow already
   stands further along, so it never demotes the flow and may be repeated. It bumps the frontier generation, as
   an emission does, because the weight moved. Asserts the delivery rung, since a fraction is measured on this
   flow's payload and a flow whose payload is not in the program has nothing to measure. */
void  flow_observe_survival(Flow *f, double frac);
/* The rung this flow's bytes have now reached: FLOW_RUNG_DELIVERED, _ARRIVED or _ESCAPED. A separate entry
   because the observations are made at separate sites that cannot see each other's answers: the delivery where
   the substitution is performed (solver/concolic.c, a source read), the survival fraction at every
   code-execution sink, and the two sink rungs inside the candidate's own class by that class's language.
   Monotone and ordered: it raises `cand_rung`, never lowers it, and refuses a rung whose predecessor this flow
   has not stood on. */
void  flow_observe_rung(Flow *f, int rung);
/* Candidate `f` stands on no rung it can still climb (its search has fired, or it is a probe whose bytes reached
   their write): its ladder goes to zero and the three observers above leave it there (`cand_retired`). Idempotent;
   re-ranks the member. */
void  flow_retire_fitness(Flow *f);
/* A flow's path marks, read at one instant. `assumed_slot` is the decision slot of a fork's sibling arm when that
   arm takes absent application state as present, `env_slot` when it goes against an environment unknown's example
   (decide.c's dec_fork_here), and -1 otherwise; at most one is a slot. `against` is the FlowForcedBy of the sibling's
   own arm where its example contradicts it, FLOW_FORCED_NONE otherwise. `branch` is the question the arm answers. */
typedef enum {
    FLOW_BRANCH_NONE,      /* no decision: a clone for a cut, a drive, an act, a declined request */
    FLOW_BRANCH_EXAMPLE,   /* one an example answers: the arm goes against it */
    FLOW_BRANCH_UNREAD,    /* one no example answers: the arm is the second, beside the page's own run (`path_beside`) */
    FLOW_BRANCH_ORDER      /* which of two events comes first, where nothing fixes it: a visit goes either way */
} FlowBranchKind;
typedef struct { int forced, forced_by, supposed, beside; FlowBranchKind branch; int pinned, peer_driven, peer_pinned, assumed_slot, env_slot; const char *priced_name;
                 int against; }
    FlowPathMarks;
/* The producer that first set a flow's `path_forced`, and for a branch its subject's root class (decide.c's
   decide_note_forced_arm): an attacker source alone, a root with a held precondition, an environment unknown, absent
   application state, a root naming a served value or a minted hole, or no root. FLOW_FORCED_PARKED is a rebuilt path's
   whose recipe states the mark (flow.c's flow_mark_held) and which has not raised it again. */
typedef enum {
    FLOW_FORCED_NONE, FLOW_FORCED_BRANCH_ATTACKER, FLOW_FORCED_BRANCH_HELD, FLOW_FORCED_BRANCH_ENV,
    FLOW_FORCED_BRANCH_ABSENT, FLOW_FORCED_BRANCH_SERVED, FLOW_FORCED_BRANCH_ROOTLESS, FLOW_FORCED_UNSENT_REPLY,
    FLOW_FORCED_DECLINE, FLOW_FORCED_DELIVERY, FLOW_FORCED_PEER, FLOW_FORCED_PARKED,
    FLOW_FORCED_BY_N
} FlowForcedBy;
/* The running flow just took an arm its concrete example contradicts: `path_forced`'s one writer. Idempotent and
   monotone. Not a credit or a charge: a fork is rank-neutral, so it does not bump the frontier generation. `by` is
   the producer; the first one is kept as `forced_by`. */
void  flow_mark_forced_arm(FlowForcedBy by);
/* Whose supposed decision `path_supposed` states. */
enum { FLOW_SUPPOSED_OWN = 1, FLOW_SUPPOSED_PEER = 2 };
/* The running flow just took a decision that raises `path_supposed`'s own bit. */
void  flow_mark_supposed(void);
/* The running flow just took the arm that raises `path_beside`. */
void  flow_mark_beside(void);
/* The producer's name, for a report. */
const char *flow_forced_by_name(FlowForcedBy by);
/* How another instance's flow stood when its act reached this timeline: on a forced arm, on a pin, as a drive.
   `sent` says the act is a message or operation this timeline takes, and not the navigation that made its document. */
typedef struct { int forced, pinned, driven, sent; } FlowPeerMarks;
/* `f` takes another instance's flow's marks: a new timeline of a document that flow's navigation produced
   (before its seed, so its program parks carry them), or the timeline taking that flow's routed delivery or
   operation. The writer of `path_peer_driven` and `path_peer_pinned`, and a writer of `path_forced`
   and `path_supposed`. */
void  flow_take_peer_marks(Flow *f, FlowPeerMarks m);
/* Has this flow's path stood on one? Read at the park, because a parked request is a work item that takes its
   provenance with it: it was built on the path the flow had then. */
int   flow_path_forced(const Flow *f);
/* The next reply register entry's ordinal on `f`'s path, from 1 (solver/pending.h's PEND_ENTRY). */
static inline uint32_t flow_entry_next(Flow *f)
{
    DCHECK(f->pc.entries_pushed < UINT32_MAX, "a path pushed more register entries than an ordinal names");
    return ++f->pc.entries_pushed;
}
/* Both path marks of `f` at one instant: what a fork hands its sibling, read where it takes the blobs. */
FlowPathMarks flow_path_marks(const Flow *f);
/* How many assumptions `f`'s path rests on: its assumed slots. */
int   flow_assumed(const Flow *f);
/* The running flow's decision slot `slot` took absent application state as present against its example
   (decide.c, at a replay). Idempotent per slot, since a fork's sibling holds its own arm's slot from the fork.
   `name` is the subject's root (concolic_root_c), borrowed; a slot met again names what its fork named. */
void  flow_note_assumed_slot(int slot, const char *name);
/* The agent's one copy of a priced decision's name, which a flow's name arrays point at: interned so a fork
   copies pointers, and kept until flow_registry_free. `name` is borrowed and non-NULL. */
const char *flow_priced_name(const char *name);
/* What a priced decision of `f`'s path took: an arm taking absent state as present, or an arm against an environment
   unknown's example. */
typedef enum { FLOW_PRICED_ASSUMED_ARM = 0, FLOW_PRICED_ENV_ARM } FlowPricedKind;
/* The one spelling of a priced decision's kind a record states: `absent-arm`, `environment-arm`. */
const char *flow_priced_token(FlowPricedKind kind);
/* `f`'s priced decisions as one assumption set: entries `token \x1f name` (flow_priced_token's spelling), sorted
   bytewise, each once, `*n` of them; malloc'd, the caller frees each entry and the array; NULL for none. */
char **flow_priced_set(const Flow *f, int *n);
/* The same decisions as a set of the assumption log (solver/assumption_log.h), in the order the path took them. A call
   adds the ones taken since the last. */
int    flow_priced_log(Flow *f);
/* What a priced decision over an order begins its name with (decide.c's dec_priced_name): which of a reply, a timer and a
   frame comes first is decided by no party and differs between two visits of one page, so any order the event loop
   allows is a visit's own, and an attack rests on no condition for it. It is priced, since the example's order is explored
   first. */
#define FLOW_ORDER_NAME "the order of events: "
/* Whether some arm of `f`'s path against an environment unknown's example is more than an order. Amortized O(1). */
int    flow_against_env_chosen(Flow *f);
/* Visits each of `f`'s priced decisions, each slot list in slot order, with its kind and
   name (borrowed, agent-lifetime); answers how many, which equals flow_assumed(f) + flow_against_env(f). */
int   flow_priced_each(const Flow *f, void (*visit)(FlowPricedKind kind, const char *name, void *ud), void *ud);
/* How many decisions `f`'s path took against an environment unknown's example: its env slots. */
int   flow_against_env(const Flow *f);
/* The running flow's decision slot `slot` went against an environment unknown's example (decide.c, at a replay),
   idempotent per slot as flow_note_assumed_slot is, with its name in the same form. */
void  flow_note_env_slot(int slot, const char *name);
/* The running flow's decision vector now ends at slot `c` (decide.c's dec_leave_path): its assumed and env slots
   at or above go. */
void  flow_priced_truncate(int c);
/* The running flow's decision chain now ends at slot `c` (decide.c's dec_leave_path): a replay that left its
   recorded path below the member's birth shares only `c` slots with its parent, so its birth coordinate's
   decision count (Flow::born_dec) is lowered to `c`, and its reply count to the replies the replay has taken. */
void  flow_born_cut(int c);
/* An owned copy of a flow's priced decisions at one instant: its slot lists, names
   interned (flow_priced_name). A search freezes its route's with the path (solve.c's cand_learn_path). */
typedef struct FlowPricedRoute FlowPricedRoute;
FlowPricedRoute *flow_priced_freeze(const Flow *f);
void  flow_priced_route_free(FlowPricedRoute *r);
/* The counts flow_assumed and flow_against_env answer of the flow `r` was frozen off, at the freeze. */
int   flow_priced_route_assumed(const FlowPricedRoute *r);
int   flow_priced_route_env(const FlowPricedRoute *r);
/* `f`, a candidate just born on route `r` (borrowed) from the baseline or as an arm of a snapshot on the route's
   history, takes the route's priced decisions it does not hold, so it ranks as a fork of the route's flow would.
   Its replay re-meets them without counting them again (flow_note_assumed_slot). */
void  flow_priced_take_route(Flow *f, const FlowPricedRoute *r);
/* The running flow just determined a source's value on an arm no example confirmed: `path_pinned`'s one writer,
   idempotent and monotone. Called where decide.c's pin determined a value on an arm decide_note_forced_arm
   marked or decide_real_arm answered REAL_ARM_UNOBSERVED for, where a witness verification delivers a pinned
   value (concolic_deliver), and where a string domain's proposal is filed (concolic_propose_step). Outside a
   candidate's run, whose requests no record files, each caller files what it chose in the constraint store,
   which a sighting's witness reads (endpoint.c asserts it). */
void  flow_mark_pinned_value(void);
/* Has this flow determined a value on such an arm? Read at the park, beside flow_path_forced and for its reason. */
int   flow_path_pinned(const Flow *f);
/* Did another instance's flow's pin, held in that instance's store, reach this timeline? */
int   flow_path_peer_pinned(const Flow *f);
/* How many drives of `orphan_chain` this flow's path has called. A rebuilt drive waits for its first call where its parked path
   made it, and what it re-executes before that is the page's own run. */
int   flow_drives_called(const Flow *f);
/* Is this flow this tool's own act: a drive of a function the page never called (flow_drives_called), a modelled user act
   (`user_acts_n`: a scroll or a close request), a candidate session re-running the document with a payload this
   engine chose (`cand_src`, an @S sink candidate or a witness verification), or a timeline that took a delivery
   from such a flow (`path_peer_driven`)? All four are inherited by every fork. Read at the park and at every act, beside
   flow_path_forced: what such a flow requests is this tool's act, so its drive mark (solver/engine.h's
   PENDING_DRIVEN_*) reads `driven` and it never fires as the page's. */
int   flow_path_driven(const Flow *f);
/* The grading half of the same fact: did a drive of uncalled code, a victim act this tool performed, a candidate
   run or a delivery from one stand on this path? An attacker's own act (flow_attacker_act_push) is excluded: it
   makes a later request the tool's at egress but not a victim's ask. */
int   flow_path_victim_driven(const Flow *f);
/* Do the attacker's own acts stand on this path and nothing else that drives it? */
int   flow_attacker_acts_only(const Flow *f);
/* Does a victim act this tool performed stand on this flow's path: a modelled user act, or a drive member whose
   body runs as the listener of an act a person performs (a click, typing, a drop)? A message act is not one: the
   attacker's page posts it (HTML §9.3.3 "Posting messages"). A subset of flow_path_driven; a timeline that took a
   delivery from a driven peer reads 0, since the peer's acts are held in its own instance. */
int   flow_path_victim_act(const Flow *f);
/* Charge the running flow for the work a step just burned, in units of work (the reward's currency), after
   the step and by the scheduler alone, which holds both ends of the interval. Never a step count (see `work`).
   All of `us` is service: to the member's turn, its family's work, and the site it stands at, less what the step
   banked mid-step to sites it moved off and to act sites. `compile` is the part of `us` that was a compile's
   (JS_FlowCompileWorkLife's rise over the step, asserted within `us`), left out of the path's coordinate, and
   `composed` the part that composed the member's delivery (engine.c's engine_compose_delivery), left out too.
   `frameless` is the rest of `us` that ran with no page frame standing (JS_FlowFramelessWorkLife's rise less
   `composed`), what the step banked to act sites included, left out of the stand's clock.
   A step a rebuilt member begins below its recorded coordinate (`resume_pc.path_work`) is re-execution: it moves
   the path's counters and charges no account or site, counted apart (flow_prefix_work_lifetime). Answers whether
   the step was charged. */
int   flow_age_running(int64_t us, int64_t retired, int64_t compile, int64_t composed, int64_t frameless);
/* Lifetime: the work of re-execution steps below a rebuilt member's recorded coordinate, charged to nothing, and
   its share run standing at compile sites. */
int64_t flow_prefix_work_lifetime(void);
int64_t flow_prefix_compile_site_work_lifetime(void);
/* Lifetime: the work charged to code sites, which is all work charged, and its compile, frameless and act-banked
   shares (flow_age_running). */
int64_t flow_site_work_lifetime(void);
int64_t flow_compile_work_lifetime(void);
/* Lifetime: the work charged to compile sites (FLOW_SITE_COMPILE), every row compile's work among it. */
int64_t flow_compile_site_work_lifetime(void);
int64_t flow_frameless_work_lifetime(void);
/* Charges the running flow's share of the thread, and no account or coordinate of the flow, with `units` of work its
   path does not retire: what a search for code to drive read in one activation (engine.c's engine_orphan_take), and a
   fork. The shares are of the thread, which both hold. */
void flow_share_spent(int64_t units);
/* What the shares were charged together but for replays, over the process. */
int64_t flow_share_new_work(void);
int64_t flow_charged_work_lifetime(void);
/* Charge the running flow's site, mid-step, for the `us` units its step ran from there before the member moves to
   another site (a fork stands it at the decision). flow_age_running charges the step's remainder to the site the
   member stands at when the step ends; the aging halves are charged there whole. */
void  flow_site_bank_running(int64_t us);
/* A turn is one pull of the code site its member was dispatched at (docs/scheduler-policy.md): from flow_pull_begin,
   called at the dispatch, what the member runs is charged to that site and to none it passes, until flow_pull_end or
   until another member is switched in. */
void  flow_pull_begin(void);
void  flow_pull_end(void);

/* The forked sibling takes over its parent's account: both rank terms at the instant of the branch, and the fork
   edge that sends the work the arm burns to its family. Without it an arm would read zero reward and
   the full never-run bonus and outrank every flow that ever had a turn. Called by the fork only; a
   from-baseline flow (the first flow, a candidate session, a cold resume) keeps the constructor's zeros. Asserts
   the fork is rank-neutral (reasoning at the definition). `at_branch` is the parent's path marks read where the
   fork took the sibling's decision and pin blobs. */
void  flow_fork_inherit(Flow *sib, const Flow *parent, FlowPathMarks at_branch);

/* Release a flow the scheduler is not switched into: the one teardown for a frontier member, and the primitive
 * the partial self-park to the cold tier needs. It removes the flow and returns its RAM: its suspended frames,
 * heap COW delta, DOM head and reference on the frozen chain, decision and pin blobs, chunk bodies, queued jobs
 * and owed replies. Everything is released as parked state: the delta's head is freed rather than unapplied,
 * and only what the release frees is walked out of the live heap and document (cow_delta_release /
 * dom_base_release), so the flow holding the thread is undisturbed. Switch the flow out first; both halves
 * assert it. It is the only teardown, so a field added to `Flow` has one place to learn about it, and
 * flow_remove asserts it did. */
void  flow_release(JSContext *ctx, Flow *f);
/* The first half of flow_release, run alone by the pager's sale between flow_sale_begin and flow_sale_end:
   everything a park record does not read (FlowParkReads names what it does). It takes a flow that is not
   cold out of the order's index or the host-owed list. flow_release then frees the remainder. Asserts the flow
   is not switched in and not released twice. */
void  flow_release_bulk(JSContext *ctx, Flow *f);
/* An orphan take the flow rests inside ends unfinished; its next ask, if it has one, walks again. The take's reach
   holds raw marks over the flow's world, so this comes before anything of that world is released: at the head of
   flow_release_bulk, and of a sale's hand-backs, which release the register's records ahead of the bulk. */
void  flow_orphan_walk_end(JSContext *ctx, Flow *f);
/* Asked where a member that is not running has its register or its queues written. */
#define DCHECK_NO_TAKE(f)                                                                                      \
    DCHECKF((f)->orphan_walk == NULL,                                                                          \
            "world %s.%u is written while it rests inside an orphan take, whose reach holds raw marks over what " \
            "the write releases; end the take first (flow_orphan_walk_end)", world_doc_name((f)->world.doc),    \
            (unsigned)(f)->world.serial)
/* A sale (the pager's, engine.c): `f` stays a registry member as a cold-resident stub (`cold`). Begin takes it
   out of the order's index or the host-owed list and marks it; the caller then builds its stand-in register and
   runs flow_release_bulk, which for a stub also gives back its queued jobs and a drive's function (the drive is
   left waiting for its body, as a rebuilt one is); end gives back the program rows and the references on its
   history's snapshots, installs `stand_ins` (owned) as its register and asserts the order key is the one begin
   read. One sale at a time, asserted. flow_release frees a stub's remainder like any member's.
   A stub the sale wrote (`sold`, set before begin) is on the written list with its host-owed mark kept, and
   keeps what its restore reads and the bytes do not hold: its delta's frozen chain, its DOM base, its pin blob,
   its program rows and cursor, and its snapshot references. The end puts a written stub that is not host-owed, and
   every unwritten stub, in the order's index, in a stub class, under the key begin read. */
/* `funded` states whether the sale holds the block its allocations come from (engine.c's SALE_STEP). */
void  flow_sale_begin(Flow *f, bool funded);
void  flow_sale_end(Flow *f, JSValue stand_ins);
/* The flow.c halves of a written stub's restore: begin takes it out of the order's index before engine.c reads
   its bulk back, and end makes it resident again, off the written list and back in the index in a resident
   class (it was picked, so it is not host-owed), with its rank unmoved. */
void  flow_restore_begin(Flow *f);
void  flow_restore_end(Flow *f);
/* The flow.c halves of an unwritten stub's rebuild at its pick (engine.c's engine_sale_rebuild): begin takes it out
   of the order's index, makes it resident with every path-derived field at a from-baseline member's value and its
   account, world and recipe kept, and arms its replay with the counters its path had reached; end puts it back in
   the index in a resident class with its rank unmoved. The caller installs the replay between the two. */
void  flow_rebuild_begin(Flow *f);
void  flow_rebuild_end(Flow *f);
/* Unwritten stubs rebuilt within the session. Lifetime. */
long  flow_rebuilt_count(void);
/* A replaying member a resumed residue named, entered as an unwritten stub: `started` on its recorded chain, no pin
   blob, its parked path counters in `pc`, not yet seeded. Its pick rebuilds it (flow_rebuild_begin), so the value
   order decides when its replay starts, as for a sold member. */
void  flow_resume_stub(Flow *f);
/* Members flow_resume_stub entered, and those of them a pick has rebuilt. Lifetime. */
long  flow_resume_stub_count(void);
long  flow_resume_stub_rebuilt_count(void);
/* A restoring member a resumed residue named, entered as a stub holding its kept records (`restore`), its register
   and its parked decision state: cold-resident in a stub class, host-owed when its record says so.
   begin and end bracket cold.c's install of those records: begin makes it resident with its index state kept
   apart, end puts it back in the index unless it is host-owed. */
void  flow_restore_stub(Flow *f);
void  flow_restore_stub_begin(Flow *f);
void  flow_restore_stub_end(Flow *f);
/* Members flow_restore_stub entered, and those of them an install made resident. Lifetime. */
long  flow_restore_stub_count(void);
long  flow_restore_stub_installed_count(void);
/* The paid credits made by members a restore read back (Flow::restored), and their value in `*value`. Lifetime. */
int64_t flow_credit_restored(double *value);
/* The paid credits made by members a rebuild returned (Flow::rebuilt), and their value in `*value`. Lifetime. */
int64_t flow_credit_rebuilt(double *value);
/* Gives resident member `f`, which holds none, delta `d` (a CowDelta), pinned (cow.h's cow_delta_pin): a resident
   member's chain is one a switch-in may apply, so flow.c pins it while the member is resident (flow_sale_begin
   unpins it, flow_restore_end pins it again, flow_release_bulk unpins it before the release). */
void  flow_delta_attach(Flow *f, void *d);
/* Frees a written member's bytes, in memory or on the disk tier, and the graph's anchors. */
void  flow_sold_free(JSContext *ctx, FlowSold *s);
/* The written stub lowest in the order (flow_order_cmp), other than `keep`, whose chain holds a segment no pin
   reaches with its entries here (cow.h's cow_chain_spillable): the one whose chain the pager moves to the disk tier
   first (engine.c's engine_chain_spill), read off the pager's chain index (flow.c's flow_sx_* banner), which sets
   aside each stub it answers whose chain holds none, until cow.c wakes it; NULL when none stands. Not inside a sale.
   Counted: the asks, the stubs set aside and woken (lifetime), and in a dev build the asks compared with a walk of
   the written list (zero in release). */
Flow *flow_sold_chain_least(const Flow *keep);
int64_t flow_chain_pick_asks(void);
int64_t flow_chain_pick_slept(void);
int64_t flow_chain_pick_woken(void);
int64_t flow_chain_pick_oracle_asks(void);
/* The written stub lowest in the order (flow_order_cmp), other than `keep`, whose bytes are here: the one whose
   write the pager moves to the disk tier first (engine.c's engine_reclaim_tail), read off the pager's index (flow.c's
   flow_sx_* banner); NULL when none stands. Not inside a sale. flow_sold_spilled is told when a stub's bytes have
   moved (its `spill_key` set), and takes it out of that index. Counted for the census: the asks, the written stubs
   they read, the families they read off the index, the most written stubs standing at one ask (lifetime, and a
   high-water mark), and in a dev build the asks compared with a walk of the written list (zero in release). */
Flow *flow_sold_least_resident(const Flow *keep);
/* The written stub lowest in the order, other than `keep`, whose bytes are on the disk tier, read off the pager's
   SX_SHED index: with the one flow_sold_least_resident answers where the disk tier refused its bytes, the RAM
   floor sheds the lower one's snapshot first (engine.c's engine_reclaim_tail). NULL when none stands. Not inside a
   sale; a restore's stub is in no index. */
Flow *flow_sold_shed_least(const Flow *keep);
/* Sheds written stub `f`'s snapshot, which its recipe rebuilds: its bytes wherever they are and its graph, its
   frozen chains, DOM base and pin blob go, and it stands on as an unwritten stub that its pick rebuilds from the
   baseline (engine_sale_rebuild), in the order where it stood, owing nothing a wake answers. The caller holds the
   release scope the frees run in. */
void  flow_sold_shed(JSContext *ctx, Flow *f);
long  flow_snaps_shed(void);
/* Whether member `a` stands below member `b` in the order (flow_order_cmp). */
int   flow_ranks_below(const Flow *a, const Flow *b);
void  flow_sold_spilled(Flow *f);
int64_t flow_sold_pick_asks(void);
int64_t flow_sold_pick_reads(void);
int64_t flow_sold_pick_families(void);
int64_t flow_sold_pick_standing_max(void);
int64_t flow_sold_pick_oracle_asks(void);
int   flow_cold(const Flow *f);
/* The stubs standing, and the stubs that have left the registry (flow_remove): every member ever sold is one or
   the other. */
int   flow_cold_count(void);
int64_t flow_cold_departed(void);
/* A sibling's assembly: begin takes the just-added flow out of the order's index, so no sale can pick it while the
   fork writes its fields with the refusal edge armed; end puts it in once it is complete, and dates it and the
   `parent` it was forked from at the fork (FlowBirth). One at a time, asserted.
   flow_assembling answers how many stand between the two (0 or 1). */
void  flow_assembly_begin(Flow *f);
void  flow_assembly_end(Flow *f, Flow *parent);
int   flow_assembling(void);
/* Does `f` read, for a park record, as it did when its bulk was released? Defined in dev builds, where the
   snapshot is kept; named only inside DCHECK conditions. */
int flow_park_reads_unchanged(const Flow *f);

/* Remove + free a flow whose state has already been released. Asserts what flow_release owes it. */
void  flow_remove(JSContext *ctx, Flow *f);

int   flow_count(void);
/* Is this pointer still a member of the frontier? By address, in constant time, and pure, so a DCHECK may ask it. A Flow* is held across a return
   to the host (engine.c's g_sess_cur) and across a switch-out, and a removed flow is freed. */
int   flow_is_member(const Flow *f);
/* The i'th flow in registry order, or NULL past the end — a walk over the frontier's members, which is what a
   register living on the flows needs. flow_best answers which one to run; this answers who exists. */
Flow *flow_at(int i);
/* How many COW entries name `v` across every member's delta and the running one, each shared segment once
   (cow_entries_naming_over), and how many written stubs' graphs anchor it: the references the frontier's deltas
   hold. A written stub's head is in its bytes, whose anchors are its references; another stub holds none. */
int   flow_cow_entries_naming(JSValueConst v);

/* How many unstarted programs the whole frontier holds for the realm whose serial is `realm`: rows whose
 * `dyn_realm` is it, summed over every member. A row keeps nothing alive, so core/frame/navigable.c asserts this
 * is zero at the moment a realm dies. A started row is the flow's history, not a queued task (HTML §7.5.10 step 5
 * removes only tasks not yet run), and is never compiled again. Pure (no allocation, no JS value, no reference),
 * because the realm-teardown hook runs inside a collection. */
int   flow_frontier_programs_unstarted_in_realm(uint64_t realm);

/* How many programs of one document one flow has queued and not started. Per flow because HTML §7.5.10
 * "Destroying documents" runs once per timeline over its own delta, and another flow's rows for that document
 * belong to a document that still exists there. Unstarted because step 5 removes tasks "without running those
 * tasks"; a compiled row may hold a suspended continuation, which is the flow's own state. `last_compiled` is
 * the line between them. Pure, so a DCHECK may ask it. */
int   flow_programs_unstarted_for_document(const Flow *f, uint32_t doc);
/* Whether row `k` of `f` is one that count counts for its own document: at or past the cursor and past the last
   started row. The one spelling of "unstarted", for a caller that asks more of the row than its document. */
int   flow_row_unstarted(const Flow *f, int k);

/* HTML §7.5.10 "Destroying documents" step 5, "Remove any tasks whose document is document from any task queue
 * (without running those tasks)", on the queue JS_DropJobsForContext cannot see: a document's scripts are rows
 * of the running flow's program sequence, and a row is a task (§8.1.4.4 "Calling scripts" runs it; §4.12.1.1
 * "Processing model" queues it). Returns how many rows went, which the count above answered just before.
 * The running flow's rows only, since another timeline has not destroyed the document. `script_i` and
 * `last_compiled` are unaffected (see the note in the body). The
 * pending register needs no repair, since entries name rows by `dyn_id`; the walk drops the entries whose rows
 * go (HTML §7.5.11 "Aborting a document load" step 2's "Cancel any instances of the fetch algorithm in the
 * context of document"). Not pure: it frees rows and mutates the register, so never call it inside a
 * collection or a DCHECK. */
int   flow_programs_remove_for_document(Flow *f, uint32_t doc);

/* How many fetches `f`'s register holds that were issued in the context of `doc`: every park but a document
 * script's (which names its row) and a host request (which is not a fetch). Side-effect-free, so a DCHECK may
 * ask it. */
int   flow_fetches_for_document(const Flow *f, uint32_t doc);

/* HTML §7.5.11 "Aborting a document load" step 2, "Cancel any instances of the fetch algorithm in the context
 * of document, discarding any tasks queued for them, and discarding any further data received from the network
 * for them", for one timeline: the document's unstarted program rows go (flow_programs_remove_for_document) and
 * so does every register entry flow_fetches_for_document counts. The running flow's state only, for the reason
 * the removal above gives. Not pure. */
void  flow_abort_document_load(Flow *f, uint32_t doc);

/* The bytes `f`'s program table holds itself: every column at its capacity, and the address and token strings
 * its rows copy. The bodies are shared (dyn_body.h) and counted once for the instance, not here; a table or paid
 * list several members share is counted at the first of them a census reaches after flow_shares_census_begin. */
size_t flow_rows_bytes(const Flow *f);
void  flow_shares_census_begin(void);
/* `f` holds one reference on `b`, a parser-executed classic script's body it compiled, until it is released. */
void  flow_hold_nested_body(Flow *f, DynBody *b);
/* `sib`, which holds no rows, takes `parent`'s program table as a shared one (a fork's arm). */
void  flow_rows_share(Flow *sib, Flow *parent);
/* Gives `f` columns of its own before it writes its program table: a copy of a shared table's rows (each body
   referenced, each address and token copied), or nothing where it owns them already. */
void  flow_rows_own(Flow *f);
/* Room for one more row in the program table `f` owns (after flow_rows_own): every column at twice its capacity,
   allocated before any is published. */
void  flow_rows_room(Flow *f);

/* What a member holds by itself in the C heap, in c_alloc_live's unit (solver/c_alloc.h's c_alloc_block): its
 * Flow, its agents' array, its fork-tree node while it owns one (with the node's code-site ledger), its paid
 * identities, its candidate's strings and target key, its program table (every column and its rows' address and
 * token strings) and its other arrays and the strings they own. Added to `acc`. Allocates nothing; a node whose
 * owner departed is no member's and is not counted. */
/* Flow::born's values. */
enum { FLOW_BORN_ARRIVAL = 0, FLOW_BORN_IN_PROGRAMS, FLOW_BORN_AFTER_PROGRAMS, FLOW_BORN_N };
/* The members' own blocks by what they hold; `tables` counts the distinct program tables among them and
   `table_holders` the members holding a row, `paid_lists` the distinct paid lists and `paid_holders` the members
   holding one. */
typedef struct FlowOwnedBytes {
    size_t flow, agents, acct, paid, cand, rows, other;
    long tables, table_holders, paid_lists, paid_holders;
} FlowOwnedBytes;
void flow_owned_add(const Flow *f, FlowOwnedBytes *acc);

/* Which row of `f`'s sequence is called `id`, or -1 when this flow holds none (see `dyn_id`). Pure, so it may
 * stand in a DCHECK, and it asserts nothing itself: each of its three callers (the two halves of a document
 * script's delivery and §7.5.10's removal walk) says what its own -1 means. */
int   flow_dyn_row_by_id(const Flow *f, uint64_t id);

#endif
