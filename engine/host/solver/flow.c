/* Flow registry and WFQ (flow.h). The registry also owns the teardown of a flow that never finished: the fields are
 * declared in flow.h, so their destructors belong where a Flow is freed, rather than in a scheduler that must
 * remember to sweep the survivors before the registry goes down. */
#include "solver/flow.h"
#include "solver/reply_body.h"   /* the open body sources released at teardown */
#include "solver/reply_record.h" /* a flow's reply trail, and the store released at teardown */
#include "solver/reply_bytes.h"  /* the reply body store, released beside it */
#include "solver/reply_value.h"  /* …and the replies held by what the zone stated */
#include "solver/engine.h"     /* ENGINE_QUANTUM_WORK: the scheduler's slice is this file's service quantum */
#include "solver/cow.h"        /* a survivor's heap COW delta */
#include "solver/dom_cow.h"    /* …and its DOM delta head + shared base segment */
#include "solver/decide.h"     /* …and its suspended decision vector */
#include "solver/assumption_log.h"   /* what a path assumed, as the surface states it */
#include "solver/concolic.h"   /* …and its suspended path constraint */
#include "solver/cold.h"       /* …and the park document written out of all of them */
#include "solver/dom_seal.h"   /* …and the seal's names for the document's nodes */
#include "solver/reclaim.h"   /* the engine's own allocations ask for a flow back before they fail */
#include "solver/world.h"    /* …and whether two sending timelines it committed to can both be true */
#include "solver/source_cut.h" /* …and the time-travel points its history holds */
#include "solver/pick_ledger.h" /* the observer told when a code site is first served */
#include "solver/act_replay.h" /* where a path performed the person's acts, released with it */
#include "solver/pending.h"   /* a host-owed member's register, read at a wake */
#include "solver/c_alloc.h"   /* a member's own blocks and the largest block the census asks */
#include "solver/buckets.h"   /* the ledgers' and the identities' paged chained tables */
#include "solver/paged.h"     /* the registry's pages */
#include "solver/delivery_compose.h" /* the delivery a member composes, its census and teardown */
#include "core/events/listener_act.h" /* a listener act walk released at teardown */
#include "core/layout/layout_job.h"   /* a kept layout freed at a write and at teardown */
#include "check.h"
#include <stdlib.h>
#include <math.h>      /* INFINITY: the `nmax` of a treap subtree holding no never-dispatched member */
#include <string.h>    /* memset */

/* The registry: member `i` is FLOW_AT(i), held in a Paged array of pointers (solver/paged.h), so admitting a member
   asks the allocator for at most a page at every frontier size, never one block the frontier's size, which at the
   RAM floor only new address space could answer. */
static Paged g_flow_reg = PAGED_INIT(Flow *, reclaim_calloc);
#define FLOW_AT(i) (*(Flow **)paged_at(&g_flow_reg, (size_t)(i)))
static int g_flows_n = 0;
static long g_rank_changes = 0;   /* the rank-change event counted for the life of the instance, commensurable
                                     with the scan counters, which nothing resets either (see
                                     frontier_rank_changed for why the generation number is not) */
static unsigned g_gen = 0;   /* bumped whenever the frontier's membership changes (add/remove) — lets the
                                value-yield recompute the rival only on a change, never per-opcode */
/* Every row ever appended to any flow's commitment ledger for the life of this frontier: a lifetime counter, kept
   here rather than on a Flow because a sum over the standing members is a gauge that falls when a receiver departs,
   and the question is what flows that have gone wrote. Declared at the top because flow_registry_free, which resets
   it beside the ask census it is read against, stands above the ledger's block. flow.h has the three states it
   separates; flow_world_commit_push is its one raise. */
static long g_world_commit_rows;
/* Every switch-in this instance has made (a slice that keeps the switched-in member is none; `Flow.picks` says
   which counter answers slices): a lifetime counter, kept here because `Flow.picks` is a gauge once a member
   departs (its number leaves with it). The pair separates "each dispatch reached a fresh member" from "dispatches
   land on members that already had one". Not reset by flow_registry_init, for `g_rank_changes`' reason: a ratio of
   one lifetime to a lifetime that restarted is about no run. Cross-checkable: flow_credit_pick has one caller and
   engine.c raises `g_switches` beside it, so this equals the result document's `_switches`. */
static int64_t g_picks_total = 0;
/* Members first dispatched while resting on a priced decision, and while resting on an assumption: lifetime. */
static int64_t g_priced_first_picks = 0, g_assumed_first_picks = 0;
/* Dispatches of an observed-class member: lifetime, raised beside `g_picks_total`. */
static int64_t g_observed_picks_total = 0;
/* The half of that total the frontier no longer holds, which makes the total a partition: the members' gauge sum
   plus this equals `g_picks_total`, asserted at the end of flow_wfq_census and published as `picksDeparted`
   (`WfqCensus.picks_departed`), so flow.h's reading `(picks_lifetime - picks_live) / departures` is checked rather
   than assumed. Raised at flow_remove, two lines from the departure count by necessity (the departure is counted
   after `free(f)` and this reads `f->picks`); an early return between them fires the identity. Not reset by
   flow_registry_init: the drain through flow_remove credits every member, so the identity reads `0 + total ==
   total` at the next init. It decides nothing: flow_weight does not read it and no fork carries it
   (flow_fork_inherit asserts a newborn arm's `picks` is 0). */
static int64_t g_picks_departed = 0;
/* How many of those dispatches reached a member whose JavaScript execution context stack was empty: the lifetime
   half of the census's `mem_unframed`, which as a gauge cannot answer it (a member dispatched unframed that then
   framed itself, or departed, has left the gauge). Raised in flow_credit_pick in the same block as `g_picks_total`,
   so the containment asserted at flow_wfq_census holds by construction rather than by a numerator raised at a
   selector over a denominator raised at a switch. Asked through flow_stack_empty, the predicate the census's arms
   use (HTML §8.1.4.4 "Calling scripts"' clean up after running script step 3), so one edit reaches numerator and
   population together. Not reset by flow_registry_init. It decides nothing and moves no rank: a count of dispatches
   a population did not receive is the numerator a watchdog would be built from, and none may be. */
static int64_t g_unframed_picks_total = 0;
/* The subset of those that reached a member the census's ready arm counts (`!flow_host_owed && flow_stack_empty &&
   flow_job_pending > 0`), which makes `unframed_picks_lifetime` a measurement of the job backlog rather than a
   bound. Raised inside the superset's `if`, so the containment holds by construction and flow_job_pending's property
   read is paid once per unframed dispatch. flow.h's identity `jobs_ready == (jobs / members) * mem_unframed` holds
   only for a frontier that has run no job (a fork byte-copies its parent's queue) and fails after the first, which
   is why this row exists. It decides nothing, under the same ban. */
static int64_t g_ready_picks_total = 0;
/* The one clock both of a flow's task carriers are stamped from, which lets flow_step choose between them without a
   preference. HTML §8.1.7.1 "Definitions" partitions work by source ("For each event loop, every task source must
   be associated with a specific task queue"), while a flow's arrays partition it by carrier, a program (`dyn`) or a
   queued C callback (`jobs`); core/timing/task_source.h states the cost and one repair. Arrival order is the other:
   within one source arrival order is queue order, so a source on two carriers is ordered exactly over arrival, and
   one clock discharges §8.1.7.1 for every source, including ones no producer has written yet. It also makes
   non-starvation structural: HTML §8.1.7.3 "Processing model" step 2.1 leaves the queue choice
   "implementation-defined", and §8.1.7.1's example bounds that freedom ("keeping the interface responsive but not
   starving other task queues"). A fixed arm order starves when the arm above is fed by a set the page extends,
   while an item's stamp never changes and the items older than it are finite and fixed at its birth: an order, not
   a budget. It starts past
   FLOW_WORK_SEQ_AHEAD, so 0 (`dyn_id`'s default) names no item. It is not parked: the cold tier stores a recipe
   and replays, so a resumed flow's rows and callbacks are rebuilt and restamped together. */
static uint64_t g_work_seq = FLOW_WORK_SEQ_AHEAD + 1;

uint64_t flow_work_seq_next(void) {
    /* The stamp is carried as a JS number on the job record, so it is only a name while it round-trips: past 2^53
       two items would be ordered by a number that is neither one's arrival. A DCHECK, since it is this engine's own
       arithmetic. */
    DCHECK(g_work_seq < 9007199254740992ull,
           "this instance has queued more work items than a JS number names exactly — the stamp is stored on "
           "the job record as a number and read back to order it against a program row, so past this point two "
           "items compare by a value that is neither one's arrival");
    return g_work_seq++;
}

void flow_work_seq_past(uint64_t stamp) {
    DCHECK(stamp < 9007199254740992ull, "a restored stamp is past what a JS number names exactly");
    if (g_work_seq <= stamp) g_work_seq = stamp + 1;
}
/* Every member this instance has ever admitted to the frontier and every one it has let go: lifetime counters that
 * say whether the order is deciding anything. `g_rank_changes` is not this count: frontier_rank_changed is called
 * at the clock write (frontier_vt_serve), the fitness observations (flow_observe_replay/_survival/_rung), a site's
 * repricing and a member's move between sites (flow_age_running, flow_stand_at), the host-owed transitions (flow_set_host_owed, flow_clear_host_owed,
 * flow_wake_owed_holding), the arrival (flow_new) and the departure (flow_remove), and only the last two change
 * membership; on a page that emits nothing and never moves the clock it happens to track arrivals closely, which
 * is the agreement that never gets checked.
 *
 * `arrivals / picksLifetime` is how many members are minted per dispatch. Below 1 the frontier is draining and the
 * order decides who is served first, which is what flow_weight's terms argue about; above 1 the served prefix is a
 * vanishing fraction of a growing set, and separating two members of the untouched remainder reorders something
 * nothing consumes. It is not a bound and licenses none: it says which reading a `neverPickedAtTop` plateau has.
 * `members / picksLifetime` is a gauge over a counter, a holding ratio that cannot be differenced into a rate.
 * Before calling an ordering defect, read `picksLifetime` beside `neverPicked` (a fork factor fills a frontier no
 * thread has reached) and `starvedPicksIdle` against `picksLifetime`, the one instrument that asks whether a pick
 * passed over a member; `neverPickedGap` 0 means the best never-picked member stands at the top. An ordering defect
 * is repaired by a term and a throughput one by finding where a turn goes.
 *
 * The order is asked once per step and about twice per fork (the rival cache's key is a disjunction of the
 * generation and the incumbent; `rivalMissGen`, `rivalMissCur` and `rivalMissBoth` in solver/engine.h partition
 * `scanRivalRuns`), and those runnable asks go through the order's index (the flow_ix_* banner), which weighs the
 * members whose bound reaches its answer rather than the frontier. A diff here changes what an ask costs, never what
 * it answers; capping a fork site or shedding an arm would answer a different question.
 *
 * `arrivals - departures == members` is a conservation identity asserted in flow_wfq_census and checkable on the
 * published document; it is exact because each counter has one writer (flow_new appends the only member the
 * registry gains, and flow_remove's swap-remove is the only decrement of `g_flows_n`). Not reset by
 * flow_registry_init: flow_registry_free drains the frontier through flow_release (`while (g_flows_n)`),
 * flow_remove's one caller, so the identity reads 0 == 0 at the next init, which is asserted there and catches a
 * second registry raised over a live frontier. */
static int64_t g_arrivals = 0;
static int64_t g_departures = 0;
/* The departure cause that had no counter. `flow_remove` is the one line a member leaves the frontier on and
   `flow_release` its one caller, so every departure is a flow that completed (engine.c's flow_finish, crediting
   `finished`), one retired or shed, or the drain in flow_registry_free below, counted here, and the causes
   partition `g_departures` (asserted at engine_frontier_census). A sold member stays (flow_sale_begin) and leaves
   by this drain. A member counted here is one
   the frontier still held when its registry went down. Counted at the release rather than from `g_flows_n` before
   the loop, because a release announces a world death to this instance's peers (the end of flow_release), as
   `g_departures` is raised on the line that removes. */
static int64_t g_departures_teardown = 0;
static Flow *g_running = NULL;   /* the flow currently holding the worker (the scheduler sets it) */
static const Flow *g_pull_of;    /* the flow whose turn is a pull (flow_pull_begin), NULL outside one, */
static struct FlowCodeSite *g_pull_at;  /* and the code site it was dispatched at, which its family's ledger keeps */
/* The written stubs (flow.h's `sold`), each standing until its pick restores it or the registry releases it. */
static Flow *g_rest_head;
static size_t g_holds_n;   /* entries in the written stubs' record index (FlowHold, below) */
/* How many times the thread changed hands (flow_set_running), for the life of the process: never reset, so two
   readings that agree name one tenure of one flow and not two tenures of it with another flow's between. */
static uint64_t g_running_switches = 0;

/* The fork tree, which the aging term is about, and the one thing in this file that is not a property of a single
 * flow. The term demotes "a monopolizer that spends work without emitting", and a fork chain is one monopolizer
 * wearing N names: quickjs.c's step_length_unknown walk forks a "stop at n" arm at every position, each arm runs the
 * rest of the document and finishes, and charging only the arm would leave the walker's family unaged. So a
 * departing flow hands its service to the flow that forked it, hierarchical fair share's rule (a group is charged
 * for everything below it, or any member sheds its debt by splitting); flow_weight is unchanged, only what `work`
 * accumulates. A node rather than a `Flow *` parent, because an arm can outlive its parent: the node is refcounted by
 * its owning flow and by every live child's `up`, so the ancestry is addressable exactly as long as something below
 * it can be charged. `owner == NULL` is a flow that left the frontier: a charge walks past it to the nearest live
 * ancestor and compresses the run it walked (union-find's find), so a deep dead ancestry is paid for once. */
typedef struct FlowCodeSite FlowCodeSite;

BUCKETS_DEFINE(FlowCodeBuckets, FlowCodeSite, reclaim_calloc)
BUCKETS_DEFINE(FlowSiteBuckets, FlowSite, reclaim_calloc)
/* A family table's own blocks in c_alloc_block's unit, for the owner census. */
#define FLOW_BUCKETS_BLOCKS(Name)                                                                               \
    static size_t Name##_blocks(const Name *b) { return b->cap ? paged_blocks(&b->heads) : 0; }
FLOW_BUCKETS_BLOCKS(FlowCodeBuckets)
FLOW_BUCKETS_BLOCKS(FlowSiteBuckets)

/* A code identity (`kind`, `key`) across every family's ledger: the one node each family's code site of that identity
   names, so the census counts distinct identities over the frontier by a stamp on it, and the identities a class
   stands at are counted as classes are minted and freed. Held in one chained table of paged heads, minted with the
   first code site naming it and freed with the last. */
typedef struct FlowCodeId FlowCodeId;
struct FlowCodeId {
    FlowCodeId *hnext;      /* its chain in `g_code_ids` */
    int kind;
    uint64_t key;
    long sites;             /* code sites naming it */
    long classes;           /* standing classes over those code sites */
    /* The census generation that last counted it over all members and over the never-dispatched ones. */
    unsigned census_all, census_never;
};
BUCKETS_DEFINE(FlowCodeIdBuckets, FlowCodeId, reclaim_calloc)
static FlowCodeIdBuckets g_code_ids;
static size_t g_code_ids_n;
/* The standing classes minted and not yet freed, and the identities at least one of them stands at: the census's
   `all_sites` and `all_codes`, kept where a class is minted (flow_site_of) and freed (flow_site_leave). */
static long g_sites_live, g_code_ids_standing;

/* A family's node in one of the order's heaps over families (the fam_* banner). It carries no copy of its key: a
   family's key is read off its site heap's root and its coordinate. */
typedef struct FamNode {
    struct FamNode *l, *r, *up;
    int s;                    /* the null-path length */
} FamNode;
#define FAM_K (3 * FLOW_SHARES_N + 3)               /* the heaps a family can stand in; the fam_* banner names them */

typedef struct FlowAcct {
    Flow *owner;              /* the flow this node accounts for; NULL once it has left the frontier */
    /* The node of the flow this one was forked from; NULL for a from-baseline flow. Nothing charges through it and
     * nothing ranks by it: it is read by acct_unref, acct_compress_dead, three preconditions, the fan count in
     * flow_wfq_census, and the one-level branch derivation in flow_acct_edge. The third accounting scope is
     * `branch` below, one level deep: every flow reaches the top-level arm its subtree hangs under in one
     * indirection, and flow_wfq_census publishes that bucket's live and lifetime membership and lifetime burn.
     * Per-node buckets would pin, per departed arm and without bound, the nodes acct_compress_dead exists to
     * free. The minting fan (`br_fan_max`, `br_fan_sum`, `br_fan_depth`), counted by `up` over non-root parents
     * in the census's existing walk, says which deep fork is minting and how wide it stands now.
     * Named residual. Not covered: the burn and lifetime mint count of a deep fork; `sub_work`, `sub_born` and
     * `sub_gone` are maintained only where `branch == self`, and the fan is a gauge that says nothing about
     * receipt. Next diff builds: a per-deep-fork receipt whose maintenance pins no node the compression would
     * otherwise free (a property; the mechanism is not established). Absence shows as: a census in which
     * `br_fan_max` is a large share of `br_fan_sum` while every burn row is a top-level arm's, so which fork minted
     * the frontier is known and what its two sides received is not. */
    struct FlowAcct *up;
    int refcount;             /* the owner's reference + every live child's `up` */
    /* On a root: the @S searches holding it as a route (flow_route_hold). A root whose `refcount` falls to zero
       while held has its bucket folded and stays allocated for the next join; `bucket_folded` keeps that fold
       to one. */
    int route_holds;
    unsigned char bucket_folded;
    /* The last flow_site_served_elsewhere walk that counted this family, so a walk counts each family once and
       allocates nothing (it runs inside a census composed between steps); 0 for none. */
    uint64_t served_walk;
    /* The work this family has ever received, the quantity flow_weight's aging term is made of: a lifetime count, never
       forgiven, because the aging is a debit in work and an emission is a credit in value (`earned`), and credit and
       debit are kept at one unit, so neither cancels the other. Meaningful only on a root (`up == NULL`); every flow
       carries a direct `family` pointer at its root, so it is read and written in O(1). It also decides when the first
       turn ends. It is charged to the family because the reward is the family's (`base + earned` below): charging only
       the arm holding the thread would make each of N live arms burn V / FLOW_AGE_RATE separately before it stopped
       outranking a reward-0 member, N * V / RATE in all, and N is not bounded. So a fork chain, one monopolizer wearing
       N names, is charged as one thing. */
    int64_t fam_work;
    /* The family's accumulated emitted value, the reward term, held at the accounting unit that pays the aging and
     * meaningful only on a root. A credit minted once may be presented once: an emission raising N members' rank
     * against a debit charged to one account would inflate the credit by the bundle's fork factor, and no silence
     * could pay it off. Read through the shared root, the term is rank-neutral across forks at any instants: there
     * is nothing to copy, so two arms of one parent forked at two instants read the same value. Within a family it
     * is a common offset and cancels, so members are ordered by the optimism bonus and then their turn (least
     * served site first, least own burn first among members level on every term), neither reset by the emitting
     * member: the optimism bonus is not moved by an emission (flow_credit_emit), and every arm's turn is forgiven
     * at an emission (`emit_gen`) except the emitter's, which keeps its burn. Between families it is the whole bandit
     * ordering, credited once against a work charge made once.
     *
     * It is two quantities. `earned` is a ledger, what this account emitted, raised only by flow_credit_emit, one
     * point per finding and unbounded. `base` is a queue coordinate, where the account entered the order: a
     * from-baseline flow founds its own family and is placed at the virtual time of the account in service
     * (flow_arrive_at_virtual_time) for its first turn only (`first_turn`), a resumed flow at the total the parking
     * session wrote down; neither was emitted. The census's assert that `emit_gen` is past zero exactly when the reward is holds of `earned` and
     * would be false of the sum (an arrived account stands at the leader's reward with `emit_gen` 0). The order
     * reads `base + earned` through acct_family_val, so the split changes no arithmetic; `self_emit` and `val_zero`
     * (flow.h) are the census rows about it. */
    double base;
    double earned;
    /* Whether the account has held the thread. While it has not, or while it is owed its first turn
       (`first_turn`), the coordinate is the frontier's virtual time (`g_vt`) or a larger `base`, re-read at
       every pick: this order takes the maximum and an emission raises the served account's tag, so v(t) runs away
       from waiting members, and a coordinate stamped at creation or at a first dispatch would be passed by
       whatever the incumbent earns while the account waits (stranding every arrival whose turn a fork or a park
       interrupted). A fact about the account, never a member: two arms forked at two instants must read it the
       same, so the arm joins the family (flow_fork_inherit) and reads this bit through the same pointer. */
    unsigned char placed;
    /* Whether this account is owed the turn its placement bought: set at its first dispatch (flow_set_running),
       cleared where it has received one quantum of service (flow_age_running). Level 2's terms are the account's
       emitted value, the fitness, the UCB bonus and the aging; the placement is none of them, so it buys the turn
       that tries the account and no standing after it. `base` is 0 throughout; a cold-tier restore writes a parked
       total into it and sets this, so a resumed account is tried too. */
    unsigned char first_turn;
    /* Which silence window this account is in, bumped by every emission credited here and read only against
       `Flow.work_gen`. A member's turn is read over the family's window: `Flow.work` is written only for the flow
       holding the thread, so a never-dispatched member would carry its parent's burn at the fork for ever, a turn
       only the dispatch it forecloses could serve. So the own burn is read over this window: a member whose `work_gen` does
       not match this counter has burned nothing since the window opened, and its own silence is zero with no walk.
       uint64 and never wrapped: one increment per finding cannot reach 2^64, and a wrap would alias a stale mark
       onto the live generation. */
    uint64_t emit_gen;
    /* The census's mark, here because a family has no member of its own to be counted through: counting distinct
       families in one walk is a set problem whose identity is this node's address (two families at one `fam_work`
       are two), so marking the root as the walk passes makes the count O(members) with one word per node. Zero is
       unmarked, which `reclaim_calloc` supplies, so a node minted between censuses is counted by the next one; the
       generation skips zero on wrap. Written only by the census. */
    unsigned census_gen;
    /* How many live members of this family stand away from its epoch base: a gauge, meaningful where
       `family == self`, the length of `away_head`'s list. flow_own_silence is `work_gen == family->emit_gen ? work :
       0`, so a member is at base exactly when that reads zero, and flow_credit_emit sends a whole family there by
       moving `emit_gen` with no per-member write; the order's index re-keys only the members away, read off the
       list. Maintained incrementally at four sites, beside the list's links, and never walked (a walk at the
       emission would be an instrument changing the run): flow_age_running (a charge takes the running member
       away), flow_fork_inherit (a newborn inherits its parent's silence), acct_depart (an away member leaves) and
       flow_credit_emit (the bump takes the family back and re-stamps the emitter alone). The arrival door is not
       among them: flow_arrive_at_virtual_time asserts `work == 0 && work_gen == 0`. flow_wfq_census sums this over
       distinct families in the walk that counts members with nonzero flow_own_silence, and the two must agree, so
       a missed transition fires. */
    long away_n;
    /* The top-level arm this node's subtree hangs under: the accounting scope between the member and the family
     * root. A root's is itself; a node forked directly off a root is itself (a new arm); anything deeper inherits
     * its parent's. So every ancestry path holds exactly one node with `branch == self`, set once at creation, and
     * every flow reaches its bucket in one indirection, as `Flow.family` reaches the root, because flow_weight is
     * evaluated inside DCHECK conditions where a compressing walk is forbidden.
     *
     * No term of the weight reads it and the order's index does not file by it (it files by site, FlowSite); the
     * census reports it. A weight term over its membership would not be fork-neutral: a fork off a non-root raises the
     * bucket's `sub_born`, moving the forker and every bucket-mate, while a fork off a root raises nothing, so a
     * root alone in its bucket would keep the term's maximum for its life.
     *
     * It is why acct_compress_dead has a third stop: retention wants the dead spine gone, while a subtree figure
     * wants it (a departed arm's service is part of what its subtree received). Only one node per path must
     * survive its owner, so the compression splices out every dead node between a live member and its branch node
     * and stops at the branch node, pinned by its descendants' `up` references: one extra node per live bucket, and
     * a bucket with no live member is freed like any other. */
    struct FlowAcct *branch;
    /* The work every flow in this branch's subtree has ever burned, in units of work: a lifetime counter,
       meaningful where `branch == self` and never reset, because it answers how much of the thread this side of
       the branch received. Every unit
       charged in flow_age_running lands on exactly one of these, which makes flow_wfq_census's identity exact.
       Units, not notches: the `svc*` rows are work / FLOW_SERVICE_WORK under names that do not say so,
       and a raw total has no quotient to misread. */
    int64_t sub_work;
    /* Every member ever minted into this branch's subtree and every one that has left: lifetime counters whose
       difference is the live membership, a pair because a gauge cannot say whether a bucket of a hundred members has
       minted a hundred or a hundred thousand. Both are raised once per member: flow_new opens a bucket for a
       from-baseline flow and flow_acct_edge one for an arm off a root, and any other arm is counted into its
       parent's at its mint (flow_acct_edge) and out of it at its departure (acct_depart). */
    long sub_born;
    long sub_gone;
    /* How deep in the fork tree this node sits: 0 at a root, parent + 1 at a fork, never moved by the compression
       (which rewrites `up`). A gauge over the members the census reaches that ranks nothing; it says whether the
       fork tree is a star or a chain, which decides whether an aggregate maintained by walking to the root per
       charge (O(depth)) is affordable. */
    int depth;
    /* The census's mark for the bucket walk, separate from `census_gen` because a root is both a family and a
       branch and one field cannot record that it was counted once as each. Same generation value; zero unmarked. */
    unsigned branch_gen;
    /* A third mark with a count under it: how many live members were forked directly off this node (a node can be
       counted as a family, a bucket and a fork parent in one scan). Keyed on `up`, which is exact: a live member's
       `up` (its `acct_up` before its node is minted) is written once, at the fork (flow_acct_edge, flow_acct_own),
       and acct_compress_dead moves only a departing flow's own node's, so it is its fork parent's node. A gauge, reset by
       generation on the first member of a scan that reaches its node rather than by a clearing pass. */
    unsigned fan_gen;
    long fan_n;
    /* The family's code-site ledger (FlowCodeSite), meaningful only on a root: a chained hash table of every code
       site a member has stood at, never shrunk while the family lives, so a site's service outlives its members;
       and the standing classes (FlowSite) members stand in, a chained hash table of the classes holding a member.
       Both freed with the node. */
    FlowCodeBuckets codes;
    size_t codes_n;
    FlowSiteBuckets sites;
    size_t sites_n;
    /* The order's index (the flow_ix_* banner), meaningful only on a root: the roots of its three site heaps (the
       tail heap `ix_msites` orders sites by their smallest member). One of each heap per share (FlowShare), since
       each share is ordered by itself. */
    FlowIxNode *ix_sites[FLOW_SHARES_N], *ix_nsites[FLOW_SHARES_N], *ix_msites[FLOW_SHARES_N];
    /* The pager's indexes (the flow_sx_* banner), meaningful only on a root: in each, the heap of its sites
       holding a stub of that index, lowest first. */
    FlowIxNode *sx_sites[3];
    /* Its node in the heap over families of each of those (the fam_* banner), and the group it is filed in
       there, plus one; zero while that site heap is empty. */
    FamNode fam_n[FAM_K];
    unsigned char fam_in[FAM_K];
    /* The head of its away list (the members `away_n` counts). */
    Flow *away_head;
    /* The birth sequence of the flow this node was minted for: on a root, the family's name in the pick ledger
       (flow_pick_terms). Written once at flow_new; nothing ranks by it. */
    uint64_t founder;
} FlowAcct;

/* One code site in one family's ledger: the service the family has given members dispatched from there. Level 2's
   UCB bonus is optimism over it, `1/(1 + pulls + ...)` with `pulls` the service in quanta of work (a real number, so
   service under a quantum still counts); the count is the family's (a share it owns, kept on the account) and every
   member at the site reads it at every instant. Both arms of a fork stand at the decision. Service at a site lowers
   every member standing there at once; a member reaching code its family has not served reads full optimism, less
   what its own operands price (FlowSite).
   The identity is (`kind`, `key`): `kind` 0 is a member that has decided nothing, FLOW_SITE_CODE a code position
   (quickjs's JS_RunningSiteHash: the body's cross-session locator folding the bundle's content digest, plus the
   opcode offset; or a program's entry, its row's content digest), FLOW_SITE_DRIVE a driven body (its orphan hash),
   FLOW_SITE_ACT an act the engine forces (its rung's step unit), FLOW_SITE_COMPILE a program's compile (its row's
   content digest), so the parse is debited apart from the code the program runs at its entry.
   A member stands at its last decision, at the entry of the unit it last began (engine.c's engine_stand_unit), or
   at the code it executed at its last rest (engine_stand_rest, each quantum of service, never of the slice),
   whichever came last, so service is charged to the code whose work it is and every move is a function of the path. */
/* Named residual. Not covered: the ledger is not parked, so a cold-resumed member stands at its family's keyless
   site at zero service. Next diff builds: the ledger in the cold tier's family record. Absence shows as: a resumed
   session re-serving sites from zero. */
struct FlowCodeSite {
    FlowAcct *fam;                  /* the family root whose ledger holds it; never NULL */
    FlowCodeId *id;                 /* its identity across families; never NULL */
    struct FlowCodeSite *hnext;     /* its chain in `fam->codes` */
    int kind;
    uint64_t key;
    /* Lifetime: all the work members received while standing here, compiles and the page loop's frameless work
       included. The optimism a member is ranked by is read here, so its service is debited here; work left off
       every site would leave a member's rank unmoved however long it held the thread. */
    int64_t served;
    FlowSite *classes;              /* its standing classes that hold a member, linked through `cnext`/`cprev` */
};

/* One standing class at a code site: the members of one family at one code site whose own operands of the optimism
   denominator agree, so that the order's index files the class as one entry and its members' treap orders them by
   their fitness, the one operand of a member's optimism left (site_key). The operands are `seen` (the members'
   `orphan_seen`: drives of the same body known elsewhere) and `priced` (flow_priced: the decisions the member rests
   on that a world the page runs in would not take), each added to the code site's pulls; and `share` is the share
   of the thread the members draw on (flow_share_of), so a class is in one share's heaps. A class holds nothing that
   outlives its members: the service is the code site's, so the class is minted at its first member and freed at its
   last member's leaving. */
struct FlowSite {
    FlowAcct *fam;              /* the family root whose ledger holds it; never NULL */
    FlowCodeSite *code;         /* the code site whose service it reads; never NULL */
    struct FlowSite *hnext;     /* its chain in `fam->sites` */
    struct FlowSite *cnext, *cprev;   /* its links in `code->classes` */
    int64_t seen;
    int64_t priced;
    FlowShare share;
    long members;               /* live members whose `at` names it */
    /* The census generation that last reached it over any member and over its never-dispatched ones, and how many
       of those that census counted here. Written only by flow_site_census. */
    unsigned census_gen, census_top;
    long census_never;
    /* Its node in its family's site heap, set while it holds an indexed member (`ix_bin`), in the family's tail
       heap while it holds an indexed resident member (`ix_bmin`, `ix_bm`), its node in the family's
       never-dispatched heap (`ix_bnin`), the root of its members' class treap, and its node in one query's queue. */
    FlowIxNode ix_b, ix_bn, ix_bm, ix_q;
    FlowIxTreap *ix_members;
    unsigned char ix_bin, ix_bmin, ix_bnin;
    /* In each of the pager's indexes (the flow_sx_* banner), the stubs of that index standing here, lowest in the
       order at the root, and this site's node in its family's heap of such sites, set under `sx_bin`. */
    FlowIxNode *sx_members[3];
    FlowIxNode ix_sxb[3];
    unsigned char sx_bin[3];
};

/* The node census, counted where a node's lifetime begins and ends and asserted at the frontier's teardown, as for
   the four frozen chains. */
static long g_acct_live;

/* Every unit this instance has charged, and the share that went to branch buckets whose whole subtree has
   since departed: lifetime counters that make the per-branch burn a conservation. Every charged `us` lands on one
   branch's `sub_work`, and a branch node is freed only when nothing in its subtree is live, its total folded into the
   retired term then, so `sum over live buckets + retired == charged` at every instant, asserted at the census's end
   and checkable on the document. Not reset by flow_registry_init: the drain through flow_release frees every node,
   folding every bucket, before a second registry comes up. Microseconds received, never reset, unlike the members'
   turns. */
static int64_t g_charged_work = 0;
/* The work charged to code sites (flow_code_charge), which is all of that total; and two shares of what the charged steps'
   paths retired (solver/engine.h's two accounts), a compile's and the part that ran with no page frame standing: lifetime. */
static int64_t g_compile_work = 0;
static int64_t g_frameless_work = 0;
static int64_t g_charged_retired = 0;
static int64_t g_site_work = 0;
/* And the share of the code sites' work charged at compile sites (FLOW_SITE_COMPILE), which holds every row
   compile's (engine.c's engine_stand_entry asserts it). */
static int64_t g_compile_site_work = 0;
int64_t flow_site_work_lifetime(void) { return g_site_work; }
int64_t flow_compile_site_work_lifetime(void) { return g_compile_site_work; }
int64_t flow_compile_work_lifetime(void) { return g_compile_work; }
int64_t flow_frameless_work_lifetime(void) { return g_frameless_work; }
int64_t flow_charged_work_lifetime(void) { return g_charged_work; }
/* The work of re-execution steps below a rebuilt member's recorded coordinate, outside every total above, and the
   share of it run standing at compile sites (flow_prefix_charge): lifetime. */
static int64_t g_prefix_work = 0;
static int64_t g_prefix_compile_site_work = 0;
int64_t flow_prefix_work_lifetime(void) { return g_prefix_work; }
int64_t flow_prefix_compile_site_work_lifetime(void) { return g_prefix_compile_site_work; }
static int64_t g_branch_retired_work = 0;

/* The price of one priced decision (flow_priced: an assumption, or an arm against an environment unknown's
   example), in work: a priced member reads its code site as served at least this much per priced decision,
   `1/(1 + max(served, W*priced)/Q + seen)` with Q = ENGINE_PULL_WORK. At code no member has served the world the
   page runs in reads 1/1 and a world resting on one priced decision 1/(1 + W/Q), so the example's world keeps the
   thread at a code site until it has spent W of service there; once the code site has been served W*priced both
   read the site's own count and rank on the same terms, which is the observed world's optimism being spent. A
   floor and not a sum: a sum leaves the priced world a fraction behind at every service level, so against a crowd
   of observed members tied on every other term (one family, no own aging since its last emission) it never ranks
   first, which is a tier. W is the price of one finding in silence (FLOW_SILENCE_WORK, asserted equal where it is
   defined): the observed world may spend at a code site what one finding is worth before a priced world competes
   there. A floor of one pull buys nothing, since the running flow keeps the thread for its quantum and the aging
   step separates the two at the next one. Whole work units keep flow_optimism_den an exact integer.
   A code site's own service raises the floor by one part in FLOW_PRICED_LEVEL of itself, so priced members at two
   sites are not level: the site served less is first, as it is among unpriced ones. */
#define FLOW_PRICED_WORK ((int64_t)4500000)
#define FLOW_PRICED_LEVEL 1024

/* A member's optimism from its operands: `1/(1 + max(served/(1+fit), W*priced)/Q + seen)`, the one expression the
   order, its index and the census operands compose. `fit` is the member's @S fitness (flow_distance, in [0, 1]), the
   weight of its share of the code site's service in WFQ's sense: a member of fitness `fit` reads the site's service
   at 1/(1+fit) of its count, so at equal optimism its site has received (1+fit) times the service of a fitness-0
   member's. It cannot lift a member above an unserved site (the reading stays at most 1), and the price stays a floor
   of service the fitness does not discount. At `fit` 0 the division is exact, so every non-candidate reads the
   unweighted count to the bit. Non-decreasing in `fit`, which is what lets the index bound a treap by its largest
   key. */
static double site_optimism(int64_t served, int64_t seen, int64_t priced, double fit) {
    double v = (double)served / (1.0 + fit);
    double least = priced ? (double)(priced * FLOW_PRICED_WORK + served / FLOW_PRICED_LEVEL) : 0.0;
    return 1.0 / (1.0 + (v > least ? v : least) / (double)ENGINE_PULL_WORK + (double)seen);
}

/* The site-relative half of the order for a member of fitness `fit` standing in class `st`: its optimism, read off
   the code site's count and the class's operands. Asked of a treap's largest key it bounds every member there, and of
   its smallest it bounds them from below. */
static double site_key(const FlowSite *st, double fit) {
    DCHECK(fit >= 0.0 && fit <= 1.0, "an optimism was weighted by a fitness outside [0, 1] — flow_distance's range");
    return site_optimism(st->code->served, st->seen, st->priced, fit);
}

static size_t site_slot(int kind, uint64_t key, int64_t seen, int64_t priced, FlowShare share, size_t cap) {
    uint64_t z = key ^ ((uint64_t)kind << 56) ^ ((uint64_t)share << 48) ^ ((uint64_t)seen * 0x9e3779b97f4a7c15ull)
                 ^ ((uint64_t)priced * 0xc2b2ae3d27d4eb4full);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
    return (size_t)((z ^ (z >> 31)) & (cap - 1));
}

/* The code site (`kind`, `key`) in `fam`'s ledger if it has been minted, else NULL. A read. */
static const FlowCodeSite *flow_code_find(const FlowAcct *fam, int kind, uint64_t key) {
    const FlowCodeSite *c;

    if (!fam || !fam->codes.cap) return NULL;
    for (c = *FlowCodeBuckets_at(&fam->codes, site_slot(kind, key, 0, 0, 0, fam->codes.cap)); c; c = c->hnext)
        if (c->kind == kind && c->key == key) return c;
    return NULL;
}

/* The identity (`kind`, `key`), minted on first use with no code site naming it; the caller names it at once. The
   table doubles at load one, so a lookup is O(1) expected. */
static FlowCodeId *flow_code_id_of(int kind, uint64_t key) {
    FlowCodeId *d;
    size_t i;

    if (g_code_ids.cap)
        for (d = *FlowCodeIdBuckets_at(&g_code_ids, site_slot(kind, key, 0, 0, 0, g_code_ids.cap)); d; d = d->hnext)
            if (d->kind == kind && d->key == key) return d;
    if (g_code_ids_n + 1 > g_code_ids.cap) {
        FlowCodeIdBuckets t = { NULL, 0 };
        const int made = FlowCodeIdBuckets_make(&t, g_code_ids.cap ? g_code_ids.cap * 2 : 8);

        CHECK(made, "flow: OOM growing the code identities' table");
        for (size_t j = 0; j < g_code_ids.cap; j++) {
            FlowCodeId *n = *FlowCodeIdBuckets_at(&g_code_ids, j);
            while (n) {
                FlowCodeId *next = n->hnext, **head = FlowCodeIdBuckets_at(&t, site_slot(n->kind, n->key, 0, 0, 0, t.cap));
                n->hnext = *head; *head = n;
                n = next;
            }
        }
        FlowCodeIdBuckets_free(&g_code_ids);
        g_code_ids = t;
    }
    d = reclaim_calloc(1, sizeof *d);
    CHECK(d, "flow: OOM minting a code identity");
    d->kind = kind; d->key = key;
    i = site_slot(kind, key, 0, 0, 0, g_code_ids.cap);
    d->hnext = *FlowCodeIdBuckets_at(&g_code_ids, i); *FlowCodeIdBuckets_at(&g_code_ids, i) = d;
    g_code_ids_n++;
    return d;
}

/* A code site naming `d` is freed: `d` goes with the last. */
static void flow_code_id_drop(FlowCodeId *d) {
    FlowCodeId **pp;

    DCHECK(d->sites > 0, "a code identity lost a code site it does not count");
    if (--d->sites > 0) return;
    DCHECK(d->classes == 0, "a code identity lost its last code site with a standing class still over it");
    for (pp = FlowCodeIdBuckets_at(&g_code_ids, site_slot(d->kind, d->key, 0, 0, 0, g_code_ids.cap)); *pp != d;
         pp = &(*pp)->hnext)
        DCHECK(*pp != NULL, "a code identity is missing from its chain");
    *pp = d->hnext;
    g_code_ids_n--;
    free(d);
}

/* The code site (`kind`, `key`) in `fam`'s ledger, minted at zero service on first use. The table doubles at load
   one, so a lookup is O(1) expected. */
static FlowCodeSite *flow_code_of(FlowAcct *fam, int kind, uint64_t key) {
    FlowCodeSite *c = (FlowCodeSite *)flow_code_find(fam, kind, key);
    size_t i;

    if (c) return c;
    if (fam->codes_n + 1 > fam->codes.cap) {
        FlowCodeBuckets t = { NULL, 0 };
        const int made = FlowCodeBuckets_make(&t, fam->codes.cap ? fam->codes.cap * 2 : 8);

        CHECK(made, "flow: OOM growing a family's code-site ledger");
        for (size_t j = 0; j < fam->codes.cap; j++) {
            FlowCodeSite *n = *FlowCodeBuckets_at(&fam->codes, j);
            while (n) {
                FlowCodeSite *next = n->hnext, **head = FlowCodeBuckets_at(&t, site_slot(n->kind, n->key, 0, 0, 0, t.cap));
                n->hnext = *head; *head = n;
                n = next;
            }
        }
        FlowCodeBuckets_free(&fam->codes);
        fam->codes = t;
    }
    c = reclaim_calloc(1, sizeof *c);
    CHECK(c, "flow: OOM minting a code site in a family's ledger");
    c->fam = fam; c->kind = kind; c->key = key;
    c->id = flow_code_id_of(kind, key);
    c->id->sites++;
    i = site_slot(kind, key, 0, 0, 0, fam->codes.cap);
    c->hnext = *FlowCodeBuckets_at(&fam->codes, i); *FlowCodeBuckets_at(&fam->codes, i) = c;
    fam->codes_n++;
    return c;
}

/* The standing class (`kind`, `key`, `seen`, `priced`, `share`) in `fam`, minted on first use with no member; the caller
   stands a member in it at once (flow_site_join), since a class is freed at its last member's leaving. */
static FlowSite *flow_site_of(FlowAcct *fam, int kind, uint64_t key, int64_t seen, int64_t priced, FlowShare share) {
    FlowCodeSite *code;
    FlowSite *st;
    size_t i;
    DCHECK(fam != NULL && fam->up == NULL && seen >= 0 && priced >= 0 &&
               (kind == 0 ? key == 0 : (kind >= FLOW_SITE_CODE && kind <= FLOW_SITE_COMPILE)),
           "a code site was asked of a node that is not a family root, with a negative drive or priced count, or "
           "with a kind this ledger does not name — sites are the family's, and kind 0 is the one keyless site");
    if (fam->sites.cap) {
        for (st = *FlowSiteBuckets_at(&fam->sites, site_slot(kind, key, seen, priced, share, fam->sites.cap)); st;
             st = st->hnext)
            if (st->code->kind == kind && st->code->key == key && st->seen == seen && st->priced == priced &&
                st->share == share)
                return st;
    }
    code = flow_code_of(fam, kind, key);
    if (fam->sites_n + 1 > fam->sites.cap) {
        FlowSiteBuckets t = { NULL, 0 };
        const int made = FlowSiteBuckets_make(&t, fam->sites.cap ? fam->sites.cap * 2 : 8);

        CHECK(made, "flow: OOM growing a family's standing classes");
        for (size_t j = 0; j < fam->sites.cap; j++) {
            FlowSite *n = *FlowSiteBuckets_at(&fam->sites, j);
            while (n) {
                FlowSite *next = n->hnext;
                FlowSite **head = FlowSiteBuckets_at(&t, site_slot(n->code->kind, n->code->key, n->seen, n->priced,
                                                                    n->share, t.cap));
                n->hnext = *head; *head = n;
                n = next;
            }
        }
        FlowSiteBuckets_free(&fam->sites);
        fam->sites = t;
    }
    st = reclaim_calloc(1, sizeof *st);
    CHECK(st, "flow: OOM minting a standing class in a family's ledger");
    st->fam = fam; st->code = code; st->seen = seen; st->priced = priced; st->share = share;
    i = site_slot(kind, key, seen, priced, share, fam->sites.cap);
    st->hnext = *FlowSiteBuckets_at(&fam->sites, i); *FlowSiteBuckets_at(&fam->sites, i) = st;
    fam->sites_n++;
    st->cnext = code->classes; st->cprev = NULL;
    if (code->classes) code->classes->cprev = st;
    code->classes = st;
    g_sites_live++;
    if (code->id->classes++ == 0) g_code_ids_standing++;
    return st;
}

/* Stand `f`, which stands nowhere, in class `st`. */
static void flow_site_join(Flow *f, FlowSite *st) {
    DCHECK(f->at == NULL && st->fam != NULL, "a member was stood in a class while standing in another");
    f->at = st;
    st->members++;
}

/* Take `f` out of its class, freeing the class when it was the last member: nothing outlives the members but the
   code site's service, which the class only reads. */
static void flow_site_leave(Flow *f) {
    FlowSite *st = f->at, **pp;

    DCHECK(st != NULL && st->members > 0, "a member left a class it does not stand in, or one counting no member");
    f->at = NULL;
    if (--st->members > 0) return;
    DCHECK(!st->ix_bin && !st->ix_bmin && !st->ix_bnin && !st->ix_members && !st->sx_members[0] && !st->sx_bin[0] && !st->sx_members[1] && !st->sx_bin[1] &&
               !st->sx_members[2] && !st->sx_bin[2],
           "a class lost its last member while still filed in the order's index — every member leaves the index "
           "before it leaves its class");
    for (pp = FlowSiteBuckets_at(&st->fam->sites,
                                 site_slot(st->code->kind, st->code->key, st->seen, st->priced, st->share,
                                           st->fam->sites.cap));
         *pp != st; pp = &(*pp)->hnext)
        DCHECK(*pp != NULL, "a class is missing from its family's chain");
    *pp = st->hnext;
    st->fam->sites_n--;
    if (st->cprev) st->cprev->cnext = st->cnext; else st->code->classes = st->cnext;
    if (st->cnext) st->cnext->cprev = st->cprev;
    g_sites_live--;
    if (--st->code->id->classes == 0) g_code_ids_standing--;
    free(st);
}

/* A node's ledger at its free: no class may be left, since each is freed with its last member, and the code sites
   go with the node. */
static void acct_free_sites(FlowAcct *a) {
    DCHECK(a->sites_n == 0,
           "a family's ledger was freed with a standing class still in it — every member leaves its class at "
           "flow_remove or at the fork that moves it, and the class goes with its last member");
    for (size_t j = 0; j < a->codes.cap; j++) {
        FlowCodeSite *n = *FlowCodeBuckets_at(&a->codes, j);
        while (n) {
            FlowCodeSite *next = n->hnext;
            DCHECK(n->classes == NULL, "a code site was freed with a standing class still linked to it");
            flow_code_id_drop(n->id);
            free(n);
            n = next;
        }
    }
    FlowSiteBuckets_free(&a->sites);
    FlowCodeBuckets_free(&a->codes);
    a->sites_n = 0;
    a->codes_n = 0;
}

/* Drop a reference: refcount--, free at zero, continue into `up`. A loop, not recursion: the ancestry is as deep as
   the fork tree, which an unknown-length walk makes as deep as the walk, and the C stack cannot be parked. The twin
   of cow_seg_unref / dec_seg_unref / cons_seg_unref. */
/* Whether any of the order's heaps of this family holds a class. */
static int acct_ix_filed(const FlowAcct *a) {
    for (int s = 0; s < FLOW_SHARES_N; s++)
        if (a->ix_sites[s] || a->ix_nsites[s] || a->ix_msites[s]) return 1;
    return 0;
}

static void acct_unref(FlowAcct *a) {
    while (a && --a->refcount <= 0) {
        FlowAcct *up = a->up;
        DCHECK(a->owner == NULL,
               "a fork-tree node was freed while the flow it accounts for is still in the frontier — that flow holds "
               "a reference of its own, so the reference was dropped twice");
        /* A branch bucket's totals outlive the bucket, folded here so the census's burn identity stays exact: a
           node with `branch == self` reaching zero means nothing in its subtree is live. This is also where
           `branch` is shown not to dangle: every live member's `branch` names a node on its own ancestry path,
           which acct_compress_dead keeps, so a bucket freed here has no live member naming it. */
        DCHECK(a->branch != NULL,
               "a fork-tree node reached its free with no branch bucket — every mint (flow_new, flow_acct_edge, "
               "flow_acct_own) points the node at one, so this node was built somewhere else");
        if (a->branch == a && !a->bucket_folded) { g_branch_retired_work += a->sub_work; a->bucket_folded = 1; }
        /* And the index holds nothing through it: a site leaves its family's heap with its last indexed member,
           and a family leaves the heaps over families with its last site, both before the departure that drops
           the last reference. */
        DCHECK(!acct_ix_filed(a) && !a->away_head && !a->sx_sites[0] && !a->sx_sites[1] && !a->sx_sites[2],
               "a fork-tree node was freed while the order's index still links it — flow_remove takes a member out "
               "of the index before acct_depart, so a node reaching its free is no member's family");
        /* A root a search holds as a route stays for the candidate that may join it (flow_route_drop frees it). */
        DCHECK(a->route_holds == 0 || a->up == NULL, "a route is held on a fork-tree node that is not a root");
        if (a->route_holds > 0) break;
        acct_free_sites(a);
        free(a);
        g_acct_live--;
        a = up;
    }
}

/* Shorten the run of dead ancestors above `a`, for retention: without this a family whose arms depart one at a time
   retains one node per departed arm while any descendant lives, one per iteration of an unknown-length walk. It
   stops at the root (`t->up` non-NULL), the node every member's `family` tag names, so no compression moves a tag;
   and at a branch node, which a subtree figure needs (FlowAcct's `branch`), for one comparison per trip. The root
   clause is implied by the branch clause (a root's `branch` is itself) and kept because it states the root stop
   directly. It refs the new target before dropping the old link, so the unref cannot free the node it walked to. */
static void acct_compress_dead(FlowAcct *a) {
    FlowAcct *t = a->up;
    while (t && !t->owner && t->up && t->branch != t) t = t->up;
    if (t && t != a->up) { t->refcount++; acct_unref(a->up); a->up = t; }
}

/* A flow leaves the frontier: the node's lifetime and nothing else. No residual service is handed up: `fam_work`
   counts every unit the family burns as it burns it, so a hand-up would bill the family twice. What the
   departure owes the tree is the compression above, retention rather than accounting. */
/* The silence reading, forward-declared for its one caller above its definition: acct_depart asks whether the
   departing member was away from its family's base before it clears `f->acct` and `f->family`. In every build,
   since the away count is maintained in every build. */
static int64_t flow_own_silence(const Flow *f);

/* A member's links on its family's away list: the members whose own silence is non-zero in the current window,
   the ones `away_n` counts and the ones an emission re-keys in the order's index (flow_credit_emit). Linked and
   unlinked at the transitions that move `away_n`, beside them, so the list and the gauge are one population. */
static void flow_away_link(Flow *f) {
    DCHECK(f->family != NULL && f->away_prev == NULL && f->away_next == NULL && f->family->away_head != f,
           "a member was put on its family's away list twice, or with no family — a member becomes away once per "
           "window, at the charge or the fork that gives it its first unit");
    f->away_next = f->family->away_head;
    if (f->away_next) f->away_next->away_prev = f;
    f->family->away_head = f;
}

static void flow_away_unlink(Flow *f) {
    DCHECK(f->family != NULL && (f->away_prev != NULL || f->family->away_head == f),
           "a member left its family's away list without standing on it — the list and `away_n` move together, so "
           "an away member missing from the list was made away at a site that raised the gauge alone");
    if (f->away_prev) f->away_prev->away_next = f->away_next;
    else f->family->away_head = f->away_next;
    if (f->away_next) f->away_next->away_prev = f->away_prev;
    f->away_prev = f->away_next = NULL;
}

/* The members standing with no node of their own (a gauge, raised by flow_acct_edge and lowered by
   flow_acct_own and acct_depart) and the arms minted their node after their fork (lifetime). */
static long g_arms_unminted;
static int64_t g_arm_nodes_minted;

long flow_arm_nodes(int64_t *minted) {
    *minted = g_arm_nodes_minted;
    return g_arms_unminted;
}

/* `f`'s own node, minted under the node it holds (`acct_up`) where it has none yet: at its first dispatch
   (flow_set_running) and at its first fork (flow_acct_edge), the first instants anything is charged to it or
   stands under it. The node takes over the member's reference on its parent's and stands in the bucket
   flow_acct_edge counted the member in, so it is the node that fork would have minted. */
static FlowAcct *flow_acct_own(Flow *f) {
    FlowAcct *up = f->acct_up, *n;

    if (f->acct != NULL) {
        DCHECK(up == NULL && f->acct->owner == f, "a member holds a node of its own and a parent's to stand under");
        return f->acct;
    }
    DCHECK(up != NULL && up->up != NULL && up->branch != NULL && up->branch->sub_born > up->branch->sub_gone &&
               f->family != NULL && f->family->up == NULL,
           "a member with no node of its own holds no parent's node, holds a root's (an arm off a root is minted "
           "its node with the flow), or stands in a bucket counting nobody or in no family");
    n = reclaim_calloc(1, sizeof *n);
    CHECK(n, "flow: OOM minting an arm's fork-tree node — the work it is about to be charged would reach no family");
    n->owner = f; n->refcount = 1;
    n->up = up;
    n->depth = up->depth + 1;
    n->branch = up->branch;
    g_acct_live++;
    g_arm_nodes_minted++;
    DCHECK(g_arms_unminted > 0, "an arm's node was minted while no member was counted standing without one");
    g_arms_unminted--;
    f->acct = n;
    f->acct_up = NULL;
    return n;
}

/* A continuation's place in the fork tree: under node `under` of family `fam`, which is the account it continues
   (the term the aging reads and the term the reward is, so every unit and every finding any member produces is
   charged or credited once, to `fam`, and read by every member). Two doors ask it: a fork's arm stands under its
   parent's node (flow_add_arm), and a flow rebuilt on a recorded route stands under the route's family root
   (flow_add_on_route). A member under a root is a top-level arm, whose node is the branch bucket a census reaches,
   so it is minted with the flow; any other is counted into `under`'s bucket now and holds a reference on `under`
   until flow_acct_own mints its own. The node's `depth`, `branch` and rootness are written once, so one minted
   later is the node a mint at the fork would have been. `under` may be a root a route holds with no member left
   (`refcount` 0, its bucket folded): the joining member opens a bucket of its own and never re-populates it. */
static void flow_acct_edge(Flow *f, FlowAcct *under, FlowAcct *fam) {
    DCHECK(under != NULL && (under->refcount > 0 || under->route_holds > 0) && fam != NULL && fam->up == NULL &&
               (under->up != NULL || under == fam),
           "a member joined a family under a node that is freed, or through a tag that is not a root, or under a "
           "root that is not the family named — a node joined under is a live node of that family");
    DCHECK(f->acct == NULL && f->acct_up == NULL && f->family == NULL,
           "a member took its place in the fork tree twice");
    f->family = fam;
    under->refcount++;
    if (under->up != NULL) {
        f->acct_up = under;
        under->branch->sub_born++;
        g_arms_unminted++;
        return;
    }
    f->acct = reclaim_calloc(1, sizeof *f->acct);
    CHECK(f->acct, "flow: OOM minting a top-level arm's fork-tree node — its subtree would be counted in no bucket");
    f->acct->owner = f; f->acct->refcount = 1;
    f->acct->up = under;
    f->acct->depth = under->depth + 1;
    f->acct->branch = f->acct; f->acct->sub_born = 1;
    g_acct_live++;
}

/* The fork edge a member stands on, read the same whether its node is minted: its parent's node (NULL for a root),
   its depth and its bucket. */
static FlowAcct *flow_acct_up(const Flow *f, int *depth, FlowAcct **branch) {
    DCHECK((f->acct != NULL) != (f->acct_up != NULL),
           "a live member holds both a node of its own and a parent's to stand under, or neither");
    *depth = f->acct ? f->acct->depth : f->acct_up->depth + 1;
    *branch = f->acct ? f->acct->branch : f->acct_up->branch;
    return f->acct ? f->acct->up : f->acct_up;
}

static void acct_depart(Flow *f) {
    DCHECK((f->acct != NULL && f->acct->owner == f && f->acct_up == NULL) || (f->acct == NULL && f->acct_up != NULL),
           "a flow departed without owning its own fork-tree node or a parent's to stand under — either it never "
           "got one, or another flow's node is standing in for it, and the family this flow's arms are charged to is "
           "not its own");
    if (f->acct == NULL) {
        /* An arm never dispatched nor forked: it leaves its parent's bucket and lets go of the parent's node, which
           is what its own node's departure and free would have done. */
        if (flow_own_silence(f) > 0) { f->family->away_n--; flow_away_unlink(f); }
        f->acct_up->branch->sub_gone++;
        DCHECK(g_arms_unminted > 0, "an arm with no node departed while no member was counted standing without one");
        g_arms_unminted--;
        acct_unref(f->acct_up);
        f->acct_up = NULL;
        f->family = NULL;
        return;
    }
    f->acct->owner = NULL;   /* it has left the frontier: a later compression walks past it */
    /* And an away member leaves the away population (FlowAcct's `away_n`), asked first because the statements
       below clear `f->acct` and then `f->family`, after which flow_own_silence answers zero and the gauge would
       drift up by one per away departure. */
    if (flow_own_silence(f) > 0) { f->family->away_n--; flow_away_unlink(f); }
    /* And the member leaves its branch bucket, before the unref below, because the bucket may be this node and this
       is the last instant it is certainly addressable. `sub_gone` rather than a live decrement, for `g_departures`'
       reason. What the bucket received (`sub_work`) is untouched: a departed arm's work is part of what its
       subtree got, which is why the bucket outlives it. */
    DCHECK(f->acct->branch != NULL,
           "a departing flow's fork-tree node names no branch bucket — every mint points the node at one, so "
           "this member's whole subtree is unaccounted and the census's membership identity is about to fail "
           "on a frontier that is otherwise healthy");
    f->acct->branch->sub_gone++;
    acct_compress_dead(f->acct);
    acct_unref(f->acct);
    f->acct = NULL;
    /* The tag goes with it: the root node stays alive while any descendant's `up` chain refs it, so a live flow's
       `family` never dangles, and a departed flow's would once the last of its family goes. */
    f->family = NULL;
}

/* The work this flow's whole fork family has ever burned (FlowAcct's `fam_work`), in one indirection, because
   every flow points straight at its family's root (`family`, joined at flow_fork_inherit). flow_weight calls this
   once per member per pick and is itself evaluated inside DCHECK conditions, so this is read-only: a compressing
   find here would make every assertion in this file mutate the structure it asks about. */
static int64_t acct_family_work(const Flow *f) {
    return f->family ? f->family->fam_work : 0;   /* departed: its node is gone and so is its rank */
}

/* And this flow's own burn since its family last emitted, the member's turn, read over the family's window (FlowAcct's
   `emit_gen`): `Flow.work` is a reading only while `work_gen` matches the account's generation, and past an emission
   the answer is zero, because a flow not charged since the window opened has burned nothing in it. This is the one
   place `Flow.work` may be read as a quantity (the weight, both notches, the census rows, flow_pick's guard and the
   arrival rule all come through here), so the field and its generation cannot be separated by an edit to one of them;
   the raw field would hand a member a turn from a window already closed. Read-only, for acct_family_work's reason; the
   normalisation happens where the flow is charged (flow_age_running), and is observationally a no-op. */
static int64_t flow_own_silence(const Flow *f) {
    if (!f->family) return 0;                   /* departed: its node is gone and so is its rank */
    return f->work_gen == f->family->emit_gen ? f->work : 0;
}

/* The relation a member's turn owes its family's work: a flow's own burn since its family last emitted is part of what
   the family has ever burned, so the turn can never exceed the family's work. Its inversion is a turn read over a
   window the family never had, which only a dispatch the turn forecloses could clear. A macro expanded at every
   transition that can move either half, so the abort names the transition; not in flow_own_silence, which is called
   once per member per pick and inside other DCHECK conditions, so it would name one line for every caller. Both sides
   are read-only, so it is a legal DCHECK condition. */
#define DCHECK_AGING_ONE_WINDOW(f, what)                                                                     \
    DCHECK(flow_own_silence(f) <= acct_family_work(f),                                                          \
           "a flow's own burn since its family last emitted exceeds all the work its family ever received, "   \
           "after " what " — the turn is being read over a window the family never had: fix the transition "  \
           "this abort names so the turn moves over the window FlowAcct's `emit_gen` keeps")

/* The queue coordinate, forward-declared because the frontier's virtual time below is a reading of it and the
   ordering is stated once, further down beside the terms it is made of. */
static double flow_queue_weight(const Flow *f);

/* And the reward alone, forward-declared because the clock's writer samples that and not the queue weight (see
   frontier_vt_serve for why the server's own aging may not enter the coordinate a newcomer arrives at). */
static double acct_family_val(const Flow *f);

/* And the one statement that says the order moved, forward-declared because the clock's writer below raises it and
   the raise is defined with the registry it belongs to. */
static void frontier_rank_changed(void);

/* The order's index, forward-declared for the writers above its definition (the flow_ix_* banner): each writer of
   an operand of a member's key re-keys that member after the write, and `g_ix_never_n` is the count of indexed
   members never dispatched, which flow_credit_pick moves. */
static void flow_ix_insert(Flow *f);
static void flow_ix_remove(Flow *f);
static void flow_owed_unlink(Flow *f);
static void flow_ix_rekey(Flow *f);
static void flow_ix_first_pick(Flow *f);
static void flow_ix_site_sync(FlowSite *st);
static int flow_priced(const Flow *f);
static FlowShare flow_share_of(const Flow *f);
static void ix_set(FlowIxNode *n, double key, double x, double ikey, int64_t turn, FlowBirth seq);
static void ix_push(FlowIxNode **root, FlowIxNode *x);
static void ix_unlink(FlowIxNode **root, FlowIxNode *x);
/* The pager's indexes of written stubs (the flow_sx_* banner), forward-declared likewise: SX_BYTES holds those
   whose bytes are here, SX_CHAIN those the chain spill has not set aside, SX_SHED those whose bytes are on the disk
   tier. A stub's bytes are in one place, so SX_BYTES and SX_SHED share its first node (sx_node). */
enum { SX_BYTES, SX_CHAIN, SX_SHED, SX_N };
_Static_assert(SX_N == 3, "FlowAcct's, FlowSite's and Flow's per-index arrays are sized for three indexes");
static void flow_sx_insert(Flow *f, int k);
static void flow_sx_remove(Flow *f, int k);
static void flow_sx_site_sync(FlowSite *st, int k);
static void flow_sx_leave(Flow *f);
/* The heaps over families (the fam_* banner): FAM_MAX + a share orders the families by their largest member in it, FAM_NEVER + a share by
   their heaviest never-dispatched one, FAM_TAIL by their least resident one, and FAM_SX + k by the lowest stub of
   the pager's index k. fam_refile re-files a family in each after its coordinate moved; fam_refile_clock re-files
   the families whose own ledger is added to the frontier's clock after the clock moved. */
enum { FAM_MAX, FAM_NEVER = FLOW_SHARES_N, FAM_TAIL = 2 * FLOW_SHARES_N, FAM_SX = 3 * FLOW_SHARES_N };
_Static_assert(FAM_SX + SX_N == FAM_K, "FlowAcct's per-heap arrays are sized for every heap over families");
static double acct_family_coord(const FlowAcct *fam);
static void fam_refile(FlowAcct *a);
static void fam_refile_clock(void);
static long g_fam_n[FAM_K];         /* the families each holds */
static long g_sx_n[SX_N];           /* the stubs each holds */
static long g_ix_n[FLOW_SHARES_N];        /* members in the index, by share: the runnable order (flow_in_order) */
static long g_ix_never_n[FLOW_SHARES_N];  /* …of those, the ones never dispatched (`picks == 0`) */
static long share_sum(const long n[FLOW_SHARES_N]) {
    long s = 0;

    for (int k = 0; k < FLOW_SHARES_N; k++) s += n[k];
    return s;
}
/* One division of the thread between two sides, 0 and 1 (flow_share_dispatch): the side served last, whether both
   could run then, the work side 0 received beyond side 1, what was charged since that dispatch (a step, its forks and
   its searches) with the most one dispatch was, what the side in service ran since it took the thread, re-executions
   apart, and the re-executions with the most one turn ran. */
typedef struct {
    int now, contended;
    int64_t lead, step, step_max, turn_new, turn_replay, replay_max;
} ShareClock;
static ShareClock g_share_own, g_share_rest;   /* the page's own run and the rest; in the rest, proofs and worlds */
static int64_t g_share_work[FLOW_SHARES_N], g_share_contended_work[FLOW_SHARES_N];   /* lifetime */
static int64_t flow_share_served(FlowShare s) { return g_share_work[s]; }
static int64_t g_share_new_work;   /* lifetime: what the three were charged, replays left out */
static uint64_t g_ix_seq;     /* the last treap sequence number flow_new gave a member; never reused */
static Flow *g_owed_head;     /* the host-owed members, out of the index; see flow_owed_link */

/* And the member half of the weight, forward-declared for the optimism readers above its definition and for the one
   writer that moves it without raising the statement above: flow_age_running is deliberately silent (its banner:
   the charge is what the aging term reads, and a bump per charge would invalidate every cached rival every
   dispatch), so it maintains the stamp flow_best's walk compares against. Defined beside the terms it is made of. */
static double flow_index_key(const Flow *f);
/* The weight with the assumption term left out, for flow_fork_inherit's equality; defined beside flow_order_key. */
static double flow_weight_observed(const Flow *f);

/* The frontier's virtual time: SFQ's v(t), a scalar because it must be readable when nothing is in service (the
 * frontier persists across slices and sessions). It is the largest coordinate (`base + earned`) of an account on its
 * own ledger (acct_on_ledger), raised where such an account emits and where a first turn ends, and constant between,
 * so a newcomer's placement is a fact rather than a race with its creation instant. `base` is a parked total on a
 * restored account and 0 on every other, so no newcomer's placement compounds into the clock. A dispatch does not
 * write it (see flow_set_running), and it does not follow the aging down: a member given nothing owes nothing for the
 * work of the one being served. Every write raises the frontier generation, since the clock is a term of every account
 * that reads it and the preempt hook's rival cache is correct only if such a move arrives through the generation. Its
 * origin is zero, and it is read-only and O(1) at every reader, inside DCHECK conditions included. */
static double g_vt;

static double frontier_vt(void) {
    DCHECK(g_vt >= 0.0 && g_vt == g_vt,
           "the frontier's virtual time is not a coordinate any member could have entered at — the clock is "
           "floored at the start of the busy period where it is written, so a negative or NaN reading here is "
           "a second writer that did not go through frontier_vt_serve, and every unplaced account is being "
           "ranked at a position no flow has ever stood at");
    return g_vt;
}

/* The one writer of it. `f` is the item whose tag the clock is now a reading of, the flow in service whose own tag
   an emission (or a restore) has just raised, already installed as `g_running`. */
/* Whether an account stands on its own ledger: dispatched, and past the first turn its placement bought. */
static int acct_on_ledger(const FlowAcct *fam) { return fam->placed && !fam->first_turn; }

/* Does the clock still lead every account: the definition of `g_vt` asked as a question, for the assert in the
   writer below. Walked over the members, as the census counts families; a family reached twice answers the same
   value, so no marking is needed for a maximum. Mentioned only inside a DCHECK condition, so release neither calls
   nor emits it, as flow_is_min_weight. */
static int acct_vt_leads(void) {
    int i;
    for (i = 0; i < g_flows_n; i++)
        if (FLOW_AT(i)->family && acct_on_ledger(FLOW_AT(i)->family) &&
            FLOW_AT(i)->family->base + FLOW_AT(i)->family->earned > g_vt) return 0;
    return 1;
}

static void frontier_vt_serve(const Flow *f) {
    double v;
    DCHECK(f != NULL && f->family != NULL,
           "the frontier's clock was asked to follow a flow that owns no account — a departed flow cannot be the "
           "item in service");
    DCHECK(acct_on_ledger(f->family),
           "the frontier's clock was asked to follow an account that still reads the clock — an account stands on its "
           "ledger only once its first turn is served (flow_age_running) or a park restored it");
    /* The account's coordinate and not its queue weight, which carries the server's aging: a newcomer would be charged
       for the leader's debt. */
    v = f->family->base + f->family->earned;
    /* And the maximum over accounts, taken incrementally: SFQ's `max(v(t), F)` computed here rather than at every
       arrival. Nothing decreases a coordinate on its ledger, and it is written by an emission and by the end of a first
       turn, which both call this, so the incremental maximum is exact. */
    if (v > g_vt) { g_vt = v; fam_refile_clock(); }
    /* The definition, asserted: `g_vt` is the largest coordinate on a ledger. It catches a second writer of
       `earned` that does not serve the clock. O(members) and dev-only, so it is asked of one emission in 1 + n/16
       for a frontier of n members, as the order's oracle is of a pick (flow_pick). */
#if APICLIENT_DEV
    static int64_t serves;
    const bool asked = serves++ % (1 + g_flows_n / 16) == 0;

    DCHECK(!asked || acct_vt_leads(),
           "an account on its ledger stands above the frontier's clock — the clock must be the largest coordinate any "
           "such account holds, so a site credited an account without serving it");
#endif
    /* And moving the clock is a rank change, raised at the writer: this value is a term of every unplaced account's
       weight, and the preempt hook's rival cache is correct only if every such move arrives through the frontier
       generation (engine.c: "the eligible set the hook ranks against is the same one the pick used"). Raised on
       every call, not only where the maximum moved, since a caller here has just written a reward and an account's
       own coordinate changing re-ranks that account. */
    frontier_rank_changed();
}

/* And the reward that silence is subtracted from, read through the same pointer (FlowAcct's reward): the WFQ's
   reward term and the only reading of it the order makes (`Flow.val` is what one member emitted, a census quantity).
   Exported as flow_reward (flow.h) because the node is private to this file and the ranked-state cache and the cold
   tier both name the quantity the weight is a function of. Read off the family root, so the order's index reads it
   once per family (acct_family_coord) and every member's weight reads the same bits. */
static double acct_root_val(const FlowAcct *fam) {
    /* The order's reward is the sum of the two, spelled only here, so the split cannot leak into a caller that adds
       one of them. Until the account's first turn is served the first is a relation, the frontier's virtual time
       re-read at every pick, SFQ's `max(v(t), F)` as a continuing relation; from then on `base` is 0 (or a cold tier's
       parked coordinate) and the account stands on its own ledger. The `+ earned` is written on both arms rather than
       factored out: it is zero on the unplaced arm by construction (asserted), and factoring it would read as an arm
       that discards a ledger rather than one where it is empty. */
    DCHECK(fam->up == NULL, "a reward was read off a fork-tree node that is not a family root — the reward is held "
                            "only on the root every member's `family` names");
    DCHECK(fam->placed || fam->earned == 0.0,
           "an account that has never held the thread was credited an emission — only the running flow is credited "
           "and a dispatch places its account, so a detector credited a flow not in service or an account was "
           "un-placed");
    /* An account owed its first turn reads the clock, or its parked total where that is larger: a tag frozen at its
       first dispatch would be passed by every finding the frontier makes while the account waits out the rest of a
       turn a fork or a park interrupted, and the turn it was placed for would never be served. */
    if (acct_on_ledger(fam)) return fam->base + fam->earned;
    return (fam->base > frontier_vt() ? fam->base : frontier_vt()) + fam->earned;
}

static double acct_family_val(const Flow *f) {
    if (!f->family) return 0.0;                                     /* departed: its node is gone, so is its rank */
    return acct_root_val(f->family);
}

double flow_reward(const Flow *f) {
    DCHECK(f != NULL, "the WFQ's reward term was asked of no flow");
    return acct_family_val(f);
}

/* A rebuilt flow's account, replaced rather than inherited: the one writer of the reward that is neither an
   emission nor an arrival, called only by the cold tier's rebuild. flow_add places a from-baseline flow at the
   frontier's virtual time so a newcomer enters beside the flow in service, but a rebuilt flow is a member coming
   back with the account the parking session wrote down: adding would credit this session's findings to last
   session's flow, and keeping the placement would discard the cross-session ordering the park exists to keep ("a
   high-value flow suspended last week resumes ahead of a low-value fresh one today"). It may only write a family of
   its own: a rebuilt flow founds its own family (flow_add_unseeded mints it a root and joins it to nothing), and
   writing through a joined tag would re-place every arm of another family. Asserted, since the caller cannot see
   the tag. */
void flow_restore_reward(Flow *f, double val) {
    DCHECK(f != NULL && f->acct != NULL && f->family == f->acct && f->acct->up == NULL,
           "a rebuilt flow's parked reward was written through a fork family it does not own — a rebuilt flow founds "
           "its own account, and writing through a joined tag would re-place every arm of another family");
    DCHECK(val == val && val >= 0.0 && val < 1e300,
           "a parked reward came back as something the WFQ cannot order by — a NaN compares false in both "
           "directions, so the resumed frontier's order would fall back on registry position");
    /* A resume restores a coordinate, not earnings: the parked number is where this recipe stood when its session
       ended, and crediting it as `earned` would report last session's findings on the `self_emit` row and break the
       census's emission identity. It comes back owed a first turn like any arrival, read at the clock or at its parked
       total, whichever is larger: so the most productive resumes first, and every other resumed member is dispatched
       once the clock has reached that one, however far behind it was parked. After its turn it stands on its total.
       Named residual. Not covered: a recipe parked before its first turn was served comes back with this clock's
       reading as its total: cold.c parks such an account as `%.17g` of flow_reward. Next diff builds: a park record
       carrying `base`, `earned` and the first-turn bit apart (cold.c's format and writer). Absence shows as: a resumed
       member that never emitted standing beside the leader after its first turn. */
    f->family->base       = val;
    f->family->placed     = 1;
    f->family->first_turn = 1;
    fam_refile(f->family);
    frontier_rank_changed();
}

/* The ranking changed, so the running flow's claim on the thread may have: the value yield fires "the moment a
   parked flow outranks (or on an emit/fork/suspension that changes ranks)", and this is that moment (a sibling
   landed, a flow left, the running flow emitted). Bumping the generation alone would make the answer available but
   unasked until the running flow reached a suspend point, so the bump raises the engine's yield request: the running
   flow reaches its next opcode boundary, the poll asks preempt_hook, and the WFQ decides there. Raising is not
   deciding: a flow that still outranks everything keeps the thread for one declined hook call. */
static void frontier_rank_changed(void) {
    g_gen++;
    /* And the same event counted for the life of the instance: flow_registry_init resets `g_gen` and not the scan
       counters, so the generation number and `scanRivalRuns` would be over two lifetimes once a host initialised a
       second registry, and a ratio of them would be about no run. Counted here, the one place a rank change
       happens. */
    g_rank_changes++;
    JS_RequestFlowYield();
}

/* The frontier's members, in registry order. A walk, not a rank: the pending-fetch register lives on the flows, so
   whoever asks what the host owes visits all of them. flow_best answers a different question. */
FlowAgent *flow_agent_running(const Flow *f)
{
    CHECK(f->agents != NULL && f->cur_agent >= 0 && f->cur_agent < f->n_agents,
          "a flow's selected agent is outside its agent list");
    return &f->agents[f->cur_agent];
}

int flow_holds_frame(const Flow *f)
{
    for (int i = 0; i < f->n_agents; i++)
        if (f->agents[i].frame) return 1;
    return 0;
}

static int job_queue_len(JSValueConst q);

int flow_holds_parks(const Flow *f)
{
    if (f->parked != NULL) return 1;
    for (int i = 0; i < f->n_agents; i++)
        if (f->agents[i].parked != NULL) return 1;
    return 0;
}

void flow_roots_each(const Flow *f, const FlowRootVisit *v, void *arg)
{
    DCHECK(f != NULL && v != NULL && v->value && v->frame && v->parked && v->realm,
           "a flow's roots were enumerated with no flow or a visitor missing a holder shape");
    v->value(FLOW_ROOT_FN, f->fn, arg);
    v->value(FLOW_ROOT_PENDING, f->pending, arg);
    v->value(FLOW_ROOT_DELIVER_Q, f->deliver_q, arg);
    v->value(FLOW_ROOT_DELIVER_WORLD_Q, f->deliver_world_q, arg);
    v->value(FLOW_ROOT_PERFORM_Q, f->perform_q, arg);
    v->value(FLOW_ROOT_CLAIM_FN, f->orphan_claim_fn, arg);
    v->value(FLOW_ROOT_HELD, f->orphan_held, arg);
    if (f->parked) v->parked(FLOW_ROOT_PARKED, f->parked, arg);
    for (int i = 0; i < f->n_agents; i++) {
        const FlowAgent *a = &f->agents[i];

        v->value(FLOW_ROOT_AGENT_JOBS, a->jobs, arg);
        v->value(FLOW_ROOT_AGENT_PROGRAM, a->program, arg);
        if (a->frame) v->frame(FLOW_ROOT_AGENT_FRAME, a->frame, arg);
        if (a->parked) v->parked(FLOW_ROOT_AGENT_PARKED, a->parked, arg);
        if (a->realm) v->realm(FLOW_ROOT_AGENT_REALM, a->realm, arg);
    }
}

const char *flow_root_kind_name(FlowRootKind k)
{
    static const char *const names[FLOW_ROOT_KINDS] = {
        "fn", "pending", "deliver_q", "deliver_world_q", "perform_q", "orphan_claim_fn", "orphan_held", "parked",
        "agents[].jobs", "agents[].program", "agents[].frame", "agents[].parked", "agents[].realm",
    };

    DCHECKF((unsigned)k < FLOW_ROOT_KINDS, "flow root kind %d is not one FlowRootKind names", (int)k);
    return names[k];
}

/* Whether agent `i`, which is not the selected one, has work: a base, parks or a queued job. */
static int flow_agent_runnable_off(const Flow *f, int i)
{
    const FlowAgent *a = &f->agents[i];

    DCHECK(i != f->cur_agent, "the off-runtime runnable test was asked of the selected agent, whose parks are in "
                              "the runtime");
    return a->frame != NULL || a->parked != NULL || !JS_IsUndefined(a->program) || job_queue_len(a->jobs) > 0;
}

/* The selected agent's parks go onto its own slot and agent `i`'s into the runtime. */
static void flow_agent_switch(JSContext *ctx, Flow *f, int i)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(i >= 0 && i < f->n_agents, "an agent outside the flow's list was selected");
    if (i == f->cur_agent) return;
    DCHECK(g_running == f, "a flow's agent was switched while the flow was not switched in, so the runtime does not "
                           "hold the selected agent's parks");
    DCHECK(f->agents[f->cur_agent].parked == NULL,
           "the selected agent's own park slot holds a set while its parks are in the runtime");
    f->agents[f->cur_agent].parked = JS_TakeParkedFlows(rt);
    JS_PutParkedFlows(rt, f->agents[i].parked);
    f->agents[i].parked = NULL;
    f->cur_agent = i;
}

/* Why the selected agent stands inside an operation the engine makes atomic (JSTrampStepDef.unforkable), in its
   base or in its parks, which are the runtime's while `f` is switched in; NULL when it does not.
   AN AGENT STANDING THERE KEEPS THE THREAD until the operation ends, so no agent off the forking chain is ever
   inside one: a fork of the flow clones every other agent's base and parks (flow_agents_fork), and that clone
   cannot wait the way a rung on the forking chain does. Each operation ends within its own agent's work, bounded
   by its input: HTML §8.5.5's fragment parse at its placement (FRAG_DONE), its XML half at the end of the parse,
   a §7.4 step 14 text or XML document load at the end of the decoded entity (an HTML load is forkable at every
   item); js_idl_args_unforkable only forwards.
   Named residual. Not covered: those three are engine passes over page-grown input held as atomic sections,
   where the design makes each a forkable step state like every other pass. Next diff builds: the fragment
   parse's and the text and XML loads' parser state as step state a fork copies or re-derives, as the HTML
   load's is, retiring their unforkable reasons and this hold with them. Absence shows as: a page-sized innerHTML
   or XML document load during which no other agent of its flow runs and every fork its flow owes waits for the
   end. */
const char *flow_agent_atomic(JSContext *ctx, const Flow *f)
{
    const FlowAgent *a = &f->agents[f->cur_agent];
    const char *why = a->frame ? JS_FlowUnforkable(ctx, (JSValue *)a->frame) : NULL;

    return why ? why : JS_ParkedFlowsUnforkable(ctx);
}

/* Whether the selected agent stands inside a unit it can go on with: a frame, a continuation that can resume (a
   document's parse rests as one), a checkpoint its task owes, or a script whose decode or compile it has begun. A
   window's script rests on its row's body, which every world shares, so a replay that finds it done never rests. */
static int flow_agent_mid_unit(JSContext *ctx, const Flow *f)
{
    const FlowAgent *a = &f->agents[f->cur_agent];

    return a->frame != NULL || JS_HasRunnableParkedFlow(JS_GetRuntime(ctx)) || flow_job_microtask(f) ||
           a->program_compile != NULL ||
           (f->cur_agent == 0 && (f->in_compile || f->step_unit == STEP_UNIT_DECODE_RESTED));
}

/* The agent whose turn is next. A step ends where the schedule ends it, which a replay does not repeat, so the thread
   passes to another agent only at a point of the path: between two units, or inside one where the path has given a
   quantum of framed work (`agent_rest`, engine.c's engine_stand_rest). */
int flow_agent_next(JSContext *ctx, const Flow *f)
{
    int best = 0;

    DCHECK(f->n_agents >= 1, "a flow with no agent was asked which agent runs next");
    if (flow_agent_atomic(ctx, f) || (!f->agent_rest && flow_agent_mid_unit(ctx, f))) return f->cur_agent;
    /* ECMA-262 §9.6 Agents executes each agent's steps independently of the others, so which runnable agent goes
       next is this scheduler's decision, charged in work: the runnable agent that has retired the least work while
       selected. The window agent is always a candidate, since its ladder decides for itself whether it has work;
       flow_select_other_agent takes over when it has none.
       Named residual. Not covered: forking the order where more than one agent is runnable and the choice is
       observable. Next diff builds: a fork at this rest point over the runnable agents whose next steps touch
       state another agent reads (a SharedArrayBuffer, a posted message). Absence shows as: a page whose worker and
       window race on a SharedArrayBuffer is explored in one order only. */
    for (int i = 1; i < f->n_agents; i++) {
        int runnable = i == f->cur_agent
                     ? (f->agents[i].frame != NULL || JS_HasParkedFlow(JS_GetRuntime(ctx)) ||
                        !JS_IsUndefined(f->agents[i].program) || job_queue_len(f->agents[i].jobs) > 0)
                     : flow_agent_runnable_off(f, i);

        if (runnable && f->agents[i].work < f->agents[best].work) best = i;
    }
    return best;
}

void flow_select_agent(JSContext *ctx, Flow *f)
{
    flow_agent_switch(ctx, f, flow_agent_next(ctx, f));
}

int flow_select_other_agent(JSContext *ctx, Flow *f)
{
    int best = -1;

    if (flow_agent_atomic(ctx, f)) return 0;

    for (int i = 0; i < f->n_agents; i++)
        if (i != f->cur_agent && flow_agent_runnable_off(f, i) &&
            (best < 0 || f->agents[i].work < f->agents[best].work))
            best = i;
    if (best < 0) return 0;
    flow_agent_switch(ctx, f, best);
    return 1;
}

int flow_agent_add(Flow *f, JSAgentRecord *agent, JSContext *realm)
{
    FlowAgent *a;
    int i;

    DCHECK(agent != NULL && realm != NULL && JS_GetRealmAgent(realm) == agent,
           "an agent was added to a flow without the one realm it runs in");
    for (i = 0; i < f->n_agents; i++)
        DCHECK(f->agents[i].agent != agent, "an agent was added to a flow that already runs it");
    a = reclaim_realloc(f->agents, sizeof *a * (size_t)(f->n_agents + 1));
    CHECK(a != NULL, "flow: OOM growing a flow's agent list — the agent's work would have no execution context stack");
    f->agents = a;
    a = &f->agents[f->n_agents];
    a->agent = agent;
    a->frame = NULL;
    a->jobs = JS_UNDEFINED;
    a->parked = NULL;
    a->realm = JS_DupContext(realm);   /* each flow running the agent holds its realm; released with the flow */
    a->work = 0;
    a->program = JS_UNDEFINED;
    a->program_module = 0;
    a->program_compile = NULL;
    a->reporting = 0;
    return f->n_agents++;
}

FlowAgentCompile *flow_agent_compile_of(FlowAgent *a)
{
    FlowAgentCompile *c = a->program_compile;

    DCHECK(!JS_IsUndefined(a->program) && a->realm != NULL, "a compile was asked of an agent with no program");
    if (!c) {
        JSValue url_v = JS_GetPropertyUint32(a->realm, a->program, 0);
        JSValue src_v = JS_GetPropertyUint32(a->realm, a->program, 1);

        c = calloc(1, sizeof *c);
        CHECK(c != NULL, "flow: OOM allocating an agent's program compile");
        c->url = JS_ToCString(a->realm, url_v);
        c->src = JS_ToCStringLen(a->realm, &c->n, src_v);
        JS_FreeValue(a->realm, url_v);
        JS_FreeValue(a->realm, src_v);
        CHECK(c->url && c->src, "flow: OOM reading an agent's program");
        a->program_compile = c;
    }
    return c;
}

void flow_agent_compile_drop(FlowAgent *a)
{
    FlowAgentCompile *c = a->program_compile;

    if (!c)
        return;
    JS_FlowCompileDrop(a->realm, &c->carrier);
    JS_FreeCString(a->realm, c->url);
    JS_FreeCString(a->realm, c->src);
    free(c);
    a->program_compile = NULL;
}

FlowAgent *flow_agent_of(Flow *f, JSAgentRecord *agent)
{
    for (int i = 0; i < f->n_agents; i++)
        if (f->agents[i].agent == agent) return &f->agents[i];
    DCHECK(0, "an agent's entry was asked of a flow that does not run it");
    return NULL;
}

void flow_agents_fork(JSContext *ctx, Flow *sib, const Flow *parent)
{
    DCHECK(sib->n_agents == 1 && sib->agents[0].frame == NULL && sib->agents[0].parked == NULL &&
           JS_IsUndefined(sib->agents[0].jobs),
           "an arm's agent list was inherited onto an arm that is not freshly assembled");
    /* The arm was assembled over the realm the branch ran in, which may be another agent's (a worker's), so its
       first agent is restated as the parent's window agent. */
    sib->agents[0].agent = parent->agents[0].agent;
    for (int i = 1; i < parent->n_agents; i++)
        flow_agent_add(sib, parent->agents[i].agent, parent->agents[i].realm);
    for (int i = 0; i < parent->n_agents; i++) {
        const FlowAgent *pa = &parent->agents[i];
        FlowAgent *sa = &sib->agents[i];

        sa->work = pa->work;
        sa->program = JS_DupValue(ctx, pa->program);   /* its parse, a cache, is shed: the arm parses again */
        sa->program_module = pa->program_module;
        sa->reporting = pa->reporting;   /* the running agent's frame too: the caller's clone is this frame */
        if (i == parent->cur_agent) continue;   /* the caller clones the running agent's base and parks */
        DCHECKF(!(pa->frame && JS_FlowUnforkable(ctx, (JSValue *)pa->frame)) && !JS_ParkedFlowsOfUnforkable(pa->parked),
                "a fork reached agent %d of its flow standing inside an atomic operation (%s) — "
                "flow_agent_atomic keeps such an agent selected until the operation ends, so no agent off the "
                "forking chain can be standing in one", i,
                pa->frame && JS_FlowUnforkable(ctx, (JSValue *)pa->frame)
                    ? JS_FlowUnforkable(ctx, (JSValue *)pa->frame) : JS_ParkedFlowsOfUnforkable(pa->parked));
        if (pa->frame) {
            sa->frame = JS_FlowClone(ctx, (JSValue *)pa->frame);
            CHECK(sa->frame != NULL, "flow: an agent's suspended base could not be cloned onto an arm — that "
                                     "agent's timeline in the arm would be dropped");
        }
        sa->parked = JS_CloneParkedFlowsOf(ctx, pa->parked);
    }
    sib->cur_agent = parent->cur_agent;
    sib->agent_rest = parent->agent_rest;
}

Flow *flow_at(int i) { return (i >= 0 && i < g_flows_n) ? FLOW_AT(i) : NULL; }

/* A spilled stub's held arrays, read back from its disk tier entry, where they follow the track (JSFlowGraphHeldRead). */
static void flow_sold_held_read(void *opaque, size_t off, void *buf, size_t len) {
    const FlowSold *s = opaque;

    DCHECK(s->spill_key != 0 && off + len <= s->held_n, "a written stub's held arrays were read past what its "
                                                       "disk tier entry holds, or from a stub not on the tier");
    engine_spill_read(s->spill_key, s->g_n + s->head_n + (size_t)s->track_n + off, buf, len);
}

/* flow_cow_entries_naming's deltas: the running one, then every member's. */
static const CowDelta *flow_delta_at(int i, void *arg)
{
    (void)arg;
    return i == 0 ? cow_current() : FLOW_AT(i - 1)->delta;
}

int flow_cow_entries_naming(JSValueConst v)
{
    int r = cow_entries_naming_over(v, flow_delta_at, g_flows_n + 1, NULL);

    for (Flow *m = g_rest_head; m; m = m->rest_next) {
        const FlowSold *s = m->sold;
        const JSValue *a;
        uint32_t na = JS_FlowGraphAnchors(s->g, &a);
        JSValue chunk[256];
        const uint32_t cn = (uint32_t)(sizeof chunk / sizeof *chunk);

        if (!s->spill_key) {
            for (uint32_t k = 0; k < na; k++) r += JS_VALUE_GET_PTR(a[k]) == JS_VALUE_GET_PTR(v);
            continue;
        }
        /* The anchors are the first held part, written after the track (engine_sale_spill). */
        for (uint32_t k = 0; k < na; k += cn) {
            uint32_t n = na - k < cn ? na - k : cn;

            flow_sold_held_read((void *)s, (size_t)k * sizeof *chunk, chunk, (size_t)n * sizeof *chunk);
            for (uint32_t j = 0; j < n; j++) r += JS_VALUE_GET_PTR(chunk[j]) == JS_VALUE_GET_PTR(v);
        }
    }
    return r;
}

void flow_registry_init(const char *doc_name) {
    /* The frontier this replaces must have gone. A registry raised over a live frontier leaks every standing flow (its COW delta, DOM head, suspended frame and queued jobs), and no
       per-member invariant can see it because no member is left to ask. `g_arrivals - g_departures` counts the
       members this instance still holds; it is checked against `g_flows_n` rather than zero so this is the
       identity the census publishes, not a second claim. */
    DCHECK(g_arrivals - g_departures == (int64_t)g_flows_n,
           "the flow registry is coming up over a frontier that never departed — every member still standing "
           "is about to become unreachable with its delta, its DOM head and its suspended frame, and the "
           "arrival/departure pair is the only thing that can see it because there will be no member left to "
           "ask. flow_registry_free drains through flow_release, so this is a host that raised a second "
           "registry without taking the first one down");
    /* And the order's index drained with it: every departure takes its member out (flow_remove), so a drained
       frontier leaves no family filed, no member counted and no host-owed member waiting to be re-admitted. */
    for (int k = 0; k < FAM_K; k++) DCHECK(g_fam_n[k] == 0, "the flow registry is coming up over a heap of families");
    DCHECK(share_sum(g_ix_n) == 0 && share_sum(g_ix_never_n) == 0 && g_owed_head == NULL &&
               g_holds_n == 0 && g_sx_n[SX_BYTES] == 0 && g_sx_n[SX_CHAIN] == 0 && g_sx_n[SX_SHED] == 0,
           "the flow registry is coming up over an order's index or a record index that still holds members — a "
           "departure that skipped flow_ix_remove or flow_holds_drop, whose nodes are about to be freed under it");
    DCHECK(g_flow_reg.n == 0, "the flow registry is coming up over pages its last frontier never freed");
    g_flows_n = 0; g_gen = 0; g_running = NULL;
    /* The queue's clock comes up with the queue, at SFQ's v(0) = 0. Left standing, it would place this frontier's
       first from-baseline flows at the coordinate another document's leader reached: a lifetime quantity read as
       an instant. */
    g_vt = 0.0;
    g_share_own.now = g_share_rest.now = 0;
    g_share_own.lead = g_share_own.turn_new = g_share_own.turn_replay = 0;
    g_share_rest.lead = g_share_rest.turn_new = g_share_rest.turn_replay = 0;
    /* The world namespace comes up with the frontier: every flow added below is minted a world named by this
       document, and an unnamed world could not be reached from another instance. */
    world_registry_init(doc_name);
}

unsigned flow_frontier_gen(void) { return g_gen; }

uint64_t flow_running_switches(void) { return g_running_switches; }

/* How many times the order changed, for the life of this instance: the denominator the preempt hook's rescan
   count has and `scanNextRuns` is not. See solver/flow.h. */
long flow_rank_changes(void) { return g_rank_changes; }
int64_t flow_picks_lifetime(void) { return g_picks_total; }
int flow_in_index(const Flow *f) { return f->ix_in; }

/* How many members this instance has admitted and how many it has let go: whether the frontier is drained at all,
   the precondition for the order deciding anything. `arrivals / picksLifetime` is members minted per dispatch; see
   the banner at `g_arrivals`. */
int64_t flow_arrivals(void) { return g_arrivals; }
int64_t flow_departures(void) { return g_departures; }

/* And how many of those departures were the instance going down under them: the third arm of the departure total,
   exported so engine.c's engine_frontier_census, which holds the other two, asserts that the three sum. See the
   banner at g_departures_teardown. */
int64_t flow_departures_teardown(void) { return g_departures_teardown; }

/* How many times the scheduler's pick returned an already-dispatched member while a never-dispatched one stood at
   exactly the same weight: starvation, counted at the one line that decides which flow runs, which no census gauge
   can read. See solver/flow.h. */
static long g_starved_picks = 0;
long flow_starved_picks(void) { return g_starved_picks; }

/* The whole rebuild an epoch-keyed index would pay, summed over a run: the reading that decides whether a
 * sub-linear order over flow_index_key is buildable. At every emission the members standing away from their
 * family's base are the ones such an index must move, so this adds `away_n` at each bump.
 *
 * A lifetime sum, not a gauge: a census lands at an arbitrary point between two emissions, so a gauge of the away
 * population reads near zero just after one and at its peak just before. The gauge is also published, for the
 * identity, and is read as a shape, never as the cost.
 *
 * Its denominator is `scanNextWeights`, the lifetime sum over scans of the members each one weighed, which is the
 * walk an index would replace: well below it the index pays; at or above it the rebuild is the walk moved rather
 * than removed. `epochResetsLifetime` is the number of bumps, so the quotient is the mean rebuild per emission.
 *
 * Release-live, unlike the key and index stamps: the maintenance is four O(1) statements, so the row can be read
 * off the release artifact, which is where the product runs. */
static long g_epoch_rebuild = 0;
long flow_epoch_rebuild(void) { return g_epoch_rebuild; }

/* And how many times the epoch moved: the counter above's denominator, a lifetime count of emissions that reset a
   family's base. Raised in the same statement group as the sum and nowhere else, so the two describe one
   population. */
static long g_epoch_resets = 0;
long flow_epoch_resets(void) { return g_epoch_resets; }

/* And the subset of those picks in which the re-dispatched member had nothing to continue. A member re-picked
   while inside a unit of work is being handed the thread to finish a program, which is necessary work and not
   starvation, so `g_starved_picks` sums two populations that call for opposite repairs, and this row separates
   them. See solver/flow.h for the reading and flow_between_units for the boundary. */
static long g_starved_picks_idle = 0;
/* What the last dispatch ask found, counted where its pick is dispatched. */
static bool g_pick_starves, g_pick_starves_idle;
long flow_starved_picks_idle(void) { return g_starved_picks_idle; }

/* How deep the plateau is: the complement of `g_starved_picks` at the same line. `g_starved_picks` counts the pick
 * that displaces the incumbent while a never-dispatched member stands level; these count the pick that keeps it.
 * The value yield blesses that population ("a top-ranked flow runs on at ~zero switch cost") while the optimism
 * bonus must end it, so these rows tell the two requirements apart.
 *
 * They are not a starvation count. A single retention is the value yield working; the claim is a bound on how long
 * it lasts (flow.h's aging term: "a flow tied with an unrun sibling on reward and bonus hands over after ONE
 * quantum"), a claim about the depth of a stretch, which is why the run count below turns the count into a depth.
 * The demotion that ends a stretch is certain: flow_age_running is called unconditionally by the dispatch loop and
 * its charges telescope across the quantum (engine.c carries the previous turn's reading into the next `t0`, and
 * asserts that observability at the charge), so an incumbent's notch outruns a level waiter's by about two per
 * quantum. What nothing states is how many scans fit inside that quantum, and that is the plateau's depth.
 *
 * Release-live, for `g_epoch_rebuild`'s reason: four O(1) statements over quantities the scan already computed.
 * Lifetime counters off the flows, for `g_picks_total`'s reason, and reset by nothing, for `g_rank_changes`', so
 * they difference across two samples of one instance. See solver/flow.h for the two quotients; flow_between_units
 * for the boundary the idle subset is an upper bound on. */
static long g_plateau_asked = 0;
long flow_plateau_asked(void) { return g_plateau_asked; }

/* And the subset of `g_plateau_asked` in which the incumbent kept the thread: contained in it by construction,
   being raised inside its `if`, so the pair is the share of makeable comparisons the tie-break gave the incumbent. */
static long g_plateau_held = 0;
long flow_plateau_held(void) { return g_plateau_held; }

/* And how many maximal stretches those retentions formed: the denominator that turns the count into a depth.
   `held / runs` is the mean number of consecutive scans an incumbent kept the thread while an untouched member stood
   level with it:
     runs == 0, ask > 0              the tie-break never favoured the incumbent while a never-run member was level;
                                     the guarantee is not under test on this run.
     held / runs bounded             the queue rotates: every stretch ends, and the depth is what one quantum
                                     costs in scans.
     runs == 1, held large           one unbroken hold for the whole run: the guarantee is false, and this is the
                                     one reading here that asks for a diff.
   A lifetime count, not a high-water mark: a maximum saturates and its plateau looks like a ceiling, while two sums
   over one walk give a mean that differences into a rate over a window. A stretch is closed by any dispatch scan
   that did not hold, including one that was not asked (nobody untouched is level, so nobody is passed over).
   `g_plateau_open` is that boundary and the one piece of state here; it decides nothing and no term or pick reads
   it. Reset by nothing, as the counters. */
static long g_plateau_runs = 0;
long flow_plateau_runs(void) { return g_plateau_runs; }
static int g_plateau_open = 0;

/* And the subset of retentions in which the incumbent had nothing to continue: the half of `held` the value yield
   does not bless, since a member at the unit boundary has finished its trial.
   Named residual. Not covered: two of the three clauses of engine.c's unit boundary, so this is an upper bound on
   "the incumbent had nothing to continue". The park clause is unaskable here: a parked continuation is a
   per-member fact for every member except the one holding the thread, whose queue lives in the runtime for its turn
   (flow_holds_park asserts it is not asked), and this row is about the running member. The microtask clause is
   askable but not asked, since flow_job_microtask walks the job queue taking and freeing a JSValue per entry and
   this row fires on nearly every scan of a tied frontier. Next diff builds: the runtime handle at the pick (engine.c
   asks JS_HasParkedFlow; this file holds no handle), with an O(1) microtask predicate, a count carried on the flow;
   either alone leaves the bound. Absence shows as: this row at or near `plateauHeld` on a document with a large
   `jobsQueued`, where only `jobsQueued`/`jobsRun` beside it separates holding queued continuations from idling. */
static long g_plateau_held_idle = 0;
long flow_plateau_held_idle(void) { return g_plateau_held_idle; }

/* A flow takes or releases the thread, and a dispatch is where an account's first turn begins. The account keeps
   reading the frontier's clock until that turn's quantum of service is spent (flow_age_running), so the placement
   is value-preserving by construction, and asserted. The two statements are one operation and in this order,
   because between them the clock would be defined by an account defined by the clock.
   Releasing the thread leaves the clock where it is: v(t) holds between busy periods, so a newcomer created between
   two slices enters where the frontier last stood rather than at zero. */
void  flow_set_running(Flow *f) {
    if (f) flow_acct_own(f);   /* the first dispatch is the first instant anything is charged to its node */
    if (f && f->family && !f->family->placed) {
        double w = flow_queue_weight(f);
        DCHECK(f->family->earned == 0.0,
               "an account is being placed with a ledger already on it — a non-zero `earned` here means this "
               "account emitted before it ever held the thread, so the reward it is about to be ranked on counts "
               "one finding twice");
        f->family->placed = 1;
        f->family->first_turn = 1;
        DCHECK(flow_queue_weight(f) == w,
               "placing an account moved the flow's queue coordinate — an unplaced account and one owed its first turn "
               "both read the frontier's clock, so the placement must leave the weight the pick compared unchanged");
    }
    g_running = f;
    g_running_switches++;
    if (f != g_pull_of) flow_pull_end();
    /* The clock is not moved here. Serving the clock at a dispatch sets it to the winner's own queue coordinate,
       so an unplaced never-run account R stands at `g_vt + 1.0 + distance(R)` while the flow just dispatched stands
       at `g_vt + 1/(1+pulls) + distance`: R outranks it strictly once the winner's site has been served at all,
       with no term of the winner having moved. The pick's own choice would promote the tail above it, after the pick compared them
       and before engine.c records what the winner was ranked on. The argument for following the item in service
       is about findings, and the emission caller of frontier_vt_serve answers it. Because every writer of the
       clock raises the frontier generation, the pick and the preempt hook read one clock, and a rival cached at a
       generation is one the pick was shown. Placement above is rank-neutral and raises nothing: the account reads
       the identical clock before and after, which the DCHECK asserts. */
}
Flow *flow_running(void) { return g_running; }

WorldId flow_running_world(void) { return g_running ? g_running->world : WORLD_NONE; }

/* The history epoch: raised at each rebuild from the baseline, so every creation before a rebuild carries an epoch
   below the rebuilt member's floor and every one its replay makes carries one at or above it. */
static uint32_t g_history_epoch;

FlowCreation flow_creation_in(WorldId w) { return (FlowCreation){ w, g_history_epoch }; }

FlowCreation flow_running_creation(void) { return flow_creation_in(flow_running_world()); }

bool flow_continues(const Flow *f, FlowCreation c)
{
    DCHECK(c.epoch <= g_history_epoch, "a creation carries a history epoch not yet reached — it was stamped by "
                                       "something other than flow_creation_in");
    return world_is_none(c.world) || f == NULL ||
           (world_descends_from(f->world, c.world) && c.epoch >= f->history_floor);
}

bool flow_running_continues(FlowCreation c) { return flow_continues(g_running, c); }

/* The interned creations: handle h names `at[h - 1]`, and `prev[h - 1]` is the handle its world was interned
   under at the epoch before (0 for none). `newest` is an open-addressed map from a world to its newest handle
   (0: empty), so a world's handles are a list newest first. `chain` is flow_continued_handles' answer. */
static struct {
    FlowCreation *at;
    uint32_t *prev, n, cap;
    uint32_t *newest, newest_cap, worlds;
    uint32_t *chain, chain_cap;
} g_creations;

static uint32_t creation_world_slot(WorldId w, uint32_t cap)
{
    uint64_t k = ((uint64_t)w.doc * 0x9E3779B97F4A7C15ULL) ^ ((uint64_t)w.session * 0xC2B2AE3D27D4EB4FULL) ^ w.serial;

    return (uint32_t)((k ^ (k >> 29)) & (cap - 1));
}

/* The slot holding `w`'s newest handle, or the empty slot it would take. */
static uint32_t *creation_newest_of(WorldId w)
{
    uint32_t i = creation_world_slot(w, g_creations.newest_cap);

    while (g_creations.newest[i] && !world_eq(g_creations.at[g_creations.newest[i] - 1].world, w))
        i = (i + 1) & (g_creations.newest_cap - 1);
    return &g_creations.newest[i];
}

uint32_t flow_creation_handle(FlowCreation c)
{
    uint32_t *slot, h;

    DCHECK(!world_is_none(c.world) && c.epoch <= g_history_epoch,
           "a handle was asked for a creation outside every flow, or at an epoch not yet reached");
    if ((g_creations.worlds + 1) * 2 > g_creations.newest_cap) {
        uint32_t *old = g_creations.newest, old_cap = g_creations.newest_cap;

        g_creations.newest_cap = old_cap ? old_cap * 2 : 1024;
        g_creations.newest = calloc(g_creations.newest_cap, sizeof *g_creations.newest);
        CHECK(g_creations.newest != NULL, "flow: OOM growing the interned creations' world map");
        for (uint32_t k = 0; k < old_cap; k++)
            if (old[k]) *creation_newest_of(g_creations.at[old[k] - 1].world) = old[k];
        free(old);
    }
    slot = creation_newest_of(c.world);
    h = *slot;
    if (h && g_creations.at[h - 1].epoch == c.epoch) return h;
    /* The newest is the only one a creation joins, since a creation is interned at the epoch it is made at. */
    DCHECK(!h || g_creations.at[h - 1].epoch < c.epoch,
           "a creation was interned at an epoch below its world's newest — creations are interned as they are made");
    CHECK(g_creations.n < JS_TIMELINE_UNPLACED - 1, "flow: the interned creations outgrew a 32-bit stamp");
    if (g_creations.n == g_creations.cap) {
        uint32_t cap = g_creations.cap ? g_creations.cap * 2 : 1024;
        FlowCreation *at = realloc(g_creations.at, (size_t)cap * sizeof *at);
        uint32_t *prev = at ? realloc(g_creations.prev, (size_t)cap * sizeof *prev) : NULL;

        CHECK(at != NULL && prev != NULL, "flow: OOM growing the interned creations");
        g_creations.at = at;
        g_creations.prev = prev;
        g_creations.cap = cap;
    }
    g_creations.at[g_creations.n] = c;
    g_creations.prev[g_creations.n] = h;
    if (!h) g_creations.worlds++;
    *slot = ++g_creations.n;
    return g_creations.n;
}

FlowCreation flow_creation_at(uint32_t handle)
{
    DCHECK(handle != 0 && handle <= g_creations.n, "a creation handle was read that flow_creation_handle never "
                                                   "answered");
    return g_creations.at[handle - 1];
}

uint32_t flow_continued_handles(const Flow *f, const uint32_t **out)
{
    const uint32_t *serials;
    uint32_t n = world_chain(f->world, &serials), k = 0;

    for (uint32_t i = 0; i < n; i++) {
        const WorldId w = { .doc = f->world.doc, .serial = serials[i], .session = f->world.session };

        for (uint32_t h = g_creations.newest_cap ? *creation_newest_of(w) : 0;
             h && g_creations.at[h - 1].epoch >= f->history_floor; h = g_creations.prev[h - 1]) {
            if (k == g_creations.chain_cap) {
                uint32_t cap = k ? k * 2 : 64, *g = realloc(g_creations.chain, (size_t)cap * sizeof *g);

                CHECK(g != NULL, "flow: OOM growing a timeline's continued handles");
                g_creations.chain = g;
                g_creations.chain_cap = cap;
            }
            DCHECK(flow_continues(f, g_creations.at[h - 1]),
                   "a handle the walk of a member's chain lists is one the member does not continue");
            g_creations.chain[k++] = h;
        }
    }
    *out = g_creations.chain;
    return k;
}

/* The one door the counts of what the running path wrote are raised through; NULL with no flow running. A context switch
   puts a delta back through the engine's own write primitives, so a step under one of them that raises a count without
   asking whose write it is would count the switches. */
static FlowPathCounters *flow_written_counters(void)
{
    DCHECK(!dom_cow_restoring(), "a DOM delta's restore raised a count of the running path's writes; the step under the "
                                 "write primitive asks dom_cow_restoring() first");
    return g_running != NULL ? &g_running->pc : NULL;
}

void flow_running_cascade_written(void)
{
    FlowPathCounters *pc = flow_written_counters();

    if (pc == NULL) return;
    pc->cascade_inputs++;
    flow_running_layout_drop();
}

void flow_running_cascade_reach_written(const ElementTable *reached, CssPropertyReach reach)
{
    FlowPathCounters *pc = flow_written_counters();
    bool kept;

    if (pc == NULL) return;
    kept = layout_job_kept() && (reach < CSS_REACH_PLANE || layout_job_boxes_written(g_running->layout, reached, reach));
    pc->cascade_inputs++;
    if (!kept) {
        flow_running_layout_drop();
        return;
    }
    style_write_log_add(layout_job_style_writes(g_running->layout), pc->cascade_inputs, reached);
    for (size_t i = 0; i < reached->cap; i++)
        if (reached->v[i] != NULL) layout_job_restyled(g_running->layout, reached->v[i]);
    layout_job_inputs_moved(g_running->layout);
}

/* A layout input of `el` alone was written, by which its boxes are as `reach` says, and its styles where `style`. */
static void flow_element_input_written(lxb_dom_element_t *el, CssPropertyReach reach, bool style)
{
    FlowPathCounters *pc = flow_written_counters();
    bool kept;

    if (pc == NULL) return;
    kept = layout_job_kept() && (reach < CSS_REACH_PLANE || layout_job_box_written(g_running->layout, el, reach));
    pc->layout_inputs++;
    if (!kept) {
        flow_running_layout_drop();
        return;
    }
    if (style) layout_job_restyled(g_running->layout, el);
    layout_job_inputs_moved(g_running->layout);
}

void flow_running_effect_written(lxb_dom_element_t *el, CssPropertyReach reach) { flow_element_input_written(el, reach, true); }
void flow_running_box_written(lxb_dom_element_t *el) { flow_element_input_written(el, CSS_REACH_LAYOUT, false); }

void flow_running_ink_written(lxb_dom_element_t *el)
{
    FlowPathCounters *pc = flow_written_counters();

    if (pc == NULL) return;
    pc->ink_writes++;
    if (g_running->layout != NULL) kept_paint_written(layout_job_kept_paint(g_running->layout), el, pc->ink_writes);
}

uint64_t flow_running_ink_writes(void) { return g_running != NULL ? g_running->pc.ink_writes : 0; }

void flow_running_bars_moved(void)
{
    FlowPathCounters *pc = flow_written_counters();

    if (pc != NULL) pc->bar_moves++;
}

uint64_t flow_running_bar_moves(void) { return g_running != NULL ? g_running->pc.bar_moves : 0; }

static void flow_layout_drop(Flow *f)
{
    LayoutJob *job = f->layout;

    f->layout = NULL;
    if (job != NULL) layout_job_discard(job);
}

struct LayoutJob **flow_running_layout(void) { return g_running != NULL ? &g_running->layout : NULL; }

void flow_running_layout_drop(void)
{
    if (g_running != NULL) flow_layout_drop(g_running);
}

void flow_running_layout_written(void)
{
    FlowPathCounters *pc = flow_written_counters();

    if (pc == NULL) return;
    pc->layout_inputs++;
    flow_running_layout_drop();
}

const Flow *flow_running_cascade_writes(uint64_t *gen)
{
    DCHECK(gen != NULL, "the running flow's cascade input generation was asked with nowhere to put it");
    *gen = g_running != NULL ? g_running->pc.cascade_inputs : 0;
    return g_running;
}

/* The last state named, and how many writes host time made to the baseline's, which every state includes: a name is both. */
STATIC_TOKEN static uint64_t g_sheets_states;
static uint32_t g_sheets_host_writes;

void flow_sheets_state_own(Flow *f)
{
    f->sheets_state = ++g_sheets_states;
}

void flow_running_sheets_written(void)
{
    FlowPathCounters *pc = flow_written_counters();

    flow_running_cascade_written();
    if (pc == NULL) {
        g_sheets_host_writes++;
        return;
    }
    pc->sheet_writes++;
    flow_sheets_state_own(g_running);
}

bool flow_running_sheets(uint64_t *state, uint64_t *writes)
{
    if (g_running == NULL) return false;
    DCHECK(g_sheets_states >> 40 == 0 && g_sheets_host_writes >> 24 == 0, "the names of the style sheets' states ran out");
    *state = g_running->sheets_state << 24 | g_sheets_host_writes;
    *writes = g_running->pc.sheet_writes;
    return true;
}

void flow_running_tree_written(void)
{
    FlowPathCounters *pc = flow_written_counters();

    if (pc != NULL) pc->tree_writes++;
}

const Flow *flow_running_tree_writes(uint64_t *gen)
{
    DCHECK(gen != NULL, "the running flow's tree write count was asked with nowhere to put it");
    *gen = g_running != NULL ? g_running->pc.tree_writes : 0;
    return g_running;
}

/* One shared parse's payment by the path (flow.h's FlowPaidKind). A sheet's digest is FNV-1a 64 over the
   emission (css_author_sheets.c); a collision could only make one parse's charge another's, never an answer,
   since the table compares the bytes. A body's id is unique over the process. */
struct FlowPaid {
    FlowPaidKind kind;
    uint64_t key, len, amount;
};

/* A path's paid parses, `n` of `cap` entries, named by `refs` members: a fork's arm names its parent's list, and
   whichever of them writes first takes a copy of its own (flow_paid_own), so every writer holds the only name of
   the list it writes. `census_gen` is the share census's stamp (flow_shares_census_begin). */
struct FlowPaidList {
    int refs, n, cap;
    unsigned census_gen;
    struct FlowPaid e[];
};

static int flow_paid_find(const struct FlowPaidList *l, FlowPaidKind kind, uint64_t key, uint64_t len)
{
    for (int i = 0; l != NULL && i < l->n; i++)
        if (l->e[i].kind == kind && l->e[i].key == key && l->e[i].len == len) return i;
    return -1;
}

/* Lets go of `f`'s name for its list, freeing the list at its last name. */
static void flow_paid_unref(Flow *f)
{
    struct FlowPaidList *l = f->paid;

    if (l == NULL) return;
    DCHECK(l->refs >= 1 && l->n >= 1 && l->n <= l->cap, "a member named a paid list with no name, entry or room");
    f->paid = NULL;
    if (--l->refs == 0) free(l);
}

/* The write barrier: gives `f` a list it alone names with room for `room` more entries, copying a shared one. Every
   writer of a list calls it first. The old list stays named by `f` until the new one holds its entries, so an
   allocation that sells other members cannot free what is being copied. */
static struct FlowPaidList *flow_paid_own(Flow *f, int room)
{
    struct FlowPaidList *l = f->paid, *own;
    int n = l != NULL ? l->n : 0, cap;

    DCHECK(room >= 0, "a paid list was asked for negative room");
    if (l != NULL && l->refs == 1 && n + room <= l->cap) return l;
    cap = l != NULL && l->refs == 1 ? (n + room > 2 * l->cap ? n + room : 2 * l->cap) : n + room;
    if (cap < 1) cap = 1;
    if (l != NULL && l->refs == 1) {
        own = reclaim_realloc(l, sizeof *own + (size_t)cap * sizeof own->e[0]);
        CHECK(own != NULL, "engine: OOM growing a flow's paid parses");
    } else {
        own = reclaim_malloc(sizeof *own + (size_t)cap * sizeof own->e[0]);
        CHECK(own != NULL, "engine: OOM giving a flow its own paid parses");
        own->n = n;
        own->census_gen = 0;
        if (n > 0) memcpy(own->e, l->e, (size_t)n * sizeof own->e[0]);
        if (l != NULL) l->refs--;
    }
    own->refs = 1;
    own->cap = cap;
    f->paid = own;
    return own;
}

uint64_t flow_running_paid(FlowPaidKind kind, uint64_t key, uint64_t len)
{
    int i = g_running != NULL ? flow_paid_find(g_running->paid, kind, key, len) : -1;

    return i >= 0 ? g_running->paid->e[i].amount : 0;
}

void flow_running_pay(FlowPaidKind kind, uint64_t key, uint64_t len, uint64_t amount)
{
    struct FlowPaidList *l;
    int i;

    if (g_running == NULL) return;
    i = flow_paid_find(g_running->paid, kind, key, len);
    if (i >= 0) {
        DCHECKF(amount >= g_running->paid->e[i].amount,
                "a parse's paid amount fell from %llu to %llu — the path's payments only grow",
                (unsigned long long)g_running->paid->e[i].amount, (unsigned long long)amount);
        if (amount == g_running->paid->e[i].amount) return;
        l = flow_paid_own(g_running, 0);
        l->e[i].amount = amount;
        return;
    }
    l = flow_paid_own(g_running, 1);
    l->e[l->n++] = (struct FlowPaid){ kind, key, len, amount };
}

int flow_paid_n(const Flow *f) { return f->paid != NULL ? f->paid->n : 0; }

void flow_paid_at(const Flow *f, int i, FlowPaidKind *kind, uint64_t *key, uint64_t *len, uint64_t *amount)
{
    DCHECK(i >= 0 && i < flow_paid_n(f), "a paid parse was read past the flow's list");
    *kind = f->paid->e[i].kind;
    *key = f->paid->e[i].key;
    *len = f->paid->e[i].len;
    *amount = f->paid->e[i].amount;
}

void flow_paid_put(Flow *f, FlowPaidKind kind, uint64_t key, uint64_t len, uint64_t amount)
{
    struct FlowPaidList *l;

    DCHECK(flow_paid_find(f->paid, kind, key, len) < 0, "a restored member was handed one paid parse twice");
    l = flow_paid_own(f, 1);
    l->e[l->n++] = (struct FlowPaid){ kind, key, len, amount };
}

/* A fork's arm or a snapshot's: the paid parses of the prefix it continues, named rather than copied. */
static void flow_paid_inherit(Flow *sib, const Flow *from)
{
    DCHECK(sib->paid == NULL, "a flow inherited its paid parses twice");
    if (from->paid == NULL) return;
    DCHECK(from->paid->refs >= 1, "a member names a paid list nobody holds");
    from->paid->refs++;
    sib->paid = from->paid;
}

/* A fork's arm: a reference on each parser-executed script's body the prefix compiled, which the paid parses it
   inherits name, so the arm pays those bodies' records whether or not its parent still holds them. */
static void flow_nested_inherit(Flow *sib, const Flow *from)
{
    DCHECK(sib->nested == NULL && sib->nested_n == 0, "a flow inherited its nested bodies twice");
    if (from->nested_n == 0) return;
    sib->nested = reclaim_malloc((size_t)from->nested_n * sizeof *sib->nested);
    CHECK(sib->nested != NULL, "flow: OOM inheriting a parent's parser-executed scripts' bodies");
    for (int k = 0; k < from->nested_n; k++) sib->nested[k] = dyn_body_ref(from->nested[k]);
    sib->nested_n = sib->nested_cap = from->nested_n;
}

/* How many times a finding was offered to the order, and how many of those the order could not be given: the
 * partition `valTop`, `topForgiven` and `selfEmit` presuppose. All three read zero both when no detector fired (a
 * reach question: build the surface) and when detectors fired with no flow to pay (a question about which side of
 * the host/flow boundary the detection happened on), and only these rows separate the two.
 *
 * The drop is correct, which is why it is counted rather than fixed. This function is reached on host time:
 * core/loader/document_load.c's "the production ABI's `qjs_init`, which parses before the first flow is seeded",
 * so every subresource the root document's markup names is minted by endpoint_record with `g_running` NULL. No
 * flow discovered it, so there is no account to credit; a plain parse gives the `<head>`, and paying an arm for it
 * would pay for work it did not do. A credit made at the wrong site looks identical from outside the process,
 * which is the argument for the rows.
 *
 * Three counters rather than two, for `g_prog_starts`' reason: the total is raised at the one entry and each arm on
 * the line that decides it, so a third exit added later breaks the identity flow_wfq_census reads. Lifetime
 * counters (flow.h states the kind): none falls and nothing resets them, so they difference across two censuses.
 * A report, never a bound: no term, pick, cap or shed reads them. The record retires when a credit made outside a
 * slice has an account to land on, since the dropped arm is then unreachable. */
static int64_t g_credit_calls = 0, g_credit_paid = 0, g_credit_dropped = 0;
static double  g_credit_paid_value = 0.0;
double flow_credit_paid_value(void) { return g_credit_paid_value; }
/* The paid credits whose flow a sale wrote and a restore read back at least once (Flow::restored): what the
   members the tier returned went on to find. Lifetime; a report no term reads. */
static int64_t g_credit_restored = 0;
static double  g_credit_restored_value = 0.0;
int64_t flow_credit_restored(double *value) { *value = g_credit_restored_value; return g_credit_restored; }
/* The same for the members an unwritten stub's rebuild returned (Flow::rebuilt). */
static int64_t g_credit_rebuilt = 0;
static double  g_credit_rebuilt_value = 0.0;
int64_t flow_credit_rebuilt(double *value) { *value = g_credit_rebuilt_value; return g_credit_rebuilt; }

/* Credit the running flow with newly emitted value (a new @H endpoint or @S PoC): its family's reward rises by `v`
   and nothing else of the account moves, so a flow outranks another by what it produced net of the work it was
   given, and every member's turn restarts. Called by the detectors (endpoint.c,
   solve.c) when they record something new; this is what orders the WFQ by value of information rather than
   by service alone. The rank change is raised through frontier_vt_serve. */
int flow_credit_emit(double v) {
    int64_t own_work;   /* the emitter's own burn over the window this emission closes — see the bump below */
    /* One emission is one point, the unit the aging term's exchange rate is stated in. A credit of zero or less
       would restart every member's turn without changing the account's rank, so the sign is asserted where the
       reward enters. */
    DCHECK(v > 0.0, "a flow was credited a non-positive emission — the reward term counts new @H/@S findings at one "
                    "point each, and a zero credit would reset the aging without adding reward");
    /* The offer, counted before the one test that can refuse it, so the two arms below partition the total. */
    g_credit_calls++;
    /* And the arm with nobody to pay. Not an error, so no assert: a detector reached on host time (the root
       document's markup, inventoried by `qjs_init`'s parse before `qjs_begin` seeds the frontier) has no running
       flow because no flow discovered it. Counted, for the banner's reason. */
    if (!g_running) { g_credit_dropped++; return 0; }
    /* The order's reward is the family's, so the credit lands on the family (FlowAcct's `val`): raised once, the
       silence charged to that family cancels exactly it, while raising every arm would present one emission as
       many times as the bundle branches against a debit charged once. A running flow is a member and owns its
       account, so a NULL family here is a flow credited after it left. */
    DCHECK(g_running->family != NULL,
           "the flow holding the thread belongs to no fork family — a departed flow was left running, and this "
           "emission has no account to be credited to");
    DCHECK(g_running->family->placed,
           "the flow holding the thread belongs to an account that has never been dispatched — a dispatch is "
           "what places an account and this credit is being made from inside one, so the two writers of that "
           "fact have come apart and this account's reward is about to be a ledger stacked on a clock reading "
           "that is still moving underneath it");
    /* The account as the credit finds it, for the unit assert at the end (read in release by its `sizeof`). */
    const double earned0 = g_running->family->earned;
    const int64_t work0 = g_running->family->fam_work;
    g_running->family->earned += v;
    fam_refile(g_running->family);
    g_credit_paid++;   /* and the arm that reached an account: the ledger write and its count are one event */
    g_credit_paid_value += v;
    if (g_running->restored) { g_credit_restored++; g_credit_restored_value += v; }
    if (g_running->rebuilt) { g_credit_rebuilt++; g_credit_rebuilt_value += v; }
    /* And the frontier's clock, because the ledger it reads has just grown. This is frontier_vt_serve's one
       event, and it makes v(t) a continuing relation: without it every account never served would stand at the
       largest ledger as of its last pick, and be passed by the findings the producer makes during the slice it
       holds. */
    if (acct_on_ledger(g_running->family)) frontier_vt_serve(g_running);
    else frontier_rank_changed();   /* the account reads the clock, so its ledger orders it and the clock stays */
    /* And this member's own ledger, which ranks nothing. The family total is what an account has emitted and is
       the order; this is what this flow emitted, which the census asks (a frontier retiring members while every
       one reads zero here is coasting on an ancestor's findings). Never copied, inherited or read by flow_weight. */
    g_running->val += v;
    /* An emission does not touch the optimism term's site count. The reward is the family's, so within a family it
       is a common offset; forgiving the site's service here would present one credit twice (to the family through
       `val`, and to every member standing at the emitter's site). A within-family preference for the productive
       member is what `Flow.val` would express, and it is deliberately unranked. The rank still changes on an
       emission through the reward, every turn and the generation bump. The family's work (`fam_work`) is not
       touched: it is the debit, in work, and zeroing it would pay the emitter every unit it was given since its
       last finding on top of the point, a credit in another unit than the one this function writes. */
    /* And the window, in one statement about the account: every member's turn is read over it. `Flow.work` is written
       only for the flow holding the thread, so a separate per-flow reset would leave a never-dispatched member carrying
       its parent's fork-instant burn for ever. The generation bump makes every turn read zero at once, in O(1). It does
       not flatten the order: once the thread is handed to one member, that member's turn grows a notch per quantum
       against the members it ties with. The emitter's own burn over the closing window is read through flow_own_silence
       before the bump: the raw field is that quantity only while its mark is current, and a flow that emits twice with
       no charge between holds a previous window's arithmetic in it. */
    own_work = flow_own_silence(g_running);
    /* The rebuild this bump costs an index, taken before it happens (see `g_epoch_rebuild`): after the bump moves
       the generation there is nothing left to count. Raised with its own denominator. */
    g_epoch_rebuild += g_running->family->away_n;
    g_epoch_resets++;
    g_running->family->emit_gen++;
    /* And the gauge goes with the window it counted: every member now reads zero own silence, so the away
       population is empty for an instant; the emitter is put back below. The list goes with it, held here to be
       re-keyed once the emitter's own half is final. */
    long was_away_n = g_running->family->away_n;
    Flow *was_away = g_running->family->away_head;
    g_running->family->away_head = NULL;
    g_running->family->away_n = 0;
    /* And the emitter carries its own burn across the bump. The bump restarts every arm's turn, which is right for
       every arm except the one holding the thread, which must hand over to the members it ties with next.
       Named residual. Not covered: an arm that burned the thread earlier in this window and did not emit still has
       its turn forgiven here. Fair queueing over the arms would remember every arm's service; this is a
       one-emission memory, correct for the emitter, which must hand over next. Next diff builds: the turn kept
       per arm across the bump, a per-member window mark the O(1) bump cannot reach, so a change to how `emit_gen`
       forgives. Absence shows as: `picksMax` staying at the mean sweep depth between two emissions (flow.h's
       `top_forgiven` reading) while `neverPicked` climbs with `members`, a sweep that restarts. */
    g_running->work             = own_work;
    g_running->work_gen         = g_running->family->emit_gen;
    /* And the emitter is the whole away population again: it is re-stamped into the new window carrying `own_work`,
       so if it burned anything it stands away from a base every sibling is at. Tested on `own_work`, the value just
       stored, rather than by reading flow_own_silence back. */
    if (own_work > 0) g_running->family->away_n = 1;
    /* And the index learns what the bump did: every member that was away now reads a zero turn, and the order's
       index holds every tuple exact (the flow_ix_* banner), so each is re-keyed. These are the only members whose
       turn the bump moved; the family's notch and reward are read per family at the query.
       Then the emitter rejoins the list it is the whole of. */
    {
        long n = 0;
        while (was_away) {
            Flow *m = was_away;
            was_away = m->away_next;
            m->away_prev = m->away_next = NULL;
            flow_ix_rekey(m);
            n++;
        }
        DCHECK(n == was_away_n,
               "an emission's away list did not hold the members its gauge counted — `away_n` and the list move at "
               "the same four transitions, so one of them moved alone and the index re-keyed the wrong population");
        if (own_work > 0) flow_away_link(g_running);
    }
    /* The emitter's turn is its own burn of the closed window, part of the family's work, and every other arm's turn
       is zero. */
    DCHECK_AGING_ONE_WINDOW(g_running, "an emission restarted this family's turns");
    /* Credit and debit at one accounting unit each: the emission moved the ledger by `v` and the family's work by
       nothing, so no finding repays work in a unit it is not paid in. */
    DCHECKF(g_running->family->earned == earned0 + v && g_running->family->fam_work == work0,
            "an emission moved its account by something other than its credit (ledger %.17g -> %.17g for %.17g, "
            "work %lld -> %lld)", earned0, g_running->family->earned, v, (long long)work0,
            (long long)g_running->family->fam_work);
    /* The rank change is raised by frontier_vt_serve above and not again here: an emission is one event and
       `g_rank_changes` is a lifetime count of order changes, so a second raise would double-count every rate built
       on it, the preempt hook's rescan cadence first. An emission reaches the clock's writer unconditionally past
       the early return. The yield request is a bit polled at the next opcode, so raising it before `emit_gen` is
       updated is observationally identical. */
    return 1;
}

/* Append `hash` to `f`'s chain of drives (flow.h's `orphan_chain`). A member names a body in a document, and one
   body of one document is not driven twice in the chain: a take hands a body over once per timeline, and every
   document that compiles the script builds a body of that locator of its own. */
bool flow_orphan_chain_holds(const Flow *f, uint64_t hash, uint32_t doc)
{
    for (int i = 0; i < f->orphan_chain_n; i++)
        if (f->orphan_chain_doc[i] == doc && f->orphan_chain[i] == hash) return true;
    return false;
}

void flow_orphan_chain_push(Flow *f, uint64_t hash, char *act, uint32_t doc, int again)
{
    uint64_t *grown;
    uint32_t *docs;
    unsigned char *agains;
    char **acts;

    DCHECK(hash != 0, "a drive was added to a chain with the locator that means 'not a drive'");
    DCHECK(doc != 0, "a drive was added to a chain with no document — the member names its body's document");
    DCHECK(!again || flow_orphan_chain_holds(f, hash, doc),
           "a drive was added to a chain as a listener's later event, and no earlier member calls its body");
    grown = realloc(f->orphan_chain, (size_t)(f->orphan_chain_n + 1) * sizeof *grown);
    CHECK(grown, "engine: OOM extending a flow's chain of drives");
    f->orphan_chain = grown;
    docs = realloc(f->orphan_chain_doc, (size_t)(f->orphan_chain_n + 1) * sizeof *docs);
    CHECK(docs, "engine: OOM extending a flow's chain of drives");
    f->orphan_chain_doc = docs;
    f->orphan_chain_doc[f->orphan_chain_n] = doc;
    agains = realloc(f->orphan_again, (size_t)(f->orphan_chain_n + 1) * sizeof *agains);
    CHECK(agains, "engine: OOM extending a flow's chain of drives");
    f->orphan_again = agains;
    f->orphan_again[f->orphan_chain_n] = again != 0;
    acts = realloc(f->orphan_acts, (size_t)(f->orphan_chain_n + 1) * sizeof *acts);
    CHECK(acts, "engine: OOM extending a flow's chain of drives");
    f->orphan_acts = acts;
    f->orphan_acts[f->orphan_chain_n] = act;
    f->orphan_chain[f->orphan_chain_n++] = hash;
}

/* `dst`'s chain becomes the first `n` members of `src`'s: an arm stands in the drives its parent has called. */
void flow_orphan_chain_copy(Flow *dst, const Flow *src, int n)
{
    DCHECK(dst->orphan_chain_n == 0 && dst->orphan_seat_n == 0 && n >= 0 && n <= src->orphan_chain_n,
           "an arm's chain of drives was copied over one it already had, or from past its parent's");
    for (int i = 0; i < n; i++) {
        char *act = src->orphan_acts[i] ? reclaim_strdup(src->orphan_acts[i]) : NULL;

        CHECK(act || !src->orphan_acts[i], "engine: OOM copying a drive's act");
        flow_orphan_chain_push(dst, src->orphan_chain[i], act, src->orphan_chain_doc[i], src->orphan_again[i]);
    }
    dst->orphan_seat_n = n < src->orphan_seat_n ? n : src->orphan_seat_n;
}

/* Records beside `f`'s path counters, which its recipe carries, that it held each mark it holds by the path work `by`
   stands at: its own, or at a fork its parent's. An arm that re-dispatches what precedes its ask stands at the ask. */
static void flow_marks_counted(Flow *f, const Flow *by) {
    const int64_t at = by->pc.reask_slot != 0 ? by->pc.reask_path : engine_path_coord(by);

    if (f->path_forced && !f->pc.forced_at) f->pc.forced_at = at + 1;
    if ((f->path_pinned || f->path_peer_pinned) && !f->pc.pinned_at) f->pc.pinned_at = at + 1;
    if ((f->user_acts_n > 0 || f->path_peer_driven) && !f->pc.driven_at) f->pc.driven_at = at + 1;
}

static void user_act_append(Flow *f, char *act, int at, int attacker)
{
    char **acts;
    int *ats;
    unsigned char *who;

    DCHECK(act != NULL && at >= 0 && (f->user_acts_n == 0 || f->user_act_at[f->user_acts_n - 1] <= at),
           "a scroll act was recorded with no envelope step, or before one already recorded");
    acts = realloc(f->user_acts, (size_t)(f->user_acts_n + 1) * sizeof *acts);
    CHECK(acts, "engine: OOM recording a scroll act");
    f->user_acts = acts;
    ats = realloc(f->user_act_at, (size_t)(f->user_acts_n + 1) * sizeof *ats);
    CHECK(ats, "engine: OOM recording a scroll act");
    f->user_act_at = ats;
    who = realloc(f->user_act_attacker, (size_t)(f->user_acts_n + 1));
    CHECK(who, "engine: OOM recording whose act it was");
    f->user_act_attacker = who;
    f->user_acts[f->user_acts_n] = act;
    f->user_act_attacker[f->user_acts_n] = (unsigned char)attacker;
    f->user_act_at[f->user_acts_n++] = at;
    flow_marks_counted(f, f);
}

/* One (source, value) pair appended to the parallel lists `*srcs`/`*vals` of `*n` entries, both copied: a
   candidate's deliveries and its gates are each one such list. */
static void pair_add(char ***srcs, char ***vals, int *n, const char *src, const char *val)
{
    char **s, **v;

    s = realloc(*srcs, (size_t)(*n + 1) * sizeof *s);
    CHECK(s, "flow: OOM growing a candidate's deliveries");
    *srcs = s;
    v = realloc(*vals, (size_t)(*n + 1) * sizeof *v);
    CHECK(v, "flow: OOM growing a candidate's deliveries");
    *vals = v;
    s[*n] = reclaim_strdup(src);
    v[*n] = reclaim_strdup(val);
    CHECK(s[*n] && v[*n], "flow: OOM copying a delivery");
    (*n)++;
}

static const char *pair_of(char *const *srcs, char *const *vals, int n, const char *src)
{
    for (int i = 0; i < n; i++) if (!strcmp(srcs[i], src)) return vals[i];
    return NULL;
}

/* The list as `<n>:<src><n>:<val>…`, malloc'd; NULL for none. */
static char *pair_text(char *const *srcs, char *const *vals, int n)
{
    size_t len = 1, o = 0;
    char *out;

    if (n == 0) return NULL;
    for (int i = 0; i < n; i++) len += strlen(srcs[i]) + strlen(vals[i]) + 42;
    out = reclaim_malloc(len);
    CHECK(out, "flow: OOM spelling a candidate's deliveries");
    for (int i = 0; i < n; i++)
        o += (size_t)snprintf(out + o, len - o, "%zu:%s%zu:%s", strlen(srcs[i]), srcs[i], strlen(vals[i]), vals[i]);
    return out;
}

void flow_delivery_add(Flow *f, const char *src, const char *val)
{
    DCHECK(src && *src && val && *val && !flow_delivery_of(f, src),
           "a delivery was added with no source or value, or at a source the candidate already delivers at");
    pair_add(&f->cand_dsrc, &f->cand_dval, &f->cand_dn, src, val);
}

void flow_delivery_replace(Flow *f, const char *src, const char *val)
{
    for (int i = 0; i < f->cand_dn; i++) {
        if (strcmp(f->cand_dsrc[i], src)) continue;
        free(f->cand_dval[i]);
        f->cand_dval[i] = reclaim_strdup(val);
        CHECK(f->cand_dval[i], "flow: OOM copying a delivery");
        return;
    }
    DFAIL("a delivery was replaced at a source the candidate does not deliver at");
}

const char *flow_delivery_of(const Flow *f, const char *src)
{
    return pair_of(f->cand_dsrc, f->cand_dval, f->cand_dn, src);
}

void flow_deliveries_copy(Flow *dst, const Flow *src)
{
    DCHECK(dst->cand_dn == 0, "a candidate's deliveries were copied over ones it already had");
    for (int i = 0; i < src->cand_dn; i++) flow_delivery_add(dst, src->cand_dsrc[i], src->cand_dval[i]);
}

char *flow_deliveries_text(const Flow *f) { return pair_text(f->cand_dsrc, f->cand_dval, f->cand_dn); }

void flow_gate_add(Flow *f, const char *src, const char *val)
{
    DCHECK(src && *src && val && !pair_of(f->cand_gsrc, f->cand_gval, f->cand_gn, src),
           "a gate was added with no source or value, or at a source the candidate already gates");
    pair_add(&f->cand_gsrc, &f->cand_gval, &f->cand_gn, src, val);
}

void flow_gates_copy(Flow *dst, const Flow *src)
{
    DCHECK(dst->cand_gn == 0, "a candidate's gates were copied over ones it already had");
    for (int i = 0; i < src->cand_gn; i++) flow_gate_add(dst, src->cand_gsrc[i], src->cand_gval[i]);
}

char *flow_gates_text(const Flow *f) { return pair_text(f->cand_gsrc, f->cand_gval, f->cand_gn); }

/* One `<n>:<bytes>` field at `*p`, malloc'd; advances past it. The text is this engine's own (a park record
   it wrote), so a field that does not parse is a corrupt record. */
static char *delivery_field(const char **p)
{
    char *end, *out;
    unsigned long n = strtoul(*p, &end, 10);

    CHECK(end != *p && *end == ':' && strlen(end + 1) >= n,
          "flow: a parked delivery field is not one this engine wrote");
    out = reclaim_malloc(n + 1);
    CHECK(out, "flow: OOM reading a parked delivery");
    memcpy(out, end + 1, n);
    out[n] = 0;
    *p = end + 1 + n;
    return out;
}

void flow_deliveries_parse(Flow *f, const char *text)
{
    const char *p = text;

    DCHECK(f->cand_dn == 0 && text && *text,
           "parked deliveries were read onto a candidate that has some, or from nothing");
    while (*p) {
        char *src = delivery_field(&p), *val = delivery_field(&p);

        flow_delivery_add(f, src, val);
        free(src);
        free(val);
    }
}

void flow_gates_parse(Flow *f, const char *text)
{
    const char *p = text;

    DCHECK(f->cand_gn == 0 && text && *text, "parked gates were read onto a candidate that has some, or from nothing");
    while (*p) {
        char *src = delivery_field(&p), *val = delivery_field(&p);

        flow_gate_add(f, src, val);
        free(src);
        free(val);
    }
}

void flow_cosource_add(Flow *f, const char *src)
{
    char **grown;

    DCHECK(src && *src, "a co-source was added with no source");
    for (int i = 0; i < f->cand_con; i++)
        DCHECK(strcmp(f->cand_co[i], src), "a co-source was added that the candidate already reads");
    grown = realloc(f->cand_co, (size_t)(f->cand_con + 1) * sizeof *grown);
    CHECK(grown, "flow: OOM growing a candidate's co-sources");
    f->cand_co = grown;
    f->cand_co[f->cand_con] = reclaim_strdup(src);
    CHECK(f->cand_co[f->cand_con], "flow: OOM copying a co-source");
    f->cand_con++;
}

void flow_serve_set(Flow *f, const char *method, const char *url, const char *src)
{
    DCHECK(f->cand_serve_url == NULL && method && *method && url && *url && src && *src,
           "a candidate was given a second request its server answers, or one with no method, URL or source");
    f->cand_serve_method = reclaim_strdup(method);
    f->cand_serve_url = reclaim_strdup(url);
    f->cand_serve_src = reclaim_strdup(src);
    CHECK(f->cand_serve_method && f->cand_serve_url && f->cand_serve_src, "flow: OOM giving a candidate the request its server answers");
}

void flow_cosources_copy(Flow *dst, const Flow *src)
{
    DCHECK(dst->cand_con == 0, "a candidate's co-sources were copied over ones it already had");
    for (int i = 0; i < src->cand_con; i++) flow_cosource_add(dst, src->cand_co[i]);
    dst->cand_lead = src->cand_lead;
    DCHECK(dst->cand_head == NULL, "a candidate's head was copied over one it already had");
    if (src->cand_head) {
        dst->cand_head = reclaim_strdup(src->cand_head);
        CHECK(dst->cand_head, "flow: OOM copying a candidate's head");
    }
    if (src->cand_serve_url) flow_serve_set(dst, src->cand_serve_method, src->cand_serve_url, src->cand_serve_src);
}

void flow_parse_add(Flow *f, char *base, char *input, char *out)
{
    char **grown;

    DCHECK(base && input && out, "a candidate's URL parse was kept with a part missing");
    grown = realloc(f->cand_parse, (size_t)(f->cand_parse_n + 1) * 3 * sizeof *grown);
    CHECK(grown, "flow: OOM keeping a candidate's URL parse");
    f->cand_parse = grown;
    grown[3 * f->cand_parse_n] = base;
    grown[3 * f->cand_parse_n + 1] = input;
    grown[3 * f->cand_parse_n + 2] = out;
    f->cand_parse_n++;
}

void flow_parses_copy(Flow *dst, const Flow *src)
{
    DCHECK(dst->cand_parse_n == 0, "a candidate's URL parses were copied over ones it already had");
    for (int i = 0; i < src->cand_parse_n; i++) {
        char *b = reclaim_strdup(src->cand_parse[3 * i]), *in = reclaim_strdup(src->cand_parse[3 * i + 1]),
             *o = reclaim_strdup(src->cand_parse[3 * i + 2]);

        CHECK(b && in && o, "flow: OOM copying a candidate's URL parse");
        flow_parse_add(dst, b, in, o);
    }
}

char *flow_cosources_text(const Flow *f)
{
    size_t len = 1, o = 0;
    char *out;

    if (f->cand_con == 0) return NULL;
    for (int i = 0; i < f->cand_con; i++) len += strlen(f->cand_co[i]) + 21;
    out = reclaim_malloc(len);
    CHECK(out, "flow: OOM spelling a candidate's co-sources");
    for (int i = 0; i < f->cand_con; i++)
        o += (size_t)snprintf(out + o, len - o, "%zu:%s", strlen(f->cand_co[i]), f->cand_co[i]);
    return out;
}

void flow_cosources_parse(Flow *f, const char *text)
{
    const char *p = text;

    DCHECK(f->cand_con == 0 && text && *text,
           "parked co-sources were read onto a candidate that has some, or from nothing");
    while (*p) {
        char *src = delivery_field(&p);

        flow_cosource_add(f, src);
        free(src);
    }
}

void flow_user_act_push(Flow *f, char *act, int at) {
    user_act_append(f, act, at, 0);
    flow_observed_class_moved(f);
}

void flow_recipe_act_push(Flow *f, const char *by, const char *kind, uint32_t doc, const char *target,
                          const char *detail, const char *readiness)
{
    FlowAct *grown = realloc(f->recipe_acts, (size_t)(f->recipe_acts_n + 1) * sizeof *grown), *a;
    uint64_t last = 0;
    int replies = 0;
    bool delivered = false;

    CHECK(grown != NULL, "flow: OOM recording an act of a path's recipe");
    f->recipe_acts = grown;
    /* Up to the newest reply that was delivered: one that is here and still to be delivered comes after the act. */
    for (const ReplyTrailRow *t = f->trail; t; t = reply_trail_up(t)) {
        if (!delivered && pending_slot_stands(f->pending, reply_trail_slot(t))) continue;
        delivered = true;
        if (replies && last == reply_trail_id(t)) continue;
        last = reply_trail_id(t);
        replies++;
    }
    a = &f->recipe_acts[f->recipe_acts_n++];
    a->by = reclaim_strdup(by); a->kind = reclaim_strdup(kind); a->target = reclaim_strdup(target);
    a->detail = reclaim_strdup(detail); a->readiness = reclaim_strdup(readiness);
    CHECK(a->by && a->kind && a->target && a->detail && a->readiness, "flow: OOM recording an act of a path's recipe");
    a->doc = doc;
    a->replies = replies;
    a->entail_key = NULL;
    a->entail_arm = NULL;
    a->entail_n = 0;
}

void flow_recipe_act_entail(Flow *f, const char *key, int arm)
{
    FlowAct *a;
    char **keys;
    unsigned char *arms;

    DCHECK(f->recipe_acts_n > 0 && key != NULL && (arm == 0 || arm == 1),
           "a truth was stated of a path's newest act where the path holds no act, of no question, or of no arm");
    a = &f->recipe_acts[f->recipe_acts_n - 1];
    keys = realloc(a->entail_key, (size_t)(a->entail_n + 1) * sizeof *keys);
    CHECK(keys != NULL, "flow: OOM stating what an act entails");
    a->entail_key = keys;
    arms = realloc(a->entail_arm, (size_t)(a->entail_n + 1));
    CHECK(arms != NULL, "flow: OOM stating what an act entails");
    a->entail_arm = arms;
    a->entail_key[a->entail_n] = reclaim_strdup(key);
    CHECK(a->entail_key[a->entail_n] != NULL, "flow: OOM stating what an act entails");
    a->entail_arm[a->entail_n++] = (unsigned char)arm;
}

/* Releases `f`'s recipe acts, and the person's as gestures. */
static void recipe_acts_release(Flow *f)
{
    for (int i = 0; i < f->recipe_acts_n; i++) {
        FlowAct *a = &f->recipe_acts[i];

        free(a->by); free(a->kind); free(a->target); free(a->detail); free(a->readiness);
        for (int e = 0; e < a->entail_n; e++) free(a->entail_key[e]);
        free(a->entail_key);
        free(a->entail_arm);
    }
    free(f->recipe_acts);
    f->recipe_acts = NULL;
    f->recipe_acts_n = 0;
    person_gestures_release(&f->gestures);
}
void flow_attacker_act_push(Flow *f, char *act, int at) {
    user_act_append(f, act, at, 1);
    flow_observed_class_moved(f);
}

/* How many of the flow's acts a victim performs. */
static int victim_acts(const Flow *f)
{
    int n = 0;

    for (int i = 0; i < f->user_acts_n; i++) n += !f->user_act_attacker[i];
    return n;
}

void flow_act_asked_push(Flow *f, char *key)
{
    char **asked;

    DCHECK(key != NULL && !flow_act_asked(f, key), "an act question was recorded about no act, or twice");
    asked = realloc(f->acts_asked, (size_t)(f->acts_asked_n + 1) * sizeof *asked);
    CHECK(asked, "engine: OOM recording an act question");
    f->acts_asked = asked;
    f->acts_asked[f->acts_asked_n++] = key;
}

bool flow_act_asked(const Flow *f, const char *key)
{
    for (int i = 0; i < f->acts_asked_n; i++) if (!strcmp(f->acts_asked[i], key)) return true;
    return false;
}

void flow_act_asked_drop(Flow *f, const char *key)
{
    int i = 0;

    while (i < f->acts_asked_n && strcmp(f->acts_asked[i], key)) i++;
    DCHECK(i < f->acts_asked_n, "an act question was taken back that the flow was not asked");
    if (i == f->acts_asked_n) return;
    free(f->acts_asked[i]);
    f->acts_asked[i] = f->acts_asked[--f->acts_asked_n];
}

void flow_acts_asked_release(Flow *f)
{
    for (int i = 0; i < f->acts_asked_n; i++) free(f->acts_asked[i]);
    free(f->acts_asked);
    f->acts_asked = NULL;
    f->acts_asked_n = 0;
}

void flow_reader_owed(Flow *f, int k)
{
    for (int i = 0; i < f->readers_owed_n; i++) if (f->readers_owed[i] == k) return;
    f->readers_owed = reclaim_realloc(f->readers_owed, (size_t)(f->readers_owed_n + 1) * sizeof *f->readers_owed);
    CHECK(f->readers_owed, "engine: OOM keeping the pages that use what a path stored");
    f->readers_owed[f->readers_owed_n++] = k;
}

int flow_reader_take(Flow *f)
{
    int k;

    if (!f->readers_owed_n) return -1;
    k = f->readers_owed[0];
    f->readers_owed_n--;
    memmove(f->readers_owed, f->readers_owed + 1, (size_t)f->readers_owed_n * sizeof *f->readers_owed);
    return k;
}

void flow_user_acts_copy(Flow *dst, const Flow *src)
{
    DCHECK(dst->user_acts_n == 0 && dst->acts_asked_n == 0,
           "an arm's acts were copied over ones it already had");
    for (int i = 0; i < src->user_acts_n; i++) {
        char *act = reclaim_strdup(src->user_acts[i]);

        CHECK(act, "engine: OOM copying a scroll act");
        user_act_append(dst, act, src->user_act_at[i], src->user_act_attacker[i]);
    }
    for (int i = 0; i < src->acts_asked_n; i++) {
        char *key = reclaim_strdup(src->acts_asked[i]);

        CHECK(key, "engine: OOM copying an act question");
        flow_act_asked_push(dst, key);
    }
    for (int i = 0; i < src->readers_owed_n; i++) flow_reader_owed(dst, src->readers_owed[i]);
    DCHECK(dst->recipe_acts_n == 0, "an arm's recipe acts were copied over ones it already had");
    for (int i = 0; i < src->recipe_acts_n; i++) {
        const FlowAct *a = &src->recipe_acts[i];

        flow_recipe_act_push(dst, a->by, a->kind, a->doc, a->target, a->detail, a->readiness);
        dst->recipe_acts[i].replies = a->replies;
        for (int e = 0; e < a->entail_n; e++) flow_recipe_act_entail(dst, a->entail_key[e], a->entail_arm[e]);
    }
    person_gestures_copy(&dst->gestures, &src->gestures);
}

/* Move `f` to class `to` in its own family: off its old class's treap and onto the new one's. */
static void flow_site_move(Flow *f, FlowSite *to) {
    int in = f->ix_in, sx[SX_N];
    DCHECK(f->at != NULL && to->fam == f->family,
           "a member was moved to a site with no site to leave, or into another family's ledger");
    if (to == f->at) return;
    if (in) flow_ix_remove(f);
    for (int k = 0; k < SX_N; k++)
        if ((sx[k] = f->sx_in[k]) != 0) flow_sx_remove(f, k);
    flow_site_leave(f);
    flow_site_join(f, to);
    if (in) flow_ix_insert(f);
    for (int k = 0; k < SX_N; k++)
        if (sx[k]) flow_sx_insert(f, k);
    frontier_rank_changed();
}

/* `us` more service at code site `c`: every class standing there reads it, so each is re-filed. */
static void flow_code_charge(FlowCodeSite *c, int64_t us) {
    if (c->served == 0 && us > 0) pick_ledger_site_served(c->kind, c->key);
    c->served += us;
    g_site_work += us;
    if (c->kind == FLOW_SITE_COMPILE) g_compile_site_work += us;
    for (FlowSite *st = c->classes; st; st = st->cnext) {
        flow_ix_site_sync(st);
        for (int k = 0; k < SX_N; k++)
            if (st->sx_bin[k]) flow_sx_site_sync(st, k);
    }
    frontier_rank_changed();
}

/* Whether `f` re-executes below the coordinate its rebuild recorded: its work there is the recipe's, charged once
   when the path first ran it. Read off the coordinate at the step's open, which only the step's close moves. */
int flow_in_prefix(const Flow *f) {
    return f->resume_armed && f->pc.path_work < f->resume_pc.path_work;
}

bool flow_short_of_park(const Flow *f) {
    return f->resume_armed && !f->resume_met && f->pc.path_work <= f->resume_pc.path_work &&
           f->pc.stand_moves < f->resume_pc.stand_moves;
}

bool flow_replays(const Flow *f) { return f->resume_armed && (!f->resume_met || flow_in_prefix(f)); }

/* Whether the pager's tail may not sell `f`: a stub is sold already, and a rebuilt member that has run nothing new
   holds only what its recipe rebuilds. Selling that one restarts its replay at the baseline, and the replay rests
   where it rested before, so a pressure that outlasts the replay would sell it at the same rest each time and it
   would never run on. Its exemption ends with the first step that opened where its parked path stood; the
   coordinate alone does not say it stands there, since a drive row's rungs and their forks retire no work. */
static int flow_sale_exempt(const Flow *f) { return f->cold || (f->resume_armed && f->resume_past < 2); }

/* Whether `f`'s path holds a mark (`raised` by its own arms or not), as a request states it. `at` is where its parked
   path first held it (`forced_at` and its fellows of the parked counters): from there on a rebuilt path holds it,
   below its parked coordinate too, where a request no reply or refusal of its recipe answers is asked again
   (engine.c's reply_trail_recorded, refusal_answer). A release build whose replay lost the mark states it. */
static int flow_mark_held(const Flow *f, int64_t at, int raised) {
    const int64_t held = at - 1 < f->resume_pc.path_work ? at - 1 : f->resume_pc.path_work;
    int64_t now;

    if (raised || !f->resume_armed || at == 0) return raised;
    now = engine_path_coord(f);
    DCHECKF(now <= held || (f == g_running && decide_order_owed()),
            "a rebuilt member's mark was read at path work %lld, past %lld where its parked path held it, and its "
            "replay had not raised it — a decision, a pin, an act or a peer's delivery it met raised no mark",
            (long long)now, (long long)held);
    return now >= held;
}

/* The running member's step closed: `resume_past` counts it where the member stands past its parked series, and the
   marks it was parked with stand on its own counters from its coordinate on, for its next park. Its class is what it
   was parked with up to there and its path's from there (flow_observed_class), and no write marks the crossing. */
static void flow_resume_step_closed(Flow *f) {
    if (!f->resume_armed) return;
    flow_observed_class_moved(f);
    if (!flow_in_prefix(f)) {
        if (!f->pc.forced_at) f->pc.forced_at = f->resume_pc.forced_at;
        if (!f->pc.pinned_at) f->pc.pinned_at = f->resume_pc.pinned_at;
        if (!f->pc.driven_at) f->pc.driven_at = f->resume_pc.driven_at;
    }
    if (f->resume_met && f->resume_past < 2) f->resume_past++;
}

/* `us` units of re-execution run standing at code site `c` (NULL for an act site), counted and charged to nothing. */
static void flow_prefix_charge(const FlowCodeSite *c, int64_t us) {
    g_prefix_work += us;
    if (c && c->kind == FLOW_SITE_COMPILE) g_prefix_compile_site_work += us;
}

void flow_pull_begin(void) {
    DCHECK(g_running != NULL && g_running->at != NULL, "a turn was opened with no flow running, or at no site");
    g_pull_of = g_running;
    g_pull_at = g_running->at->code;
}
void flow_pull_end(void) { g_pull_of = NULL; g_pull_at = NULL; }

/* The code site the running member's work is charged to: its pull's, and past the pull the one it stands at. A
   compile is charged where it is ranked in either case (FLOW_SITE_COMPILE). */
static FlowCodeSite *flow_service_site(void) {
    FlowCodeSite *at = g_running->at->code;
    return g_pull_of == g_running && at->kind != FLOW_SITE_COMPILE ? g_pull_at : at;
}

void flow_site_bank_running(int64_t us) {
    DCHECK(g_running != NULL && g_running->at != NULL && us >= 0,
           "work was banked to a site with no flow running, at no site, or as a negative amount");
    if (us == 0) return;
    g_running->site_banked += us;
    if (flow_in_prefix(g_running)) flow_prefix_charge(g_running->at->code, us);
    else flow_code_charge(flow_service_site(), us);
}

/* The class `f` belongs in at code site (`kind`, `key`): its own drive count and priced decisions beside it. */
static FlowSite *flow_site_for(Flow *f, int kind, uint64_t key) {
    return flow_site_of(f->family, kind, key, f->orphan_seen, flow_priced(f), flow_share_of(f));
}

/* The stand series of the members that have departed (flow.h's flow_stand_series), folded at flow_remove. */
static uint64_t g_stand_digest_gone;
static int64_t g_stand_moves_gone;

static uint64_t stand_fold(uint64_t h, uint64_t v) {
    for (int i = 0; i < 8; i++) { h ^= (v >> (8 * i)) & 0xff; h *= 1099511628211ULL; }
    return h;
}

/* Members the cold tier rebuilt with their parked counters, and of those that reached the parked stand series'
   move count, the ones whose series agreed and the ones whose series left it (flow.h's `resume_met`). Lifetime. */
static long g_resume_armed, g_resume_met, g_resume_left, g_resume_moot;

void flow_settled(Flow *f) {
    DCHECK(f != NULL && f->cand_src != NULL, "a member that asks no question was ended as one another run settled");
    if (f->cand_measured) return;
    f->cand_measured = 1;
    f->resume_moot = f->resume_armed && !f->resume_met;
    g_resume_moot += f->resume_moot;
}
long flow_resume_moot(void) { return g_resume_moot; }

void flow_resume_arm(Flow *f, const FlowPathCounters *parked, bool restored) {
    DCHECK(f != NULL && parked != NULL && !f->resume_armed && f->pc.stand_moves == 0 && f->pc.path_work == 0,
           "a member was handed parked path counters twice, or after its replay had moved — the cold tier hands "
           "them to the flow it has just rebuilt from the baseline");
    f->resume_pc = *parked;
    f->resume_armed = 1;
    f->resume_restored = restored;
    g_resume_armed++;
}

/* The restored members that have departed (flow.h's flow_restored_census), folded at flow_remove. */
static FlowRestored g_restored_gone;
static void flow_restored_add(FlowRestored *r, const Flow *f) {
    r->members++;
    r->prefix_work += f->resume_pc.path_work;
    r->charged_work += f->pc.path_work - f->resume_pc.path_work;
    r->parks += f->park_slots;
    r->picked += f->picks > 0;
    r->emitters += f->val > 0.0;
}
void flow_restored_census(FlowRestored *live, FlowRestored *gone) {
    DCHECK(live != NULL && gone != NULL, "the restored members' census was asked for with nowhere to put it");
    *live = (FlowRestored){ 0 };
    for (int i = 0; i < g_flows_n; i++)
        if (FLOW_AT(i)->resume_restored) flow_restored_add(live, FLOW_AT(i));
    *gone = g_restored_gone;
}

void flow_resume_stand(long *armed, long *met, long *left) {
    DCHECK(armed != NULL && met != NULL && left != NULL, "the resumed stand census was asked for with nowhere to put it");
    *armed = g_resume_armed;
    *met = g_resume_met;
    *left = g_resume_left;
}

void flow_resume_standing(long *stubs, long *unmet) {
    DCHECK(stubs != NULL && unmet != NULL, "the resumed members standing were asked for with nowhere to put them");
    *stubs = *unmet = 0;
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);

        *stubs += f->resume_stub || (f->cold && f->restore != NULL);
        *unmet += f->resume_armed && !f->resume_met;
    }
}

/* A rebuilt member reaches its parked stand series' move count: it stands where its parked path stood when the
   digests are equal and its next move (at `coord`, -1 at departure) is past the parked coordinate. Engine work is a
   function of the path, so a member replayed by re-execution and one restored from its counters both reach the
   parked series move for move, and their work series with it; a difference is a charge that read state other flows
   wrote. Counted in both builds (`standMet`, `standLeft`) and asserted in a dev build. Asked once, on the way past
   the parked point. */
static void flow_resume_meet(Flow *f, int64_t coord) {
    bool same = f->pc.stand_digest == f->resume_pc.stand_digest && f->pc.work_digest == f->resume_pc.work_digest &&
                (coord < 0 || coord >= f->resume_pc.framed_work);

    f->resume_met = 1;
    if (same) g_resume_met++; else g_resume_left++;
    if (f->resume_moot) { f->resume_moot = 0; g_resume_moot--; }
    DCHECKF(f->pc.stand_digest == f->resume_pc.stand_digest,
            "a member the cold tier rebuilt (%s) reached its parked stand series' %lld moves on a different series "
            "(digest %llx at framed work %lld, parked %llx at %lld) — its rebuild moved its stand where the parked "
            "path did not, skipped a move it made, or was charged work at another coordinate",
            f->resume_restored ? "restored" : "replayed", (long long)f->pc.stand_moves,
            (unsigned long long)f->pc.stand_digest, (long long)f->pc.framed_work,
            (unsigned long long)f->resume_pc.stand_digest, (long long)f->resume_pc.framed_work);
    DCHECKF(f->pc.work_digest == f->resume_pc.work_digest,
            "a member the cold tier rebuilt (%s) reached its parked stand series' %lld moves on that series with a "
            "different work series (digest %llx, parked %llx, at path work %lld against the park's %lld) — its "
            "rebuild ran frameless work or a birth on the other side of one of those moves than its parked path did",
            f->resume_restored ? "restored" : "replayed", (long long)f->pc.stand_moves,
            (unsigned long long)f->pc.work_digest, (unsigned long long)f->resume_pc.work_digest,
            (long long)f->pc.path_work, (long long)f->resume_pc.path_work);
    DCHECKF(coord < 0 || coord >= f->resume_pc.framed_work,
            "a rebuilt member's %s path made a move at framed work %lld, before the parked coordinate %lld, that "
            "its parked path had not made — the two series share the parked one's moves and no other below it",
            f->resume_restored ? "restored" : "replayed", (long long)coord, (long long)f->resume_pc.framed_work);
}

/* A rebuilt member's step has run work past its parked coordinate, so every move its parked path made at or below
   the coordinate is made (a move at the coordinate itself, such as a unit's entry, comes before the work past it).
   Having made no move past the parked count on the way (flow_stand_at would have met it), it stands where the parked
   path stood when it holds the parked count of moves. A step that closes at the coordinate itself holding that count
   stands there too, as the parked path's park did; holding fewer, its moves at the coordinate are still to come, and so
   is a wait the parked path made there, which moves its reply clock and lands replies with no work and no move. Its
   next move may come at no later pick, since the value order need not pick the member again, so the meet is asked
   here, at a point of the path. Asked at each step's close. */
static void flow_resume_reach(Flow *f) {
    if (!f->resume_armed || f->resume_met || f->pc.path_work < f->resume_pc.path_work) return;
    if (f->pc.path_work == f->resume_pc.path_work &&
        (f->pc.stand_moves < f->resume_pc.stand_moves || f->pc.reply_skip < f->resume_pc.reply_skip ||
         f->pc.replies_taken < f->resume_pc.replies_taken))
        return;
    DCHECKF(f->pc.stand_moves == f->resume_pc.stand_moves,
            "a replayed member reached its parked coordinate (path work %lld, parked %lld) with %lld stand moves, "
            "where its parked path had made %lld — its replay made fewer moves below the coordinate than the parked "
            "path did", (long long)f->pc.path_work, (long long)f->resume_pc.path_work, (long long)f->pc.stand_moves,
            (long long)f->resume_pc.stand_moves);
    if (f->pc.stand_moves != f->resume_pc.stand_moves) {
        f->resume_met = 1;
        g_resume_left++;
        return;
    }
    flow_resume_meet(f, f->pc.framed_work);
}

void flow_resume_leave(void) {
    Flow *f = g_running;
    FlowPathCounters at;
    int in, sx[SX_N];

    DCHECK(f != NULL, "a replay left its recorded path with no flow running");
    if (!f->resume_armed || engine_path_coord(f) >= f->resume_pc.path_work) return;
    if (!f->journal.foreign)
        DFAILF("a rebuilt member left its recorded path at path work %lld, below its parked coordinate %lld: an input of "
               "its path was answered otherwise than in the recording (engine_provide's residual names the inputs a path "
               "keeps no record of). Build: that input answered from the recipe at the replay's park",
               (long long)engine_path_coord(f), (long long)f->resume_pc.path_work);
    at = f->pc;
    at.forced_at = f->resume_pc.forced_at;
    at.pinned_at = f->resume_pc.pinned_at;
    at.driven_at = f->resume_pc.driven_at;
    /* The coordinate is read by the member's keys, which are taken off the order while it changes. */
    if ((in = f->ix_in) != 0) flow_ix_remove(f);
    for (int k = 0; k < SX_N; k++)
        if ((sx[k] = f->sx_in[k]) != 0) flow_sx_remove(f, k);
    f->resume_pc = at;
    if (!f->resume_met) {
        f->resume_met = 1;
        g_resume_left++;
        if (f->resume_moot) { f->resume_moot = 0; g_resume_moot--; }
    }
    f->journal.left = true;
    /* What the recording was answered past here answers nothing this path asks. */
    f->trail = reply_trail_cut(f->trail, f->park_slots);
    journal_cut(&f->journal, JOURNAL_REFUSAL, (uint64_t)f->park_slots);
    /* Its birth lay on the recorded path too. */
    if (f->born_work > at.path_work) f->born_work = at.path_work;
    if (f->born_replies > at.replies_taken) f->born_replies = at.replies_taken;
    if (in) flow_ix_insert(f);
    for (int k = 0; k < SX_N; k++)
        if (sx[k]) flow_sx_insert(f, k);
    frontier_rank_changed();
}

void flow_stand_at(Flow *f, int kind, uint64_t key, int64_t coord, int64_t path, uint32_t births) {
    DCHECK(f != NULL && f->family != NULL && f->at != NULL &&
               kind >= FLOW_SITE_CODE && kind <= FLOW_SITE_COMPILE,
           "a code site was stood at by a flow outside the frontier, or with a kind the ledger does not name");
    DCHECKF(coord >= f->pc.framed_work && path - coord >= f->pc.path_work - f->pc.framed_work && births < 1024,
            "a member was stood at a code site at coordinate %lld and path work %lld, behind its own framed work "
            "%lld or its frameless work %lld, or with a birth share %u past a unit — both are the member's own "
            "counters at the move", (long long)coord, (long long)path, (long long)f->pc.framed_work,
            (long long)(f->pc.path_work - f->pc.framed_work), births);
    if (f->at->code->kind != kind || f->at->code->key != key) {
        if (f->resume_armed && !f->resume_met && f->pc.stand_moves == f->resume_pc.stand_moves)
            flow_resume_meet(f, coord);
        f->pc.stand_digest = stand_fold(stand_fold(stand_fold(f->pc.stand_digest, (uint64_t)coord), (uint64_t)kind), key);
        f->pc.work_digest = stand_fold(stand_fold(f->pc.work_digest, (uint64_t)path), births);
        f->pc.stand_moves++;
    }
    flow_site_move(f, flow_site_for(f, kind, key));
}

void flow_stand_series(uint64_t *digest, int64_t *moves) {
    uint64_t d = g_stand_digest_gone;
    int64_t m = g_stand_moves_gone;

    DCHECK(digest != NULL && moves != NULL, "the stand series was asked for with nowhere to put it");
    for (int i = 0; i < g_flows_n; i++) { d += FLOW_AT(i)->pc.stand_digest; m += FLOW_AT(i)->pc.stand_moves; }
    *digest = d;
    *moves = m;
}

/* See flow.h: the seed's statement of how much of this body the product had explored. The drive was assembled as
   a sibling, so flow_fork_inherit has already held it equal to its discoverer; this is the one term that differs,
   and it is written before the drive is ever dispatched. Two drives seeded at two instants may read two counts:
   the count is a fact about the product at the drive's arrival, as the clock it is placed at is, and not about any
   executed prefix, so nothing on either drive's path could make them agree. */
void flow_orphan_seen_restored(Flow *f) {
    DCHECK(f != NULL && (f->orphan || f->row) && f->started && f->restore == NULL && !f->resume_armed && f->at != NULL,
           "a drive count was restored on a member that is neither a drive nor a drive row the cold tier is keeping");
    flow_site_move(f, flow_site_for(f, f->at->code->kind, f->at->code->key));
}

void flow_set_orphan_seen(Flow *f, int64_t seen) {
    DCHECK(f != NULL && f->orphan && f->picks == 0 && seen >= 0 && f->at != NULL &&
               f->at->code->kind == FLOW_SITE_DRIVE,
           "a product drive count was written on a flow that is not a just-seeded, never-dispatched drive standing "
           "at its body — engine.c stands the drive at its body before it writes the count");
    f->orphan_seen = seen;
    flow_site_move(f, flow_site_for(f, f->at->code->kind, f->at->code->key));
}

static int64_t g_drives_waiting;
int64_t flow_drives_waiting(void) { return g_drives_waiting; }

void flow_dispatch_due_set(Flow *f, int due) {
    g_drives_waiting += due - f->dispatch_due;
    f->dispatch_due = due;
    DCHECK(g_drives_waiting >= 0, "more drives were dispatched than made");
}

bool flow_row_rank(Flow *f) {
    const int64_t was = f->orphan_seen;

    DCHECK((f->row & (FLOW_ROW_ACTS | FLOW_ROW_FRESH | FLOW_ROW_PAST)) && f->at != NULL,
           "a world that is no drive row, or one with no choice left, was ranked as one");
    if (f->orphan_want) return false;   /* a replay on its way to one recorded choice makes no other */
    f->orphan_seen = g_drives_waiting / FLOW_ROW_WAITING;
    if (f->at->seen != f->orphan_seen) flow_site_move(f, flow_site_for(f, f->at->code->kind, f->at->code->key));
    return f->orphan_seen > was;
}

/* The other kind of quantity in the weight. flow_credit_emit is a ledger entry: it records that something was
 * learned, so it is paid once and adds. This is a comparator reading: it records where a candidate stands, so it
 * is written, not added, and says the same thing however many times it is taken. A distance paid into a ledger
 * would have to be paid at most once per search, which makes every candidate after the first indistinguishable
 * from one that never started.
 *
 * Monotone, as an invariant rather than a clamp: a flow's payload is fixed for its life, so the longest run of it
 * any re-execution delivered can only be discovered, never undone. A later lower reading is another sample of the
 * same fixed question (taking it would let a page that writes the payload twice demote the flow for its second
 * write), so it is discarded, and the early return keeps the generation still for a rank that did not move.
 * Keyed on the flow passed, not the running flow: the observation is about a specific flow's bytes the caller
 * holds, so this is not a second way to ask which flow is running. */
void flow_observe_replay(Flow *f, long consumed, long total) {
    double frac;

    DCHECK(f != NULL,
           "an @S candidate's runway position was recorded against no flow — the fraction is one flow's progress "
           "along its own recorded path");
    DCHECK(f->cand_payload != NULL,
           "a runway position was recorded for a flow carrying no payload — the runway approaches a candidate's own "
           "source read, and decide.c asks it only of a candidate");
    DCHECK(total > 0 && consumed >= 0 && consumed <= total,
           "an @S candidate's runway position is outside [0, total] — `consumed` is the arms this run replayed and "
           "`total` the recorded path they are a prefix of, so the two came from different flows");
    /* Past the delivery this rung is pinned and may not be written, the ladder's own rule: the source read is
       behind this flow, and a live fraction would rank a delivered candidate whose recorded path runs on past its
       source read below an undelivered one that consumed all of its own. Asserted rather than skipped, because
       reaching here in that state means dec_replay still consumes arms for a flow whose delivery is recorded. */
    if (f->cand_retired) return;
    if (f->cand_rung >= FLOW_RUNG_DELIVERED) {
        DCHECK(f->cand_replay == 1.0,
               "a delivered @S candidate's runway fraction is not pinned at 1.0 — flow_observe_rung pins it at the "
               "delivery, so the pin was missed and the ladder's bottom two bands overlap");
        return;
    }
    /* The triple describes one sample, asserted on the way in. Below the delivery the fraction is exactly the
       division of the pair beside it, so a disagreement is two writers reaching these fields separately and the
       report built on the pair would contradict the comparator. Asserted after the pin's early return, because
       past the delivery the fraction is a policy and the pair the last observation, which may differ (see the
       field). */
    DCHECK((f->cand_replay_of == 0) == (f->cand_replay == 0.0),
           "an @S candidate's runway fraction and its arm pair disagree about whether a reading was ever taken — `of "
           "== 0` and a zero fraction both mean never observed, so one was written without the other");
    DCHECK(f->cand_replay_of == 0 ||
           f->cand_replay == (double)f->cand_replay_arms / (double)f->cand_replay_of,
           "an @S candidate's runway fraction is not the division of the pair stored beside it — the three are "
           "written together at one sample by the three assignments that end this function, and by nothing "
           "else, so a mismatch means the report's two "
           "halves and the comparator's one number are describing different moments, which is the exact "
           "defect holding a fraction as its halves exists to remove");
    frac = (double)consumed / (double)total;
    /* Monotone, as flow_observe_survival one rung down: a candidate's recorded path is fixed for its life, so the
       longest prefix any replay consumed can only be discovered, and a lower reading would demote a flow for a
       re-execution that diverged earlier. The early return keeps the frontier from re-ranking. */
    if (frac <= f->cand_replay) return;
    /* All three in one place, because the pair is the fraction and not a second observation of it; the asserts
       above enforce that on every later call. */
    f->cand_replay = frac;
    f->cand_replay_arms = consumed;
    f->cand_replay_of = total;
    flow_ix_rekey(f);   /* the fitness distance is an operand of the member's key in the order's index */
    frontier_rank_changed();
}

void flow_observe_survival(Flow *f, double frac) {
    DCHECK(f != NULL,
           "an @S candidate's surviving fraction was recorded against no flow — the distance is a fact about one "
           "flow's own payload");
    DCHECK(frac >= 0.0 && frac <= 1.0,
           "an @S candidate's surviving fraction is outside [0, 1] — it is the surviving run over the payload's own "
           "length, so it was measured against another denominator");
    DCHECK(f->cand_payload != NULL,
           "a surviving fraction was recorded for a flow carrying no payload — the fraction's denominator is the "
           "payload");
    if (f->cand_retired) return;
    /* And the rung below this one, the ladder's order asserted from its own side. A payload says the substitution
       was installed, not that it happened, and the run about to be recorded is a run of the payload's bytes in a
       string, which the page's own text matches just as readily because a breakout is punctuation. solve.c's three
       candidate-arm entries return before here unless the substituting component reports it performed; this is the
       same statement one layer down, so a fourth sink class or route cannot forget to ask. It also makes
       flow_distance's `cand_surv + cand_rung` sound: the fraction is arithmetically below the delivery and
       chronologically above it, and this asserts that a nonzero fraction at rung 0 cannot exist. */
    DCHECK(f->cand_rung >= FLOW_RUNG_DELIVERED,
           "an @S survival fraction is being recorded for a flow not observed to deliver its payload — the run "
           "measured would be the page's own bytes coinciding with the candidate's");
    if (frac <= f->cand_surv) return;  /* not an improvement: the rank did not move, so nothing may re-rank */
    f->cand_surv = frac;
    flow_ix_rekey(f);   /* as flow_observe_replay */
    frontier_rank_changed();
}

/* The same quantity one rung up; flow.h says why the writers are separate entry points, why the ladder's bottom rung
 * sits below every stage @S names, and why the fire is not on it. Everything flow_observe_survival says about a
 * reading rather than a payment holds here; this adds the order, which the fraction does not have.
 *
 * The order is asserted rather than arranged. Each escape site in solve.c runs downstream of the arrival site on
 * the same string of the same flow, and both downstream of a delivery (every candidate-arm sink entry returns at its
 * door unless this flow's substitution was performed), so the predecessor is always recorded, except where it
 * matters: the arrival write is refused for a candidate the search's delivery table has contradicted, and an
 * escape past a refused arrival would give that candidate the rank of one that arrived and escaped.
 *
 * A re-delivery is not a demotion. A candidate restarted rather than resumed (decide_enter clears the component's
 * per-flow state) replays from the baseline and delivers again, so this is called with FLOW_RUNG_DELIVERED for a
 * flow already on ARRIVED. The early return is the whole handling: the payload is fixed, so a lower later sample is
 * another look at a fixed answer, never an un-delivery. */
void flow_observe_rung(Flow *f, int rung) {
    DCHECK(f != NULL,
           "an @S candidate's rung was recorded against no flow — a rung is a fact about one flow's own bytes at one "
           "sink");
    DCHECK(rung == FLOW_RUNG_DELIVERED || rung == FLOW_RUNG_ARRIVED || rung == FLOW_RUNG_ESCAPED,
           "an @S rung outside the ladder was recorded — the rungs are the numerator over FLOW_RUNGS_N, so this "
           "would put the fitness term outside [0, 1]");
    DCHECK(f->cand_payload != NULL,
           "a rung was recorded for a flow carrying no payload — a rung says where this flow's injected bytes stood");
    if (f->cand_retired) return;
    DCHECK(rung <= f->cand_rung + 1,
           "an @S candidate skipped a rung — its bytes were recorded escaping a context they were never recorded "
           "arriving in, so the two observations are about different strings or the arrival was refused for this "
           "payload");
    if (rung <= f->cand_rung) return;  /* not an improvement: the rank did not move, so nothing may re-rank */
    f->cand_rung = rung;
    /* And the runway beneath it is complete, by definition rather than observation: a flow cannot hold a rung
       without its predecessor, and rung zero is the approach to the source read this delivery reports at. Written
       here rather than left to dec_replay because the recorded path may run past the source read, and a delivered
       candidate reading a fraction below 1.0 would rank beneath an undelivered one that consumed all of its path.
       Pinned, the bottom bands are disjoint ([0, 0.2] undelivered, [0.4, 0.6] delivered). Unconditional because a
       rung is reached once (the early return), and idempotent because 1.0 is the fraction's ceiling.
       The pair beside it is not pinned: the pin is by definition, so an arm count here would be invented (a
       candidate can reach its source read having replayed nothing). Past this line the fraction is where the
       comparator stands and the pair what was last observed, which is why flow_observe_replay asserts their
       identity only below the delivery. */
    f->cand_replay = 1.0;
    flow_ix_rekey(f);   /* as flow_observe_replay: the rung and the pinned fraction are both its operands */
    frontier_rank_changed();
}

/* A fitness is a promise of a finding, and once the search has fired the product holds that finding, so a promise
   of it orders nothing ("value is novelty against the product"). The member runs on; its ladder no longer lifts its
   share, and the observers do not rebuild it. Without this, a fired search's remaining candidates, which escaped,
   would keep the largest weight on their share for a finding the product already holds. A probe past its write
   is the same case: it cannot fire, so its delivered and survival rungs would lift its arms above the breakouts
   built from its own measurement. The pair goes with the fraction, so flow_observe_replay's identity still holds
   of what is left. */
void flow_retire_fitness(Flow *f) {
    DCHECK(f != NULL && f->cand_payload != NULL, "a fitness was retired from no flow, or from one with no payload");
    if (f->cand_retired) return;
    f->cand_retired = 1;
    f->cand_replay = 0.0; f->cand_replay_arms = 0; f->cand_replay_of = 0;
    f->cand_surv = 0.0;
    f->cand_rung = 0;
    flow_ix_rekey(f);
    frontier_rank_changed();
}

/* A third kind of quantity, which is neither a ledger nor a comparator and is not read by flow_weight. It is a fact
 * about the path, whether this flow ever took an arm the concrete example contradicts, recorded so that a request
 * the flow builds afterwards declares itself forced rather than derived (a request carries the provenance of its
 * values; see `path_forced` in flow.h for why no value can answer it).
 *
 * It decides which share of the thread the flow draws on (flow_share_of) and is no term of the weight: a fork is
 * rank-neutral, so both arms of a forced branch are worth what their parent is worth at the branch. Idempotent by
 * the assignment: a path cannot un-take an arm. */
void flow_mark_forced_arm(FlowForcedBy by) {
    /* No `if (g_running)` guard, for flow_age_running's reason: every caller marks a flow it stands in. decide.c's
       two decision seams (a bytecode branch, and a native operation's outcome fork over a machine's stated real
       completion) reach here only with a flow switched in, and engine.c's two exploration seams (a declined
       request's failure arm, a modelled close request's arrival) assert `flow_running() == f` before calling. A
       mark with nothing running would leave the path's later requests declaring themselves derived. The standing
       list of callers is flow.h's, beside `path_forced`. */
    DCHECK(g_running != NULL,
           "an arm contradicting its own example was recorded with no flow running — the contradiction is a fact "
           "about one flow's path");
    DCHECK(by > FLOW_FORCED_NONE && by < FLOW_FORCED_BY_N && (g_running->path_forced == 0) ==
               (g_running->forced_by == FLOW_FORCED_NONE),
           "a forced arm was marked with no producer, or a flow's first producer disagrees with its forced mark");
    /* A session that does not fork runs the person's own world (main.c's qjs_set_observed_world): every value it
       reads is observed, so no arm it takes can contradict its example, and the window would show a world nobody
       observed. */
    DCHECKF(engine_session_forks(),
            "the person's own world took an arm its example contradicts (producer %d, solver/flow.h's FlowForcedBy) "
            "— that producer is reachable in a session that explores nothing; make it unreachable there", (int)by);
    if (!g_running->path_forced) g_running->forced_by = by;
    g_running->path_forced = 1;
    flow_marks_counted(g_running, g_running);
    flow_observed_class_moved(g_running);
}

void flow_mark_supposed(void) {
    DCHECK(g_running != NULL, "a decision the page is not known to take was recorded with no flow running");
    DCHECK(engine_session_forks(), "the person's own world took a decision no observation picked");
    g_running->path_supposed |= FLOW_SUPPOSED_OWN;
}

void flow_mark_beside(void) {
    DCHECK(g_running != NULL && engine_session_forks(),
           "an arm beside the page's own run was taken with no flow running, or in the person's own world");
    if (g_running->path_beside) return;
    g_running->path_beside = 1;
    flow_observed_class_moved(g_running);
}

void flow_take_peer_marks(Flow *f, FlowPeerMarks m) {
    DCHECK(f != NULL, "another instance's flow's marks were written onto no flow");
    DCHECK((m.forced == 0 || m.forced == 1) && (m.pinned == 0 || m.pinned == 1) && (m.driven == 0 || m.driven == 1) &&
               (m.sent == 0 || m.sent == 1),
           "another instance's flow's marks are not bits — engine.c composes them from the wire's three "
           "words");
    DCHECK(!m.forced || engine_session_forks(),
           "the person's own world took a forced flow's act from another instance — a forced world's navigation, "
           "delivery or operation reached a timeline of the world the window shows");
    if (m.forced && !f->path_forced) f->forced_by = FLOW_FORCED_PEER;
    if (m.sent && (m.forced || m.driven)) f->path_supposed |= FLOW_SUPPOSED_PEER;
    f->path_forced |= m.forced;
    f->path_peer_pinned |= m.pinned;
    f->path_peer_driven |= m.driven;
    flow_marks_counted(f, f);
    flow_observed_class_moved(f);
}

int flow_drives_called(const Flow *f) {
    return !f->orphan ? 0 : f->orphan_want ? f->orphan_claim_at : f->orphan_chain_n;
}

int flow_path_driven(const Flow *f) {
    DCHECK(f != NULL, "a flow was asked whether it is this tool's own act, of no flow");
    DCHECK(f->orphan == 0 || f->orphan == 1,
           "a flow's orphan mark is neither set nor clear — engine.c's orphan seed writes it as a constant and a "
           "fork copies it, so any other value is memory this field does not own");
    DCHECK(!f->cand_src == (f->fire.kind == FIRE_NONE) &&
               (!f->cand_src || (f->fire.kind == FIRE_REQUEST ? !f->cand_payload != !f->compose : !!f->cand_payload)) &&
               (!f->compose || f->cand_src),
           "a candidate session is missing its payload and composes none, a verification holds both, or its fire "
           "target disagrees with whether it is one");
    DCHECK(f->path_peer_driven == 0 || f->path_peer_driven == 1,
           "a flow's peer drive mark is neither set nor clear — flow_take_peer_marks writes it as a bit");
    return flow_mark_held(f, f->resume_pc.driven_at,
                          flow_drives_called(f) > 0 || f->user_acts_n > 0 || f->cand_src != NULL || f->path_peer_driven);
}

int flow_attacker_acts_only(const Flow *f) {
    return f->user_acts_n > 0 && victim_acts(f) == 0 && !f->orphan && !f->cand_src && !f->path_peer_driven;
}

int flow_path_victim_driven(const Flow *f) {
    DCHECK(f != NULL, "a flow was asked whether a victim act or a drive gates its path, of no flow");
    return flow_drives_called(f) > 0 || victim_acts(f) > 0 || f->cand_src != NULL || f->path_peer_driven;
}

int flow_path_victim_act(const Flow *f) {
    int called;

    DCHECK(f != NULL, "a flow was asked whether a victim act stands on its path, of no flow");
    if (victim_acts(f) > 0) return 1;
    if (!f->orphan) return 0;
    called = f->orphan_want ? f->orphan_claim_at : f->orphan_chain_n;
    DCHECK(called >= 0 && called <= f->orphan_chain_n,
           "a drive's built-call count lies outside its chain — the claim advances one member at a time");
    for (int k = 0; k < called; k++)
        if (f->orphan_acts[k] && !strstr(f->orphan_acts[k], "\"kind\":\"message\"")) return 1;
    return 0;
}

FlowPathMarks flow_path_marks(const Flow *f) {
    const int forced = flow_path_forced(f);
    FlowPathMarks m = { forced, forced && !f->path_forced ? FLOW_FORCED_PARKED : f->forced_by,
                        f->path_supposed, f->path_beside, FLOW_BRANCH_NONE,
                        flow_path_pinned(f) && !f->path_peer_pinned,
                        f->path_peer_driven, f->path_peer_pinned,
                        -1, -1, NULL, FLOW_FORCED_NONE };
    return m;
}

int flow_assumed(const Flow *f) {
    DCHECK(f->assumed_slots_n >= 0 && (f->assumed_slots_n == 0) == !f->assumed_slots &&
           (f->assumed_slots_n == 0) == !f->assumed_slot_names,
           "a flow's assumption count is negative, or its slot or name list and its length disagree");
    return f->assumed_slots_n;
}

int flow_against_env(const Flow *f) {
    DCHECK(f->env_slots_n >= 0 && (f->env_slots_n == 0) == !f->env_slots && (f->env_slots_n == 0) == !f->env_slot_names,
           "a flow's env slot or name list and its length disagree");
    return f->env_slots_n;
}

/* The decisions the optimism term prices at FLOW_PRICED_WORK each: the assumptions and the arms against an
   environment unknown's example. */
static int flow_priced(const Flow *f) { return flow_assumed(f) + flow_against_env(f); }

/* The observed class: a member whose path took no arm against its example nor the one beside the page's own run where no
   example answers (`path_beside`), rests on no priced decision, carries no act
   this tool performed, and is neither a drive nor an @S candidate, so its path is one the page's own run takes. The
   one predicate the census, the pick ledger and the shares below ask. A member re-executing below its recorded
   coordinate has not re-reached the arms that would say, so it is what it was when its rebuild began.
   Named residual. Not covered: a parked recipe replayed under another build does not state the class its path had, so
   it is not of the class until its replay ends. Next diff builds: the class in the recipe's record. Absence shows as:
   a resumed page's own run waiting among the explored worlds. */
static int flow_observed_class(const Flow *f) {
    if (flow_in_prefix(f)) return f->resume_observed;
    return !f->path_forced && !f->path_beside && flow_priced(f) == 0 && !f->orphan && f->cand_src == NULL && f->user_acts_n == 0 &&
           !f->path_peer_driven && !f->resume_stub && !f->row;
}

int flow_observed(const Flow *f) { return flow_observed_class(f); }

static FlowShare flow_share_of(const Flow *f) {
    return flow_observed_class(f) ? FLOW_SHARE_OBSERVED : f->cand_src != NULL ? FLOW_SHARE_PROOF : FLOW_SHARE_EXPLORED;
}

const char *flow_forced_by_name(FlowForcedBy by) {
    static const char *const NAME[FLOW_FORCED_BY_N] = {
        [FLOW_FORCED_NONE] = "none", [FLOW_FORCED_BRANCH_ATTACKER] = "an arm over an attacker source",
        [FLOW_FORCED_BRANCH_HELD] = "an arm over held state", [FLOW_FORCED_BRANCH_ENV] = "an arm over an environment value",
        [FLOW_FORCED_BRANCH_ABSENT] = "an arm over absent state", [FLOW_FORCED_BRANCH_SERVED] = "an arm over a served value",
        [FLOW_FORCED_BRANCH_ROOTLESS] = "an arm over a value with no root",
        [FLOW_FORCED_UNSENT_REPLY] = "a reply no server sent", [FLOW_FORCED_DECLINE] = "a declined request's failure",
        [FLOW_FORCED_DELIVERY] = "a delivery",
        [FLOW_FORCED_PEER] = "a forced peer", [FLOW_FORCED_PARKED] = "a mark of the path it re-executes",
    };

    DCHECK((int)by >= 0 && by < FLOW_FORCED_BY_N && NAME[by], "a forced mark's producer has no name");
    return NAME[by];
}

/* Why the running member is no longer of the observed class: the first of flow_observed_class's facts that says so. */
static const char *flow_observed_left_why(const Flow *f) {
    if (flow_path_forced(f)) return flow_forced_by_name((FlowForcedBy)f->forced_by);
    if (flow_priced(f)) return "a priced decision";
    if (f->path_beside) return "the second arm of a question with no example";
    if (f->orphan) return "a drive";
    if (f->cand_src) return "an @S candidate";
    if (f->user_acts_n) return "an act this tool performs";
    if (f->path_peer_driven) return "a peer's drive";
    if (f->row) return "a drive row";
    return "a resume";
}

static const char *g_page_run_left;   /* why the last member to leave the class did (flow_page_run); static text */

FlowPageRun flow_page_run(void)
{
    FlowPageRun r = { .served = flow_share_served(FLOW_SHARE_OBSERVED), .left = g_page_run_left };

    for (int s = 0; s < FLOW_SHARES_N; s++) r.of += flow_share_served((FlowShare)s);
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);
        const int64_t work = flow_in_prefix(f) ? f->resume_pc.path_work
                             : f->pc.reask_slot != 0 ? f->pc.reask_path : engine_path_coord(f);

        if (f->held || !flow_observed_class(f)) continue;
        r.paths++;
        if (r.path == NULL || work > r.work) { r.path = f; r.work = work; }
    }
    if (r.path != NULL) r.left = NULL;
    /* A resumed session's members may all be of explored worlds, the run having ended or left before the park. */
    else if (r.left == NULL && g_flows_n > 0) r.left = "a session before this one";
    return r;
}

void flow_observed_class_moved(Flow *f) {
    const FlowShare to = flow_share_of(f);

    DCHECK(f != NULL && flow_is_member(f), "a class fact was reported written on a flow outside the frontier");
    if (f->at->share == to) return;
    if (f->at->share == FLOW_SHARE_OBSERVED && f == g_running) {
        g_page_run_left = flow_observed_left_why(f);
        decide_note_observed_left(g_page_run_left);
    }
    flow_site_move(f, flow_site_for(f, f->at->code->kind, f->at->code->key));
}

/* The shares' clock. While the page's own run and the rest both hold a member that can run, each receives half of the
   work the instance does, whatever either holds and whatever it is worth: so the page's own run is never slower than
   half of running alone, and the rest never loses more than half. In the rest, while proof searches and explored
   worlds both hold one, each receives half of what the rest does. These are shares and not terms of the weight because
   every arm of an attacker source is worth what the page's own run is (docs/spec/scheduler.md), so no weight tells one
   from many: a page forks worlds faster than any one of them is served, and a sink already reached would wait for its
   proof behind all of them.
   `lead` is the work side 0 received beyond side 1. The side in service keeps the thread until it leads by a quantum
   (side 0) or the lead is paid back (side 1), so the two alternate at the granularity the thread is handed out in and
   one switch serves a quantum. A side that holds nobody runnable is owed nothing for that time: a lead against it ends
   at the next dispatch, so a wake finds it due within one quantum. */

/* Every step counts, a re-execution's too, because the thread is what is shared. But a turn ends only once it ran a
   quantum past what it re-executed, and as much as it re-executed: memory pressure sells the member a turn ends on, so
   the next turn re-executes this one's path again, and turns of one length would spend the square of the path. So the
   lead stays under a quantum, one step and twice one turn's replay (share_clock_charge asserts it), and a park drops
   it. */
static int share_clock_dispatch(ShareClock *c, int first, int second) {
    const int was = c->now;

    if (!first && c->lead < 0) c->lead = 0;
    if (!second && c->lead > 0) c->lead = 0;
    c->contended = first && second;
    c->step = 0;
    if (!c->contended) c->now = !first;
    else if (c->turn_new >= ENGINE_QUANTUM_WORK && c->turn_new >= c->turn_replay) {
        if (c->lead <= 0) c->now = 0;
        else if (c->lead >= ENGINE_QUANTUM_WORK) c->now = 1;
    }
    if (c->now != was) c->turn_new = c->turn_replay = 0;
    return c->now;
}

/* The share the next dispatch serves. */
static FlowShare flow_share_dispatch(void) {
    const int proof = g_ix_n[FLOW_SHARE_PROOF] > 0, explored = g_ix_n[FLOW_SHARE_EXPLORED] > 0;

    if (share_clock_dispatch(&g_share_own, g_ix_n[FLOW_SHARE_OBSERVED] > 0, proof || explored) == 0)
        return FLOW_SHARE_OBSERVED;
    return share_clock_dispatch(&g_share_rest, proof, explored) == 0 ? FLOW_SHARE_PROOF : FLOW_SHARE_EXPLORED;
}

static void share_clock_charge(ShareClock *c, int64_t us, int replay) {
    c->step += us;
    if (c->step > c->step_max) c->step_max = c->step;
    if (replay) {
        c->turn_replay += us;
        if (c->turn_replay > c->replay_max) c->replay_max = c->turn_replay;
    } else c->turn_new += us;
    c->lead += c->now == 0 ? us : -us;
    DCHECKF(!c->contended || llabs(c->lead) < ENGINE_QUANTUM_WORK + c->step_max + 2 * c->replay_max,
            "a share of the thread leads the other by %lld units (of the %s), past a quantum, the largest step (%lld) "
            "and twice the largest replay of one turn (%lld) — a step ran that flow_share_dispatch did not choose the share of",
            (long long)c->lead, c == &g_share_own ? "page's own run and the rest" : "proof searches and the worlds",
            (long long)c->step_max, (long long)c->replay_max);
}

/* `us` units the step just run did, against the share it was dispatched for; `replay` for a re-execution's. */
static void flow_share_charge(int64_t us, int replay) {
    const FlowShare s = g_share_own.now == 0 ? FLOW_SHARE_OBSERVED
                        : g_share_rest.now == 0 ? FLOW_SHARE_PROOF : FLOW_SHARE_EXPLORED;

    share_clock_charge(&g_share_own, us, replay);
    if (s != FLOW_SHARE_OBSERVED) share_clock_charge(&g_share_rest, us, replay);
    g_share_work[s] += us;
    if (!replay) g_share_new_work += us;
    if (g_share_own.contended || (s != FLOW_SHARE_OBSERVED && g_share_rest.contended)) g_share_contended_work[s] += us;
}

int64_t flow_share_new_work(void) { return g_share_new_work; }

void flow_share_spent(int64_t units) {
    DCHECK(g_running != NULL && units >= 0, "work of no path was charged to no share, or for less than nothing");
    flow_share_charge(units, 0);
}

/* The interned names of priced decisions (flow_priced_name), owned here and released by flow_registry_free. */
static char **g_priced_names;
static int g_priced_names_n, g_priced_names_cap;

const char *flow_priced_name(const char *name) {
    char *c;
    DCHECK(name != NULL && *name, "a priced decision was named by nothing — a read names its source and a slot its "
                                  "subject's root, and both are non-empty");
    for (int i = 0; i < g_priced_names_n; i++) if (!strcmp(g_priced_names[i], name)) return g_priced_names[i];
    if (g_priced_names_n == g_priced_names_cap) {
        int nc = g_priced_names_cap ? g_priced_names_cap * 2 : 16;
        char **g = realloc(g_priced_names, (size_t)nc * sizeof *g);
        CHECK(g, "flow: OOM interning a priced decision's name");
        g_priced_names = g; g_priced_names_cap = nc;
    }
    c = strdup(name);
    CHECK(c, "flow: OOM interning a priced decision's name");
    g_priced_names[g_priced_names_n++] = c;
    return c;
}

/* Appends `name` to a name array of length `n` (`*names`), whose count field the caller moves. */
static void flow_name_push(const char ***names, int n, const char *name) {
    const char **g;
    DCHECK(name != NULL, "a priced decision arrived with no name — every producer states its subject");
    g = realloc(*names, (size_t)(n + 1) * sizeof *g);
    CHECK(g, "flow: OOM recording a priced decision's name");
    *names = g;
    (*names)[n] = name;
}

/* Appends `slot` and its interned `name` to one of a flow's priced slot lists (`*v`, `*names`, `*n`), which stay
   ascending because a flow's decisions are consumed in cursor order and a fork's sibling arm is the slot past
   every one its parent holds. */
static void flow_slot_push(int **v, const char ***names, int *n, int slot, const char *name) {
    int *g;
    DCHECK(slot >= 0 && (*n == 0 || (*v)[*n - 1] < slot),
           "a priced decision slot arrived below one the flow already holds — slots are taken in cursor order");
    g = realloc(*v, (size_t)(*n + 1) * sizeof *g);
    CHECK(g, "flow: OOM recording a priced decision slot");
    *v = g;
    flow_name_push(names, *n, name);
    (*v)[(*n)++] = slot;
}

static void flow_assumed_slot_push(Flow *f, int slot, const char *name) {
    flow_slot_push(&f->assumed_slots, &f->assumed_slot_names, &f->assumed_slots_n, slot, name);
}
static void flow_env_slot_push(Flow *f, int slot, const char *name) {
    flow_slot_push(&f->env_slots, &f->env_slot_names, &f->env_slots_n, slot, name);
}

int flow_priced_each(const Flow *f, void (*visit)(FlowPricedKind kind, const char *name, void *ud), void *ud) {
    int i;
    DCHECK(f != NULL && visit != NULL, "a flow's priced decisions were enumerated of no flow or with no visitor");
    for (i = 0; i < f->assumed_slots_n; i++) visit(FLOW_PRICED_ASSUMED_ARM, f->assumed_slot_names[i], ud);
    for (i = 0; i < f->env_slots_n; i++) visit(FLOW_PRICED_ENV_ARM, f->env_slot_names[i], ud);
    return flow_priced(f);
}

const char *flow_priced_token(FlowPricedKind kind) {
    switch (kind) {
    case FLOW_PRICED_ASSUMED_ARM: return "absent-arm";
    case FLOW_PRICED_ENV_ARM:     return "environment-arm";
    }
    CHECK_FAIL("a priced decision of no kind was spelled");
}

typedef struct { char **e; int n; } PricedSet;

static void priced_set_visit(FlowPricedKind kind, const char *name, void *ud) {
    PricedSet *a = ud;
    const char *tok = flow_priced_token(kind);
    size_t kl = strlen(tok), nl = strlen(name);
    char **g = realloc(a->e, (size_t)(a->n + 1) * sizeof *g);

    CHECK(g, "flow: OOM collecting a path's assumptions");
    a->e = g;
    a->e[a->n] = malloc(kl + 1 + nl + 1);
    CHECK(a->e[a->n], "flow: OOM collecting a path's assumptions");
    memcpy(a->e[a->n], tok, kl);
    a->e[a->n][kl] = '\x1f';
    memcpy(a->e[a->n] + kl + 1, name, nl + 1);
    a->n++;
}

static int priced_entry_cmp(const void *x, const void *y) { return strcmp(*(char *const *)x, *(char *const *)y); }

char **flow_priced_set(const Flow *f, int *n) {
    PricedSet a = { NULL, 0 };
    int seen = flow_priced_each(f, priced_set_visit, &a), u = a.n ? 1 : 0;

    DCHECK(seen == a.n, "a flow's priced decisions and the names they were visited with disagree in number");
    if (a.n > 1) qsort(a.e, (size_t)a.n, sizeof *a.e, priced_entry_cmp);
    for (int i = 1; i < a.n; i++) {
        if (!strcmp(a.e[u - 1], a.e[i])) { free(a.e[i]); continue; }
        a.e[u++] = a.e[i];
    }
    *n = u;
    return a.e;
}

int flow_priced_log(Flow *f) {
    int a = f->priced_log.slots, v = f->priced_log.env, set = f->priced_log.set;

    DCHECKF(a <= f->assumed_slots_n && v <= f->env_slots_n, "a path's assumption set covers %d and %d slots of its %d "
            "and %d", a, v, f->assumed_slots_n, f->env_slots_n);
    while (a < f->assumed_slots_n || v < f->env_slots_n) {
        const int aat = a < f->assumed_slots_n ? f->assumed_slots[a] : INT_MAX;
        const int vat = v < f->env_slots_n ? f->env_slots[v] : INT_MAX;
        const FlowPricedKind kind = aat <= vat ? FLOW_PRICED_ASSUMED_ARM : FLOW_PRICED_ENV_ARM;
        const char *name = kind == FLOW_PRICED_ASSUMED_ARM ? f->assumed_slot_names[a++] : f->env_slot_names[v++];

        set = assumption_log_extend(set, &(WitEntry){ .what = WIT_PRICED, .subject = (char *)name,
                                                      .value = (char *)flow_priced_token(kind) });
    }
    f->priced_log.set = set;
    f->priced_log.slots = a;
    f->priced_log.env = v;
    return set;
}

int flow_against_env_chosen(Flow *f) {
    while (f->priced_log.orders < f->env_slots_n &&
           !strncmp(f->env_slot_names[f->priced_log.orders], FLOW_ORDER_NAME, sizeof FLOW_ORDER_NAME - 1))
        f->priced_log.orders++;
    return f->priced_log.orders < f->env_slots_n;
}

/* `f`'s priced lists lost a decision, or took one under those its assumption set covers. */
static void flow_priced_log_drop(Flow *f) { memset(&f->priced_log, 0, sizeof f->priced_log); }

/* A priced count moved: the member stands in the class of its new count at the same code site, which moves no
   service, since the service is the code site's. */
static void flow_priced_moved(Flow *f) {
    flow_site_move(f, flow_site_for(f, f->at->code->kind, f->at->code->key));
}

void flow_priced_restore(Flow *f, int ns, const int *sl, const char *const *sn, int ne, const int *el,
                         const char *const *en) {
    DCHECK(f->assumed_slots_n == 0 && f->env_slots_n == 0,
           "a restored member's priced decisions were installed over ones it holds");
    for (int i = 0; i < ns; i++) flow_assumed_slot_push(f, sl[i], flow_priced_name(sn[i]));
    for (int i = 0; i < ne; i++) flow_env_slot_push(f, el[i], flow_priced_name(en[i]));
    flow_priced_moved(f);
}

/* Records `slot` in the running flow's list `*v`/`*n` unless it holds it: a sibling's own fork slot is recorded at
   the fork and met again at its replay, and so is each slot below `route_end` a candidate was born holding
   (flow_priced_take_route); a held slot names what its first record named. A slot below `route_end` the route did
   not price may arrive under the last held one, since the payload can change whose value a replayed arm decides.
   Answers whether the list grew. */
static int flow_slot_note(int **v, const char ***names, int *n, int slot, const char *name, int route_end) {
    const char *in = flow_priced_name(name);
    int k;
    for (k = *n; k > 0 && (*v)[k - 1] > slot; k--) {}
    if (k > 0 && (*v)[k - 1] == slot) {
        DCHECKF((*names)[k - 1] == in,
                "priced slot %d was named `%s` at its first record and `%s` at its replay — both read the root of "
                "the one subject the slot decides", slot, (*names)[k - 1], in);
        return 0;
    }
    DCHECKF(k == *n || slot < route_end,
            "replayed slot %d arrived below the flow's last priced slot %d without being among them, past the "
            "%d its route held — slots are replayed in cursor order, so only a held slot is met again there",
            slot, (*v)[*n - 1], route_end);
    if (k == *n) { flow_slot_push(v, names, n, slot, in); return 1; }
    {
        int *g = realloc(*v, (size_t)(*n + 1) * sizeof *g);
        const char **gn;
        CHECK(g, "flow: OOM recording a priced decision slot");
        *v = g;
        gn = realloc(*names, (size_t)(*n + 1) * sizeof *gn);
        CHECK(gn, "flow: OOM recording a priced decision's name");
        *names = gn;
        memmove(*v + k + 1, *v + k, (size_t)(*n - k) * sizeof **v);
        memmove(*names + k + 1, *names + k, (size_t)(*n - k) * sizeof **names);
        (*v)[k] = slot;
        (*names)[k] = in;
        (*n)++;
    }
    return 1;
}

/* Drops the slots at or above `c` from `*v`/`*names`/`*n`; answers whether any went. */
static int flow_slot_truncate(int **v, const char ***names, int *n, int c) {
    int k;
    for (k = *n; k > 0 && (*v)[k - 1] >= c; k--) {}
    if (k == *n) return 0;
    *n = k;
    if (!k) { free(*v); *v = NULL; free(*names); *names = NULL; }
    return 1;
}

void flow_note_assumed_slot(int slot, const char *name) {
    Flow *f = g_running;
    DCHECK(f != NULL, "an assumed decision slot was recorded with no flow running");
    if (flow_slot_note(&f->assumed_slots, &f->assumed_slot_names, &f->assumed_slots_n, slot, name,
                       f->route_slots_end)) {
        if (f->assumed_slots[f->assumed_slots_n - 1] != slot) flow_priced_log_drop(f);
        flow_priced_moved(f);
    }
}

void flow_note_env_slot(int slot, const char *name) {
    Flow *f = g_running;
    DCHECK(f != NULL, "an env decision slot was recorded with no flow running");
    if (flow_slot_note(&f->env_slots, &f->env_slot_names, &f->env_slots_n, slot, name, f->route_slots_end)) {
        if (f->env_slots[f->env_slots_n - 1] != slot) flow_priced_log_drop(f);
        flow_priced_moved(f);
    }
}

void flow_priced_truncate(int c) {
    Flow *f = g_running;
    int a, e;
    DCHECK(f != NULL && c >= 0, "a priced-slot truncation was asked with no flow running or below slot 0");
    a = flow_slot_truncate(&f->assumed_slots, &f->assumed_slot_names, &f->assumed_slots_n, c);
    e = flow_slot_truncate(&f->env_slots, &f->env_slot_names, &f->env_slots_n, c);
    if (f->route_slots_end > c) f->route_slots_end = c;
    if (a || e) {
        flow_priced_log_drop(f);
        flow_priced_moved(f);
    }
}

void flow_born_cut(int c) {
    Flow *f = g_running;

    DCHECK(f != NULL && c >= 0, "a birth coordinate was cut with no flow running or below slot 0");
    if (f->born_dec <= c) return;
    f->born_dec = c;
    if (f->born_ask_slot > c) f->born_ask_slot = 0;
    if (f->born_replies > f->pc.replies_taken) f->born_replies = f->pc.replies_taken;
}

struct FlowPricedRoute {
    int *sl; const char **sn; int ns;
    int *el; const char **en; int ne;
};

static void flow_priced_copy(int **dv, const char ***dn, const int *v, const char *const *n, int k) {
    *dv = NULL; *dn = NULL;
    if (!k) return;
    *dv = malloc((size_t)k * sizeof **dv);
    *dn = malloc((size_t)k * sizeof **dn);
    CHECK(*dv && *dn, "flow: OOM freezing a route's priced decisions");
    memcpy(*dv, v, (size_t)k * sizeof **dv);
    memcpy(*dn, n, (size_t)k * sizeof **dn);
}

FlowPricedRoute *flow_priced_freeze(const Flow *f) {
    FlowPricedRoute *r = calloc(1, sizeof *r);
    CHECK(r, "flow: OOM freezing a route's priced decisions");
    DCHECK(flow_assumed(f) >= 0 && flow_against_env(f) >= 0, "a route was frozen off a flow whose priced lists disagree");
    flow_priced_copy(&r->sl, &r->sn, f->assumed_slots, f->assumed_slot_names, f->assumed_slots_n);
    r->ns = f->assumed_slots_n;
    flow_priced_copy(&r->el, &r->en, f->env_slots, f->env_slot_names, f->env_slots_n);
    r->ne = f->env_slots_n;
    return r;
}

void flow_priced_route_free(FlowPricedRoute *r) {
    if (!r) return;
    free(r->sl); free(r->sn); free(r->el); free(r->en);
    free(r);
}

int flow_priced_route_assumed(const FlowPricedRoute *r) { return r->ns; }
int flow_priced_route_env(const FlowPricedRoute *r) { return r->ne; }

/* Takes the slots of `v`/`n` (`k` of them, ascending) into one of `f`'s slot lists, which holds a subset of them: an
   arm of a snapshot on the route's history holds what the route held at that instant. */
static void flow_priced_take_slots(int **fv, const char ***fn, int *fk, const int *v, const char *const *n, int k) {
    int j = 0;
    int *g = NULL;
    const char **gn = NULL;
    for (int i = 0; i < *fk; i++) {
        while (j < k && v[j] < (*fv)[i]) j++;
        DCHECKF(j < k && v[j] == (*fv)[i] && n[j] == (*fn)[i],
                "an arm of a snapshot on a route's history holds priced slot %d, which the route does not — the "
                "route is that snapshot's later instant, and a slot leaves a flow only when its replay leaves its "
                "path, which a flow standing at its own sink did not", (*fv)[i]);
    }
    if (k) {
        g = malloc((size_t)k * sizeof *g);
        gn = malloc((size_t)k * sizeof *gn);
        CHECK(g && gn, "flow: OOM taking a route's priced decisions");
        memcpy(g, v, (size_t)k * sizeof *g);
        memcpy(gn, n, (size_t)k * sizeof *gn);
    }
    free(*fv); free(*fn);
    *fv = g; *fn = gn; *fk = k;
}

void flow_priced_take_route(Flow *f, const FlowPricedRoute *r) {
    DCHECK(r != NULL && f->cand_payload != NULL, "a route's priced decisions were given to no candidate");
    flow_priced_take_slots(&f->assumed_slots, &f->assumed_slot_names, &f->assumed_slots_n, r->sl, r->sn, r->ns);
    flow_priced_take_slots(&f->env_slots, &f->env_slot_names, &f->env_slots_n, r->el, r->en, r->ne);
    {
        int end = 0;
        if (r->ns && r->sl[r->ns - 1] + 1 > end) end = r->sl[r->ns - 1] + 1;
        if (r->ne && r->el[r->ne - 1] + 1 > end) end = r->el[r->ne - 1] + 1;
        f->route_slots_end = end;
    }
    flow_priced_log_drop(f);
    flow_priced_moved(f);
}

int flow_path_forced(const Flow *f) {
    DCHECK(f != NULL, "a flow's path was asked whether it stood on a forced arm, of no flow");
    DCHECK(f->path_forced == 0 || f->path_forced == 1,
           "a flow's forced-path mark is neither set nor clear — it is written in exactly one place, as a "
           "constant, so any other value is memory this field does not own");
    return flow_mark_held(f, f->resume_pc.forced_at, f->path_forced);
}

/* flow.h's field says why it is recorded at the choice of a witness and not at the address that spends it. */
void flow_mark_pinned_value(void) {
    DCHECK(g_running != NULL,
           "a determined witness was recorded with no flow running — the determination is a fact about one flow's "
           "path");
    g_running->path_pinned = 1;
    flow_marks_counted(g_running, g_running);
}

int flow_path_pinned(const Flow *f) {
    DCHECK(f != NULL, "a flow's path was asked whether it determined a witness, of no flow");
    DCHECK(f->path_pinned == 0 || f->path_pinned == 1,
           "a flow's determined-witness mark is neither set nor clear — it is written in exactly one place, "
           "as a constant, so any other value is memory this field does not own");
    DCHECK(f->path_peer_pinned == 0 || f->path_peer_pinned == 1,
           "a flow's peer witness mark is neither set nor clear — flow_take_peer_marks writes it as a bit");
    return flow_mark_held(f, f->resume_pc.pinned_at, f->path_pinned || f->path_peer_pinned);
}

int flow_path_peer_pinned(const Flow *f) {
    DCHECK(f != NULL, "a flow was asked whether a peer's pin reached it, of no flow");
    return f->path_peer_pinned;
}

/* Age the running flow by the work its step just burned. A monopolizer that runs without
   emitting sinks below productive and unrun flows; FLOW_AGE_RATE states the exchange that makes that true. This is
   the only charge on `work`: `fam_work` counts every unit a family burns as it burns it, so the fork chain is
   charged through the family half below and nothing is handed up at a departure.
   No `if (g_running)` guard: the one caller charges between a switch-in and a finish, so a charge with nothing
   running means the scheduler lost track of which flow burned the time, and discarding it would stop a monopolizer
   aging. */
int flow_age_running(int64_t us, int64_t retired, int64_t compile, int64_t composed, int64_t frameless) {
    DCHECK(g_running != NULL,
           "work was charged with no flow running — the scheduler charges the flow it just stepped");
    DCHECK(compile >= 0 && composed >= 0 && compile + composed <= retired && compile + composed <= us,
           "a step's compile or composition work is negative or the two exceed the step's work — each is a "
           "difference of a counter the one step bracket reads");
    DCHECKF(frameless >= 0 && frameless <= retired - compile - composed,
            "a step's frameless work (%lld) is negative or exceeds what it ran apart from its compile and its "
            "composition (%lld) — they are raised at disjoint retire sites of the counter the step's work is a "
            "difference of", (long long)frameless, (long long)(retired - compile - composed));
    /* What the step ran, apart from what it compiled and composed: the path's coordinate and the stand's clock. Its
       service `us` (solver/engine.h's engine_service_work) has the compile and the composition in it, because a member's rank is credited at the site it stands at and its
       debit must land on the same account; a share left on the family alone is a common offset among its members,
       so a member receiving it would hold the thread with its rank unmoved. */
    const int64_t ran = retired - compile - composed;
    /* The scheduler's clock is monotonic, asserted where its reading arrives. A negative charge raises the flow's
       weight, so a flow burning the thread would climb to the top and stay; only a non-monotonic or wrapping clock
       at the call site produces one. */
    DCHECK(us >= 0, "a negative thread-time charge reached the WFQ — the aging clock must be monotonic, and a "
                    "negative charge would raise the flow's weight");
    /* Re-execution below the recorded coordinate moves the path's counters and is charged to no account: the work is
       the recipe's, charged when the path first ran it. A step that opens below the coordinate is uncharged whole.
       Named residual. Not covered: the part of such a step past the coordinate. Next diff builds: the step's charge
       split at the coordinate. Absence shows as: a rebuilt member's charged work short of its departure's
       `path_work` less its recorded one by under one quantum. */
    if (flow_in_prefix(g_running)) {
        DCHECKF(g_running->site_banked >= 0 && g_running->site_banked <= us,
                "a re-execution step banked %lld units to sites of the %lld it ran",
                (long long)g_running->site_banked, (long long)us);
        flow_share_charge(us, 1);
        g_running->pc.path_work += ran;
        if (g_running->pc.rereach_path != 0 && g_running->pc.path_work >= g_running->pc.rereach_path)
            g_running->pc.rereach_path = 0;   /* the re-reaching arm has climbed back to its ask */
        g_running->pc.framed_work += ran - frameless;
        flow_prefix_charge(g_running->at->code, us - g_running->site_banked);
        g_running->site_banked = 0;
        flow_resume_reach(g_running);
        flow_resume_step_closed(g_running);
        flow_ix_rekey(g_running);
        return 0;
    }
    flow_share_charge(us, 0);
    /* The account both halves land on, asserted before either reads it: the own half is read over the account's
       silence window (FlowAcct's `emit_gen`), so the first statement dereferences the family pointer. */
    DCHECK(g_running->family != NULL && g_running->family->up == NULL,
           "the running flow's family tag is not the root of a fork tree — an arm joins its parent's family, so a "
           "tag naming its own node is an arm that founded a family and shed its parent's aging");
    /* The window this charge belongs to, normalised before it is added to. `Flow.work` is a reading only while
       `work_gen` matches the account's generation (flow_own_silence); past an emission it holds a previous window's
       arithmetic every reader already answers zero for, and adding to it would charge this flow for time burned
       before its family's last finding. Writing the field to what its readers return is observationally a no-op,
       so it is safe at a site the preempt hook's seam assertion straddles; it is done here because this is a write
       site, and flow_own_silence stays read-only. A stale generation is the ordinary state of every member of a
       family that has just emitted, so this is the normal path, not a repair.
       Whether this member was already away from its family's base (FlowAcct's `away_n`) is read first, because the
       normalise and the charge below can both move it. */
    int was_away = flow_own_silence(g_running) > 0;
    if (g_running->work_gen != g_running->family->emit_gen) {
        g_running->work = 0;
        g_running->work_gen = g_running->family->emit_gen;
    }
    g_running->work += us;
    /* And the flow's coordinate, which no emission restarts (flow.h's `path_work`). It counts what the step
       ran and no compile: a replay that finds the body's parse held compiles nothing, and its coordinate
       must still equal the original's. */
    g_running->pc.path_work += ran;
    if (g_running->pc.rereach_path != 0 && g_running->pc.path_work >= g_running->pc.rereach_path)
        g_running->pc.rereach_path = 0;   /* the re-reaching arm has climbed back to its ask */
    flow_resume_reach(g_running);
    flow_resume_step_closed(g_running);   /* the re-key below reads the exemption */
    /* And the one transition a charge can make: `work` only rises here and the normalise fires only where
       flow_own_silence already answered zero, so base to away is the only direction and a member already away
       stays away. A zero-unit charge against a member at base moves nothing, and the test says so rather
       than assuming `us` is positive. */
    if (!was_away && flow_own_silence(g_running) > 0) { g_running->family->away_n++; flow_away_link(g_running); }
    /* And the same units on the family, the aging: `work` is this flow's turn since the family last emitted,
       ordering a family's members against each other, and `fam_work` everything the whole family has received,
       ordering one family against another. Neither is the optimism term's quantity, a count of completed units
       charged by flow_credit_visit. */
    const double coord = acct_family_coord(g_running->family);
    g_running->family->fam_work += us;
    /* The first turn ends at one quantum of the family's service, Level 1's unit of a pull: the placement
       is forgiven and the account stands on what it emitted. A rank change, so the order is told. */
    if (g_running->family->first_turn && g_running->family->fam_work >= ENGINE_QUANTUM_WORK) {
        g_running->family->first_turn = 0;
        fam_refile(g_running->family);
        /* It now stands on its ledger, which the clock's maximum reads from here on; the serve raises the rank
           change the move from the clock to the ledger is. */
        frontier_vt_serve(g_running);
    } else if (acct_family_coord(g_running->family) != coord) fam_refile(g_running->family);
    /* And the same units on this flow's branch bucket: an observation, not a third charge, and nothing in
       flow_weight reads it. This is the one site that adds to either half above, so it is the one site where every
       unit of work can be attributed to a side of a branch without disagreeing with the halves it partitions.
       Lifetime, like `fam_work`: a bucket answers how much of the thread this side of the branch got, and an arm that
       burned an hour and then emitted did not receive less. The instance total beside it makes the buckets a
       conservation: `sum over live buckets + retired == charged`, asserted at the end of flow_wfq_census. */
    DCHECK(g_running->acct != NULL && g_running->acct->branch != NULL,
           "the running flow has no fork-tree node, or its node names no branch bucket — a member's node is "
           "minted by its first dispatch at the latest and released only at its departure, so this flow is being "
           "charged thread time that can be attributed to no side of any branch");
    g_running->acct->branch->sub_work += us;
    g_charged_work += us;
    g_compile_work += compile;
    g_frameless_work += frameless;
    g_charged_retired += retired;
    /* And the site the member stands at: Level 2's UCB count is the service its code site has received, in pulls of
       one quantum (Level 1's unit, a real number). Any charge reprices the site, which re-ranks every member
       standing there at once, so the site is re-filed and the order told. Service is all the step's work less what
       it banked mid-step to sites it moved off; the stand's clock is its framed part. */
    const int64_t framed = ran - frameless;
    g_running->pc.framed_work += framed;
    DCHECKF(g_running->site_banked >= 0 && g_running->site_banked <= us,
            "a step banked %lld units to sites it moved off and ended having charged %lld — the bank reads the "
            "counters the step's charge is a difference of", (long long)g_running->site_banked, (long long)us);
    if (us - g_running->site_banked > 0) {
        FlowSite *st = g_running->at;
        DCHECK(st != NULL && st->fam == g_running->family,
               "the running flow stands at no site, or at one in another family's ledger — flow_new, the fork and "
               "flow_stand_at keep `at` in the member's own family");
        flow_code_charge(flow_service_site(), us - g_running->site_banked);
    }
    /* The units went to the turn, to the family's work and to the sites the member stood at. This is the only site
       that adds to the turn or the family's work, so a charge reaching `work` and missing `fam_work` would make a
       turn outgrow the family's work. */
    g_running->site_banked = 0;
    DCHECK_AGING_ONE_WINDOW(g_running, "a slice of the thread was charged to this flow and its family");
    /* And the charge moves the member's turn, an operand of its tuple in the order's index, so it is re-keyed; the
       family's half was re-filed above where the family's notch moved. */
    flow_ix_rekey(g_running);
#if APICLIENT_DEV
    /* And the stamps flow_best's walk compares against, maintained here because this charge is the one writer of
       the member's turn (flow_service_notch over `work`) that raises no generation. The walk exempts `m ==
       g_running` only while it holds the thread; flow_switch_out clears the pointer and leaves the charge in the
       turn, so without these stamps the first scan after a slice boundary would meet a non-running member whose
       turn moved. Between two dispatches the turn moves for at most one member of the frontier. */
    g_running->ikey_last   = flow_index_key(g_running);
    g_running->turn_last   = flow_service_notch(g_running);
    g_running->key_gen     = g_gen;
    g_running->key_stamped = 1;
#endif
    /* That a slice of the thread moves the rank it is charged to is asserted where the charge meets the pick, in
       engine.c's scheduler loop, the one place both are visible; the claim is about their order. FLOW_SILENCE_WORK
       states what a charge the pick cannot see costs. */
    return 1;
}

/* Is this member between units of work, asked of any member and not only the one holding the thread (which is why
   it is a function here rather than engine.c's local). HTML §8.1.4.4 "Calling scripts", clean up after running
   script step 3: "If the JavaScript execution context stack is now empty, perform a microtask checkpoint". A live
   frame answers no (`Flow::frame` is that stack, solver/flow.h), and so does an owed checkpoint, which is a step of
   the turn that is ending. These are the two clauses flow_credit_visit asserts, asserted through this predicate so
   the readings cannot drift.
   It is narrower than engine.c's `unit_ended` by one clause that is not a per-member fact: that local asks
   `!JS_HasParkedFlow(JS_GetRuntime(ctx))` of the runtime, because the running flow's parked-continuation queue is
   moved into the runtime for its turn (flow_switch_out's JS_TakeParkedFlows stores it back on `Flow::parked`). The
   residual at the counter below states what that costs. It decides nothing and moves no rank: flow_weight does not
   read it, no fork carries it, and its consumers are an assert and a census counter. */
static int flow_between_units(const Flow *f) {
    return flow_frame(f) == NULL && !flow_job_microtask(f);
}

/* The third clause of engine.c's unit boundary, asked of a member that is not holding the thread. `Flow::parked`
   holds a member's parked continuations and is authoritative for every member except the running one, whose queue
   is in the runtime for its turn, so `parked` reads NULL for it however many it holds. It asserts rather than
   guards: answering "no park" for the running flow would be plausible and wrong, and a caller that needs it needs a
   runtime handle (passed at the pick), which is a capability to build. The counter below never asks about the
   running member (its raise requires `best != seed`, and the seed is the incumbent), and this assert makes that
   checkable: a fire means the seed was not the running flow and the residual's population argument is wrong. */
static int flow_holds_park(const Flow *f) {
    DCHECK(f != g_running,
           "a member's parked continuations were asked for while it holds the thread — its queue is in the runtime "
           "for its turn, not on Flow::parked; build the runtime handle at the pick (engine.c asks JS_HasParkedFlow "
           "of the runtime)");
    return flow_holds_parks(f);
}

/* A flow completed a unit of work: a count the census publishes (flow.h's `visits` says what a unit is), read by no
   weight term. The flow is not asserted to be the running one (the finish path can have cleared `g_running`); what
   is asserted is the unit boundary, which flow_between_units states for the starvation counter too. */
void flow_credit_visit(Flow *f) {
    DCHECK(f != NULL, "a completed unit of work was credited to no flow");
    DCHECK(flow_frame(f) == NULL,
           "a flow was credited a completed unit of work while still inside a program — a preempt is the middle of a "
           "trial, and crediting it would make the optimism term a second clock");
    /* And an owed microtask checkpoint is the same sentence, and is where the unit ends. HTML §8.1.4.4 "Calling
       scripts", clean up after running script step 3: "If the JavaScript execution context stack is now empty,
       perform a microtask checkpoint": the checkpoint is a step of cleaning up after the script, in the same turn,
       and §8.1.7.3 "Processing model" places the identical step at the end of a task. The checkpoint runs "While
       the event loop's microtask queue is not empty: … Run oldestMicrotask", so the turn is over when the queue is
       empty; an empty execution context stack is the checkpoint's trigger, not the unit's end. */
    DCHECK(!flow_job_microtask(f),
           "a flow was credited a completed unit of work while it still owes a microtask checkpoint — HTML §8.1.4.4 "
           "\"Calling scripts\" step 3 of clean up after running script runs the checkpoint in the turn that is "
           "ending, so the unit is not over");
    /* And the two above are read through the predicate a second consumer shares, so the boundary cannot gain a
       clause in one place without the other. The two specific asserts stay because each names its cause; this one
       pins that they are the whole of flow_between_units' boundary, which the starvation counter relies on. An
       identity under the code as it stands, so it fires only on an edit that breaks it. */
    DCHECK(flow_between_units(f),
           "a completed unit of work was credited to a flow flow_between_units says is inside one, while the two "
           "asserts above passed — the unit boundary gained a clause in one of the two places that state it and not "
           "the other");
    f->visits++;
}

/* The scheduler chose this member. flow.h's `picks` says why a dispatch count is the one statement about a member
   an emission cannot erase, and `never_picked` the reading it makes possible. It decides nothing and moves no
   rank: flow_weight does not read it, no fork carries it and nothing resets it, which keeps it a measurement. If it
   ever acquired a consumer inside the ordering, flow_fork_inherit's rank-neutrality equality would fire. */
void flow_credit_pick(Flow *f) {
    DCHECK(f != NULL, "the scheduler credited a dispatch to no flow — this is the one point every context "
                      "switch converges on, so a NULL here is a switch that ran with nothing switched in");
    DCHECK(flow_is_member(f),
           "the scheduler credited a dispatch to a flow that is not a member of the frontier — the census row "
           "this feeds is taken over the members, so a departed flow's dispatch would be counted nowhere and "
           "the starvation reading would be a fraction of the wrong population");
    /* And the index's count of eligible members never dispatched loses this one, read by the plateau rows. */
    if (f->picks == 0) {
        flow_ix_first_pick(f);
        g_priced_first_picks += flow_priced(f) > 0;
        g_assumed_first_picks += flow_assumed(f) > 0;
    }
    f->picks++;
    /* And the same event counted for the life of the instance: a member that departs takes its share of the
       per-member total with it, so the sum over standing members is a gauge and a difference of two gauges is not
       a number of dispatches. Counted on the one line every dispatch passes. */
    g_picks_total++;
    g_starved_picks += g_pick_starves;
    g_starved_picks_idle += g_pick_starves_idle;
    g_pick_starves = g_pick_starves_idle = false;
    g_observed_picks_total += f->at->share == FLOW_SHARE_OBSERVED;
    /* And the subset that reached a member with an empty JavaScript execution context stack; see
       `g_unframed_picks_total` for why the census's gauge cannot answer this and why the increment is in the same
       block as its total. The predicate is the one flow_checkpoint_due and the census's job and delivery arms
       call, so the numerator and its population move together. It reads the same on either side of the switch:
       engine.c credits this after flow_switch_in, which writes the delta, the decision cursor, the pins and the
       ranked-at terms and touches neither `frame` nor the program cursor this predicate reads. */
    if (flow_stack_empty(f)) {
        g_unframed_picks_total++;
        /* And the ready arm's own three conjuncts (see `g_ready_picks_total`), asked here rather than at the
           census. The cheap boolean precedes flow_job_pending's property read, so the read is paid per unframed
           dispatch; `flow_stack_empty` is the conjunct the enclosing `if` answered. */
        if (!flow_host_owed(f) && flow_job_pending(f) > 0) g_ready_picks_total++;
    }
}

/* Is this flow's JavaScript execution context stack empty? HTML §8.1.4.4 "Calling scripts", clean up after running
   script step 3: "If the JavaScript execution context stack is now empty, perform a microtask checkpoint." That is
   the precondition of a checkpoint and of a task alike (§8.1.7.3 "Processing model" runs one task, then a
   checkpoint). `Flow::frame` is that stack (NULL between scripts, solver/flow.h), so a live frame answers no; so
   does a flow inside its row's compile (`Flow::in_compile`), since §8.1.4.3 Creating scripts runs ParseScript or ParseModule
   inside the task that creates the script. Every program the flow has left in its sequence is a task (the next
   <script>, a lazy chunk, a `javascript:` URL, a peer's operation): §4.12.1.1 "Processing model"'s "immediately
   execute the script element el" queues no row, since its causing algorithm runs the program in place.
   One predicate for every consumer: the microtask checkpoint, the networking task source's arm in flow_step, the
   engine's reply-delivery arm, and the census. cold_census asks it directly (solver/cold.h's `stack_empty`):
   `flows - framed` answers only the first half and is an upper bound, so this count is what separates replies
   members cannot take from an arm not reached for another reason. */
int flow_stack_empty(const Flow *f) {
    if (flow_frame(f)) return 0;
    if (f->in_compile) return 0;
    return 1;
}

/* A forked sibling is a continuation, not a newcomer, so it inherits every term of its parent's account; this is
 * the one place that says so. A fork appends an arm to a decision vector (flow.h): the sibling holds the parent's
 * frame snapshot, COW delta, DOM base, queued jobs and outstanding replies, and the constructor's zeros on the
 * ranked terms would each be a false statement that promotes it:
 *
 *   the reward: the sibling has executed every emission the parent made before the branch (they are in its delta
 *   and its recipe replays them). It is not copied either: a copy is neutral against the arm born at this instant
 *   but makes two arms of one parent forked at two instants differ by what the parent emitted in between, which
 *   is birth order. The reward lives on the fork family (FlowAcct's `val`) and the arm joins it below.
 *   `work`: the sibling has burned the parent's work on the prefix it resumes. A zero would hand a flow
 *   running since boot the silence of one that just emitted, so a forking loop (the `Array.from(state.items)`
 *   walk FLOW_AGE_RATE was written against) would hand its debt to a debt-free child and never sink.
 *   `at`: the sibling stands at its parent's site and reads its count. A site of its own would hand it the full
 *   optimism bonus (1.0) reserved for unserved code, a reset-by-splitting the aging cannot reach.
 *
 * Inheriting puts the fork at the back. The sibling ties with its parent, so it does not dislodge it (flow_pick
 * seeds the incumbent and compares strictly), and ranks below every flow that has consumed less service, which is
 * the backlog: start-time fair queueing's rule that a continuation enters at its flow's virtual time, or any flow
 * resets its clock by splitting.
 *
 * Never-starved holds among members of equal reward, and the family is what makes reward equal: every member of a
 * family reads the same reward, so within a family an arm's silence is frozen at its fork while the flow that forked
 * it goes on burning, an unrun arm ranks at or above its maker, and the queue drains oldest-arm-first. An emission
 * restarts every member's turn (FlowAcct's `emit_gen`) and touches neither the family's work nor a site's count
 * (flow_credit_emit), so it breaks neither axis. One writer does move a parent away from its frozen arms, as intended:
 * flow_observe_survival and flow_observe_rung raise the parent's fitness while the arm's stays where it was born, a
 * flow that just carried its payload a rung further being the one the frontier should run. So the guarantee holds
 * "for as long as that flow does not advance its search". The arm's frozen `work` is a turn, read over the
 * account's window, so an emission restarts it. Between families the reward orders what it is for.
 *
 * Which state a run is in is a measurement: flow_wfq_census reports the reward spread and how many members have
 * emitted themselves, emitted as @WFQ beside @PROGRESS and @COLD, and a spread above 1.0 is a statement about
 * several families. The family join below carries both the reward and the aging's family half: a fork chain is one
 * monopolizer wearing N names, so it enters, is charged and is credited as one thing. See FlowAcct. */
static FlowBranchKind g_assembling_branch;   /* the question whose other arm is being assembled (flow_fork_inherit) */

void flow_fork_inherit(Flow *sib, const Flow *parent, FlowPathMarks at_branch) {
    DCHECK(sib != NULL && parent != NULL && sib != parent,
           "a fork's accounting was inherited from nobody, or from itself");
    DCHECK(sib->born == FLOW_BORN_ARRIVAL && parent->script_i <= parent->dyn_n,
           "a sibling's birth was stated twice, or its parent stands past the end of its program sequence");
    sib->born = parent->script_i < parent->dyn_n ? FLOW_BORN_IN_PROGRAMS : FLOW_BORN_AFTER_PROGRAMS;
    /* The marks are monotone, so the parent holds every mark it held at the branch; one it has gained since is
       its own arm's (decide.c marks after the fork takes its blobs) and is not the sibling's. */
    DCHECK(at_branch.forced <= flow_path_forced(parent) && at_branch.beside <= parent->path_beside && !(at_branch.supposed & ~parent->path_supposed) &&
           at_branch.pinned <= flow_path_pinned(parent) &&
           at_branch.peer_driven <= parent->path_peer_driven && at_branch.peer_pinned <= parent->path_peer_pinned &&
           (at_branch.forced == 0 || at_branch.forced == 1) && (at_branch.pinned == 0 || at_branch.pinned == 1) &&
           (at_branch.peer_driven == 0 || at_branch.peer_driven == 1) &&
           (at_branch.peer_pinned == 0 || at_branch.peer_pinned == 1),
           "a fork handed its sibling a path mark its parent does not hold — the marks are read off the parent at "
           "the branch and only grow, so this is a mark read off another flow or a bit that is not one");
    /* Nothing may have been credited or charged first, because the inheritance assigns both terms: a sibling run or
       credited before receiving its account ran at a rank nobody chose, and the assignment would erase the result. */
    DCHECK(sib->val == 0.0 && sib->work == 0 && sib->work_gen == 0 && sib->visits == 0 && sib->orphan_seen == 0 &&
           sib->picks == 0 &&
           sib->cand_replay == 0.0 && sib->cand_replay_of == 0 && sib->cand_replay_arms == 0 &&
           sib->cand_surv == 0.0 && sib->cand_rung == 0 && sib->path_forced == 0 && sib->forced_by == 0 &&
           sib->path_supposed == 0 && sib->path_beside == 0 && sib->path_pinned == 0 && sib->path_peer_driven == 0 && sib->path_peer_pinned == 0 &&
           sib->assumed_slots_n == 0 && sib->env_slots_n == 0,
           "a forked sibling was credited, charged, dispatched or decided before inheriting its parent's account — "
           "the inheritance assigns every one of these fields, and `picks` must still be zero because no dispatch "
           "may precede it");
    /* And it stands in its parent's family under its parent's node, which flow_add_arm gave it (flow_acct_edge). */
    {
        int depth;
        FlowAcct *br, *up = flow_acct_up(sib, &depth, &br);

        DCHECK(sib->family == parent->family && parent->acct != NULL && up == parent->acct &&
                   depth == parent->acct->depth + 1 &&
                   br == (parent->acct->up ? parent->acct->branch : sib->acct),
               "a forked sibling does not stand under its parent's node in its parent's family and bucket — "
               "flow_add_arm places every arm there, so this sibling was minted by another door");
    }
    /* Out of the order's index while its key's operands and its site and family are rewritten: the assembly took
       it out (flow_assembly_begin) and puts it back under its parent's family once it is complete. */
    DCHECK(sib->assembling && !sib->ix_in,
           "a sibling inherited its parent's fork-tree state outside its assembly — its key's operands would be "
           "rewritten while the order's index holds it, and a sale could pick it half-written");
    /* The reward is not copied here; the family join below carries it, one pointer read by every arm, which is why
       the equality at the end holds over a term this function never names. `Flow.val` is what one member emitted,
       never inherited and unranked, so the precondition requires it to be zero rather than assigning it. */
    sib->work = parent->work;
    /* And the window that reading belongs to: `Flow.work` is the burn since the account last emitted and is read only
       while `work_gen` matches the account's generation (flow_own_silence). The arm joins the parent's family below,
       so copying the mark makes the arm read exactly what the parent reads; copying `work` alone would hand an arm of
       a just-emitted parent the parent's previous window's burn, a turn already restarted, and the equality at the
       end fires on it. */
    sib->work_gen = parent->work_gen;
    /* And the completed units, an observation: an arm has finished every unit its parent finished before the
       branch. */
    sib->visits = parent->visits;
    /* And the path's coordinate, park count and reply trail, facts about the prefix both arms share. The
       coordinate is the parent's at its step's entry; the assembly adds what the open step ran before the
       branch (engine.c). */
    DCHECK(sib->pc.path_work == 0 && sib->pc.reply_skip == 0 && sib->pc.stand_moves == 0 && sib->park_slots == 0 && sib->trail == NULL &&
               sib->trail_seen == 0,
           "a forked sibling ran, parked or took a reply before inheriting its parent's path");
    sib->pc = parent->pc;
    sib->sheets_state = parent->sheets_state;
    sib->park_slots = parent->park_slots;
    sib->trail = reply_trail_share(parent->trail);
    sib->trail_seen = parent->trail_seen;
    flow_paid_inherit(sib, parent);
    flow_nested_inherit(sib, parent);
    /* And the drive count, part of the class's identity below. An arm of a drive drives the same body, and the count
       is the one its seed read; a non-drive copies zero to zero; a drive's own seed rewrites the copy it was
       assembled with (flow_set_orphan_seen), after this equality, because the seed is an arrival and not a branch. */
    sib->orphan_seen = parent->orphan_seen;
    /* And the distance, the term that is read rather than accumulated. An arm of a candidate carries the same payload
       to the same sink (engine.c copies the substitution to the sibling), so it stands where its parent stood: the
       bytes that survived to a sink, and the rungs they reached, did so on the prefix both share. A zero would let a
       candidate refresh its rank by branching, and the equality below catches it. For a non-candidate parent this
       copies zero to zero. The equality is written over flow_weight rather than a list of fields because the
       fitness is several fields: a list that missed the rung would let a candidate that had arrived and escaped
       re-enter as one that merely survived, worth two thirds of the comparator's range. */
    sib->cand_replay = parent->cand_replay;
    /* And the pair that fraction is the halves of, carried for a different reason: nothing in the order reads the
       pair, so the equality cannot see it. What forces it is the identity flow_observe_replay asserts on its next
       arm: a sibling holding its parent's fraction over a zeroed pair would make two contradictory statements about
       one sample. It is also true: the arm has replayed that prefix. Two arms of one parent forked at two instants
       read it the same, because a flow that forks has stopped replaying (decide.c reaches its fork arm only with the
       cursor at the end of the vector, or after dec_leave_path has truncated it there), so a parent consumes no arm
       between two of its own forks. */
    sib->cand_replay_arms = parent->cand_replay_arms;
    sib->cand_replay_of = parent->cand_replay_of;
    sib->cand_surv = parent->cand_surv;
    sib->cand_rung = parent->cand_rung;
    sib->cand_retired = parent->cand_retired;
    /* The family the arm joined at its mint is the term the aging reads and the term the reward is, which makes "a
       fork chain is one monopolizer wearing N names" true of the arithmetic: every unit and every finding any arm
       produces is charged or credited once, to the root, and read by every arm. It carries two of the equality's
       terms. The edge (`acct`/`up`, or `acct_up` before the arm's node is minted) is the ancestry, who forked whom
       and what keeps a root addressable; collapsing it into the family would mean walking the ancestry on every
       flow_weight, which is evaluated inside DCHECK conditions where a compressing walk is forbidden.
       A newborn that inherited a burn is born away from its family's base (FlowAcct's `away_n`): its turn is only
       now copied, so this is the first instant flow_own_silence reads it; a fork off a parent at base mints a
       member at base, hence the test. */
    if (flow_own_silence(sib) > 0) { sib->family->away_n++; flow_away_link(sib); }
    /* The priced decisions, before the arm takes its class: the parent's, plus the sibling's own arm when that arm
       takes absent application state as present or goes against an environment unknown's example. That one is the
       stated exception to the rank-neutrality equality, which compares the weights with the priced decisions left
       out of the optimism. */
    DCHECK(at_branch.assumed_slot < 0 || at_branch.env_slot < 0,
           "a fork priced its sibling's one arm twice, as an assumption and as an arm against an environment "
           "unknown — decide.c asks the environment question only of a subject it did not price as an assumption");
    DCHECK((at_branch.assumed_slot >= 0 || at_branch.env_slot >= 0) == (at_branch.priced_name != NULL),
           "a fork's priced arm and its name disagree — engine_prepare_fork interns the name exactly when decide.c "
           "prices the sibling's arm");
    sib->route_slots_end = parent->route_slots_end;   /* the arm resumes where `parent` stands and re-meets them */
    for (int i = 0; i < parent->assumed_slots_n; i++)
        flow_assumed_slot_push(sib, parent->assumed_slots[i], parent->assumed_slot_names[i]);
    if (at_branch.assumed_slot >= 0) flow_assumed_slot_push(sib, at_branch.assumed_slot, at_branch.priced_name);
    for (int i = 0; i < parent->env_slots_n; i++)
        flow_env_slot_push(sib, parent->env_slots[i], parent->env_slot_names[i]);
    if (at_branch.env_slot >= 0) flow_env_slot_push(sib, at_branch.env_slot, at_branch.priced_name);
    sib->priced_log = parent->priced_log;   /* over a prefix of the lists the two share */
    /* And the site, the optimism term's operand: the arm stands at its parent's code site, in the family it just
       joined, so both read one service count and the fork moves nothing; in its parent's class unless its own arm
       is priced. The keyless class flow_new stood it in is freed as the arm leaves it, if it was the last there. */
    flow_site_leave(sib);
    flow_site_join(sib, flow_site_for(sib, parent->at->code->kind, parent->at->code->key));
    /* And the path's forced mark, the one inherited thing the ranking never reads: an arm is its parent's path with
       one more arm on it, so it stands on everything the parent's path stood on. A sibling born clean of it would
       declare its requests derived on the strength of being forked, the provenance form of reset-by-splitting, and
       forcing is what makes most siblings. It is not in the equality below, since `path_forced` is not a weight
       term; the precondition (the sibling has decided nothing yet) and the equality (nothing entered the weight
       unnoticed) are what bracket it. engine.c grades every request built past it PROV_FORCED rather than
       PROV_DERIVED. It decides the share the arm draws on (flow_share_of), which is taken once the assembly is
       complete (flow_assembly_end); a weight term reading it would differ across the two arms of a forced branch and
       fire the equality below.
       Read at the branch (`at_branch`), not off the parent now: a snapshot fork is assembled after the parent's
       branch has marked its own arm. The sibling's own arm is stated with it (`against`), so an arm its example
       contradicts never draws on the page's own run's share, not even for the step that re-executes the branch. */
    sib->path_forced = at_branch.forced || at_branch.against != FLOW_FORCED_NONE;
    sib->forced_by = at_branch.forced ? at_branch.forced_by : at_branch.against;
    /* And the witness mark with it, for the same reason: a witness the parent had chosen is one the arm computes
       from too, and a sibling born clean of it would claim its addresses rest on the document's own bytes. Not in
       the equality, for `path_forced`'s reason. */
    sib->path_pinned = at_branch.pinned;
    sib->path_beside = at_branch.beside || at_branch.branch == FLOW_BRANCH_UNREAD;
    g_assembling_branch = at_branch.branch;
    sib->path_supposed = at_branch.supposed;   /* its own arm raises it where it re-executes the branch */
    sib->path_peer_driven = at_branch.peer_driven;
    sib->path_peer_pinned = at_branch.peer_pinned;
    /* The parent's counters hold what its own arm raised since the branch, and the sibling's arm raised its own there. */
    if (!at_branch.forced) sib->pc.forced_at = 0;
    if (!at_branch.pinned && !at_branch.peer_pinned) sib->pc.pinned_at = 0;
    if (parent->user_acts_n == 0 && !at_branch.peer_driven) sib->pc.driven_at = 0;
    flow_marks_counted(sib, parent);
    /* The scheduler's one WFQ, asserted at the fork: a fork is rank-neutral, so at birth the sibling is worth exactly
       what its parent is worth. It fires the moment anything enters flow_weight that a fork does not carry (a depth
       bonus, a script-index term, a separate visit counter, a "prefer flows that have run" tiebreak).
       flow_weight is `fam_val + 1/(1+max(served/(1+D),W*priced)/Q+orphan_seen) − fam_work*RATE` with
       D = (cand_replay + cand_surv + cand_rung)/FLOW_RUNGS_N, and the turn is `work` over `work_gen`, so a fork
       carries nine things: the three `cand_*` (decide_fork_blob hands the sibling the parent's cursor); `work` and
       `work_gen`; the family tag, joined, which carries the reward and the aging (a fresh root would read 0 and fire);
       the code site, which carries the site's count; `orphan_seen`; and the priced decisions.
       What it cannot see: it compares the arm with the parent after the fork has written both, so a term over a
       count the fork raises in a shared place (a bucket's membership, say) moves the forker and
       everyone sharing the count while passing this line, and is not fork-neutral. And it is a claim about one
       instant, blind to two arms of one parent forked at two instants, which a term copied at the fork makes differ
       by birth order; a term read through the shared root is equal across every arm at every instant, so any term
       whose value can move between two forks of one parent belongs on the account, not on the flow. */
    /* And the aging's two halves are one reading for the arm, which the equality cannot say: it compares a sum, so it
       passes however the halves are split, including the split an arm is born into if `work` is carried without
       `work_gen`. This is the site that mints that population, so the relation is asserted on the newborn. */
    DCHECK_AGING_ONE_WINDOW(sib, "a fork handed this arm its parent's account");
    DCHECK(flow_weight_observed(sib) == flow_weight_observed(parent) &&
               flow_service_notch(sib) == flow_service_notch(parent) &&
               flow_assumed(sib) == flow_assumed(parent) + (at_branch.assumed_slot >= 0) &&
               flow_against_env(sib) == flow_against_env(parent) + (at_branch.env_slot >= 0) &&
               (at_branch.assumed_slot >= 0 || at_branch.env_slot >= 0 || flow_weight(sib) == flow_weight(parent)),
           "a fork changed the ranking — the sibling is the parent's path with one arm appended, so the two "
           "must be worth the same at the instant of the branch apart from the one priced decision the sibling's "
           "arm may take; a weight term the fork does not carry lets a flow change its own rank by branching, "
           "which is the one thing the WFQ may never let it do");
}

static int g_flows_assembling;   /* siblings between flow_assembly_begin and flow_assembly_end, 0 or 1 */

void flow_assembly_begin(Flow *f) {
    DCHECK(f != NULL && f->ix_in && !f->assembling && g_flows_assembling == 0,
           "a sibling's assembly began on a flow the order's index does not hold, or inside another assembly");
    flow_ix_remove(f);
    f->assembling = 1;
    g_flows_assembling++;
}

/* The member's date (FlowBirth) becomes `path`, its path's length at the fork it just made. */
static void flow_redate(Flow *f, int64_t path) {
    const int in = f->ix_in;

    DCHECKF((FlowBirth)path << 64 >= (f->ix_t.seq >> 64) << 64,
            "a member forked at path length %lld, behind the fork it was last dated at", (long long)path);
    if (in) flow_ix_remove(f);
    f->ix_t.seq = (FlowBirth)path << 64 | (uint64_t)f->ix_t.seq;
    if (in) flow_ix_insert(f);
}

void flow_assembly_end(Flow *f, Flow *parent) {
    const int64_t length = f->pc.path_work + FLOW_FORK_WORK * (f->dec_blob ? decide_blob_cursor(f->dec_blob) : 0);

    DCHECK(f != NULL && f->assembling && !f->ix_in && !flow_host_owed(f),
           "a sibling's assembly ended on a flow that was not being assembled, or one something indexed or marked "
           "host-owed mid-assembly");
    f->assembling = 0;
    g_flows_assembling--;
    DCHECK(f->ix_t.seq >> 64 == 0 && f->pc.path_work >= 0, "a member's birth was dated twice");
    f->ix_t.seq |= (FlowBirth)length << 64;
    flow_observed_class_moved(f);   /* what the assembly copied after the site: the marks, a drive, a payload, the acts */
    DCHECK(g_assembling_branch == FLOW_BRANCH_NONE || g_assembling_branch == FLOW_BRANCH_ORDER || !flow_observed_class(f),
           "the page's own run forked where no order was open: a visit goes one way there, so one of the two arms rests on "
           "an assumption its marks do not state");
    flow_ix_insert(f);
    flow_redate(parent, length);
}

int flow_assembling(void) { return g_flows_assembling; }

static void flow_ix_remove(Flow *f);
static void flow_owed_unlink(Flow *f);
static void frontier_rank_changed(void);
static void flow_rows_release(Flow *f);

/* The stubs standing and the stubs departed (flow.h). */
static int g_cold_n;
static long g_rest_n;   /* the written list's length */
static void flow_rest_link(Flow *f) {
    f->rest_prev = NULL; f->rest_next = g_rest_head;
    if (g_rest_head) g_rest_head->rest_prev = f;
    g_rest_head = f;
    g_rest_n++;
}
static const Flow *g_sale_of;   /* the member a sale is open on, NULL between sales */
static const Flow *g_restore_of;   /* the written stub a restore is reading back, NULL between restores */
static void flow_rest_unlink(Flow *f) {
    DCHECK(f->rest_prev != NULL || g_rest_head == f, "a stub left the written list without standing on it");
    if (f->rest_prev) f->rest_prev->rest_next = f->rest_next;
    else g_rest_head = f->rest_next;
    if (f->rest_next) f->rest_next->rest_prev = f->rest_prev;
    f->rest_prev = f->rest_next = NULL;
    g_rest_n--;
}

/* The record index of the host-owed stubs: by a record's object, the stubs whose register holds it or whose
   bytes name it, so a wake reads the stubs its records name rather than the written list. Chains keyed on the
   object's address, which stays the record's while it is filed, since the register and the write each hold a
   reference on it. Plain calloc: a refusal through the reclaim edge would sell a flow inside the index's update. */
typedef struct FlowHold { const void *rec; Flow *f; struct FlowHold *next, **pprev; } FlowHold;
BUCKETS_DEFINE(FlowHoldBuckets, FlowHold, calloc)
static FlowHoldBuckets g_holds;

static size_t hold_slot(const void *rec, size_t cap) {
    uint64_t z = (uint64_t)(uintptr_t)rec + 0x9e3779b97f4a7c15ull;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
    return (size_t)((z ^ (z >> 31)) & (cap - 1));
}

static void hold_put(FlowHoldBuckets *tab, FlowHold *h) {
    FlowHold **head = FlowHoldBuckets_at(tab, hold_slot(h->rec, tab->cap));
    h->next = *head;
    if (h->next) h->next->pprev = &h->next;
    *head = h;
    h->pprev = head;
}

static void hold_link(FlowHold *h) {
    if (2 * (g_holds_n + 1) > g_holds.cap) {
        FlowHoldBuckets t = { NULL, 0 };
        const int made = FlowHoldBuckets_make(&t, g_holds.cap ? 2 * g_holds.cap : 1024);

        CHECK(made, "flow: OOM growing the written stubs' record index");
        for (size_t j = 0; j < g_holds.cap; j++)
            for (FlowHold *o = *FlowHoldBuckets_at(&g_holds, j), *nx; o; o = nx) { nx = o->next; hold_put(&t, o); }
        FlowHoldBuckets_free(&g_holds);
        g_holds = t;
    }
    hold_put(&g_holds, h);
    g_holds_n++;
}

/* Files `f`, a stub keeping its host-owed mark, under each record its register holds and a written one's bytes name. */
static void flow_holds_index(Flow *f) {
    const void *const *named = NULL;
    uint32_t nn = f->sold ? JS_FlowGraphNamedObjects(f->sold->g, &named) : 0;
    int nr = pending_count(f->pending), k = 0;

    DCHECK(f->cold && f->owed && f->holds == NULL && f->holds_n == 0,
           "a member was filed in the record index that is not a host-owed stub, or was filed twice");
    if (nr + (int64_t)nn == 0) return;
    f->holds = malloc(sizeof *f->holds * ((size_t)nr + nn));
    CHECK(f->holds != NULL, "flow: OOM filing a written stub in the record index");
    for (int i = 0; i < nr; i++, k++) {
        JSValue e = pending_entry(f->pending, i);

        DCHECK(JS_IsObject(e), "a stub's register holds an entry that is no record");
        f->holds[k].rec = JS_VALUE_GET_PTR(e);
        JS_FreeValue(pending_ctx(), e);
        f->holds[k].f = f;
        hold_link(&f->holds[k]);
    }
    for (uint32_t i = 0; i < nn; i++, k++) {
        f->holds[k].rec = named[i];
        f->holds[k].f = f;
        hold_link(&f->holds[k]);
    }
    f->holds_n = k;
}

/* Takes `f` out of the index under its filings from the `keep`-th on; its register's come first. */
static void flow_holds_unlink(Flow *f, int keep) {
    for (int i = keep; i < f->holds_n; i++) {
        FlowHold *h = &f->holds[i];

        *h->pprev = h->next;
        if (h->next) h->next->pprev = h->pprev;
        g_holds_n--;
    }
    f->holds_n = keep;
}

static void flow_holds_drop(Flow *f) {
    flow_holds_unlink(f, 0);
    free(f->holds);
    f->holds = NULL;
}

void flow_delta_attach(Flow *f, void *d) {
    DCHECK(f != NULL && f->delta == NULL && d != NULL && !f->cold,
           "a delta was attached to no member, over another, or to a stub — a stub's chain is pinned at its restore");
    f->delta = d;
    cow_delta_pin((CowDelta *)d, 1);
}

void flow_sold_free(JSContext *ctx, FlowSold *s) {
    DCHECK(s->dom_made == NULL, "a written stub's record was freed still owning the creations its DOM bytes name");
    for (int i = 0; i < s->n_cells; i++) JS_VarRefUnref(ctx, s->cells[i]);
    free(s->cells);
    if (s->g) pending_bytes_unname(s->g);
    /* A spilled graph's held references are given back from the disk tier's copy, read before it is dropped. */
    if (s->g) JS_FlowGraphFreeHeldOut(ctx, s->g, s->spill_key ? flow_sold_held_read : NULL, s);
    if (s->spill_key)
        engine_spill_drop(s->spill_key, s->g_n + s->head_n + (size_t)s->track_n + s->held_n + s->dom_len);
    free(s->dom);
    free(s->head);
    free(s->track);
    free(s);
}

/* A written stub's bytes and what it kept for its restore, given back: it leaves the pager's indexes, the record
   index and the written list, and keeps what an unwritten stub keeps (flow_sale_end's unwritten arm). */
static void flow_sold_drop(JSContext *ctx, Flow *f) {
    /* The creations its DOM bytes own, before its DOM base, as flow_release_bulk orders a head and its chain. */
    dom_cow_made_free(f->sold->dom_made, f->sold->dom_made_n, true);
    f->sold->dom_made = NULL;
    f->sold->dom_made_n = 0;
    flow_sx_leave(f);
    /* Out from under the records its bytes named; what it rests on stays filed, with no allocation in a shed. */
    if (f->holds) flow_holds_unlink(f, pending_count(f->pending));
    flow_rest_unlink(f);
    flow_sold_free(ctx, f->sold); f->sold = NULL;
    cow_delta_release(ctx, (CowDelta *)f->delta); f->delta = NULL;
    dom_base_release(f->dom_base); f->dom_base = NULL;
    concolic_pins_blob_free(f->pin_blob); f->pin_blob = NULL;
    source_cut_flow_cold(f);
    flow_rows_release(f);
    f->script_i = 0; f->last_compiled = -1; f->in_compile = 0; f->module_run = FLOW_MODULE_RUN_NONE;
}

/* A written stub never picked, released with the registry. */
static void flow_stub_release(JSContext *ctx, Flow *f) {
    if (f->ix_in) flow_ix_remove(f);
    flow_sold_drop(ctx, f);
}

/* A drive whose rebuild replays it, its stub unwritten or its snapshot shed, waits for its body again: its chain
   names every member the replay calls, and each call is built when the body is handed over (engine.c's
   engine_orphan_resume). Only a restore reads the built calls back, so only a written stub keeps its claim state. */
static void flow_drive_waits_again(Flow *f)
{
    DCHECK(f->orphan && f->orphan_chain_n > 0 && JS_IsUndefined(f->fn) && JS_IsUndefined(f->orphan_claim_fn),
           "a drive was made to wait for its body again with no member in its chain, or holding the function a "
           "release gives back");
    f->orphan_want = 1;
    f->orphan_hash = 0;
    f->orphan_claim_at = 0;
    for (int k = 0; f->orphan_acts && k < f->orphan_chain_n; k++) {
        free(f->orphan_acts[k]);
        f->orphan_acts[k] = NULL;
    }
}

static long g_snaps_shed;   /* written stubs whose snapshot flow_sold_shed gave back, lifetime */

void flow_sold_shed(JSContext *ctx, Flow *f) {
    DCHECK(f != NULL && f->cold && f->sold != NULL && (f->sx_in[SX_SHED] || f->sx_in[SX_BYTES]) &&
               f != g_running && g_sale_of == NULL && f != g_restore_of && f->ix_in == !f->owed,
           "a snapshot was shed that is not a written stub in the pager's indexes, inside a sale, the stub a restore "
           "is reading, or one whose index state disagrees with its host-owed mark");
    flow_sold_drop(ctx, f);
    /* Its rebuild replays it, so a drive waits for its body as an unwritten stub's does. */
    if (f->orphan) flow_drive_waits_again(f);
    g_snaps_shed++;
}

long flow_snaps_shed(void) { return g_snaps_shed; }

void flow_restore_begin(Flow *f) {
    DCHECK(f != NULL && f->cold && f->sold != NULL && f->bulk_released && !f->held && f != g_running &&
               g_sale_of == NULL && f->ix_in == !f->owed,
           "a restore began on a member that is not a written stub, or one whose index state disagrees with its "
           "host-owed mark");
    DCHECK(g_restore_of == NULL && f->sx_in[SX_BYTES] == !f->sold->spill_key &&
               f->sx_in[SX_SHED] == !!f->sold->spill_key && f->sx_in[SX_CHAIN] == !f->cx_wait.filed,
           "a restore began inside another, or on a stub the pager's bytes index files against where its bytes are, "
           "or the chain index both holds and sets aside, or neither");
    if (f->ix_in) flow_ix_remove(f);
    flow_sx_leave(f);
    if (f->holds) flow_holds_drop(f);
    g_restore_of = f;
}

void flow_restore_end(Flow *f) {
    DCHECK(f != NULL && f->cold && f->sold == NULL && f->bulk_released && !f->ix_in && !flow_host_owed(f) &&
               f != g_running && g_sale_of == NULL,
           "a restore ended on a member that is not a stub its pick read back, or one still host-owed");
    DCHECK(g_restore_of == f, "a restore ended on a member no restore began on");
    g_restore_of = NULL;
    flow_rest_unlink(f);
    cow_delta_pin((CowDelta *)f->delta, 1);
    f->cold = 0;
    f->bulk_released = 0;
    f->restored = 1;
    g_cold_n--;
    flow_ix_insert(f);
    frontier_rank_changed();
}
static int64_t g_cold_departed;

/* What a member's path owns, given back; its scalars stand. */
static void flow_path_release(Flow *f) {
    source_cut_flow_rebuild(f);
    for (int k = 0; k < 3 * f->cand_parse_n; k++) free(f->cand_parse[k]);
    free(f->cand_parse);
    for (int k = 0; k < f->user_acts_n; k++) free(f->user_acts[k]);
    free(f->user_acts); free(f->user_act_at); free(f->user_act_attacker);
    flow_acts_asked_release(f);
    free(f->readers_owed);
    recipe_acts_release(f);
    free(f->assumed_slots); free(f->assumed_slot_names);
    free(f->env_slots); free(f->env_slot_names);
    free(f->arrival_key); free(f->arrival_ex);
    flow_paid_unref(f);
}

/* The path of a member that has run nothing, over a path class that reads zero. */
static void flow_path_start(Flow *f) {
    f->pc = (FlowPathCounters){ .stand_next = ENGINE_QUANTUM_WORK, .stand_digest = 14695981039346656037ULL,
                                .work_digest = 14695981039346656037ULL };
    f->last_compiled = -1;
    f->timers_at_step_end = -1;
}

/* `f`'s path as a fresh member's, for a replay that computes it again. The class is emptied whole (flow.h's Flow), so a
   field of it is reset by standing there, and one that owns something has its release above. */
static void flow_path_restart(Flow *f) {
    flow_dispatch_due_set(f, 0);
    flow_path_release(f);
    memset(f->path_at, 0, sizeof *f - offsetof(Flow, path_at));
    flow_path_start(f);
}

/* An unwritten stub's rebuild. Its path is a fresh member's (flow_path_restart) and the classes above it in the record
   (flow.h's Flow) are kept, so the replay continues the member it was. The replay is armed with the counters the path
   had reached, or with the ones an unfinished earlier replay was still re-deriving. */
static long g_rebuilt, g_resume_stubs, g_resume_stubs_rebuilt;

void flow_rebuild_begin(Flow *f) {
    FlowPathCounters reached;

    DCHECK(f != NULL && f->cold && f->sold == NULL && f->bulk_released && f->ix_in && !f->owed && !f->held &&
               f != g_running && g_running == NULL && g_sale_of == NULL && g_restore_of == NULL,
           "a rebuild began on a member that is not an unwritten stub in the order's index, or with a member "
           "switched in, or inside a sale or a restore");
    DCHECK(f->delta == NULL && f->dom == NULL && f->dom_base == NULL && f->pin_blob == NULL && f->parked == NULL &&
               f->dyn_n == 0 && f->script_i == 0 && JS_IsUndefined(f->fn),
           "an unwritten stub holds a delta, a document, a pin blob, a parked continuation, program rows or a "
           "function — its sale gives back every one");
    for (int i = 0; i < f->n_agents; i++)
        DCHECK(f->agents[i].frame == NULL && f->agents[i].parked == NULL && JS_IsUndefined(f->agents[i].jobs) &&
                   (i == 0 || (f->agents[i].realm == NULL && JS_IsUndefined(f->agents[i].program))),
               "an unwritten stub's agent holds a frame, parks, jobs, or a realm or program the bulk gives back");
    flow_ix_remove(f);
    f->resume_observed = (unsigned char)flow_observed_class(f);
    reached = flow_in_prefix(f) ? f->resume_pc : f->pc;
    f->cold = 0;
    f->bulk_released = 0;
    g_cold_n--;
    flow_path_restart(f);
    f->n_agents = 1;
    f->agents[0].work = 0;
    f->resume_armed = 0; f->resume_met = 0; f->resume_restored = 0; f->resume_past = 0; f->resume_moot = 0;
    /* How far a replay of the recipe's logs has come: the operations it performs again and the person's acts it
       performs, each where its path did. */
    f->op_done = 0;
    f->person.yielded = 0;
    f->person.done = 0;
    /* And it stands where a from-baseline member stands, at its family's keyless site, so its stand series is
       re-derived from the series' start. */
    flow_site_move(f, flow_site_for(f, 0, 0));
    /* A delivery being composed is re-derived from its recipe, as the rest of the path is. */
    if (f->compose) delivery_compose_restart(f->compose);
    flow_resume_arm(f, &reached, false);
    /* Its replay re-creates from the baseline what its earlier execution and its ancestors created, so its history
       begins now. */
    CHECK(g_history_epoch < UINT32_MAX, "the history epoch wrapped — a rebuilt member would read creations its "
                                        "replay did not make as its own");
    f->history_floor = ++g_history_epoch;
    if (f->resume_stub) { f->resume_stub = 0; g_resume_stubs_rebuilt++; }
    else { f->rebuilt = 1; g_rebuilt++; }
    flow_observed_class_moved(f);
}

void flow_resume_stub(Flow *f) {
    DCHECK(f != NULL && f->ix_in && !f->cold && !f->bulk_released && f->started && f->dec_blob != NULL &&
               f->pin_blob == NULL && f->delta == NULL && f->dyn_n == 0 && JS_IsUndefined(f->pending) &&
               !f->resume_armed && f != g_running,
           "a resumed member entered as a stub that is indexed nowhere, already cold, seeded, armed or running, or "
           "holds no recorded chain");
    flow_ix_remove(f);
    f->cold = 1;
    f->bulk_released = 1;
    f->resume_stub = 1;
    g_cold_n++;
    g_resume_stubs++;
    flow_observed_class_moved(f);
    flow_ix_insert(f);
    frontier_rank_changed();
}

long flow_resume_stub_count(void) { return g_resume_stubs; }
long flow_resume_stub_rebuilt_count(void) { return g_resume_stubs_rebuilt; }

static long g_restore_stubs, g_restore_stubs_installed;

void flow_restore_stub(Flow *f) {
    DCHECK(f != NULL && f->ix_in && !f->cold && !f->bulk_released && f->started && f->dec_blob != NULL &&
               f->restore != NULL && f->pin_blob == NULL && f->delta == NULL && f->dyn_n == 0 && !f->owed &&
               !f->resume_armed && !f->resume_stub && f != g_running,
           "a restoring member entered as a stub that is indexed nowhere, already cold, owed, seeded or armed, "
           "running, or holds no recorded chain or kept records");
    flow_ix_remove(f);
    f->cold = 1;
    f->bulk_released = 1;
    g_cold_n++;
    g_restore_stubs++;
    flow_ix_insert(f);
    frontier_rank_changed();
}

void flow_restore_stub_begin(Flow *f) {
    DCHECK(f != NULL && f->cold && f->restore != NULL && f->sold == NULL && f->bulk_released && !f->held &&
               f->ix_in == !f->owed && f != g_running && g_sale_of == NULL && g_restore_of == NULL,
           "an install began on a member that is not a restoring stub, or one whose index state disagrees with its "
           "host-owed mark, or inside a sale or a restore");
    if (f->ix_in) flow_ix_remove(f);
    f->cold = 0;
    f->bulk_released = 0;
    g_cold_n--;
}

void flow_restore_stub_end(Flow *f) {
    DCHECK(f != NULL && !f->cold && f->restore == NULL && !f->ix_in && f->resume_armed && f->resume_restored &&
               f != g_running,
           "an install ended on a member its begin did not make resident, or with no restore armed");
    g_restore_stubs_installed++;
    if (!f->owed) flow_ix_insert(f);
    frontier_rank_changed();
}

long flow_restore_stub_count(void) { return g_restore_stubs; }
long flow_restore_stub_installed_count(void) { return g_restore_stubs_installed; }

void flow_rebuild_end(Flow *f) {
    DCHECK(f != NULL && !f->cold && !f->ix_in && f->resume_armed && f != g_running,
           "a rebuild ended on a member its begin did not make resident, or with no replay armed");
    /* One that never ran holds at most its recipe's forced arms. */
    DCHECK(f->started ? f->dec_blob != NULL : f->dec_blob == NULL || decide_blob_answers_only(f->dec_blob),
           "a rebuild ended with a recorded path and the start mark apart");
    flow_ix_insert(f);
    frontier_rank_changed();
}

long flow_rebuilt_count(void) { return g_rebuilt; }

int flow_cold(const Flow *f) { return f->cold; }
int flow_cold_count(void) { return g_cold_n; }
int64_t flow_cold_departed(void) { return g_cold_departed; }

#if APICLIENT_DEV
static FlowParkReads flow_park_reads(const Flow *f) {
    FlowParkReads r;

    memset(&r, 0, sizeof r);
    r.dec_blob = f->dec_blob;
    r.perform_q = JS_VALUE_GET_PTR(f->perform_q);
    r.deliver_q = JS_VALUE_GET_PTR(f->deliver_q);
    r.deliver_world_q = JS_VALUE_GET_PTR(f->deliver_world_q);
    r.fn = JS_VALUE_GET_PTR(f->fn);
    r.agents = f->agents;
    r.n_agents = f->n_agents;
    r.dyn_token = f->dyn_token;
    r.dyn_n = f->dyn_n;
    r.cand_src = f->cand_src;
    r.cand_payload = f->cand_payload;
    r.cand_dsrc = f->cand_dsrc;
    r.cand_dval = f->cand_dval;
    r.cand_dn = f->cand_dn;
    r.cand_gsrc = f->cand_gsrc;
    r.cand_gval = f->cand_gval;
    r.cand_gn = f->cand_gn;
    r.cand_co = f->cand_co;
    r.cand_con = f->cand_con;
    r.cand_lead = f->cand_lead;
    r.cand_head = f->cand_head;
    r.cand_serve_url = f->cand_serve_url;
    r.orphan_chain = f->orphan_chain;
    r.orphan_chain_n = f->orphan_chain_n;
    r.family = f->family;
    r.acct = f->acct;
    return r;
}

int flow_park_reads_unchanged(const Flow *f) {
    FlowParkReads now = flow_park_reads(f);
    return memcmp(&now, &f->bulk_reads, sizeof now) == 0;
}
#endif

#if APICLIENT_DEV
static struct { double w, x, ikey; int64_t turn; FlowBirth seq; } g_sale_key;
static void flow_sale_key_read(const Flow *f, __typeof__(g_sale_key) *k);
#endif

/* Whether the event that ends `f`'s rest can reach the stub it becomes: an answer reaches the record its register keeps
   (pending_stand_ins, pending_stand_ins_take), a refusal is final, and every other event (a message, an operation, a
   join, the person's act, a moment) reaches each member. A rendezvous not settled yet is given back at the sale instead,
   so its rebuild asks again, unless a park is writing the member, which nothing runs after. A sale its block does not fund files
   nothing, so its stub asks again too. */
static bool flow_rest_stands(const Flow *f) {
    return engine_parking() || !pending_kind_host_owed(f->pending, FLOW_PENDING_HOSTREQ);
}

void flow_sale_begin(Flow *f, bool funded) {
    DCHECK(f != NULL && f != g_running && !f->cold && !f->held && !f->assembling && !f->bulk_released,
           "a sale began on the running flow, a held snapshot, a sibling being assembled or a member already sold");
    DCHECK(g_sale_of == NULL, "a sale began inside another — the refusal edge is latched while a sale runs");
    DCHECK((f->ix_in != 0) != (flow_host_owed(f) != 0),
           "a member to sell stands in the order's index and on the host-owed list, or on neither");
    DCHECK_NO_TAKE(f);   /* its stand-ins compact the register next */
    g_sale_of = f;
#if APICLIENT_DEV
    flow_sale_key_read(f, &g_sale_key);
#endif
    if (f->ix_in) flow_ix_remove(f);
    else { flow_owed_unlink(f); f->owed = (f->sold || funded) && flow_rest_stands(f); }
    /* A written stub keeps its mark, so the wake of a record its stand-ins hold is the event that makes its pick
       due (flow_wake_owed_holding). */
    if (f->sold) flow_rest_link(f);
    /* A stub's chains are no chains a switch-in applies until its restore (cow_delta_pin, concolic_pins_blob_rest). */
    if (f->delta) cow_delta_pin((CowDelta *)f->delta, -1);
    if (f->pin_blob) concolic_pins_blob_rest(f->pin_blob);
    f->cold = 1;
    g_cold_n++;
    /* The eligible set lost a member for the length of the sale, as when one is held; a written one not host-owed
       comes back into the index as a stub when the sale ends. */
    frontier_rank_changed();
}

void flow_sale_end(Flow *f, JSValue stand_ins) {
    DCHECK(f != NULL && f == g_sale_of && f->cold && f->bulk_released && JS_IsUndefined(f->pending),
           "a sale ended on a member it did not begin on, or before its bulk and register were given back");
    DCHECK(flow_park_reads_unchanged(f),
           "a field a park record reads changed when the flow's bulk was released — flow_release_bulk freed "
           "something a stub keeps, so move that release out of the bulk");
    /* What a replay re-derives and no collection frees (the bulk release gave back the rest): an unwritten stub's
       outstanding cut ask. The references on the history's cuts, the delivery log and an open hold stay, since a
       replay reads and delivers by them; a written stub keeps its ask too, since its restore runs no replay. */
    /* A composition's searches leave residency as the bytes that resume them.
       Named residual. Not covered: those bytes stay in this process when the stub's own bytes move to the disk
       tier. Next diff builds: them written into the stub's bytes and spilled with it. Absence shows as: a composing
       stub's candidate bytes in the frontier census after its other bytes moved to the disk tier. */
    if (f->compose) delivery_compose_park(f->compose);
    if (!f->sold) {
        source_cut_flow_cold(f);
        flow_rows_release(f);
        /* A stub stands at no row and in no row's compile: its replay starts the sequence again. */
        f->script_i = 0; f->last_compiled = -1; f->in_compile = 0; f->module_run = FLOW_MODULE_RUN_NONE;
    }
    f->pending = stand_ins;
#if APICLIENT_DEV
    {
        __typeof__(g_sale_key) now;

        flow_sale_key_read(f, &now);
        DCHECK(memcmp(&now, &g_sale_key, sizeof now) == 0,
               "a sale moved the sold member's order key — a stub keeps every operand the order reads, so the "
               "sale released or rewrote one");
    }
#endif
    g_sale_of = NULL;
    /* A stub keeps its rank: its key stood still across the sale (asserted above), so it is indexed as it stood,
       in a stub class, and a sale moves no pick; one keeping its host-owed mark is filed under the records whose wake makes
       its pick due. */
    if (!f->owed) flow_ix_insert(f);
    else if (!engine_parking()) flow_holds_index(f);   /* nothing is answered after a park */
    /* And its bytes are here, so the pager's disk-tier picks read it, host-owed or not. */
    if (f->sold) {
        flow_sx_insert(f, SX_BYTES);
        flow_sx_insert(f, SX_CHAIN);
    }
}

/* The part of a release a park record does not read (flow.h): the compile, the continuations and frames, the
   other agents' realms, the owed replies, the heap delta and the DOM head and base, and the pin blob. */
void flow_orphan_walk_end(JSContext *ctx, Flow *f) {
    JSRuntime *rt = JS_GetRuntime(ctx);

    JS_OrphanWalkFree(rt, f->orphan_walk);
    JS_OrphanWalkFree(rt, f->orphan_kept);
    JS_OrphanTakerFree(rt, f->orphan_taker);
    JS_OrphanListFree(rt, f->orphan_list);
    JS_OrphanListFree(rt, f->orphan_fresh);
    f->orphan_walk = f->orphan_kept = NULL;
    f->orphan_taker = NULL;
    f->orphan_list = f->orphan_fresh = NULL;
}

void flow_release_bulk(JSContext *ctx, Flow *f) {
    DCHECK(f != g_running,
           "the running flow was released — its heap delta, document writes and decision state are live rather than "
           "parked");
    DCHECK(!f->bulk_released, "a flow's bulk was released twice — the second walk would free its delta again");
#if APICLIENT_DEV
    f->bulk_reads = flow_park_reads(f);
#endif
    /* Out of every query first. A member being sold left them at flow_sale_begin. */
    DCHECK(!f->cold || (f == g_sale_of && !f->ix_in),
           "a stub's bulk was released outside its sale, or while a query still holds it");
    if (f->cold)        { }
    else if (f->ix_in)  flow_ix_remove(f);
    else if (!f->held)  flow_owed_unlink(f);
    flow_orphan_walk_end(ctx, f);
    flow_layout_drop(f);
    /* And the parked continuations are released here, because the flow owns them: every park takes a reference that
       only the resume gives back. Each park's disposer rides the park (quickjs.h's JSFlowParkFreeFn), so this calls one
       function over the set. `paged` does not excuse it: flow_release's work-item assert is about a dropped item, while
       the memory the continuations hold is freed by no recipe and is invisible to the gc_obj_list walk (neither the
       activations nor their TrampFrames are GC objects). That every member carries a resume, a disposer and a realm is
       asserted over the whole ring in JS_PutParkedFlows and JS_FreeParkedFlows.
       A compile this flow stood inside is not this flow's: it rests on the row's body (solver/dyn_body.h) and goes
       with the body's last reference. */
    cow_release_scope_begin();
    JS_FreeParkedFlows(f->parked);
    f->parked = NULL;
    for (int i = 0; i < f->n_agents; i++) { JS_FreeParkedFlows(f->agents[i].parked); f->agents[i].parked = NULL; }
    /* `frame` is the JS_FlowNew handle holding this flow's whole heap-frame chain (every activation, closure and
       local it is suspended across), so leaving it retains the entire realm, and the runtime's leak walk reports a
       Window, a context and many anonymous Functions with nothing naming the owner. */
    for (int i = 0; i < f->n_agents; i++)
        if (f->agents[i].frame) { JS_FlowFree(ctx, (JSValue *)f->agents[i].frame); f->agents[i].frame = NULL; }
    /* And the references this flow holds on its other agents' realms (flow_agent_add), after their bases and an
       unevaluated module program. */
    for (int i = 1; i < f->n_agents; i++) {
        flow_agent_compile_drop(&f->agents[i]);
        JS_FreeValue(ctx, f->agents[i].program);
        f->agents[i].program = JS_UNDEFINED;
        if (f->agents[i].realm) { JS_FreeContext(f->agents[i].realm); f->agents[i].realm = NULL; }
    }
    /* The replies it was still owed: the register is one JS value, so its resolve capabilities, reply values and
       strings go with one release. */
    if (f->sold) pending_free_to_bytes(ctx, &f->pending);
    else pending_free(ctx, &f->pending);
    cow_release_scope_end();
    /* A listener act walk it rests inside ends unfinished too; the flow's next ask, if it has one, walks again. */
    listener_act_walk_free(f->act_walk);
    f->act_walk = NULL;
    /* A written stub keeps its frozen heap chain, the part of its DOM chain another holder reaches, and its pin
       blob for its restore; its heap head, its DOM head and its private DOM segments are in its bytes. */
    if (f->sold) {
        DCHECK(f->delta != NULL && f->sold->dom != NULL, "a written stub holds no delta or no DOM bytes");
        cow_delta_head_drop(ctx, (CowDelta *)f->delta);
        f->dom_base = dom_cow_sold_release(f->dom, f->dom_n, f->dom_base, f->sold->dom_segs);
    } else {
        if (f->delta && !f->cold) cow_delta_pin((CowDelta *)f->delta, -1);
        cow_delta_release(ctx, (CowDelta *)f->delta); f->delta = NULL;
        /* The head before the chain below it: a head node inserted under a segment's node is that node's child,
           and a child is freed before its parent is freed deep. */
        if (f->dom) dom_buf_free(f->dom, f->dom_n);
    }
    f->dom = NULL; f->dom_n = f->dom_cap = 0;
    if (!f->sold) {
        dom_base_release(f->dom_base); f->dom_base = NULL;
        concolic_pins_blob_free(f->pin_blob); f->pin_blob = NULL;
    }
    /* A stub also gives back, here so one release scope sees them, the values its restore reads back or its
       replay re-derives: its queued jobs, a drive's function and its held closures. An unwritten drive is left waiting for its body
       as the cold tier's rebuild leaves one (the chain names every member a replay calls); a written one keeps its
       claim state, since its restore reads its frame and both functions back. */
    if (f->cold) {
        for (int i = 0; i < f->n_agents; i++) { JS_FreeValue(ctx, f->agents[i].jobs); f->agents[i].jobs = JS_UNDEFINED; }
        JS_FreeValue(ctx, f->fn); f->fn = JS_UNDEFINED;
        JS_FreeValue(ctx, f->orphan_claim_fn); f->orphan_claim_fn = JS_UNDEFINED;
        JS_FreeValue(ctx, f->orphan_held); f->orphan_held = JS_UNDEFINED;
#if APICLIENT_DEV
        f->bulk_reads.fn = JS_VALUE_GET_PTR(f->fn);
#endif
        if (f->orphan && !f->sold) flow_drive_waits_again(f);
    }
    f->bulk_released = 1;
}

/* Release one flow (flow.h): the one place every field a Flow owns is given back. */
void flow_release(JSContext *ctx, Flow *f) {
    /* The flow is not switched in. Everything below is released as parked state: the heap delta's head is freed
       rather than unapplied, the DOM head's created nodes are destroyed as detached, and the decision and pin state
       is read out of blobs rather than decide.c's live globals. All three are false for the running flow. */
    DCHECK(f != g_running,
           "the running flow was released — its heap delta, document writes and decision state are live rather than "
           "parked");
    /* A flow whose bulk went first is a stub, which the session's park writes down before the registry drains. */
    DCHECK(!f->bulk_released || (f->cold && (f->paged || f->park_left)),
           "a stub was released without being written to the park document — its work items went with its "
           "bulk and nothing replays them");
    DCHECK(f != g_sale_of, "a member was released inside its own sale");
    /* A stub's register holds its stand-ins, or a restoring stub's its own; the drop of a pair's last naming
       withdraws the request. */
    if (f->holds) flow_holds_drop(f);
    if (f->cold) pending_free(ctx, &f->pending);
    /* A restoring stub never installed: the records it kept. */
    if (f->restore) cold_restore_release(ctx, f);
    /* A written stub never picked: its bytes, and what it kept for its restore. */
    if (f->cold && f->sold) flow_stub_release(ctx, f);
    if (!f->bulk_released) {
        /* A paged flow is not a dropped one. Five things a released flow can still carry are work items on the one
           frontier: a parked continuation, the suspended frame (its whole heap-frame chain), replies the host still
           owes it, queued jobs and a peer's routed deliveries. Dropping a work item is forbidden unless the flow was
           written to the cold tier, whose recipe replays the code that created each of them (the reactions are re-
           enqueued, the requests re-issued, and deliveries are in the recipe as 'm' records). So a flow not written out
           may hold none of them, and they are one assert, not one assert plus silent frees. It asks the flow, not the
           engine: `engine_frontier_paged` answers for the whole session, and a partial self-park writes a tail while
           flows above it run on unwritten, so only the per-flow answer is exact. A driver that stops stepping without
           the park fires this, naming the flows it threw away. */
        DCHECK(f->paged || f->retired || f->held || f->park_left ||
                   (!flow_holds_parks(f) && !flow_holds_frame(f) && flow_jobs_held(f) == 0 &&
                            pending_count(f->pending) == 0 && flow_deliver_pending(f) == 0 &&
                            f->joins_taken == journal_n(&f->journal, JOURNAL_JOIN)),
               "a flow was released holding work (a parked continuation, a suspended frame, queued reactions, replies "
               "owed to it, a routed message or a joined document) without being written to the cold tier — nothing replays it, so the "
               "frontier just dropped those work items");
        flow_release_bulk(ctx, f);
    }
    /* Its read sources, its references on the snapshots of its history, and, for a snapshot, the cut's hold on it. */
    source_cut_flow_release(f);
    /* The unstarted operations: one release for the array and every [record, token, due, sent] entry. That they are gone is
       asserted by the caller (flow_finish, the pager), since a dropped record is a peer suspended for ever; this is
       the release, not the check. */
    JS_FreeValue(ctx, f->perform_q); f->perform_q = JS_UNDEFINED;
    /* The operations its path took, which are its recipe's and owe nobody. */
    for (int i = 0; i < f->op_log_n; i++) { free(f->op_log[i]); free(f->op_token[i]); }
    free(f->op_log); f->op_log = NULL; f->op_log_n = f->op_done = 0;
    free(f->op_state); f->op_state = NULL;
    free(f->op_token); f->op_token = NULL;
    free(f->op_at); f->op_at = NULL;
    free(f->op_sent); f->op_sent = NULL;
    for (int i = 0; i < f->op_back_n; i++) free(f->op_back[i]);
    free(f->op_back); f->op_back = NULL; f->op_back_n = 0;
    act_replay_path_release(&f->person);
    journal_release(&f->journal);
    /* And the routed deliveries, one release for the array and every [record, senderOrigin, due, sent] entry; that they
       are gone is asserted above and by the caller. */
    JS_FreeValue(ctx, f->deliver_q); f->deliver_q = JS_UNDEFINED;
    /* And which sending timelines it was in, one release for the array and every [vector, taken, arm, at] row. Not on
       the work-item list above: a commitment is not work owed to anybody but what this timeline was, and a flow
       that has ended has no timeline left to be wrong about. */
    JS_FreeValue(ctx, f->deliver_world_q); f->deliver_world_q = JS_UNDEFINED;
    decide_blob_free(f->dec_blob); f->dec_blob = NULL;
    /* The body column gives a reference back rather than freeing: a program's text is shared by every timeline
       holding it (solver/dyn_body.h), and the last flow to leave frees it. The other two columns are this flow's
       own strings. */
    flow_rows_release(f);
    /* And the undrained microtasks and tasks, one release for the array and every record; that they are gone is
       asserted at the top of this function. */
    for (int i = 0; i < f->n_agents; i++) { JS_FreeValue(ctx, f->agents[i].jobs); f->agents[i].jobs = JS_UNDEFINED; }
    reply_trail_release(f->trail); f->trail = NULL;
    /* And its world dies with it, the one state a released flow leaves in another instance's heap. A peer that was
       ever posted to or read by this flow holds a COW segment keyed on its world, materialized on arrival and
       released only when told, so an unannounced departure is a segment that peer carries for the rest of its
       process, and a peer holding one cannot park (cold.c refuses: a foreign segment has no recipe of ours). The
       ancestors whose last live descendant this flow was die with it, hence a list. */
    {
        const char *const *gone;
        int n = world_flow_gone(f->world, &gone);
        engine_notify_worlds_gone(ctx, gone, n);
    }
    flow_remove(ctx, f);
}

/* A shared program table's count of the members naming it, and the census generation that last counted it. */
struct FlowRowsShare { int refs; unsigned census_gen; };
/* The share census's generation, which a shared table's count and a shared paid list carry once counted. */
static unsigned g_rows_census_gen;

void flow_shares_census_begin(void) {
    if (++g_rows_census_gen == 0) g_rows_census_gen = 1;
}

void flow_rows_share(Flow *sib, Flow *parent) {
    DCHECK(sib->dyn_n == 0 && sib->dyn_cap == 0 && sib->dyn == NULL && sib->dyn_share == NULL,
           "a table was shared onto a member that already holds program rows");
    if (parent->dyn_n == 0) return;
    if (!parent->dyn_share) {
        parent->dyn_share = reclaim_calloc(1, sizeof *parent->dyn_share);
        CHECK(parent->dyn_share, "flow: OOM sharing a program table");
        parent->dyn_share->refs = 1;
    }
    parent->dyn_share->refs++;
    sib->dyn_share = parent->dyn_share;
    sib->dyn = parent->dyn; sib->dyn_cand = parent->dyn_cand; sib->dyn_type = parent->dyn_type;
    sib->dyn_url = parent->dyn_url; sib->dyn_el = parent->dyn_el; sib->dyn_doc = parent->dyn_doc;
    sib->dyn_realm = parent->dyn_realm; sib->dyn_id = parent->dyn_id; sib->dyn_run = parent->dyn_run;
    sib->dyn_token = parent->dyn_token;
    sib->dyn_n = parent->dyn_n; sib->dyn_cap = parent->dyn_cap;
}

/* Drops `f`'s name for a shared table without touching the columns, which the other members still name. */
static void flow_rows_unshare(Flow *f) {
    DCHECK(f->dyn_share && f->dyn_share->refs >= 2, "a member let go of a table it does not share");
    f->dyn_share->refs--;
    f->dyn_share = NULL;
    f->dyn = NULL; f->dyn_cand = NULL; f->dyn_type = NULL; f->dyn_url = NULL; f->dyn_el = NULL; f->dyn_doc = NULL;
    f->dyn_realm = NULL; f->dyn_id = NULL; f->dyn_run = NULL; f->dyn_token = NULL;
    f->dyn_n = f->dyn_cap = 0;
}

/* A program table's columns at one capacity, allocated together before any is published. */
typedef struct FlowRowsCols {
    DynBody **dyn; unsigned char *cand, *type; char **url, **token; lxb_dom_element_t **el;
    uint32_t *doc; uint64_t *realm, *id, *run;
} FlowRowsCols;

/* Columns of `cap` rows for `f`, copying its first `n` rows' scalars and pointers. Through the refusal edge only
   when `f` is the running flow, which no sale takes (engine_reclaim_tail): a sale an ask for another member ran
   could release that member, and with it the table being copied. */
static void flow_rows_cols(const Flow *f, int cap, int n, FlowRowsCols *c) {
    const int edge = f == flow_running();
    void *(*al)(size_t) = edge ? reclaim_malloc : malloc;

    DCHECK(cap > 0 && n >= 0 && n <= cap && n <= f->dyn_n, "a program table was copied to a capacity below its rows");
    c->dyn = al((size_t)cap * sizeof *c->dyn);
    c->cand = al((size_t)cap);
    c->type = al((size_t)cap);
    c->url = al((size_t)cap * sizeof *c->url);
    c->el = al((size_t)cap * sizeof *c->el);
    c->doc = al((size_t)cap * sizeof *c->doc);
    c->realm = al((size_t)cap * sizeof *c->realm);
    c->id = al((size_t)cap * sizeof *c->id);
    c->run = al((size_t)cap * sizeof *c->run);
    c->token = al((size_t)cap * sizeof *c->token);
    CHECK(c->dyn && c->cand && c->type && c->url && c->el && c->doc && c->realm && c->id && c->run && c->token,
          edge ? "flow: OOM allocating a member's program rows with nothing left to sell"
               : "flow: OOM allocating the program rows of a member that is not running, which asks no sale");
    if (!n) return;
    memcpy(c->dyn, f->dyn, (size_t)n * sizeof *c->dyn);
    memcpy(c->cand, f->dyn_cand, (size_t)n);
    memcpy(c->type, f->dyn_type, (size_t)n);
    memcpy(c->url, f->dyn_url, (size_t)n * sizeof *c->url);
    memcpy(c->el, f->dyn_el, (size_t)n * sizeof *c->el);
    memcpy(c->doc, f->dyn_doc, (size_t)n * sizeof *c->doc);
    memcpy(c->realm, f->dyn_realm, (size_t)n * sizeof *c->realm);
    memcpy(c->id, f->dyn_id, (size_t)n * sizeof *c->id);
    memcpy(c->run, f->dyn_run, (size_t)n * sizeof *c->run);
    memcpy(c->token, f->dyn_token, (size_t)n * sizeof *c->token);
}

static void flow_rows_publish(Flow *f, const FlowRowsCols *c, int cap) {
    f->dyn = c->dyn; f->dyn_cand = c->cand; f->dyn_type = c->type; f->dyn_url = c->url; f->dyn_el = c->el;
    f->dyn_doc = c->doc; f->dyn_realm = c->realm; f->dyn_id = c->id; f->dyn_run = c->run; f->dyn_token = c->token;
    f->dyn_cap = cap;
}

static void flow_rows_free_cols(Flow *f) {
    free(f->dyn); free(f->dyn_cand); free(f->dyn_type); free(f->dyn_url); free(f->dyn_el); free(f->dyn_doc);
    free(f->dyn_realm); free(f->dyn_id); free(f->dyn_run); free(f->dyn_token);
}

void flow_rows_own(Flow *f) {
    FlowRowsCols c;
    int n = f->dyn_n, cap = f->dyn_cap;

    if (!f->dyn_share) return;
    if (f->dyn_share->refs == 1) { free(f->dyn_share); f->dyn_share = NULL; return; }
    /* The copy is made while `f` still names the shared columns, so they are what it reads. */
    flow_rows_cols(f, cap, n, &c);
    for (int k = 0; k < n; k++) {
        char *u = f->dyn_url[k], *t = f->dyn_token[k];

        c.url[k] = u ? (f == flow_running() ? reclaim_strdup(u) : strdup(u)) : NULL;
        c.token[k] = t ? (f == flow_running() ? reclaim_strdup(t) : strdup(t)) : NULL;
        CHECK((!u || c.url[k]) && (!t || c.token[k]), "flow: OOM copying a program row's address or token");
        dyn_body_ref(c.dyn[k]);
    }
    flow_rows_unshare(f);
    flow_rows_publish(f, &c, cap);
    f->dyn_n = n;
}

void flow_rows_room(Flow *f) {
    FlowRowsCols c;
    int cap;

    DCHECK(f->dyn_share == NULL, "a shared program table was grown in place — flow_rows_own gives the writer its own");
    if (f->dyn_n < f->dyn_cap) return;
    cap = f->dyn_cap ? f->dyn_cap * 2 : 8;
    flow_rows_cols(f, cap, f->dyn_n, &c);
    flow_rows_free_cols(f);
    flow_rows_publish(f, &c, cap);
}

size_t flow_rows_bytes(const Flow *f) {
    size_t b;

    if (f->dyn_share) {
        if (f->dyn_share->census_gen == g_rows_census_gen) return 0;
        f->dyn_share->census_gen = g_rows_census_gen;
    }
    b = (size_t)f->dyn_cap * (sizeof *f->dyn + sizeof *f->dyn_cand + sizeof *f->dyn_type +
                                     sizeof *f->dyn_url + sizeof *f->dyn_el + sizeof *f->dyn_doc +
                                     sizeof *f->dyn_realm + sizeof *f->dyn_id + sizeof *f->dyn_run +
                                     sizeof *f->dyn_token);

    DCHECK(f->dyn_n <= f->dyn_cap && (f->dyn_n == 0 || (f->dyn_url != NULL && f->dyn_token != NULL)),
           "a flow holds program rows past its table's capacity, or rows with no address or token column");
    for (int k = 0; k < f->dyn_n; k++) {
        if (f->dyn_url[k]) b += strlen(f->dyn_url[k]) + 1;
        if (f->dyn_token[k]) b += strlen(f->dyn_token[k]) + 1;
    }
    return b;
}

/* A string vector's blocks: the array and each string it owns. */
static size_t flow_strv_blocks(char *const *v, int n) {
    size_t b = c_alloc_block(v);

    for (int k = 0; v && k < n; k++) b += c_alloc_block(v[k]);
    return b;
}

void flow_owned_add(const Flow *f, FlowOwnedBytes *acc) {
    const FlowAcct *a = f->acct;

    acc->flow += c_alloc_block(f);
    acc->agents += c_alloc_block(f->agents);
    if (a && a->owner == f) {
        acc->acct += c_alloc_block(a) + FlowCodeBuckets_blocks(&a->codes) + FlowSiteBuckets_blocks(&a->sites);
        for (size_t j = 0; j < a->codes.cap; j++)
            for (const FlowCodeSite *n = *FlowCodeBuckets_at(&a->codes, j); n; n = n->hnext)
                acc->acct += c_alloc_block(n);
    }
    if (f->paid) {
        acc->paid_holders++;
        if (f->paid->census_gen != g_rows_census_gen) {
            f->paid->census_gen = g_rows_census_gen;
            acc->paid_lists++;
            acc->paid += c_alloc_block(f->paid);
        }
    }
    acc->cand += c_alloc_block(f->cand_src) + c_alloc_block(f->cand_payload) +
                 delivery_compose_bytes(f->compose) + c_alloc_block(f->cand_head) +
                 c_alloc_block(f->cand_serve_method) + c_alloc_block(f->cand_serve_url) +
                 c_alloc_block(f->cand_serve_src) +
                 flow_strv_blocks(f->cand_dsrc, f->cand_dn) +
                 flow_strv_blocks(f->cand_dval, f->cand_dn) +
                 flow_strv_blocks(f->cand_gsrc, f->cand_gn) + flow_strv_blocks(f->cand_gval, f->cand_gn) +
                 flow_strv_blocks(f->cand_co, f->cand_con) + flow_strv_blocks(f->cand_parse, 3 * f->cand_parse_n);
    if (f->dyn_n > 0) acc->table_holders++;
    if (!f->dyn_share || f->dyn_share->census_gen != g_rows_census_gen) {
        if (f->dyn_n > 0) acc->tables++;
        if (f->dyn_share) {
            f->dyn_share->census_gen = g_rows_census_gen;
            acc->rows += c_alloc_block(f->dyn_share);
        }
        acc->rows += c_alloc_block(f->dyn) + c_alloc_block(f->dyn_cand) + c_alloc_block(f->dyn_type) +
                     c_alloc_block(f->dyn_url) + c_alloc_block(f->dyn_el) + c_alloc_block(f->dyn_doc) +
                     c_alloc_block(f->dyn_realm) + c_alloc_block(f->dyn_id) + c_alloc_block(f->dyn_run) +
                     c_alloc_block(f->dyn_token);
        for (int k = 0; k < f->dyn_n; k++) acc->rows += c_alloc_block(f->dyn_url[k]) + c_alloc_block(f->dyn_token[k]);
    }
    acc->other += c_alloc_block(f->nested) +
                  flow_strv_blocks(f->src_read, f->src_read_n) + flow_strv_blocks(f->cut_due, f->cut_due_n) +
                  c_alloc_block(f->cuts) + c_alloc_block(f->orphan_chain) + c_alloc_block(f->orphan_chain_doc) +
                  c_alloc_block(f->orphan_again) +
                  (f->orphan_acts ? flow_strv_blocks(f->orphan_acts, f->orphan_chain_n) : 0) +
                  flow_strv_blocks(f->user_acts, f->user_acts_n) + c_alloc_block(f->user_act_at) +
                  c_alloc_block(f->user_act_attacker) + flow_strv_blocks(f->acts_asked, f->acts_asked_n) +
                  c_alloc_block(f->readers_owed) +
                  c_alloc_block(f->assumed_slots) + c_alloc_block(f->assumed_slot_names) +
                  c_alloc_block(f->env_slots) +
                  c_alloc_block(f->env_slot_names) + c_alloc_block(f->holds);
}

void flow_hold_nested_body(Flow *f, DynBody *b) {
    DCHECK(f != NULL && b != NULL, "a parser-executed script's body was held by no flow, or none was held");
    for (int k = 0; k < f->nested_n; k++)
        if (f->nested[k] == b) return;
    if (f->nested_n == f->nested_cap) {
        int cap = f->nested_cap ? f->nested_cap * 2 : 8;
        DynBody **grown = reclaim_realloc(f->nested, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "flow: OOM holding a parser-executed script's body");
        f->nested = grown;
        f->nested_cap = cap;
    }
    f->nested[f->nested_n++] = dyn_body_ref(b);
}

/* The program rows, every column, and the nested bodies (flow_hold_nested_body). A body gives a reference back
   (above); the element column frees only itself: a row's `script` element is a borrowed node of the document's
   tree, owned by that tree or, for a node a flow created, by the flow's DOM delta, which dom_buf_free discarded. */
static void flow_rows_release(Flow *f) {
    for (int k = 0; k < f->nested_n; k++) dyn_body_unref(f->nested[k]);
    free(f->nested); f->nested = NULL;
    f->nested_n = f->nested_cap = 0;
    if (f->dyn_share && f->dyn_share->refs >= 2) { flow_rows_unshare(f); return; }
    free(f->dyn_share); f->dyn_share = NULL;
    for (int k = 0; k < f->dyn_n; k++) { dyn_body_unref(f->dyn[k]); free(f->dyn_token[k]); free(f->dyn_url[k]); }
    free(f->dyn); f->dyn = NULL;
    free(f->dyn_cand); f->dyn_cand = NULL;
    free(f->dyn_type); f->dyn_type = NULL;
    free(f->dyn_url); f->dyn_url = NULL;
    free(f->dyn_el); f->dyn_el = NULL;
    free(f->dyn_doc); f->dyn_doc = NULL;
    free(f->dyn_realm); f->dyn_realm = NULL;
    free(f->dyn_id); f->dyn_id = NULL;
    free(f->dyn_run); f->dyn_run = NULL;
    free(f->dyn_token); f->dyn_token = NULL;
    f->dyn_n = f->dyn_cap = 0;
}

/* The standing members by address, chained through `member_next`: what flow_is_member asks. Plain calloc, as the
   record index's: a refusal through the reclaim edge would sell a flow inside the table's update. */
BUCKETS_DEFINE(FlowMemberBuckets, Flow, calloc)
static FlowMemberBuckets g_members;

static size_t member_slot(const Flow *f, size_t cap) {
    return (size_t)(((uint64_t)(uintptr_t)f >> 4) * 0x9e3779b97f4a7c15ull >> 32) & (cap - 1);
}

static void member_put(FlowMemberBuckets *t, Flow *f) {
    Flow **head = FlowMemberBuckets_at(t, member_slot(f, t->cap));

    f->member_next = *head;
    *head = f;
}

/* Room for one member more, its chains one long on average. */
static void members_reserve(void) {
    FlowMemberBuckets t = { 0 };
    int made;

    if ((size_t)g_flows_n + 1 <= g_members.cap) return;
    made = FlowMemberBuckets_make(&t, g_members.cap ? 2 * g_members.cap : 64);
    CHECK(made, "flow: OOM growing the table of the frontier's members");
    for (int i = 0; i < g_flows_n; i++) member_put(&t, FLOW_AT(i));
    FlowMemberBuckets_free(&g_members);
    g_members = t;
}

static void member_drop(Flow *f) {
    Flow **p = FlowMemberBuckets_at(&g_members, member_slot(f, g_members.cap));

    while (*p != f) {
        CHECK(*p != NULL, "flow: a departing member stands in no chain of the frontier's member table");
        p = &(*p)->member_next;
    }
    *p = f->member_next;
}

void flow_registry_free(JSContext *ctx) {
    /* A flow left in the frontier is the ordinary case, not an error: the session closes over its survivors by
       design (engine_sched_step's exhausted path leaves every host-owed flow alive, and in the product a parked
       flow outlives the session). The teardown for a flow that never finished is the same operation as evicting
       and finishing one, so it is one call.
       Who left them is recorded at each release, because by the assert below every owner is gone and the census
       there only says frames survived. A flow's heap chain is its own (JS_FlowClone deep-copies), so a count that
       does not drop when a suspended flow is released is a fact about that flow. It records rather than asserts
       and calls nothing: flow_step's JS_FLOW_DETACHED arm hands a base to an awaited promise and leaves `frame`
       NULL on purpose, so "a released flow must drop a frame" is not claimable here; it reads four fields it owns
       and carries them into the existing abort. */
#if APICLIENT_DEV
    int rel_i = 0, culprit = -1, culprit_frame = 0, culprit_park = 0, culprit_paged = 0, culprit_started = 0;
    JSRuntime *rrt = JS_GetRuntime(ctx);
#endif
    /* Every take a survivor rests inside ends unfinished before any survivor is released: a release frees the DOM
       nodes its flow created, whose wrappers another survivor's resting reach can hold marks on. */
    for (int i = 0; i < g_flows_n; i++) flow_orphan_walk_end(ctx, FLOW_AT(i));
    while (g_flows_n) {
        /* And which arm of `g_departures` this one is, raised on the line that performs it and above the
           dev/release split because the departure happens in both. See g_departures_teardown. */
        g_departures_teardown++;
#if APICLIENT_DEV
        Flow *rf = FLOW_AT(0);
        int had_frame = flow_holds_frame(rf), had_park = flow_holds_parks(rf);
        int paged = rf->paged, started = rf->started;
        int before = JS_TrampFrameCount(rrt);

        flow_release(ctx, rf);
        /* The last suspended flow whose release freed no frame; the newest candidate wins, because a chain that
           outlives the frontier was left by the last release that failed to take one. */
        if ((had_frame || had_park) && JS_TrampFrameCount(rrt) == before) {
            culprit = rel_i; culprit_frame = had_frame; culprit_park = had_park;
            culprit_paged = paged; culprit_started = started;
        }
        rel_i++;
#else
        flow_release(ctx, FLOW_AT(0));
#endif
    }
    paged_free(&g_flow_reg);
    FlowMemberBuckets_free(&g_members);
    for (int i = 0; i < g_priced_names_n; i++) free(g_priced_names[i]);
    free(g_priced_names); g_priced_names = NULL; g_priced_names_n = g_priced_names_cap = 0;
    /* And the world namespace goes down after the flows: releasing a flow announces the death of its world, and the
       registry is what names that world. Any segment this instance still holds for a peer's world is a foreign
       flow's malloc'd state that nothing else frees and the GC walk never names. */
    world_registry_free(ctx);
    /* Not one heap call frame and not one step machine may outlive the frontier, and this is the one point where
       that is decidable. A TrampFrame and a suspended builtin's state are the two largest things in the @HEAP
       line's `unattributed` residual, invisible to gc_obj_list (neither is a GC object), and each belongs to some
       flow's suspended chain, so with every flow released the census must be zero. This makes it a gate. */
    {
        JSRuntime *rt = JS_GetRuntime(ctx);
#if APICLIENT_DEV
        DCHECKF(JS_TrampFrameCount(rt) == 0,
                "the frontier is gone and %d heap call frame(s) are still live — every frame belongs to some flow's "
                "suspended chain. %d flow(s) were released; the last suspended one whose release freed no frame was "
                "#%d (frame=%d park=%d paged=%d started=%d), and -1 means every suspended flow dropped its chain",
                JS_TrampFrameCount(rt), rel_i, culprit, culprit_frame, culprit_park, culprit_paged,
                culprit_started);
#endif
        DCHECK(JS_StepMachineCount(rt) == 0,
               "the frontier is gone and step machines are still live — a continuation-holding builtin's state "
               "outlived the flow suspended inside it");
    }
    /* And not one node of the fork tree: every reference on a node is its own flow's, a live descendant's or an @S
       search's route (solve_free, which runs first), and all are gone. This makes acct_compress_dead's re-pointing
       checkable (a node it re-pointed and failed to release holds the ancestry above it, and a node is not a GC
       object), and it catches a family root kept alive by a `family` tag nobody dropped: a departing flow clears
       its own (acct_depart), so a survivor names the exit that did not. */
    DCHECK(g_acct_live == 0,
           "a fork-tree node outlived the frontier — its only references are its flow's, live descendants' and "
           "search routes', all released by here");
    /* And with every family's ledger freed, no class and no identity: each goes with the last thing naming it. */
    DCHECKF(g_code_ids_n == 0 && g_sites_live == 0 && g_code_ids_standing == 0,
            "the frontier is gone with %zu code identities, %ld classes and %ld standing identities still counted — a "
            "code site or class was freed without dropping what it names", g_code_ids_n, g_sites_live,
            g_code_ids_standing);
    FlowCodeIdBuckets_free(&g_code_ids);
    /* And not one frozen segment. A segment of the heap or document chain is referenced only by the deltas forked
       below it and the segments above it, the world registry's foreign segments and the frontier's flows, both
       released above, so the count must be zero, as decide_free asserts for the third chain on the same primitive.
       A non-zero count is a delta reference nobody dropped, holding no live JSValue and invisible to gc_obj_list.
       This makes cow_delta_release's and dom_base_release's refcount arithmetic checkable. */
    {
        long segs = 0, entries = 0;
        cow_chain_stats(&segs, &entries);
        DCHECK(segs == 0,
               "a frozen heap segment outlived the frontier — every reference on the chain belongs to a delta the "
               "flows and the world registry have released");
        dom_cow_chain_stats(&segs, &entries);
        DCHECK(segs == 0,
               "a frozen document segment outlived the frontier — every reference belongs to a released delta, and "
               "the segment still holds nodes the flows created");
    }
    /* And the decision state the frontier stands on, released here and not by each host. Every flow's parked vector
       is a reference on a shared frozen chain, and the running flow holds one more in decide.c's globals; the blobs
       went with the flows. A line in each of the three hosts' teardowns would be a hand-copied list a host can
       forget. The flows are not the only holder: an open @S search holds one (solve.c's add_pending freezes the
       path its candidates are re-injected at), and that blob belongs to the search, which outlives the flow that
       detected it. Its give-back is solve_free, so solver_agent_free calls that before this function, or
       decide_free's assert fires. */
    decide_free();
    /* And the path constraint the same decisions were made under, the fourth chain on the same refcounted immutable
       segment. Its blobs went with the flows; the one reference left is the globals', held by whichever flow was
       switched out last, and without this release a session leaks that flow's frozen constraint, its entries and
       every key and value string, with nothing naming an owner. Released here for the decision chain's reason. */
    concolic_clear_pins();
    {
        long segs = 0, entries = 0, bytes = 0;
        concolic_chain_stats(&segs, &entries, &bytes);
        DCHECK(segs == 0,
               "a frozen constraint segment outlived the frontier — every reference on that chain is a parked flow's "
               "blob or the running flow's globals, both released by here");
    }
    /* And the park document written out of this frontier, the frontier's own residue, released here for the same
       reason: the host has read it out of the result document before any teardown runs. */
    cold_free();
    dom_seal_free();
    /* And the ledger count the ask census cold_free just reset is read against, reset on the next line: the two
       are comparable only while they describe one document. The flows are already gone, so no member holds a row
       this stops counting. */
    g_world_commit_rows = 0;
    /* And the pending register's interned field names, here for the same reason: the corpus hosts take a runtime
       down and bring another up per file, so an atom left here is a handle into a freed table the next session's
       first push would write through. The open body sources go first: they hold pending records. */
    reply_body_reset(ctx);
    /* And the reply records, after the flows whose trails name them, then the bodies they shared. */
    reply_record_reset(ctx);
    reply_value_reset(ctx);
    reply_bytes_reset(ctx);
    pending_free_ctx(ctx);
}

/* Every flow ever created, reported beside the switch count: without it "the frontier grew" and "each flow got
   slower" look identical, and they need opposite fixes. */
static long g_flows_created;

/* Is every world minted from here on owed an image? flow.h's `flow_paint_every_world` holds the argument and why it
   is one-way. Read at the one constructor below, so a mode turned on mid-run covers the members born after it and
   the frontier walk covers those already standing. Zero is the answer for a host that never asked. */
static int g_paint_every_world;
long flow_created_count(void) { return g_flows_created; }

static void flow_arrive_at_virtual_time(Flow *f);

/* The one constructor. Every flow is born here with a world already decided, so no flow exists without one and no
   caller can hand one a second. And with its account decided by one question, which node it stands under: none
   for a flow standing on nobody's decisions, which founds a family and arrives at the frontier's virtual time;
   `under`, a node of family `fam`, for a continuation of that account (flow_acct_edge). */
static Flow *flow_new(JSContext *ctx, JSValueConst fn, WorldId w, FlowAcct *under, FlowAcct *fam) {
    g_flows_created++;
    /* The registry is what the sale walks: its growth can page a flow out (solver/reclaim.h), and the pager's
       flow_remove swap-removes within it, so paged_grow publishes each block only after its allocation. */
    CHECK(paged_grow(&g_flow_reg, (size_t)g_flows_n + 1),
          "flow_add: OOM growing the frontier — a dropped flow corrupts BFS exploration");
    Flow *f = reclaim_calloc(1, sizeof(Flow));
    CHECK(f, "flow_add: OOM allocating a flow — a dropped flow corrupts the frontier");
    /* Its agents: the one whose realm the flow is created over, with no base yet. */
    f->agents = reclaim_calloc(1, sizeof *f->agents);
    CHECK(f->agents, "flow_add: OOM allocating a flow's agent list — a flow with no execution context stack "
                     "cannot run");
    f->agents[0].agent = JS_GetRealmAgent(ctx);
    f->agents[0].jobs = JS_UNDEFINED;   /* most flows are enqueued nothing */
    f->agents[0].parked = NULL;
    f->agents[0].realm = NULL;          /* the window agent's rows each name their own realm */
    f->agents[0].work = 0;
    f->agents[0].program = JS_UNDEFINED;
    f->agents[0].program_module = 0;
    f->agents[0].program_compile = NULL;
    f->n_agents = 1;
    f->cur_agent = 0;
    /* And it is born owing the host an image if the host asked for every world (@PERWORLD). Marked at the one
       constructor because every timeline passes it: a frontier walk names only the members standing at that
       instant, and an arm forked, run and ended between two host returns is never standing at one. At the mint and
       not at the fork: every door (a from-baseline root, an arm, a rebuild on a route) mints a world here, and the
       question "was this world ever photographed" is asked of a world, decided here. */
    if (g_paint_every_world) flow_set_paint_owed(f);
    f->fn = JS_DupValue(ctx, fn);
    /* The pending register is empty, and empty is not an array. Most flows never park on anything, so an Array per
       flow would put a JSObject on the heap for every member of a frontier tens of thousands strong, and the
       blockedness question the preempt hook asks at every suspend point would read a property off it instead of
       testing a tag (on an empty Array it would read the register's count of the synchronous requests it is owed).
       Minted by the first push. */
    f->pending = JS_UNDEFINED;
    /* And the operation queue, empty for the same reason: a peer asks most documents nothing, and JS_UNDEFINED is
       not what calloc leaves behind. */
    f->perform_q = JS_UNDEFINED;
    /* And the delivery queue, the same: no peer posts to most documents. */
    f->deliver_q = JS_UNDEFINED;
    /* And which sending timelines this one is in, empty because a flow that has received nothing has committed to
       nothing: with no commitment recorded, every sender's world is still one this timeline may be in. */
    f->deliver_world_q = JS_UNDEFINED;
    /* And the register's own context, named here because every flow passes this point; a line in each host's setup
       would be a hand-copied list. */
    pending_set_ctx(ctx);
    /* `work_gen` beside `work` because they are one quantity (flow_own_silence): the burn and the account generation
       naming its window. Zero matches the fresh account minted below, whose `emit_gen` is also zero, so an
       uncharged flow reads a current window holding nothing. */
    f->val = 0.0; f->work = 0; f->work_gen = 0; f->orphan_seen = 0;
    f->trail = NULL; f->trail_seen = 0;
    f->serial = (uint64_t)g_flows_created;
    flow_path_start(f);
    f->resume_armed = 0; f->resume_met = 0; f->resume_restored = 0; f->resume_past = 0; f->resume_moot = 0;
    /* And the dispatch count, which nothing else writes to zero: a member arrives never-chosen and the number only
       rises. */
    f->picks = 0;
    /* And its place in the fork tree. A flow under no node founds a family: its node is a root (`up` NULL) and
       opens a branch bucket of its own, and the node arrives zeroed from `reclaim_calloc`, so a fresh family stands
       at reward 0 and silence 0, which the arrival's preconditions check. A continuation joins `fam` under `under`
       (flow_acct_edge). */
    DCHECK((under == NULL) == (fam == NULL), "a member was minted under a node with no family, or the reverse");
    if (under == NULL) {
        f->acct = reclaim_calloc(1, sizeof *f->acct);
        CHECK(f->acct, "flow_add: OOM allocating a flow's fork-tree node — a flow whose arms cannot be charged back "
                       "lets a fork chain burn the thread forever without its rank ever moving");
        f->acct->owner = f; f->acct->refcount = 1;
        f->acct->branch = f->acct; f->acct->sub_born = 1;
        f->acct->depth = 0;
        f->family = f->acct;
        g_acct_live++;
    } else {
        flow_acct_edge(f, under, fam);
    }
    f->cand_src = NULL; f->cand_payload = NULL; f->fire = (FireTarget){ 0 };
    f->orphan_claim_fn = JS_UNDEFINED;
    f->orphan_held = JS_UNDEFINED;
    f->world = w;
    f->history_floor = 0;
    /* The slot and the member are written as one statement, because they are one fact (flow.h's `reg_i`) and this
       is the one line the frontier gains a member on. Assigned here and not at the calloc: `reclaim_calloc` can
       page a flow out, and the pager departs through flow_remove's swap-remove, so `g_flows_n` may have fallen
       since the capacity check (it cannot have risen; only this line raises it). Read here, it names this flow's
       slot. */
    f->reg_i = g_flows_n;
    FLOW_AT(g_flows_n) = f;
    members_reserve();
    member_put(&g_members, f);
    g_flows_n++;
    f->ix_t.seq = ++g_ix_seq;   /* the treap's search tie-break, unique for the instance's life */
    if (under == NULL) f->acct->founder = g_ix_seq;
    /* And it stands at its family's keyless site: it has decided nothing yet. */
    flow_site_join(f, flow_site_of(f->family, 0, 0, 0, 0, FLOW_SHARE_OBSERVED));
    /* And into the order's index under the family and site above: a newcomer is runnable (calloc leaves no
       host-owed mark), and a fork's assembly re-indexes it at its parent's site once flow_fork_inherit is done. */
    flow_ix_insert(f);
    /* And the arrival counted as an arrival: this is the one place the frontier gains a member, so `g_arrivals` is
       a definition. The rank change below is also raised by other sites, so it cannot answer this. See the banner
       at `g_arrivals`. */
    g_arrivals++;
    frontier_rank_changed();   /* frontier changed: the newcomer may outrank the flow holding the thread */
    /* And a flow standing on nobody's decisions arrives at the frontier's virtual time; a continuation takes the
       account it joined, placed or not as that account is. */
    if (under == NULL) flow_arrive_at_virtual_time(f);
    return f;
}

/* The arrival rule: start-time fair queueing's `max{v(t), F_prev}`, as a relation rather than a copy.
 *
 * flow_fork_inherit states the rule for a fork ("a continuation of an active flow enters at that flow's virtual
 * time, never at the system's, or any flow can reset its own virtual clock by splitting"). It is a rule about
 * entering, and this covers the other entry, which founds a family whose account must be placed: a rebuilt recipe
 * (cold.c's park_flow_add). A verification (witness_verify.c) and an @S candidate are no such entry: each continues the
 * account of the flow whose sighting or path it tries (flow_add_on_route), or of its snapshot (engine_cut_arm).
 *
 * A flow at zero reward and zero silence carries only the optimism bonus, so it would enter at 1.0 against a
 * leader worth hundreds, below the entire backlog, for findings it had no opportunity to make. A copy of the
 * leader's reward fixes that for one instant only. In SFQ the server takes the minimum tag, so v(t) can never pass
 * a waiting member; this order takes the maximum and an emission raises the served account's tag, so v(t) runs
 * away from waiting members, and a coordinate stamped at creation is passed by what the incumbent earns afterwards.
 * Two newcomers created at two instants would then differ by something neither did.
 *
 * So the coordinate is read, not written, until the account's first turn is served. Its reward is frontier_vt()
 * (acct_family_val), re-read at every pick, until one quantum of service ends that turn (flow_age_running), and
 * from then on it stands on its own ledger. That is `max(v(t), F_prev)` evaluated continuously for a member with no
 * F_prev, and it makes placement a fact about the queue rather than a race with the newcomer's creation instant or
 * with how soon a fork or a park interrupts its turn.
 *
 * It does not re-relate an account whose first turn has been served: such an account earns and ages on its own tag, so
 * a leader that keeps emitting leads and a served account that produces nothing can be passed. That is the bandit
 * ordering the scheduler asks for (accumulated emitted value, order only); whether a leader's advantage decays is a
 * different question. So `val_min` does not climb with `val_max`, and the alternatives are inadmissible:
 *   (a) re-relate until the account earns: an account that emitted once stands at its tag while one that never
 *       emitted stands at the clock, so a finding demotes its author by the whole reward spread, a promise
 *       outweighing a finding without bound, which flow_nonreward exists to prevent; and the never-earning account
 *       has been dispatched, so it is tried and unproductive, the arm optimism ranks lowest.
 *   (b) re-relate every account (`max(v(t), base + earned)` for all): every account below the clock flattens onto
 *       it, so `earned` orders nothing and the reward term is a common offset.
 *   (c) stop the clock running away: a reward that is a rate is forbidden ("Additive (not a literal value/cpu
 *       ratio)"), and a decaying leader advantage is a policy about the leader, not this door.
 * A uniform lift cancels, so the handicap is by construction a promise outweighing findings, and the principled
 * place to stop granting it is the account's first dispatch, the opportunity it compensates for. A pinned `val_min`
 * then says an account given its turn that produced nothing stands below one that produced. `val_unplaced` tells
 * that apart from accounts still held at the clock because nothing has reached them, and `turns` (solve.h) is
 * where the rule is visible.
 *
 * It cannot promote: the newcomer ties the frontier's virtual time on the queue coordinate and stands one optimism
 * range above it on the full weight (bounded at 1.0 by flow_nonreward), which it pays back at FLOW_AGE_QUANTUM per
 * quantum it burns. A page that manufactures documents and verifications buys each of them turns and none a
 * monopoly.
 *
 * The function is an assertion, not an assignment. Nothing is copied: the optimism count reads 1.0 for a flow that
 * has completed nothing (flow_optimism), the reward is a reading, and the aging is not copied either: copying the
 * incumbent's turn and `acct_family_work` onto an account founding its own family would charge it for work it was
 * never given, and frontier_vt() carries no aging to copy.
 *
 * An account per branch arm is inadmissible for a separate reason. An arm founding its own account would arrive
 * here unplaced, copying nothing, but an unplaced account reads a clock, and `frontier_vt()` advances: two arms of
 * one parent founding accounts at two instants would arrive at two virtual times differing by what the frontier did
 * in between, the later one above (newest-first, the LIFO a copied reward produces). So a fork joins the family,
 * every member reads one reward, and "a never-run flow is never starved" holds within a family by construction. A
 * reader wanting the two sides of an example-free branch comparable is usually reading a throughput measurement as
 * an ordering one; the `neverPicked` block at the head of this file has the figures and their denominator. */
static void flow_arrive_at_virtual_time(Flow *f) {
    DCHECK(f->val == 0.0 && f->work == 0 && f->work_gen == 0 && f->visits == 0 && f->orphan_seen == 0 &&
           f->family == f->acct && f->family->fam_work == 0 && f->family->emit_gen == 0 &&
           f->family->base == 0.0 && f->family->earned == 0.0 && !f->family->placed,
           "a from-baseline flow was charged, credited or dispatched before it arrived — the arrival requires every "
           "one of these fields at zero, and an unplaced account");
    /* The placement is the absence of a stamp, so there is nothing to write and nothing to skip when the frontier is
       idle: `frontier_vt()` answers SFQ's v(0) = 0 for a session that has dispatched nothing and holds the last
       serving coordinate between two slices. */
    DCHECK(!g_running || flow_is_member(g_running),
           "the flow holding the thread is not a member of the frontier, so the coordinate the clock is a "
           "reading of belongs to no queue — every unplaced account is being ranked against nothing");
    /* The rule, asserted where it is applied, as an equality against the clock rather than the incumbent. A
       newcomer enters at the frontier's virtual time, and flow_pick's strict comparison then leaves the thread with
       its holder, so a tie is what "arrives" means. It reads the clock and not `flow_queue_weight(g_running)`: the
       item in service sinks as it burns, and frontier_vt_serve does not follow it down, since a member given
       nothing may not be charged for the work of the one that has.
       Written over flow_queue_weight rather than a list of fields, for flow_fork_inherit's reason: a list cannot
       fire when a term is added, and a term a newcomer cannot stand at (anything read off its own payload or
       history) makes the two sides differ here, at the door. The optimism, which the @S distance weights, sits
       outside flow_queue_weight (see flow_optimism), so this is over the tags alone: the distance is a fraction of a
       payload the newcomer does not share, and the optimism bonus reads 1.0 for a flow that has completed nothing,
       at any distance. Exact with no epsilon:
       the reward is frontier_vt() by construction (acct_family_val's unplaced arm) and the newcomer's aging notch
       is an integer division of zero, so both sides are the same float read twice. */
    DCHECK(flow_queue_weight(f) == frontier_vt(),
           "a flow arriving from the baseline did not enter at the frontier's virtual time — the arrival rule places "
           "every from-baseline account exactly at the clock");
    /* And both halves of the aging are one reading, of nothing, which is what a member never offered the thread
       owes. Asserted at this transition like every other that can move either half. */
    DCHECK_AGING_ONE_WINDOW(f, "a newcomer entered at the frontier's virtual time");
}

/* The programs a new flow starts with, installed by the session and asked at the one place a flow is created. The
   scheduler does not know what a document's programs are (the engine's inventory), so the answer arrives as a hook,
   as the timer, rendering and checkpoint steps do. Asked here rather than at each creator, because a flow with no
   sequence runs nothing and finishes immediately, indistinguishable from a document whose scripts all completed.
   There are several creators of a fresh timeline of the root document (the boot flow, a cold-resumed flow replaying
   from its first script, an @S candidate session, and whatever is written next), and a seeding line at each is a
   hand-picked list whose missed member is silent. */
static void (*g_seed_hook)(Flow *f);
void flow_set_seed_hook(void (*fn)(Flow *f)) {
    DCHECK(fn == NULL || g_seed_hook == NULL,
           "a second component claimed the flow-seeding step — a new flow's program sequence has one source, "
           "and the second claim would silently replace the first for every flow created after it");
    g_seed_hook = fn;
}

/* A flow whose sequence its creator establishes itself: the fork (flow_add_arm, which inherits the parent's rows)
   and a from-baseline flow whose creator seeds it (a cold-rebuilt member). The root sequence would make the fork
   leak the rows its copy then overwrites. Named rather than defaulted, so the exceptions say so. */
Flow *flow_add_unseeded(JSContext *ctx, JSValueConst fn, WorldId parent) {
    /* The world is minted here, so no flow exists without one: a root, since a flow standing on another flow's
       decisions has its own door (flow_add_arm, flow_add_on_route). */
    DCHECK(world_is_none(parent),
           "an unseeded flow was asked under another flow's world — a fork's arm is minted by flow_add_arm, which "
           "joins it to its parent's family, and a flow standing on nobody's decisions has no parent world");
    return flow_new(ctx, fn, world_mint(), NULL, NULL);
}

Flow *flow_add_arm(JSContext *ctx, Flow *parent, WorldId fork_point, int64_t at) {
    DCHECK(parent != NULL && !world_is_none(fork_point),
           "a fork's arm was minted with no parent or no fork point — the arm continues its parent's timeline");
    /* The world is a child of the fork point, and the arm that keeps running is re-minted as a child of the same
       name (engine_sibling_assemble), so the two arms are siblings, which makes "do these two senders
       contradict?" answerable at a peer. */
    FlowAcct *under = flow_acct_own(parent);

    DCHECK(parent->family != NULL, "a fork's arm was minted off a parent standing in no family");
    Flow *arm = flow_new(ctx, parent->fn, world_mint_child(fork_point, at), under, parent->family);

    arm->history_floor = parent->history_floor;   /* the arm continues its parent's history */
    return arm;
}

Flow *flow_add_restored(JSContext *ctx, WorldId parked) {
    /* The world edge and the arrival are two questions here: the world continues a parked one, and the account is
       founded anew, since flow_restore_reward then writes the parked one over it. */
    DCHECK(world_is_parked(parked), "a restored member's world was minted below a world of this session's own");
    return flow_new(ctx, JS_UNDEFINED, world_mint_resumed(parked), NULL, NULL);
}

/* The world and the account are two questions here as well: the world is a root, since the flow rebuilds its
   state from the baseline, and the account continues the route's, since the flow stands on that flow's decisions
   (flow_new's rule). It joins under the family root as a top-level arm, standing at the family's keyless site,
   having decided nothing yet. */
Flow *flow_add_on_route(JSContext *ctx, FlowAcct *route) {
    CHECK(route != NULL && route->up == NULL && route->route_holds > 0,
          "a flow was rebuilt on a route that is not a held family root — flow_route_hold keeps it for the rebuild");
    /* The route's flow held the thread when it froze the path its search replays, so its account is placed; an
       unplaced one here is a route captured off a member that never ran. */
    DCHECK(route->placed, "a flow was rebuilt on the route of an account that never held the thread");
    return flow_new(ctx, JS_UNDEFINED, world_mint(), route, route);
}

FlowAcct *flow_route_hold(const Flow *f) {
    /* A CHECK because the account is load-bearing in release: a candidate rebuilt on the route joins it. */
    CHECK(f != NULL && f->family != NULL && f->family->up == NULL,
          "a route was held off a flow that has departed, or whose family tag is not a root");
    f->family->route_holds++;
    return f->family;
}

void flow_route_drop(FlowAcct *route) {
    DCHECK(route != NULL && route->up == NULL && route->route_holds > 0,
           "a route was dropped that no search holds");
    if (--route->route_holds > 0 || route->refcount > 0) return;
    DCHECK(route->bucket_folded, "a route's root is freed with its bucket's burn never folded into the census");
    acct_free_sites(route);
    free(route);
    g_acct_live--;
}

int flow_account_placed(const Flow *f) {
    DCHECK(f != NULL && f->family != NULL, "the placement of a departed flow's account was asked");
    return f->family->placed;
}

void flow_seed(Flow *f) {
    /* The sequence is established before the flow is ever picked: a member picked with an empty sequence would
       report itself finished, the one answer that is never retried. */
    DCHECK(g_seed_hook != NULL,
           "a flow was added to the frontier with nothing to seed its program sequence — the session installs that "
           "hook when it opens, so this flow was created outside a session");
    /* The seed parks the new flow's program requests, and a park reads the document and records an endpoint
       against flow_running(); with another member switched in, both would be that member's (its DOM delta, its
       account and its candidate suppression). A from-baseline flow's view is the baseline. */
    DCHECK(g_running == NULL,
           "a flow was seeded while another member holds the thread — switch that member out first, since the "
           "seed's parks read its document and credit its account");
    /* A switch-out unapplies only the head, so the outgoing member's base chain still shows its family's
       history; the seed's element reads (a script park's nonce and `integrity`) would answer that history. */
    DCHECK(cow_baseline_shown() && dom_cow_baseline_shown(),
           "a flow was seeded while the heap or the document shows a member's base chain — move both to the "
           "baseline first (engine.c's engine_show_baseline)");
    g_seed_hook(f);
}

Flow *flow_add(JSContext *ctx, JSValueConst fn, WorldId parent) {
    Flow *f = flow_add_unseeded(ctx, fn, parent);
    flow_seed(f);
    return f;
}

/* Blocked: holding an unanswered synchronous host request. Counted, not scanned. The register is one flow's whole
   history of parks, not its outstanding requests: an entry stays until that flow delivers it, so the length only
   rises, and a per-opcode walk of it is the shape solver/pending_index.h records one level up. The drift hazard of
   a count beside the fact it summarises is answered at its level: the count lives on the register array, so the
   fork and the release carry it by construction, and it is audited against a full walk at those two sites, which
   already walk every entry. The answer comes from outside, so solver/pending.h has a door that is handed the
   register and a generic setter that crashes on that field. See pending.h at `pending_blocked` for why this
   classification can be counted when the reply-side ones cannot. */
int flow_blocked(const Flow *f) { return pending_blocked(f->pending); }

/* The length of one of a flow's engine queues (its jobs, `deliver_q`, `perform_q`): 0 for JS_UNDEFINED, which is
   the empty queue's one representation (flow_queue_shrink). `what` names the queue for the asserts. */
static int engine_queue_len(JSValueConst q, const char *what) {
    JSValue v;
    int n;

    if (!JS_IsObject(q)) return 0;
    v = JS_GetPropertyStr(pending_ctx(), q, "length");
    DCHECKF(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
            "a flow's %s has no small-integer length — it is the engine's own Array and nothing outside its push "
            "appends", what);
    n = JS_VALUE_GET_INT(v);
    JS_FreeValue(pending_ctx(), v);
    DCHECKF(n > 0, "a flow's %s stands as an empty Array — an emptied queue is released to JS_UNDEFINED "
                   "(flow_queue_shrink), so the Array's mint is a function of the path", what);
    return n;
}

/* An emptied queue holds no Array because a fork hands an empty queue on as JS_UNDEFINED and the next push mints
   one, a birth on the running flow's clock (quickjs.c's js_flow_birth_retire): an empty Array left standing would
   make that birth depend on whether the flow forked since its queue emptied, which a replay of the path does not. */
void flow_queue_shrink(JSContext *ctx, JSValue *q, int n) {
    DCHECK(q != NULL && JS_IsObject(*q) && n >= 0,
           "a flow's queue was shrunk with no Array standing, or to a negative length");
    JS_SetPropertyStr(ctx, *q, "length", JS_NewInt32(ctx, n));
    if (n == 0) {
        JS_FreeValue(ctx, *q);
        *q = JS_UNDEFINED;
    }
}

/* The due point of a queue entry: element 2 of a delivery's or an operation's entry. */
static int64_t flow_entry_due(JSValueConst e)
{
    JSValue dv = JS_GetPropertyUint32(pending_ctx(), e, 2);
    int64_t due = 0;

    DCHECK(JS_IsNumber(dv), "a queued delivery or operation holds no due point — its push writes one on every entry");
    CHECK(JS_ToInt64(pending_ctx(), &due, dv) == 0, "flow: a queued entry's due point could not be read");
    JS_FreeValue(pending_ctx(), dv);
    return due;
}

/* See flow.h. A point is never WORLD_AT_NONE: the edge refused a record whose clock is negative. */
int64_t flow_queue_entry_sent(JSValueConst e)
{
    JSValue sv = JS_GetPropertyUint32(pending_ctx(), e, 3);
    int64_t sent = -1;

    DCHECK(JS_IsNumber(sv), "a queued delivery or operation holds no sender's point — its push writes one on every "
                            "entry");
    CHECK(JS_ToInt64(pending_ctx(), &sent, sv) == 0, "flow: a queued entry's sender point could not be read");
    JS_FreeValue(pending_ctx(), sv);
    DCHECKF(sent >= 0, "a queued delivery or operation holds sender point %lld — the edge refuses a negative clock",
            (long long)sent);
    return sent;
}

FlowArrival flow_deliver_entry_at(JSValueConst e)
{
    JSValue cv = JS_GetPropertyUint32(pending_ctx(), e, 4), sv = JS_GetPropertyUint32(pending_ctx(), e, 5);
    FlowArrival at = { flow_entry_due(e), flow_queue_entry_sent(e), 0, 0 };

    DCHECK(JS_IsNumber(cv) && JS_VALUE_GET_TAG(sv) == JS_TAG_INT,
           "a queued delivery does not say where its path was handed it — flow_deliver_push writes the point on "
           "every entry");
    CHECK(JS_ToInt64(pending_ctx(), &at.came, cv) == 0, "flow: a queued delivery's arrival could not be read");
    at.came_slot = JS_VALUE_GET_INT(sv);
    JS_FreeValue(pending_ctx(), cv);
    return at;
}

static void flow_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v);

/* The queue `*q`, which holds nothing, minted around its first entry `e`. The Array is placed once it holds the entry:
   either allocation may ask the frontier for memory, and a sale reads every member's queues (engine_queue_len). */
static void flow_queue_mint(JSContext *ctx, JSValue *q, JSValue e)
{
    JSValue a = JS_NewArray(ctx);

    DCHECK(JS_IsUndefined(*q), "a flow's queue was minted over one standing");
    CHECK(!JS_IsException(a), "flow: OOM allocating a flow's queue");
    flow_list_put(ctx, a, 0, e);
    *q = a;
}

/* See flow.h. The position is a binary search over the due points (an upper bound); the shift is the take's. */
void flow_queue_insert_due(JSContext *ctx, JSValue *q, int n, JSValue e)
{
    const int64_t due = flow_entry_due(e);
    int lo = 0, hi = n;

    DCHECK(q != NULL && n >= 0 && (n == 0 || JS_IsObject(*q)),
           "an entry was inserted into a queue with entries and no Array standing");
    if (n == 0) {
        flow_queue_mint(ctx, q, e);
        return;
    }
    while (lo < hi) {
        const int mid = lo + (hi - lo) / 2;
        JSValue m = JS_GetPropertyUint32(ctx, *q, (uint32_t)mid);

        if (flow_entry_due(m) <= due) lo = mid + 1; else hi = mid;
        JS_FreeValue(ctx, m);
    }
    for (int i = n; i > lo; i--) flow_list_put(ctx, *q, (uint32_t)i, JS_GetPropertyUint32(ctx, *q, (uint32_t)(i - 1)));
    flow_list_put(ctx, *q, (uint32_t)lo, e);
}

/* The delivery queue's length (flow.h). Same context and tag assert as the operation queue, because it is the same
   shape: an Array this engine appends to and nothing outside it touches. */
int flow_deliver_pending(const Flow *f) {
    return engine_queue_len(f->deliver_q, "delivery queue");
}

/* Element `i` of a queue or record this file owns (a flow's job, delivery and world queues and their entries),
   written by [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): each is an Array of the page's
   realm, and a [[Set]] at or past its end consults %Array.prototype%, where a page may put a setter. The define
   is captured for the delta as a [[Set]] is. Takes `v`. */
static void flow_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "flow: OOM writing a queue");
}

/* The unmade-delivery queue (flow.h has the shape, and why all three mutators live beside the field). An entry is an
   immutable [record, senderOrigin, due, sent, came, cameSlot] Array (FlowArrival), so insert by due point, take and
   fork are the whole of it. */
void flow_deliver_push(JSContext *ctx, Flow *f, const char *record, const char *sender_origin, FlowArrival at) {
    JSValue e;

    DCHECK(record != NULL && *record, "a routed delivery was queued with no record");
    DCHECK(sender_origin != NULL && *sender_origin,
           "a routed delivery was queued with no sender origin — only the trusted zone stamps one, and every "
           "`event.origin` check reads it");
    DCHECKF(at.sent >= 0 && at.came >= 0 && at.came_slot >= 0,
            "a routed delivery was queued at sender point %lld, handed over at reply clock %lld and decision %d — "
            "engine_route refuses a negative clock, and every re-queue carries the points it accepted",
            (long long)at.sent, (long long)at.came, at.came_slot);
    e = JS_NewArray(ctx);
    CHECK(!JS_IsException(e), "flow: OOM allocating a routed delivery — a dropped record is a message a peer "
                              "sent and this document never received, which the page cannot tell from having "
                              "registered no handler");
    cow_engine_write_begin();
    flow_list_put(ctx, e, 0, JS_NewString(ctx, record));
    flow_list_put(ctx, e, 1, JS_NewString(ctx, sender_origin));
    flow_list_put(ctx, e, 2, JS_NewInt64(ctx, at.due));
    flow_list_put(ctx, e, 3, JS_NewInt64(ctx, at.sent));
    flow_list_put(ctx, e, 4, JS_NewInt64(ctx, at.came));
    flow_list_put(ctx, e, 5, JS_NewInt32(ctx, at.came_slot));
    flow_queue_insert_due(ctx, &f->deliver_q, flow_deliver_pending(f), e);
    cow_engine_write_end();
}

/* Where `f`'s path stands: its reply clock, and its decision cursor or, at its `end`, the length of the path it holds. */
static FlowArrival flow_arrival_at(const Flow *f, bool end)
{
    long slot = 0;

    if (f == flow_running()) {
        slot = decide_cursor();
        if (end) decide_live_stats(&slot, NULL);
    } else if (f->dec_blob && end) {
        decide_blob_stats(f->dec_blob, &slot, NULL);
    } else if (f->dec_blob) {
        slot = decide_blob_cursor(f->dec_blob);
    }
    DCHECK(slot >= 0 && slot <= 0x7fffffff, "a path is longer than a decision cursor counts");
    return (FlowArrival){ 0, 0, engine_reply_clock(f), (int)slot };
}

/* A path re-executed up to where it was parked is handed what comes meanwhile at that end, since the record it follows
   took nothing of it: a resumed stub's counters are its parked path's already, and a rebuilt member's restart. */
FlowArrival flow_arrival_now(const Flow *f, int64_t due, int64_t sent)
{
    const int64_t parked = f->resume_armed && !f->resume_met ? f->resume_pc.path_work + f->resume_pc.reply_skip : 0;
    const bool below = parked > engine_reply_clock(f);
    FlowArrival at = flow_arrival_at(f, below || (f != flow_running() && f->resume_stub));

    if (below) at.came = parked;
    at.due = due;
    at.sent = sent;
    return at;
}

int flow_deliver_here(const Flow *f)
{
    const int n = flow_deliver_pending(f);
    FlowArrival now;

    if (n == 0) return -1;
    now = flow_arrival_at(f, false);
    for (int i = 0; i < n; i++) {
        JSValue e = flow_deliver_entry(f, i);
        const FlowArrival at = flow_deliver_entry_at(e);

        JS_FreeValue(pending_ctx(), e);
        if (at.came < now.came || (at.came == now.came && at.came_slot <= now.came_slot)) return i;
    }
    return -1;
}

bool flow_deliver_came(const Flow *f, int from, int to)
{
    const int64_t now = engine_reply_clock(f);
    bool came = false;

    for (int i = 0, n = flow_deliver_pending(f); i < n && !came; i++) {
        JSValue e = flow_deliver_entry(f, i);
        const FlowArrival at = flow_deliver_entry_at(e);

        JS_FreeValue(pending_ctx(), e);
        came = at.came == now && at.came_slot > from && at.came_slot <= to;
    }
    return came;
}

/* Take entry `i`: the earliest-due that has come, which is why this is a queue: HTML §9.3.3 "Posting messages" ends the window post
   message steps by queueing a global task on the posted message task source, and §8.1.7.1 "Definitions" gives a
   task a source to "group and serialize related tasks", so the page observes messages in arrival order. A record
   arrives at its due point, so the head is the earliest due point, whichever sender's record was routed first. */
JSValue flow_deliver_take(JSContext *ctx, Flow *f, int i) {
    int n = flow_deliver_pending(f);
    JSValue e;

    DCHECK(i >= 0 && i < n, "a delivery was taken at a place its queue does not hold — the caller tested the queue to "
                            "get here, so the two reads have come apart");
    e = flow_deliver_entry(f, i);
    cow_engine_write_begin();
    for (i++; i < n; i++)
        flow_list_put(ctx, f->deliver_q, (uint32_t)(i - 1),
                             JS_GetPropertyUint32(ctx, f->deliver_q, (uint32_t)i));
    flow_queue_shrink(ctx, &f->deliver_q, n - 1);
    cow_engine_write_end();
    return e;
}

/* One entry, without consuming it: the accessor both non-consuming readers use (engine_route compares the arriving
   record's world against every queued one; the cold tier writes them out), so the pair's shape is asserted once. */
JSValue flow_deliver_entry(const Flow *f, int i) {
    JSValue e;

    DCHECK(i >= 0 && i < flow_deliver_pending(f),
           "a flow's delivery queue was read past its end — the caller asked it for its length to get here");
    e = JS_GetPropertyUint32(pending_ctx(), f->deliver_q, (uint32_t)i);
    DCHECK(JS_IsObject(e), "a flow's delivery queue held something that is not a delivery's "
                           "entry — it is this engine's own Array and nothing outside flow_deliver_push appends");
    return e;
}

int64_t flow_deliver_due(const Flow *f, int i) {
    JSValue e = flow_deliver_entry(f, i);
    int64_t due = flow_entry_due(e);

    JS_FreeValue(pending_ctx(), e);
    return due;
}

/* The arm's own queue: a new Array naming the parent's entries. The arm is that timeline continued, so a message
   that arrived before the branch arrived in the arm too, delivered under the arm's own delta: the multiplicity
   §7.2.1 has when a document's state is its flows, not one message delivered twice. The array is per-flow because
   each arm consumes at its own rate; the entries are shared because none changes. An empty queue forks as
   JS_UNDEFINED, and flow_deliver_push mints the Array if the arm is ever routed one. */
JSValue flow_deliver_fork(JSContext *ctx, const Flow *parent) {
    int n = flow_deliver_pending(parent), i;
    JSValue out;

    if (n == 0) return JS_UNDEFINED;
    out = JS_NewArray(ctx);
    CHECK(!JS_IsException(out), "flow: OOM forking a flow's delivery queue — an arm that lost it is a timeline "
                                "the peer's message never reached");
    cow_engine_write_begin();
    for (i = 0; i < n; i++)
        flow_list_put(ctx, out, (uint32_t)i, JS_GetPropertyUint32(ctx, parent->deliver_q, (uint32_t)i));
    cow_engine_write_end();
    return out;
}

long flow_world_commit_rows_written(void) { return g_world_commit_rows; }

/* ─── Which sending timelines this one is in (flow.h's `deliver_world_q`) ───────────────────────────────
 * The same four operations as the queue above, over the same pair shape, and separate from it for flow.h's reason:
 * the queue is work this timeline still owes, this is what it has already become. An entry is never edited after
 * it is pushed, so there is nothing here but append, read, count and fork. */
int flow_world_commits(const Flow *f) {
    JSValue v;
    int n;

    if (!JS_IsObject(f->deliver_world_q)) return 0;
    v = JS_GetPropertyStr(pending_ctx(), f->deliver_world_q, "length");
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
           "a flow's delivery-world record has no small-integer length — it is the engine's own Array and "
           "nothing outside flow_world_commit_push appends");
    n = JS_VALUE_GET_INT(v);
    JS_FreeValue(pending_ctx(), v);
    return n;
}

JSValue flow_world_commit_at(const Flow *f, int i) {
    JSValue e;

    DCHECK(i >= 0 && i < flow_world_commits(f),
           "a flow's delivery-world record was read past its end — the caller asked it for its length to get "
           "here");
    e = JS_GetPropertyUint32(pending_ctx(), f->deliver_world_q, (uint32_t)i);
    DCHECK(JS_IsObject(e), "a flow's delivery-world record held something that is not a [vector, taken, arm, at] "
                           "row — it is this engine's own Array and nothing outside flow_world_commit_push "
                           "appends");
    return e;
}

int64_t flow_world_commit_point(JSValueConst row) {
    JSValue av = JS_GetPropertyUint32(pending_ctx(), row, 3);
    int64_t at = -1;

    DCHECK(JS_IsNumber(av), "a commitment row carries no point — flow_world_commit_push writes one on every row");
    CHECK(JS_ToInt64(pending_ctx(), &at, av) == 0, "flow: a commitment row's point could not be read");
    JS_FreeValue(pending_ctx(), av);
    DCHECKF(at >= 0, "a commitment row carries point %lld — a row's point is one an edge accepted", (long long)at);
    return at;
}

/* Append one, inside cow_engine_write_begin/end for the queue's reason: this is the scheduler's record about a
   flow, written from outside any flow's delta, and a delta that captured it would un-commit a timeline the moment a
   sibling switched in. */
void flow_world_commit_push_at(JSContext *ctx, Flow *f, int slot, const char *vector, int taken,
                               FlowCommitArm arm, int64_t at, const char *file, int line) {
    JSValue e;

    /* The address is the abort's, and the abort is compiled out in release, so it is discarded here. It is not
       optional: the macro in flow.h supplies it at every call site, which is how this entry names its producer. */
    (void)file;
    (void)line;

    DCHECK(vector != NULL && *vector,
           "a receiving timeline recorded a commitment to no world — the record decides which of a sender's "
           "arms this timeline may still hear from, and an empty one constrains nothing at all");
    DCHECK(taken == 0 || taken == 1,
           "a delivery-world commitment carried something other than received (1) or foreclosed (0)");
    /* Through flow.h's membership test rather than a list of names here: a second copy of the enum's set is the copy
       that drifts when a member is added. */
    DCHECK(flow_commit_arm_is_member(arm),
           "a delivery-world commitment named a minting mechanism outside flow.h's FlowCommitArm — a producer states "
           "one of its members, so this is a producer never given a member or a park document this engine did not "
           "write");
    /* And a foreclosed row's other side is its parent, by what the row means: "this flow is the arm minted where its
       parent took `vector`", so a foreclosed row naming no other side contradicts itself. Asked here rather than at
       the one live producer because the cold tier replays rows off a document, which can hand over a pair no live
       code makes. */
    DCHECK(taken != 0 || arm != FLOW_COMMIT_ARM_NONE,
           "a receiving timeline foreclosed a sender subtree while naming no flow on the other side of the branch — "
           "a foreclosed row says this flow is the arm minted where its parent took that world, so the other side "
           "cannot be absent");
    /* FLOW_COMMIT_ARM_ANSWER_TAKEN names who took a world this flow did not, so a received row naming it says
       this flow both took and did not take one answer. */
    DCHECK(taken == 0 || arm != FLOW_COMMIT_ARM_ANSWER_TAKEN,
           "a receiving timeline recorded a world it received under FLOW_COMMIT_ARM_ANSWER_TAKEN, the member that "
           "says another member of its family took that world's answer");
    /* A row's point is the received record's, which its edge accepted with this vector; world_vec_point_ok interns
       nothing. */
    DCHECKF(world_vec_point_ok(vector, at),
            "a receiving timeline recorded <%s> at point %lld, which that vector cannot name — the producer at %s:%d "
            "passed a point other than the one the record's edge accepted", vector, (long long)at, file, line);
    /* A replaced slot is a received row of the same world and arm at an earlier point (flow.h). */
#if APICLIENT_DEV
    if (slot >= 0) {
        JSValue old = flow_world_commit_at(f, slot);
        JSValue ov = JS_GetPropertyUint32(ctx, old, 0), tv = JS_GetPropertyUint32(ctx, old, 1);
        JSValue av = JS_GetPropertyUint32(ctx, old, 2);
        const char *ovec = JS_ToCString(ctx, ov);
        int64_t oat = flow_world_commit_point(old);

        CHECK(ovec != NULL, "flow: OOM reading the commitment row a later point replaces");
        DCHECKF(taken == 1 && JS_VALUE_GET_TAG(tv) == JS_TAG_INT && JS_VALUE_GET_INT(tv) == 1 &&
                    JS_VALUE_GET_TAG(av) == JS_TAG_INT && JS_VALUE_GET_INT(av) == (int)arm && oat < at &&
                    world_vec_relate(vector, at, ovec, oat) == WORLD_REL_SAME,
                "a commitment from %s:%d replaced row %d (<%s> at %lld) with <%s> at %lld — only a received row of the "
                "same world and arm at an earlier point is dominated", file, line, slot, ovec, (long long)oat, vector,
                (long long)at);
        JS_FreeCString(ctx, ovec);
        JS_FreeValue(ctx, ov); JS_FreeValue(ctx, tv); JS_FreeValue(ctx, av); JS_FreeValue(ctx, old);
    }
#endif
    /* And the received rows stay pairwise consistent, the one claim this list makes that no row makes, asked at the
       append where a producer hands one over. Two received worlds that contradict are two sending timelines neither
       of which is the other continued, so no timeline of that document is in both (solver/engine.c's
       flow_answer_fork is about the asking side). This is not deliver_admits' gate, which asks whether an arriving
       record may be delivered: this asks whether the record itself is coherent, so it covers producers that do not
       exist yet. Foreclosed rows are skipped (the far side of a branch says nothing about what was heard), and
       WORLD_REL_INDEPENDENT is two forests, a different sending document or session, which every replayed park row
       is. world_vec_relate interns the names it parses, so it may not sit in a DCHECK condition (as
       solver/engine.c's engine_host_answer); nothing reads it in release, so the block goes with the check. The
       abort's triage is selected by the pusher's `file:line`. This retires when the received half holds one row
       per sending document, replaced in place as the timeline descends (deliver_commit_implied proves those rows
       are a chain whose deepest member decides every test). */
#if APICLIENT_DEV
    if (taken) {
        int n = flow_world_commits(f), k;

        for (k = 0; k < n; k++) {
            JSValue row = flow_world_commit_at(f, k);
            JSValue cv = JS_GetPropertyUint32(ctx, row, 0);
            JSValue tv = JS_GetPropertyUint32(ctx, row, 1);

            /* A foreclosed row is skipped structurally, by the branch, so the held vector and the arm it records
               stay in scope for the abort that prints them. */
            if (JS_VALUE_GET_TAG(tv) == JS_TAG_INT && JS_VALUE_GET_INT(tv)) {
                const char *held = JS_ToCString(ctx, cv);
                JSValue av;
                WorldRel rel;
                int held_arm;

                CHECK(held != NULL, "flow: OOM reading which sending timeline a receiving flow is already in — "
                                    "a commitment that cannot be read leaves the one pair this list can be "
                                    "wrong about unchecked");
                rel = world_vec_relate(vector, at, held, flow_world_commit_point(row));
                /* The held row's own producer, the half a threaded site cannot reach: the arriving row names its
                   pusher by the macro's address, while the held row was pushed at an earlier step and states only
                   the minting mechanism it wrote down, which is read here. */
                av = JS_GetPropertyUint32(ctx, row, 2);
                held_arm = (JS_VALUE_GET_TAG(av) == JS_TAG_INT) ? JS_VALUE_GET_INT(av) : -1;
                JS_FreeValue(ctx, av);
                DCHECKF(rel != WORLD_REL_CONTRADICT,
                        "a receiving timeline committed to two sending worlds that contradict, pushed from %s:%d "
                        "(arriving <%s>, held <%s> with FlowCommitArm %d, -1 meaning no integer was stored) — the "
                        "received rows must be pairwise consistent, so the repair is the pushing producer's and this "
                        "check is never widened to admit the pair",
                        file, line, vector, held, held_arm);
                JS_FreeCString(ctx, held);
            }
            JS_FreeValue(ctx, cv);
            JS_FreeValue(ctx, tv);
            JS_FreeValue(ctx, row);
        }
    }
#endif
    e = JS_NewArray(ctx);
    CHECK(!JS_IsException(e), "flow: OOM recording which sending timeline a receiving flow is in — without it "
                              "this timeline would go on to accept a message from the arm it did not take");
    cow_engine_write_begin();
    flow_list_put(ctx, e, 0, JS_NewString(ctx, vector));
    flow_list_put(ctx, e, 1, JS_NewInt32(ctx, taken));
    flow_list_put(ctx, e, 2, JS_NewInt32(ctx, (int)arm));
    flow_list_put(ctx, e, 3, JS_NewInt64(ctx, at));
    if (!JS_IsObject(f->deliver_world_q)) flow_queue_mint(ctx, &f->deliver_world_q, e);
    else flow_list_put(ctx, f->deliver_world_q, (uint32_t)(slot >= 0 ? slot : flow_world_commits(f)), e);
    cow_engine_write_end();
    /* And the ledger's own count, raised on the line that performs the append. This is the only site that appends
       (the fork shares its parent's entries and states nothing), so a row on a flow that was never counted here is
       a producer that reached the Array another way, which solver/cold.c's preview asserts it cannot find. */
    g_world_commit_rows++;
}

/* The arm's own record: a new Array naming the parent's entries, to which the fork then adds the one entry that
   makes the two arms different timelines. The array is per-flow because each arm commits on its own from the
   branch; the entries are shared because none changes. An arm that lost its parent's commitments would re-accept
   a message its own timeline had already foreclosed. */
JSValue flow_world_commit_fork(JSContext *ctx, const Flow *parent) {
    int n = flow_world_commits(parent), i;
    JSValue out;

    if (n == 0) return JS_UNDEFINED;
    out = JS_NewArray(ctx);
    CHECK(!JS_IsException(out), "flow: OOM forking which sending timelines a flow is in — an arm without them "
                                "is a receiver that has forgotten which of its sender's arms it took");
    cow_engine_write_begin();
    for (i = 0; i < n; i++)
        flow_list_put(ctx, out, (uint32_t)i,
                             JS_GetPropertyUint32(ctx, parent->deliver_world_q, (uint32_t)i));
    cow_engine_write_end();
    return out;
}

/* ───────────────────────────── The job queue ─────────────────────────────
 * flow.h says what a record is and why each part is there. Everything that happens to the queue is in this block,
 * so the Array's shape has one reader.
 *
 * The callee table: the runtime's job callees (JS_JobFuncs) in its order, then the host's own in the order it
 * registers them (flow_job_fn_register). An ordinal into it is a record's callee, a name for every process of one
 * build, so a record the cold tier carries names the callee in the session that restores it; nothing a run does
 * moves an ordinal. It crashes rather than grows past its size, since a new callee is an interpreter edge to read. */
#define FLOW_JOB_FN_MAX 16
static JSJobFunc *g_job_fn[FLOW_JOB_FN_MAX];
static int g_job_fn_n;

static void job_fns_seed(void) {
    JSJobFunc *const *v;
    int n;

    if (g_job_fn_n) return;
    v = JS_JobFuncs(&n);
    CHECK(n > 0 && n <= FLOW_JOB_FN_MAX, "flow: the runtime lists more job callees than this engine can name");
    for (int i = 0; i < n; i++) g_job_fn[i] = v[i];
    g_job_fn_n = n;
}

static int job_fn_lookup(JSJobFunc *fn) {
    job_fns_seed();
    for (int i = 0; i < g_job_fn_n; i++)
        if (g_job_fn[i] == fn) return i;
    return -1;
}

int flow_job_fn_register(JSJobFunc *fn) {
    int id;

    DCHECK(fn != NULL, "a job callee was registered that is no function");
    id = job_fn_lookup(fn);
    if (id >= 0) return id;
    CHECK(g_job_fn_n < FLOW_JOB_FN_MAX,
          "flow: more distinct job callees than this engine knows how to name — the table is what keeps a raw "
          "function pointer out of the queue's records, so a new one is an interpreter edge to read");
    g_job_fn[g_job_fn_n] = fn;
    return g_job_fn_n++;
}

static int job_fn_id(JSJobFunc *fn) {
    int id;

    DCHECK(fn != NULL, "a job was queued with no callee — there is nothing for the pick to run and the record "
                       "would be a work item that can never be performed");
    id = job_fn_lookup(fn);
    CHECK(id >= 0, "flow: a job was queued with a callee the runtime does not list and the host never registered, "
                   "so its record would name no table entry and the pick would call through none");
    return id;
}

/* The record's layout, stated once. The header is fixed-width and the arguments follow it, so `argc` is a length
   subtraction, never a stored count that can disagree with what is there. */
enum { JOB_FN = 0, JOB_TASK, JOB_EXTERNAL, JOB_GLOBAL, JOB_HANDLE, JOB_SEQ, JOB_HDR };

/* The provenance bracket (flow.h): the delivery entry in flight, or JS_UNDEFINED. A static rather than a field
   because it is a property of the conversion in flight, not of the timeline: exactly one can be open, as the
   asserts say. Borrowed from flow_deliver, which holds the entry across the bracket. */
static JSValue g_job_external = JS_UNDEFINED;

void flow_job_external_begin(JSValueConst entry) {
    DCHECK(JS_IsUndefined(g_job_external),
           "a second routed record was turned into local work while the first was in flight — deliveries are made "
           "from flow_step with no frame, so the brackets cannot nest");
    DCHECK(JS_IsObject(entry), "the external-work bracket was opened naming no delivery entry");
    g_job_external = entry;
}

void flow_job_external_end(void) {
    DCHECK(!JS_IsUndefined(g_job_external),
           "the external-work bracket was closed without being opened — the pair is what says which jobs a "
           "replay would not re-cause");
    g_job_external = JS_UNDEFINED;
}

/* Whether a job record is a routed delivery's task: its external field names the entry it was made from. */
static int job_is_external(JSValueConst e) {
    JSValue v = JS_GetPropertyUint32(pending_ctx(), e, JOB_EXTERNAL);
    int ext = JS_IsObject(v);

    DCHECK(ext || JS_IsUndefined(v), "a job record's external field is neither a delivery entry nor undefined — "
                                     "the header is written whole at the push");
    JS_FreeValue(pending_ctx(), v);
    return ext;
}

/* One agent's queue: its length. */
static int job_queue_len(JSValueConst q) { return engine_queue_len(q, "job queue"); }

/* The queue of the agent the scheduler selected, which is the one a step drains. */
static JSValue *job_queue_running(const Flow *f) {
    return &flow_agent_running(f)->jobs;
}

/* The queue of `realm`'s agent, which is where a job that realm enqueues goes: an agent's event loop runs only
   its own realms' work (HTML §8.1.7.1 Definitions: "Each agent has an associated event loop"). */
static JSValue *job_queue_of_realm(const Flow *f, JSContext *realm) {
    JSAgentRecord *agent = JS_GetRealmAgent(realm);

    for (int i = 0; i < f->n_agents; i++)
        if (f->agents[i].agent == agent) return &f->agents[i].jobs;
    DCHECK(0, "a job was queued from a realm whose agent this flow does not run: each agent's queue drains only "
              "into its own realms, so the realm's agent must be one of the flow's");
    return NULL;
}

int flow_job_pending(const Flow *f) {
    return job_queue_len(*job_queue_running(f));
}

int flow_jobs_held(const Flow *f) {
    int n = 0;

    for (int i = 0; i < f->n_agents; i++) n += job_queue_len(f->agents[i].jobs);
    return n;
}

/* One entry: the accessor every reader in this block uses, so the record's shape is asserted once. The caller owns
   the reference it gets back. */
static JSValue job_entry(JSValueConst q, int i) {
    JSValue e = JS_GetPropertyUint32(pending_ctx(), q, (uint32_t)i);

    DCHECK(JS_IsObject(e), "a flow's job queue held something that is not a job record — it is this engine's "
                           "own Array and nothing outside flow_job_push appends");
    return e;
}

static int job_field_int(JSValueConst e, int field) {
    JSValue v = JS_GetPropertyUint32(pending_ctx(), e, (uint32_t)field);
    int n;

    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
           "a job record's header field is not a small integer — the header is written whole at the push, so "
           "one that is not there is a record something other than this file built");
    n = JS_VALUE_GET_INT(v);
    JS_FreeValue(pending_ctx(), v);
    return n;
}

/* A wide header field, read back: a second accessor rather than a widened job_field_int, because a header int must
   be a small integer, while a handle and an arrival stamp are integer values that leave the small-integer tag at
   2^31 and stay exact. Both tags are accepted and integrality is asserted, so a field that failed to round-trip
   crashes rather than answering a wrong number, the check js_task_handle_new's ceiling assert makes at the issuing
   end. It takes the consequence as a string: the shapes are one question and the consequences two (a handle that
   stopped round-tripping names another timeline's task; a stamp orders two items by a number that is neither's). */
static uint64_t job_field_u64(JSValueConst e, int field, const char *cost) {
    JSValue v = JS_GetPropertyUint32(pending_ctx(), e, (uint32_t)field);
    uint64_t h;

    if (JS_VALUE_GET_TAG(v) == JS_TAG_INT) {
        int n = JS_VALUE_GET_INT(v);

        DCHECKF(n >= 0, "a job record's wide header field is negative — both come from monotone counters that "
                        "start at 1, so this record was written by something other than flow_job_push (%s)",
                cost);
        h = (uint64_t)n;
    } else {
        double d;

        DCHECKF(JS_TAG_IS_FLOAT64(JS_VALUE_GET_TAG(v)),
                "a job record's wide header field is not a number — the header is written whole at the push, "
                "so one that is not there is a record something other than this file built (%s)", cost);
        d = JS_VALUE_GET_FLOAT64(v);
        DCHECKF(d >= 0 && d < 9007199254740992.0 && d == (double)(uint64_t)d,
                "a job record's wide header field is not an exact integer below 2^53 — the value is only a "
                "name while the number round-trips (%s)", cost);
        h = (uint64_t)d;
    }
    JS_FreeValue(pending_ctx(), v);
    return h;
}

int flow_job_microtask(const Flow *f) {
    JSValueConst q = *job_queue_running(f);
    int n = job_queue_len(q), i;

    for (i = 0; i < n; i++) {
        JSValue e = job_entry(q, i);
        int task = job_field_int(e, JOB_TASK);

        JS_FreeValue(pending_ctx(), e);
        if (!task) return 1;
    }
    return 0;
}

/* The queue's two kinds, counted in one walk; flow.h's `jobs_ready_task` says what the pair answers and
   solver/engine.c's task arm why the two are dispatched from opposite sides of one ladder. Both halves are counted
   and neither is subtracted: the reading is a partition, so its identity must be one two independent writers can
   fail, which `t + (n - t) == n` cannot. flow_wfq_census accumulates these and the queue's length separately and
   asserts the sum. It is a walk, so a caller asks it only of a member it has admitted: the census asks inside the
   ready arm alone, whose population `mem_unframed` bounds. */
void flow_job_kinds(const Flow *f, int *task_out, int *micro_out) {
    JSValueConst q = *job_queue_running(f);
    int n = job_queue_len(q), i, t = 0, m = 0;

    DCHECK(task_out != NULL && micro_out != NULL,
           "a job-kind split was asked for with nowhere to put one of its two halves");
    for (i = 0; i < n; i++) {
        JSValue e = job_entry(q, i);
        int task = job_field_int(e, JOB_TASK);

        JS_FreeValue(pending_ctx(), e);
        if (task) t++;
        else      m++;
    }
    *task_out = t;
    *micro_out = m;
}

static void job_push(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv, int task,
                     JSTaskHandle handle, uint64_t seq);

void flow_job_push(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv, int task,
                   JSTaskHandle handle) {
    job_push(ctx, f, fn, argc, argv, task, handle, 0);
}

void flow_job_push_arrived(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv,
                           JSTaskHandle handle, uint64_t seq) {
    DCHECK(seq != 0, "a task was queued as having arrived earlier with no arrival stamp");
    job_push(ctx, f, fn, argc, argv, 1, handle, seq);
}

/* `seq` 0 is a task or microtask arriving now: a fresh stamp, appended, a task's after the answers the clock has
   passed (pending_order_due). */
static void job_push(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv, int task,
                     JSTaskHandle handle, uint64_t seq) {
    JSValue *q = job_queue_of_realm(f, ctx);
    JSValue e;
    int i, at;

    DCHECK(argc >= 0, "a job was queued with a negative argument count");
    DCHECK(argc == 0 || argv != NULL, "a job was queued claiming arguments it did not bring");
    if (task && !seq && f == flow_running() && !act_replay_holds_answers(ctx, f))
        pending_order_due(f->pending, engine_loop_clock(), flow_work_seq_next);
    e = JS_NewArray(ctx);
    CHECK(!JS_IsException(e),
          "flow: OOM allocating a queued job — a dropped reaction corrupts async exploration, and it is "
          "invisible from outside: it looks exactly like a page that registered no handler");
    cow_engine_write_begin();
    flow_list_put(ctx, e, JOB_FN, JS_NewInt32(ctx, job_fn_id(fn)));
    flow_list_put(ctx, e, JOB_TASK, JS_NewInt32(ctx, task ? 1 : 0));
    flow_list_put(ctx, e, JOB_EXTERNAL, JS_DupValue(ctx, g_job_external));
    /* The key HTML §7.5.10 "Destroying documents" step 5 compares, held as a reference (flow.h). JS_GetGlobalObject
       is the realm's identity as a JS value, so a destroyed document's jobs are found by comparing two objects,
       neither of which can be freed underneath the comparison. */
    flow_list_put(ctx, e, JOB_GLOBAL, JS_GetGlobalObject(ctx));
    /* The name the runtime issued (flow.h's handle bullet says why it is a JS number). JS_NewInt64 keeps the
       small-integer tag for the first 2^31 handles and widens to a float64 past it; both are exact below 2^53,
       which js_task_handle_new asserts is the whole range. */
    flow_list_put(ctx, e, JOB_HANDLE, JS_NewInt64(ctx, (int64_t)handle));
    /* And when it arrived, on the clock the program sequence is named by (g_work_seq). This makes HTML §8.1.7.1
       "Definitions"' one-source-one-queue rule answerable for a flow whose work is split across two carriers: the
       sequence's rows carry the same clock in `dyn_id`, so flow_step compares two work items by when they were
       queued rather than which array holds them. Taken here, not at the runtime's enqueue: a handle must be minted by
       the runtime, whose own queues and baseline list issue callbacks this file never sees, while a stamp orders this
       flow's `jobs` against its `dyn`, the host's alone. The baseline handover therefore stamps a task when a flow
       adopts it, since nothing orders it against a row before it has a flow. */
    flow_list_put(ctx, e, JOB_SEQ, JS_NewInt64(ctx, (int64_t)(seq ? seq : flow_work_seq_next())));
    for (i = 0; i < argc; i++)
        flow_list_put(ctx, e, (uint32_t)(JOB_HDR + i), JS_DupValue(ctx, argv[i]));
    at = job_queue_len(*q);
    if (at == 0) {
        flow_queue_mint(ctx, q, e);
        cow_engine_write_end();
        return;
    }
    /* An earlier arrival goes in front of the entries stamped after it, shifting them up by one, so the queue stays
       in stamp order; job_pick_index still takes a microtask before any task. */
    while (seq && at > 0) {
        JSValue prev = job_entry(*q, at - 1);
        int later = job_field_u64(prev, JOB_SEQ, "a task placed by arrival") > seq;

        if (later) flow_list_put(ctx, *q, (uint32_t)at, JS_DupValue(ctx, prev));
        JS_FreeValue(ctx, prev);
        if (!later) break;
        at--;
    }
    flow_list_put(ctx, *q, (uint32_t)at, e);
    cow_engine_write_end();
}

void flow_job_push_next(JSContext *ctx, Flow *f, JSJobFunc *fn, int argc, JSValueConst *argv) {
    JSValue *q = job_queue_of_realm(f, ctx);
    int at = job_queue_len(*q);
    JSValue last;

    job_push(ctx, f, fn, argc, argv, 0, JS_TASK_HANDLE_NONE, 0);
    if (at == 0) return;
    cow_engine_write_begin();
    last = job_entry(*q, at);
    for (; at > 0; at--) flow_list_put(ctx, *q, (uint32_t)at, job_entry(*q, at - 1));
    flow_list_put(ctx, *q, 0, last);
    cow_engine_write_end();
}

JSContext *flow_job_call_realm(JSContext *ctx, JSValueConst entry) {
    JSValue fn = JS_GetPropertyUint32(ctx, entry, JOB_HDR);
    JSContext *realm = JS_GetCallRealm(ctx, fn);

    JS_FreeValue(ctx, fn);
    return realm;
}

/* Which entry the next pick would take, without taking it: shared by flow_job_take and flow_task_precedes, because
   the order is not a FIFO pop. Within a kind it is arrival order; across kinds a task may not begin while this
   flow holds a microtask (HTML §8.1.4.4 "Calling scripts"' clean up after running script step 3), so index 0 is
   right only when the queue holds no microtask. */
static int job_pick_index(JSValueConst q, int n) {
    int pick = 0;

    while (pick < n) {
        JSValue c = job_entry(q, pick);
        int task = job_field_int(c, JOB_TASK);

        JS_FreeValue(pending_ctx(), c);
        if (!task) break;
        pick++;
    }
    if (pick == n) pick = 0;   /* nothing but tasks: the checkpoint is done, run the earliest task */
    return pick;
}

/* Does this flow hold a task queued before the row at its cursor? HTML §8.1.7.3 "Processing model" step 2.1's
 * choice of queue, made so that it cannot starve either side.
 *
 * Step 2.1 chooses a queue "in an implementation-defined manner" among those with a runnable task, and HTML
 * §8.1.7.1 "Definitions" bounds that freedom: a user agent may prefer a source "three-quarters of the time,
 * keeping the interface responsive but not starving other task queues". A fixed arm order cannot satisfy it: a
 * page's programs extend the program sequence (a lazy chunk, an injected `<script>`, a `javascript:` URL, a
 * response that is a program), and tasks run page code that appends rows while programs enqueue tasks, so either
 * strict order can exclude the other side for ever.
 *
 * Arrival order is free of that by construction: a work item's stamp never changes, so the items that outrank it
 * are fixed at its birth and finite, and whatever the page appends later is younger. Every item is reached with
 * nothing capped or counted down: an order, not a bound. It also discharges §8.1.7.1's ordering rule for a source
 * on both carriers (core/timing/task_source.h): within one source arrival order is queue order.
 *
 * The three refusals are each a rule of the standard:
 *   - `flow_stack_empty` is §8.1.4.4's "If the JavaScript execution context stack is now empty": no task begins
 *     while a script is running.
 *   - an outstanding microtask is the checkpoint's, and the checkpoint arm stands above this ladder; answering yes
 *     would put a task in front of it and fire the ladder's own assert one arm down.
 *   - an empty queue has nothing to compare.
 * A caller with `seq_compiles` false has no row to compare against and must not ask. */
int flow_task_precedes(const Flow *f, uint64_t row_seq) {
    int n;
    JSValue e;
    uint64_t s;

    DCHECK(f != NULL, "the ladder asked which of two carriers holds the older work item of no flow");
    if (!flow_stack_empty(f)) return 0;
    n = flow_job_pending(f);
    if (n <= 0) return 0;
    if (flow_job_microtask(f)) return 0;
    e = job_entry(*job_queue_running(f), job_pick_index(*job_queue_running(f), n));
    s = job_field_u64(e, JOB_SEQ,
                      "a task would be ordered against this flow's program sequence by a number that is not "
                      "its arrival, so the page's own programs and its queued callbacks would run in an order "
                      "no clock states");
    JS_FreeValue(pending_ctx(), e);
    /* Strictly older, and there is no tie: one clock issues every stamp and never reuses one (g_work_seq), so two
       work items of one flow cannot share a number and `<` is total. */
    return s < row_seq;
}

uint64_t flow_running_unit_seq(void) {
    return g_running ? g_running->unit_seq : 0;
}

int flow_job_next_site(const Flow *f, uint64_t *out) {
    JSValueConst q = *job_queue_running(f);
    int n = job_queue_len(q), argc, id, i, named;
    JSValue e, len, stack[8], *args = stack;

    DCHECK(out != NULL, "a queued job's site was asked for with nowhere to put it");
    if (n <= 0) return 0;
    e = job_entry(q, job_pick_index(q, n));
    len = JS_GetPropertyStr(pending_ctx(), e, "length");
    DCHECK(JS_VALUE_GET_TAG(len) == JS_TAG_INT, "a job record has no small-integer length");
    argc = JS_VALUE_GET_INT(len) - JOB_HDR;
    DCHECK(argc >= 0, "a job record is shorter than its own header — the header is written whole at the push");
    id = job_field_int(e, JOB_FN);
    DCHECK(id >= 0 && id < g_job_fn_n, "a job record names a callee no table entry holds");
    if (argc > (int)(sizeof stack / sizeof *stack)) {
        args = reclaim_malloc(sizeof(*args) * (size_t)argc);
        CHECK(args != NULL, "flow: OOM reading a queued job's argument vector to name its site");
    }
    for (i = 0; i < argc; i++)
        args[i] = JS_GetPropertyUint32(pending_ctx(), e, (uint32_t)(JOB_HDR + i));
    named = JS_JobSiteHash(pending_ctx(), g_job_fn[id], argc, (JSValueConst *)args, out);
    for (i = 0; i < argc; i++)
        JS_FreeValue(pending_ctx(), args[i]);
    if (args != stack) free(args);
    JS_FreeValue(pending_ctx(), e);
    return named;
}

JSValue flow_job_take(JSContext *ctx, Flow *f) {
    JSValue *q = job_queue_running(f);
    int n = job_queue_len(*q), pick, i;
    JSValue e;

    DCHECK(n > 0, "a job was taken from a flow whose queue is empty — the caller tested the queue to get here, "
                  "so the two reads have come apart");
    pick = job_pick_index(*q, n);
    e = job_entry(*q, pick);
    cow_engine_write_begin();
    for (i = pick + 1; i < n; i++)
        flow_list_put(ctx, *q, (uint32_t)(i - 1), JS_GetPropertyUint32(ctx, *q, (uint32_t)i));
    flow_queue_shrink(ctx, q, n - 1);
    cow_engine_write_end();
    return e;
}

JSValue flow_job_run(JSContext *ctx, JSValueConst entry) {
    JSValue stack[8], *args = stack, r;
    JSValue len = JS_GetPropertyStr(ctx, entry, "length");
    int argc, i, id;

    DCHECK(JS_VALUE_GET_TAG(len) == JS_TAG_INT, "a job record has no small-integer length");
    argc = JS_VALUE_GET_INT(len) - JOB_HDR;
    JS_FreeValue(ctx, len);
    DCHECK(argc >= 0, "a job record is shorter than its own header — the header is written whole at the push");
    id = job_field_int(entry, JOB_FN);
    DCHECK(id >= 0 && id < g_job_fn_n,
           "a job record names a callee no table entry holds — the runtime's are seeded before any push and the "
           "host's are registered before they are queued, so its ordinal came from a record this build did not write");
    if (argc > (int)(sizeof stack / sizeof *stack)) {
        args = reclaim_malloc(sizeof(*args) * (size_t)argc);
        CHECK(args != NULL, "flow: OOM building a queued job's argument vector — the job is on the frontier "
                            "and the WFQ may never drop a work item");
    }
    for (i = 0; i < argc; i++)
        args[i] = JS_GetPropertyUint32(ctx, entry, (uint32_t)(JOB_HDR + i));
    r = g_job_fn[id](ctx, argc, (JSValueConst *)args);
    for (i = 0; i < argc; i++)
        JS_FreeValue(ctx, args[i]);
    if (args != stack) free(args);
    return r;
}

int flow_job_drop_realm(JSContext *ctx, Flow *f, JSContext *realm) {
    JSValue *q, global;
    int n, keep = 0, i;

    DCHECK(realm != NULL, "destroy a document step 5 was asked to remove the tasks of no realm at all");
    q = job_queue_of_realm(f, realm);   /* only the realm's own agent's queue holds its tasks */
    n = job_queue_len(*q);
    if (n == 0) return 0;
    global = JS_GetGlobalObject(realm);
    cow_engine_write_begin();
    /* Compacted in one forward pass rather than spliced per hit; survivors keep their arrival order, which the task
       source guarantees the page. */
    for (i = 0; i < n; i++) {
        JSValue e = job_entry(*q, i);
        JSValue g = JS_GetPropertyUint32(ctx, e, JOB_GLOBAL);
        int mine;

        DCHECK(JS_IsObject(g), "a job record carries no enqueuing realm — §7.5.10 step 5 keys on it, so a "
                               "record without one can neither be dropped with its document nor safely left "
                               "queued");
        mine = JS_VALUE_GET_PTR(g) == JS_VALUE_GET_PTR(global);

        JS_FreeValue(ctx, g);
        /* The one job this walk takes that nothing will re-cause, counted. HTML §7.5.10 "Destroying documents" step
           5 removes "any tasks whose document is document from any task queue (without running those tasks)", which
           is correct for a routed cross-document delivery too: its Document is gone, so no listener is left. But a
           routed delivery is the one job a replay does not re-cause (flow.h's record bullet on where the work came
           from, and cold.c's park assert), so, seen through `_routedDelivered` and the receiving page's own runs, a
           delivery removed silently is indistinguishable from one the scheduler lost. It is one of the four ends
           solver/engine.h declares, the same end core/frame/window_message.c reports when the task runs and finds
           the navigable destroyed. Naming it from the external bit alone is sound because flow.h's sentence makes
           the routed delivery the only work from outside the replayed program; a second kind would revisit this.
           Counted per arm: a fork gives each arm its own Array naming the same record, so one queued delivery is an
           end in each timeline holding a copy (hence the conservation law is an inequality), and this walk is over
           one flow's queue (solver/engine.c's drop hook says why). */
        if (mine && job_is_external(e))
            engine_routed_task_end(ROUTED_TASK_TARGET_GONE);
        if (mine) { JS_FreeValue(ctx, e); continue; }
        flow_list_put(ctx, *q, (uint32_t)keep++, e);
    }
    flow_queue_shrink(ctx, q, keep);
    cow_engine_write_end();
    JS_FreeValue(ctx, global);
    return n - keep;
}

/* Remove one job by name (flow.h). The same forward-compacting pass as flow_job_drop_realm with the other
   predicate, not folded behind a mode flag, because the two questions differ in how many entries may match
   ("every job of this document" against "the one job called this"), which the assert states. The context is the
   queue's own: JSJobRemoveHook names a job by identity alone (a handle comes from one runtime counter and is not a
   fact about a document), so the caller has none to hand down. */
int flow_job_remove(Flow *f, JSTaskHandle handle) {
    JSContext *ctx = pending_ctx();
    int found = 0;

    DCHECK(handle != JS_TASK_HANDLE_NONE,
           "a queued job was asked for by the never-issued handle — records that never went through the runtime's "
           "enqueue carry exactly that handle");
    /* Every agent's queue: the handle names the job, not the agent that queued it. */
    for (int a = 0; a < f->n_agents; a++) {
        JSValue *q = &f->agents[a].jobs;
        int n = job_queue_len(*q), keep = 0, i;

        if (n == 0) continue;
        cow_engine_write_begin();
        for (i = 0; i < n; i++) {
            JSValue e = job_entry(*q, i);

            /* Every entry is compared, including after a hit, because the count is what the assert is made of. */
            if (job_field_u64(e, JOB_HANDLE,
                              "a removal made with it would take some other timeline's task off the queue "
                              "instead of finding none") == (uint64_t)handle) {
                /* And this removal may not take a routed delivery. §7.5.10's walk removes the tasks of a document
                   that is gone; this one is a tracker coalescing its own queued callback (HTML §4.11.4 "The dialog
                   element", §4.11.1 "The details element") in a running document. A delivery is pushed by the
                   engine rather than the runtime's enqueue, so it carries JS_TASK_HANDLE_NONE and no tracker's
                   handle names it; the handle field is all that separates the two, hence the assert. */
                DCHECK(!job_is_external(e),
                       "a tracker's removal by handle named the task a routed cross-document delivery became — "
                       "deliveries carry JS_TASK_HANDLE_NONE so no handle can name them, so two records share one "
                       "handle");
                found++;
                JS_FreeValue(ctx, e);
                continue;
            }
            flow_list_put(ctx, *q, (uint32_t)keep++, e);
        }
        flow_queue_shrink(ctx, q, keep);
        cow_engine_write_end();
    }
    DCHECK(found <= 1,
           "one handle named two jobs on one flow's queues — handles come from one monotone runtime counter and a "
           "fork names each record once per arm, so two entries share one handle");
    return found;
}

void flow_job_fork(JSContext *ctx, Flow *sib, const Flow *parent) {
    DCHECK(sib->n_agents == parent->n_agents,
           "an arm was forked with a different agent list from its parent's — each agent's queue is inherited by "
           "the same agent");
    for (int a = 0; a < parent->n_agents; a++) {
        JSValueConst pq = parent->agents[a].jobs;
        int n = job_queue_len(pq), i;
        JSValue out;

        DCHECK(sib->agents[a].agent == parent->agents[a].agent && JS_IsUndefined(sib->agents[a].jobs),
               "an arm's agent list is not its parent's, or the arm was enqueued before it inherited its queues");
        /* The arm inherits the queue: an arm forked with a `.then` already attached must run it, or the arm reports
           a rejection unhandled whose `.catch` job never arrived. An empty queue forks as JS_UNDEFINED, and
           flow_job_push mints the Array if the arm is ever enqueued. */
        if (n == 0) continue;
        out = JS_NewArray(ctx);
        CHECK(!JS_IsException(out), "flow: OOM forking a flow's job queue — an arm that lost it is a timeline whose "
                                    "reactions never run, which the WFQ is forbidden to do to a work item");
        cow_engine_write_begin();
        for (i = 0; i < n; i++)
            flow_list_put(ctx, out, (uint32_t)i, JS_GetPropertyUint32(ctx, pq, (uint32_t)i));
        cow_engine_write_end();
        sib->agents[a].jobs = out;
    }
}

JSValue flow_jobs_parked(JSContext *ctx, const Flow *f) {
    JSValueConst q;
    JSValue out;
    int n, keep = 0;

    DCHECK(f->n_agents >= 1, "a parked member's queue was asked of a flow that runs no agent");
    q = f->agents[0].jobs;
    n = job_queue_len(q);
    if (n == 0) return JS_UNDEFINED;
    if (flow_job_external(f) == 0) return JS_DupValue(ctx, q);
    out = JS_NewArray(ctx);
    CHECK(!JS_IsException(out), "flow: OOM composing the queue a park writes");
    for (int i = 0; i < n; i++) {
        JSValue e = job_entry(q, i);

        if (job_is_external(e)) JS_FreeValue(ctx, e);
        else flow_list_put(ctx, out, (uint32_t)keep++, e);
    }
    if (keep) return out;
    JS_FreeValue(ctx, out);
    return JS_UNDEFINED;
}

uint64_t flow_jobs_parked_check(JSContext *ctx, JSValueConst q) {
    const JSTaskHandle last = JS_LastTaskHandle(JS_GetRuntime(ctx));
    uint64_t seq_hi = 0;
    int n;

    if (JS_IsUndefined(q)) return 0;
    job_fns_seed();   /* a resume checks a queue before this session has queued a job */
    CHECK(JS_IsArray(q), "cold: a parked member's queue is neither absent nor an Array");
    n = job_queue_len(q);
    CHECK(n > 0, "cold: a parked member's queue is an empty Array, which a park writes as absent");
    for (int i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, q, (uint32_t)i), len, v;
        int64_t field[JOB_HDR];

        CHECK(JS_IsArray(e), "cold: a parked job record is not an Array");
        len = JS_GetPropertyStr(ctx, e, "length");
        CHECK(JS_VALUE_GET_TAG(len) == JS_TAG_INT && JS_VALUE_GET_INT(len) >= JOB_HDR,
              "cold: a parked job record is shorter than its header");
        for (int k = 0; k < JOB_HDR; k++) {
            v = JS_GetPropertyUint32(ctx, e, (uint32_t)k);
            if (k == JOB_EXTERNAL) CHECK(JS_IsUndefined(v), "cold: a parked job record names a routed delivery");
            else if (k == JOB_GLOBAL) CHECK(JS_IsObject(v), "cold: a parked job record names no enqueuing realm");
            else CHECK(JS_IsNumber(v) && !JS_ToInt64(ctx, &field[k], v) && field[k] >= 0,
                       "cold: a parked job record's header field is not a count");
            JS_FreeValue(ctx, v);
        }
        CHECK(field[JOB_FN] < g_job_fn_n && field[JOB_TASK] <= 1,
              "cold: a parked job record names a callee no table entry holds, or neither queue");
        CHECK((JSTaskHandle)field[JOB_HANDLE] <= last,
              "cold: a parked job record names a task handle past the last one its document states");
        CHECK(field[JOB_SEQ] > 0, "cold: a parked job record carries no arrival stamp");
        if ((uint64_t)field[JOB_SEQ] > seq_hi) seq_hi = (uint64_t)field[JOB_SEQ];
        JS_FreeValue(ctx, e);
    }
    return seq_hi;
}

void flow_jobs_restore(Flow *f, JSValue q) {
    DCHECK(f->n_agents == 1 && JS_IsUndefined(f->agents[0].jobs),
           "a restored member's queue was installed on a flow that runs other than one agent or holds a queue");
    f->agents[0].jobs = q;
}

int flow_job_external(const Flow *f) {
    int k = 0;

    for (int a = 0; a < f->n_agents; a++) {
        JSValueConst q = f->agents[a].jobs;
        int n = job_queue_len(q), i;

        for (i = 0; i < n; i++) {
            JSValue e = job_entry(q, i);

            k += job_is_external(e);
            JS_FreeValue(pending_ctx(), e);
        }
    }
    return k;
}

int flow_job_retract_external(JSContext *ctx, Flow *f) {
    int d = flow_deliver_pending(f), back = 0, i;
    JSValue q;

    DCHECK_NO_TAKE(f);
    /* A sale at the allocator's floor hands back here, so a member holding no routed task allocates nothing. */
    if (flow_job_external(f) == 0) return 0;
    q = JS_NewArray(ctx);
    CHECK(!JS_IsException(q), "flow: OOM handing a routed delivery's task back to its queue — a task the park "
                              "can neither write nor keep is a peer's message lost");
    cow_engine_write_begin();
    for (int a = 0; a < f->n_agents; a++) {
        JSValue *jq = &f->agents[a].jobs;
        int n = job_queue_len(*jq), keep = 0;

        if (n == 0) continue;
        for (i = 0; i < n; i++) {
            JSValue e = job_entry(*jq, i);

            if (job_is_external(e)) {
                flow_list_put(ctx, q, (uint32_t)back++, JS_GetPropertyUint32(ctx, e, JOB_EXTERNAL));
                engine_routed_task_end(ROUTED_TASK_RETRACTED);
                JS_FreeValue(ctx, e);
                continue;
            }
            flow_list_put(ctx, *jq, (uint32_t)keep++, e);
        }
        flow_queue_shrink(ctx, jq, keep);
    }
    if (back) {
        for (i = 0; i < d; i++) flow_list_put(ctx, q, (uint32_t)(back + i), flow_deliver_entry(f, i));
        JS_FreeValue(ctx, f->deliver_q);
        f->deliver_q = q;
    } else {
        JS_FreeValue(ctx, q);
    }
    cow_engine_write_end();
    DCHECK(flow_deliver_pending(f) == d + back && flow_job_external(f) == 0,
           "a hand-back left a routed delivery's task on the queue or lost an entry of the delivery queue");
    return back;
}

/* The operation queue's length (flow.h). The context is the pending register's, for that file's reason: the
   callers that matter (the scheduler's pick, the teardown asserts) hold a Flow and nothing else. */
int flow_perform_pending(const Flow *f) {
    return engine_queue_len(f->perform_q, "operation queue");
}

/* And whether it owes an answer at all (flow.h). Scanned rather than counted: both halves live in structures this
   file owns outright (the operation queue, whose length is an O(1) read, and the flow's token row, walked over
   `dyn_n`), so neither is the register the host settles from outside, which is what made a counter there
   necessary. Nothing has measured this as hot; if something does, the sites are all in this file. */
int flow_owes_answer(const Flow *f) {
    if (flow_perform_pending(f) > 0) return 1;
    for (int i = 0; i < f->dyn_n; i++)
        if (f->dyn_token[i]) return 1;
    for (int i = 0; i < f->op_log_n; i++)
        if (f->op_token[i]) return 1;
    return 0;
}

/* The service quantum: why the rank moves in steps rather than continuously. Aging applied continuously makes two
 * flows of equal value (the ordinary case: most have emitted the same amount, often none) trade places after every
 * step, a fair-share scheduler with an infinitesimal quantum that thrashes by construction, and here every trade
 * pays a full COW swap whose cost grows with the document.
 *
 * The rate is unchanged: a flow ages by exactly work * FLOW_AGE_RATE in the long run, so which flow wins over any
 * real interval is the same decision. What goes is sub-quantum resolution: rank moves one notch per quantum of
 * service, so the leader keeps the thread for a quantum and a tied rival then takes its turn. Nothing is dropped
 * or skipped; it is an order decision.
 *
 * The notch is the cooperative quantum, not a number of its own: ENGINE_QUANTUM_WORK is the smallest slice this
 * scheduler hands anyone, and a private constant here would drift from it. An emission still preempts at once:
 * flow_credit_emit raises the reward and the generation, so the quantum bounds thrash between equals, never the
 * response to something that changed the ranking. */
#define FLOW_SERVICE_WORK ENGINE_QUANTUM_WORK

/* How much work one emitted finding is worth: the price, about a second of the native dev build
 * (core/timing/thread_work.h's 0.222 us per unit); FLOW_AGE_RATE is its reciprocal. An account given W work that
 * emitted V findings stands V - W / price above where it entered, so it stays ahead of a never-run sibling only
 * while it finds more than one finding per price (flow_best asserts the crossing), and a fork chain is charged
 * through the family (`fam_work`, FlowAcct) as each arm works.
 *
 * The price is not the unit. The price must be commensurate with an emitted finding; the step must be
 * commensurate with the granularity at which the thread is handed over, because a term that steps coarser than
 * that is invisible to every pick inside one step. With one constant as both, a step would be 83.3 quanta of
 * silence and the order would rest on the optimism bonus alone, whose only mover is completing a unit.
 *
 * flow.h's weight (`1/(1+v) - (s+F)*Q*RATE`, "the first quantum costs a candidate 0.012") assumes a notch of one
 * quantum, and the step may not cost more than an emission, a relation between two constants asserted at compile
 * time. */
#define FLOW_SILENCE_WORK ((int64_t)4500000)
typedef char flow_quantum_costs_at_most_one_finding[(FLOW_SILENCE_WORK >= FLOW_SERVICE_WORK) ? 1 : -1];
typedef char flow_priced_decision_costs_one_finding[(FLOW_PRICED_WORK == FLOW_SILENCE_WORK) ? 1 : -1];
#define FLOW_AGE_RATE (1.0 / (double)FLOW_SILENCE_WORK)
/* And the price of one notch, the price of one quantum. The aging term is `notch * this`, so the exchange rate is
 * untouched and the order can express the smallest amount of work it hands out. Floor then multiply, never
 * multiply then floor: two flows on the same notch get the identical product, which keeps the fork's
 * rank-neutrality equality exact. */
#define FLOW_AGE_QUANTUM ((double)FLOW_SERVICE_WORK * FLOW_AGE_RATE)

/* How many whole quanta of the thread this flow has consumed since its family last emitted: the member's turn
   among the members it ties with (flow_order_key's `turn`), never a summand of the weight. The aging is charged
   where the reward is credited, on the family's account (flow_family_notch); a debit kept per member and copied to
   each arm at a fork would let a subtree's arms each spend a fresh sub-quantum, so the subtree's total service
   would go unseen, and a member that ran long would sink below every arm minted after it. Inside one class (one
   site, one priced count, one fitness) the turn rotates the thread a quantum at a time, least served first. */
int64_t flow_service_notch(const Flow *f) { return flow_own_silence(f) / FLOW_SERVICE_WORK; }

/* And the family's: whole quanta the family has ever burned. The aging term, priced at FLOW_AGE_QUANTUM per notch and
   weighed against the family's reward, so it orders one family against another and is a common offset inside one. */
int64_t flow_family_notch(const Flow *f) { return acct_family_work(f) / FLOW_SERVICE_WORK; }

/* Every term of the queue coordinate except the reward: the place in the queue, the tags an arrival must stand at.
   "The reward is the only unranged term" is the sentence every ordering assertion in this file is derived from, and
   this function is where it can be asked: as `flow_weight(f) − reward` it would be a subtraction of two composed
   doubles (cancelling badly once an account has accumulated) and a restatement of the formula at the asking site.
   As the same expression the weight is made of, the bound is asked of the quantity itself, and a term added here
   without a range is a fired assert. The fitness is not here: a per-payload reading is not a position a newcomer
   can be placed at (its payload is not the one the flow in service carries), so the arrival names it rather than
   copying it, which keeps flow_arrive_at_virtual_time's assert an exact equality. Nothing is copied at a fork or
   an arrival (the reward is read through a shared pointer or is frontier_vt(), and an arrival's notch is an integer
   division of zero), so two flows at one coordinate compare equal with no epsilon. */
static double flow_queue_nonreward(const Flow *f) {
    /* The aging, the family's work: the debit kept on the account the reward is credited to, so a fork chain is
       one accounting unit against every other family and a common offset inside one. Inside a family the optimism
       term's site service orders members, and a member's own burn only rotates it among the members it ties with
       (flow_service_notch). A flow inside a unit that never ends sinks through its site's service, which every
       quantum it runs there raises, and its tied arms pass it at its next quantum by their turn.
       It steps in cooperative quanta, the granularity the thread is already handed out in. The price is
       FLOW_AGE_RATE, one finding per FLOW_SILENCE_WORK; the step is 0.012 of a point. An emission is worth at most
       1.0 (flow_credit_emit asserts only `v > 0.0`), so flow_nonreward's bound is asked of a quantity the reward
       never enters. The preempt hook's seam assertion snapshots this notch and the optimism denominator
       (engine.c), between which a flow's weight moves only through an emission. */
    return -(double)flow_family_notch(f) * FLOW_AGE_QUANTUM;
}

/* The optimism term, CLAUDE.md's UCB bonus, with the @S fitness as the weight of the member's share:
   `1/(1 + max(served/(1+D), W*priced)/Q + orphan_seen)` read off the member's class (FlowSite) and its distance D
   (site_optimism), so a never-served site is never starved. 1.0 at a site its family has not served, over code
   unexplored elsewhere, for a member resting on no priced decision, whatever its fitness: one emission's worth of
   promise, which flow_nonreward's bound prices. The service count is the family's and the code site's, not the
   member's: arms minted at one decision stand at one code site and share one count, so minting arms does not mint
   optimism, and service at the site lowers all of them at once. The aging still prices the member's own burn.
   `orphan_seen` is the product's count of drives of the same body elsewhere (flow.h): it lowers and never removes.
   `priced` is the member's priced decisions, a floor of FLOW_PRICED_WORK each under the site's service, a fact
   about its executed prefix and so the member's. An unserved member's reading, 1/(1 + W*priced/Q + orphan_seen),
   is the floor the never-starved guards in flow_pick_walk read. */
static double flow_optimism(const Flow *f) {
    DCHECK(f->at->seen == f->orphan_seen && f->at->priced == flow_priced(f),
           "a member stands in a class whose drive count or priced count is not its own — flow_stand_at, the fork, "
           "flow_set_orphan_seen and flow_priced_moved stand a member in the class of its own operands");
    return site_key(f->at, flow_index_key(f));
}

/* The same term as if the member rested on no priced decision: what the fork's rank-neutrality equality reads,
   since the sibling's own priced arm is the one difference a fork may make. */
static double flow_optimism_unpriced(const Flow *f) {
    return site_optimism(f->at->code->served, f->at->seen, 0, flow_index_key(f));
}

/* The optimism denominator in work, `Q*(1 + seen) + max(served, W*priced)` with Q = ENGINE_PULL_WORK and
   W = FLOW_PRICED_WORK, one exact integer: what the census's spread rows and engine.c's rank asserts read. */
int64_t flow_optimism_den(const Flow *f) {
    int64_t least = FLOW_PRICED_WORK * f->at->priced;

    if (least) least += f->at->code->served / FLOW_PRICED_LEVEL;

    return ENGINE_PULL_WORK * (1 + f->at->seen) + (f->at->code->served > least ? f->at->code->served : least);
}

int64_t flow_site_served(const Flow *f) { return f->at->code->served; }

int flow_stands_at(const Flow *f, int kind, uint64_t key) {
    return f->at != NULL && f->at->code->kind == kind && f->at->code->key == key;
}

/* The queue coordinate: the reward plus the remainder above, what an arrival is placed at
   (flow_arrive_at_virtual_time); every term is a tag a newcomer can stand at, not a reading of its own payload.
   The reward is the fork family's, not the flow's. The scheduler's reward is "accumulated emitted VALUE", and the
   accumulator is the account the aging is charged to: one emission raises it once, one FLOW_SILENCE_WORK of that account's
   silence gives one point back, and the two terms are commensurate at one scope. Read off the flow it would be a
   per-chain prefix, two arms differing by what their parent held at two instants, unbounded against terms of range
   1.0, and on a one-family frontier the order would be birth position read newest-first. See FlowAcct's `val`.
   The reward has no range and needs none: every other term answers where an item stands now, while the reward is a
   ledger of what an account has produced, and bounding it would cap what a family may be worth. That asymmetry is
   why flow_nonreward's bound is one-sided. */
static double flow_queue_weight(const Flow *f) {
    return acct_family_val(f) + flow_queue_nonreward(f);
}

/* The one operand of the order that is a reading of the item rather than a tag on the queue: outside
   flow_queue_weight (what an arrival is placed at). The @S fitness, read where a fitness is read: "The search is
   DISTANCE-DIRECTED (a fitness of {filter-survived, sink-reached, context-escaped, handler-fires} the WFQ reads)".
   A comparator, not a ledger: nothing is paid or accumulated, so a search's later breakouts are ordered by how far
   each got, and two flows at the same distance rank equal.
   It weights the member's share of its code site's service (site_optimism) rather than adding to the weight,
   because a summand does not decay with service: inside one family, where the reward and the aging are common
   offsets, it would rank a candidate above every member whose optimism is below it for ever, a tier. Zero for every
   non-candidate (both fitness writers assert it).
   It is the whole ladder, since the survival rung alone is 1.0 for every candidate of a page that does not
   transform the payload. With the runway fraction there are five rungs (FLOW_RUNGS_N) and the bands are [0, 0.2]
   undelivered, [0.4, 0.6] delivered, [0.6, 0.8] arrived, [0.8, 1.0] escaped. The denominator is the macro, so a rung
   added beneath the others moves no arithmetic here; the rescale is order-preserving among candidates. The
   parked-candidate record ('c', cold.c) carries the substitution and not the ladder (a resumed candidate re-earns
   every rung), so a renumbering is not a format change unless a rung crosses the tier. */
double flow_distance(const Flow *f) {
    DCHECK(f != NULL, "the fitness term was asked of no flow");
    /* The pair invariant ("a flow with no payload stands at exactly 0") is asserted at engine.c's fork rather than
       here: it is transiently false by construction, because an arm of a candidate takes its parent's account
       (flow_fork_inherit) before its parent's substitution, and the rank-neutrality equality between those points
       calls this function. */
    return (f->cand_replay + f->cand_surv + (double)f->cand_rung) / (double)FLOW_RUNGS_N;
}


/* The range of everything the order is made of except the reward, written as the derivation, term by term against
   flow_nonreward's summands (as wfq_accounted_spread is written against flow_weight's). Each line is one term at
   the end of its range that pushes the sum up:
     - the optimism bonus 1/(1+max(served/(1+D),W*priced)/Q+orphan_seen) decreases in counts that cannot go below
       zero, so its maximum is its reading at an unserved site over unexplored code with nothing priced, the unit
       one emission is priced against, at any fitness D: the fitness divides the service and adds nothing;
     - the aging enters negatively at FLOW_AGE_QUANTUM per notch, and the notch is a floor of non-negative work
       counts (flow_age_running asserts the charge), so it contributes at most nothing.
   One-sided by design: a flow that burns the thread without emitting must be able to sink arbitrarily far, and a
   floor would be a clamp ("a bound truncates distinct work"). What is bounded is how far a term may lift an item,
   because that decides whether a member can be put behind something other than a finding. */
#define FLOW_NONREWARD_MAX ( 1.0 / (1.0 + 0.0)                                          /* optimism, unserved   */ \
                           - 0.0 * FLOW_AGE_QUANTUM )                                   /* aging, no silence    */


/* A member's birth sequence, an entry from outside this file whose callers have no other statement of its
   precondition. */
uint64_t flow_birth_seq(const Flow *f) {
    DCHECK(f != NULL && f->ix_t.seq != 0, "a birth sequence was asked of no member, or of one flow_new never stamped");
    return (uint64_t)f->ix_t.seq;
}


/* The member half of the weight, the key the order's index is keyed on: every operand that is a reading of this
   member and of nothing it shares. The weight's operands partition by scope three ways: acct_family_val and the
   family notch are per account, the site's service is per site (one count read by every member standing there), and
   the fitness distance, which weights the member's reading of that count, is per member (`f->cand_replay`/
   `cand_surv`/`cand_rung`), which no other member can move. The index holds each scope where it moves (family, site,
   member), so no write re-keys more members than it moved. A member's priced decisions are read in the optimism,
   through the class it stands in, and its turn (flow_service_notch) orders it only among members equal in all
   three. */
static double flow_index_key(const Flow *f) {
    return flow_distance(f);
}

/* The service the same code site (`kind`, `key`, `seen`) has received in every family's ledger but `f`'s own: what
   the census sets beside `site_served` to say whether a member's unserved site is code another family has run. A
   walk over the frontier for its families, each counted once by its `served_walk` stamp; asked only for the few
   members a census names. */
static int64_t flow_site_served_elsewhere(const Flow *f) {
    static uint64_t walk;
    int64_t sum = 0;

    walk++;
    for (int i = 0; i < g_flows_n; i++) {
        FlowAcct *fam = FLOW_AT(i)->family;
        const FlowCodeSite *c;

        if (!fam || fam == f->family || fam->served_walk == walk) continue;
        fam->served_walk = walk;
        c = flow_code_find(fam, f->at->code->kind, f->at->code->key);
        if (c) sum += c->served;
    }
    return sum;
}

/* A member's weight rebuilt from its operands, in flow_order_key's composition and order of operations, so it is
   the same double: the census publishes the operands and a reader recomputes this. */
static double flow_weight_recompose(const FlowWeightOperands *o) {
    double dist = (o->replay + o->surv + (double)o->rung) / (double)FLOW_RUNGS_N;
    double opt = site_optimism(o->site_served, o->orphan_seen, o->assumed + o->against_env, dist);
    return (o->reward - (double)o->coord_notch * FLOW_AGE_QUANTUM) + opt;
}

/* The operands of `f`'s weight, read through the accessors flow_order_key reads, and asserted to recompose to
   flow_weight exactly: a summand added to the order and not here fires. */
static void flow_weight_operands(const Flow *f, FlowWeightOperands *o) {
    o->present = 1;
    o->reward = flow_reward(f);
    o->coord_notch = flow_family_notch(f);
    o->own_notch = flow_service_notch(f);
    o->site_served = f->at->code->served;
    o->site_served_elsewhere = flow_site_served_elsewhere(f);
    o->pull_work = ENGINE_PULL_WORK;
    o->visits = f->visits;
    o->orphan_seen = f->orphan_seen;
    o->picks = f->picks;
    o->replay = f->cand_replay;
    o->surv = f->cand_surv;
    o->rung = f->cand_rung;
    o->w = flow_weight(f);
    o->age_quantum = FLOW_AGE_QUANTUM;
    o->assumed = flow_assumed(f);
    o->against_env = flow_against_env(f);
    o->priced_work = FLOW_PRICED_WORK;
    o->host_owed = flow_host_owed(f);
    o->running = (f == g_running);
    o->unit = o->running ? FLOW_UNIT_RUNNING
            : flow_frame(f) ? FLOW_UNIT_PROGRAM
            : flow_agent_running(f)->parked ? FLOW_UNIT_PARKED
            : flow_job_microtask(f) ? FLOW_UNIT_CHECKPOINT : FLOW_UNIT_BETWEEN;
    o->next_arm = f->next_arm1 - 1;
    o->site_kind = f->at->code->kind;
    DCHECKF(flow_weight_recompose(o) == o->w,
            "a member's weight does not recompose from the operands the census publishes (weight %.17g, recomposed "
            "%.17g) — flow_order_key gained or reordered a term that flow_weight_operands does not read",
            o->w, flow_weight_recompose(o));
}


/* What the order is made of besides the reward, and the one place "the reward is the only unranged term" is asked.
   Every ordering assertion in this file is derived from that claim; asked against a reference member whose
   non-reward terms all stand at zero, it is asserted by nothing once that population empties (flow_pick_walk says
   when), which is the stalled frontier the never-starved guarantee is about. Asked of one item, its population is
   every flow whose weight is read. It supersedes the pairwise form `w(best) − w(unrun) <= R(best) − R(unrun) + 1.0`:
   with N for this quantity that is `N(best) − N(u) <= 1.0`, and `N(u) = 1.0`, so it says `N(best) <= 2.0`, this
   bound weakened and gated on `u` existing.
   It catches an edit to the formula, not a state of the frontier: an optimism ceiling that stops being 1 (a fitness
   added to it rather than weighting its service, say), an aging term allowed to go negative (a freshness bonus, a
   credit for waiting), and a summand added with no line in FLOW_NONREWARD_MAX, which fires on its first non-zero
   reading. Exact at its corner with no epsilon: the maximum is reached by a real member (any member at an unserved
   site with zero silence and nothing priced), and every term is exact in binary there (`1.0/(1.0+0.0)`, a zero
   notch times any price), so an epsilon would only be room for the next unranged term. The caller's address is not
   threaded: every route in is a request to rank a flow, and the remedy is always an edit to the terms summed below,
   here. */
/* The family's coordinate: its reward less its whole notches of silence, the part of the weight a member reads
   through its family's pointer. A non-running member's notch only grows, so its weight only falls. The order's
   index reads the coordinate per family, through this function, so the index's bound and the weight share the
   expression. */
static double acct_family_coord(const FlowAcct *fam) {
    return acct_root_val(fam) - (double)(fam->fam_work / FLOW_SERVICE_WORK) * FLOW_AGE_QUANTUM;
}

static double flow_family_coord(const Flow *f) {
    /* departed: its node is gone and so is its rank */
    return f->family ? acct_family_coord(f->family) : 0.0;
}

/* The order's key. The weight is composed in the order the index bounds it: the family's coordinate plus `x`, the
   site's optimism weighted by the member's key (site_key). The partial values are kept, because rounding can make
   two members with unequal operands weigh one double: a tie in the weight goes to the larger site-relative `x`, then
   the larger key, then the lesser turn (flow_service_notch), and only an exact tie in all four goes to the member of
   the earlier date (FlowBirth), the shortest path first. */
typedef struct {
    double w, x, ikey;
    int64_t turn;
    FlowBirth seq;
    FlowShare share;   /* no part of the order inside a share; residency reads it (flow_residency_cmp) */
} FlowOrderKey;

static FlowOrderKey flow_order_key(const Flow *f) {
    FlowOrderKey o;
    o.ikey = flow_index_key(f);
    o.x = flow_optimism(f);
    o.w = flow_family_coord(f) + o.x;
    o.turn = flow_service_notch(f);
    o.seq = f->ix_t.seq;
    o.share = f->at->share;
    return o;
}

#if APICLIENT_DEV
static void flow_sale_key_read(const Flow *f, __typeof__(g_sale_key) *k) {
    FlowOrderKey o = flow_order_key(f);

    memset(k, 0, sizeof *k);
    k->w = o.w; k->x = o.x; k->ikey = o.ikey; k->turn = o.turn; k->seq = o.seq;
}
#endif

/* The weight with the priced decisions left out of the optimism, in flow_order_key's composition: what the fork's
   rank-neutrality equality compares. Mentioned only inside DCHECK conditions. */
static double flow_weight_observed(const Flow *f) {
    return flow_family_coord(f) + flow_optimism_unpriced(f);
}

/* Positive when `a` ranks above `b`, negative below, over everything but the birth sequence: zero for two members
   the order ranks level, which is the tie an incumbent keeps (flow_ix_query's seed). */
static int flow_order_cmp_level(const FlowOrderKey *a, const FlowOrderKey *b) {
    if (a->w != b->w) return a->w > b->w ? 1 : -1;
    if (a->x != b->x) return a->x > b->x ? 1 : -1;
    if (a->ikey != b->ikey) return a->ikey > b->ikey ? 1 : -1;
    if (a->turn != b->turn) return a->turn < b->turn ? 1 : -1;
    return 0;
}

/* …and the whole order: zero only for one member, since a birth sequence is unique. */
static int flow_order_cmp(const FlowOrderKey *a, const FlowOrderKey *b) {
    int c = flow_order_cmp_level(a, b);
    if (c != 0) return c;
    if (a->seq != b->seq) return a->seq < b->seq ? 1 : -1;
    return 0;
}

/* The order memory is kept in, over the shares: the observed class above the proof searches above the explored
   worlds, since the fewer a share's members are the sooner it hands each the thread, and each share in its own order. */
static int flow_residency_cmp(const FlowOrderKey *a, const FlowOrderKey *b) {
    if (a->share != b->share) return a->share < b->share ? 1 : -1;
    return flow_order_cmp(a, b);
}

static FlowTieSample g_tie_sample;
FlowTieSample flow_tie_sample(void) { return g_tie_sample; }

void flow_tie_sample_take(const Flow *best) {
    const FlowOrderKey k = flow_order_key(best);
    const long cost = best->delta ? cow_install_cost(best->delta) : 0;
    long least = cost;
    int level = 0;

    for (int i = 0; i < g_flows_n; i++) {
        const Flow *m = FLOW_AT(i);
        FlowOrderKey o;

        if (m == best || !m->ix_in || m->cold || m->delta == NULL || m->at->share != best->at->share) continue;
        o = flow_order_key(m);
        if (flow_order_cmp_level(&o, &k) != 0) continue;
        level = 1;
        if (cow_install_cost(m->delta) < least) least = cow_install_cost(m->delta);
    }
    g_tie_sample.picks++;
    g_tie_sample.level += level;
    g_tie_sample.cost += cost;
    g_tie_sample.least += least;
}

static int flow_order_above(const Flow *a, const Flow *b) {
    FlowOrderKey ka = flow_order_key(a), kb = flow_order_key(b);
    return flow_order_cmp(&ka, &kb) > 0;
}

/* Does `a` rank strictly above the incumbent `seed`, birth order aside: the one condition on which the thread moves
   off a member that holds it. */
static int flow_order_unseats(const Flow *a, const Flow *seed) {
    FlowOrderKey ka = flow_order_key(a), kb = flow_order_key(seed);
    return flow_order_cmp_level(&ka, &kb) > 0;
}

static double flow_nonreward(const Flow *f) {
    /* The weight's own composition with the reward left out: the family's aging, then the member's optimism. */
    return -(double)flow_family_notch(f) * FLOW_AGE_QUANTUM + flow_order_key(f).x;
}

/* The comparator's first term: the account's ledger plus everything else, with everything else bounded once, in
   flow_nonreward. */
double flow_weight(const Flow *f) {
    DCHECK(flow_nonreward(f) <= FLOW_NONREWARD_MAX,
           "a term of the WFQ's order other than the reward exceeds FLOW_NONREWARD_MAX — every non-reward term must "
           "span at most a finding; bound the term in site_optimism, or state its range in FLOW_NONREWARD_MAX");
    return flow_order_key(f).w;
}

void flow_pick_terms(const Flow *f, FlowPickTerms *t) {
    const long rank_changes = g_rank_changes;
    FlowOrderKey k;

    DCHECK(f != NULL && f->reg_i >= 0 && f->reg_i < g_flows_n && FLOW_AT(f->reg_i) == f && f->family != NULL &&
               f->at != NULL,
           "the pick ledger asked for the terms of a flow that is not a member standing at a site in a family");
    k = flow_order_key(f);
    t->w = k.w; t->x = k.x; t->ikey = k.ikey; t->turn = k.turn; t->seq = (uint64_t)k.seq;
    t->coord = flow_family_coord(f);
    t->reward = acct_family_val(f);
    t->fam_notch = flow_family_notch(f);
    t->served = f->at->code->served;
    t->seen = f->at->seen;
    t->assumed = flow_assumed(f);
    t->against_env = flow_against_env(f);
    t->replay = f->cand_replay; t->surv = f->cand_surv; t->rung = f->cand_rung;
    t->own_silence = flow_own_silence(f);
    t->visits = f->visits;
    t->picks = f->picks;
    t->on_ledger = acct_on_ledger(f->family);
    t->indexed = f->ix_in;
    t->site_kind = f->at->code->kind;
    t->site_key = f->at->code->key;
    t->family = f->family->founder;
    t->cls = 0;
    if (f->cand_src != NULL) t->cls |= FLOW_PICK_CLS_CANDIDATE;
    if (f->orphan) t->cls |= FLOW_PICK_CLS_DRIVE;
    for (int i = 0; f->orphan && f->orphan_acts && i < f->orphan_chain_n; i++)
        if (f->orphan_acts[i] && strstr(f->orphan_acts[i], "\"kind\":\"message\"") != NULL)
            t->cls |= FLOW_PICK_CLS_POST;
    if (victim_acts(f) > 0) t->cls |= FLOW_PICK_CLS_VICTIM;
    if (f->user_acts_n > victim_acts(f)) t->cls |= FLOW_PICK_CLS_ATTACKER;
    if (flow_path_forced(f)) t->cls |= FLOW_PICK_CLS_FORCED;
    t->forced_by = f->forced_by;
    if (flow_observed_class(f)) t->cls |= FLOW_PICK_CLS_OBSERVED;
    t->obs_present = f->family->ix_sites[FLOW_SHARE_OBSERVED] != NULL;
    t->obs_x = t->obs_present ? f->family->ix_sites[FLOW_SHARE_OBSERVED]->key : 0.0;
    /* The order's own composition, so a term added to flow_order_key and not read here fires. */
    DCHECKF(t->coord + t->x == t->w && t->w == flow_weight(f),
            "a member's pick-ledger terms do not recompose its weight (coord %.17g + x %.17g, weight %.17g) — "
            "flow_order_key gained or reordered a term flow_pick_terms does not read", t->coord, t->x, flow_weight(f));
    DCHECK(g_rank_changes == rank_changes,
           "reading a member's ranking terms for the pick ledger moved a rank — the ledger must only observe");
}

/* The order's index: the runnable maximum asked without weighing the frontier. The members standing at one site
   (FlowSite) with one operand tuple form a class, which weighs one number and takes one turn; each site's classes
   stand in a treap ordered by the tuple, each node holding over its subtree the largest key (`max`), the least turn
   among the classes at that key (`maxturn`), the oldest class at both (`floor`), and the largest key of a class
   holding a never-dispatched member (`nmax`); a class's members wait in a heap by birth sequence. Sites stand in two
   leftist heaps per family, every site keyed on its optimism at its treap's `max` (site_key), and the sites holding
   a never-dispatched member on its optimism at `nmax`; families holding a site stand in heaps of their own (the
   fam_* banner). An emission re-files one family and a site's service one site.
   The bound is exact: flow_order_key composes the weight in the order the index bounds it, the optimism is
   non-decreasing in the key, and rounding to nearest is monotone in each operand, so the same expression over a
   subtree's largest key is at least every member's weight
   and equals the weight of the member at it. Every heap is ordered by the order's own key (ix_above), so a query
   pops entries in the order's order and the first member it pops is the answer: the entries it takes lie on the
   paths it descends, and no family is entered that does not rank above the answer. flow_ix_check asserts the answer against a walk at every census. The nodes are embedded in
   Flow, FlowSite and FlowAcct, so no step of the index allocates or can page a flow out. */
static int ix_s(const FlowIxNode *n) { return n ? n->s : 0; }

/* Whether `a` ranks strictly above `b` birth order aside: flow_order_cmp_level's comparison over a node's copy of
   the key. */
static int ix_above_level(const FlowIxNode *a, const FlowIxNode *b) {
    if (a->key != b->key) return a->key > b->key;
    if (a->x != b->x) return a->x > b->x;
    if (a->ikey != b->ikey) return a->ikey > b->ikey;
    return a->turn < b->turn;
}

/* Whether `a` ranks strictly above `b`: flow_order_cmp's comparison over a node's copy of the key. */
static int ix_above(const FlowIxNode *a, const FlowIxNode *b) {
    if (ix_above_level(a, b)) return 1;
    if (ix_above_level(b, a)) return 0;
    return a->seq < b->seq;
}

static void ix_set(FlowIxNode *n, double key, double x, double ikey, int64_t turn, FlowBirth seq) {
    DCHECK(key == key && x == x && ikey == ikey && turn >= 0,
           "a key entered the order's index as NaN or with a negative turn — NaN compares false both ways, so the "
           "heap order and every bound read through it would be undefined, and a turn is a count of quanta");
    n->key = key; n->x = x; n->ikey = ikey; n->turn = turn; n->seq = seq;
}

/* A heap's order: whether `a` stands nearer the root than `b`. The order's own heaps are ordered by ix_above; the
   pager's (the flow_sx_* banner) by sx_first. */
typedef int (*IxFirst)(const FlowIxNode *a, const FlowIxNode *b);

/* Meld two leftist heaps of one order and return the root (whose `up` the caller sets). The recursion runs down the
   two right spines, each at most log2(n + 1) long in a leftist heap, so its depth is a property of the heap's
   size. */
static FlowIxNode *ix_meld_by(FlowIxNode *a, FlowIxNode *b, IxFirst first) {
    FlowIxNode *t;
    if (!a) return b;
    if (!b) return a;
    if (first(b, a)) { t = a; a = b; b = t; }
    a->r = ix_meld_by(a->r, b, first);
    a->r->up = a;
    if (ix_s(a->l) < ix_s(a->r)) { t = a->l; a->l = a->r; a->r = t; }
    a->s = ix_s(a->r) + 1;
    return a;
}

static FlowIxNode *ix_meld(FlowIxNode *a, FlowIxNode *b) { return ix_meld_by(a, b, ix_above); }

/* Push `x`, whose key ix_set wrote. */
static void ix_push_by(FlowIxNode **root, FlowIxNode *x, IxFirst first) {
    x->l = x->r = x->up = NULL; x->s = 1;
    *root = ix_meld_by(*root, x, first);
    (*root)->up = NULL;
}

static void ix_push(FlowIxNode **root, FlowIxNode *x) { ix_push_by(root, x, ix_above); }

/* Take an arbitrary node out: its two subtrees are melded into its place, and the null-path lengths above are
   repaired until one stops changing. Heap order needs no repair, since the meld ranks no higher than the node. */
static void ix_unlink_by(FlowIxNode **root, FlowIxNode *x, IxFirst first) {
    FlowIxNode *p = x->up, *m = ix_meld_by(x->l, x->r, first);
    if (m) m->up = p;
    if (!p) {
        DCHECK(*root == x, "a node with no parent was taken out of a heap it is not the root of");
        *root = m;
    } else {
        if (p->l == x) p->l = m; else p->r = m;
        while (p) {
            int ns;
            if (ix_s(p->l) < ix_s(p->r)) { FlowIxNode *t = p->l; p->l = p->r; p->r = t; }
            ns = ix_s(p->r) + 1;
            if (ns == p->s) break;
            p->s = ns; p = p->up;
        }
    }
    x->l = x->r = x->up = NULL;
}

static void ix_unlink(FlowIxNode **root, FlowIxNode *x) { ix_unlink_by(root, x, ix_above); }

/* The classes' treap. Search order is the operand tuple; two members with one tuple at one site weigh the same to
   the bit and take one turn (flow_order_key reads nothing else of a member), so a class is one node and its members
   wait in its heap. Heap order is `prio`. Each node holds its subtree's aggregates, repaired from its children by
   ix_t_fix; the node lives in the class's oldest member, so its own `seq` is the class's. */
static int ix_t_cmp(const FlowIxTreap *a, const FlowIxTreap *b) {
    if (a->notch != b->notch) return a->notch < b->notch ? -1 : 1;
    if (a->rung != b->rung) return a->rung < b->rung ? -1 : 1;
    if (a->replay != b->replay) return a->replay < b->replay ? -1 : 1;
    if (a->surv != b->surv) return a->surv < b->surv ? -1 : 1;
    if (a->exempt != b->exempt) return a->exempt < b->exempt ? -1 : 1;
    return 0;
}

static int ix_t_before(const FlowIxTreap *a, const FlowIxTreap *b) { return ix_t_cmp(a, b) < 0; }

/* The subtree's best class in the order's terms: the largest key, then the least turn, then the oldest. */
static void ix_t_fold(FlowIxTreap *n, const FlowIxTreap *c) {
    if (!c) return;
    if (c->max > n->max || (c->max == n->max && c->maxturn < n->maxturn)) {
        n->max = c->max; n->maxturn = c->maxturn; n->floor = c->floor;
    } else if (c->max == n->max && c->maxturn == n->maxturn && c->floor < n->floor) n->floor = c->floor;
    if (c->nmax > n->nmax) n->nmax = c->nmax;
    if (c->min < n->min) n->min = c->min;
}

static void ix_t_fix(FlowIxTreap *n) {
    n->max = n->key; n->maxturn = n->notch; n->min = n->exempt ? INFINITY : n->key; n->floor = n->seq;
    n->nmax = n->nnever > 0 ? n->key : -INFINITY;
    ix_t_fold(n, n->l); ix_t_fold(n, n->r);
}

/* After a class's members, never-dispatched count or representative changed: every aggregate above it. */
static void ix_t_fix_up(FlowIxTreap *n) {
    for (; n; n = n->up) ix_t_fix(n);
}

/* Rotate `x` above its parent, keeping search order; both nodes' aggregates are repaired, and `*root` follows. */
static void ix_t_rotate_up(FlowIxTreap **root, FlowIxTreap *x) {
    FlowIxTreap *p = x->up, *g = p->up;
    if (p->l == x) { p->l = x->r; if (x->r) x->r->up = p; x->r = p; }
    else           { p->r = x->l; if (x->l) x->l->up = p; x->l = p; }
    p->up = x; x->up = g;
    if (!g) *root = x; else if (g->l == p) g->l = x; else g->r = x;
    ix_t_fix(p); ix_t_fix(x);
}

static void ix_t_insert(FlowIxTreap **root, FlowIxTreap *x) {
    FlowIxTreap *p = NULL, *c = *root, *a;
    x->l = x->r = NULL;
    while (c) { p = c; c = ix_t_before(x, c) ? c->l : c->r; }
    x->up = p;
    if (!p) *root = x; else if (ix_t_before(x, p)) p->l = x; else p->r = x;
    ix_t_fix(x);
    while (x->up && x->up->prio < x->prio) ix_t_rotate_up(root, x);
    for (a = x->up; a; a = a->up) ix_t_fix(a);
}

static void ix_t_remove(FlowIxTreap **root, FlowIxTreap *x) {
    FlowIxTreap *p, *a;
    while (x->l || x->r) {
        FlowIxTreap *c = !x->l ? x->r : !x->r ? x->l : (x->l->prio > x->r->prio ? x->l : x->r);
        ix_t_rotate_up(root, c);
    }
    p = x->up;
    if (!p) *root = NULL; else if (p->l == x) p->l = NULL; else p->r = NULL;
    for (a = p; a; a = a->up) ix_t_fix(a);
    x->up = NULL;
}

#define IX_SITE(n) ((FlowSite *)((char *)(n) - offsetof(FlowSite, ix_b)))
#define IX_NSITE(n) ((FlowSite *)((char *)(n) - offsetof(FlowSite, ix_bn)))
#define IX_TREAP_FLOW(n) ((Flow *)((char *)(n) - offsetof(Flow, ix_t)))
#define IX_Q_SITE 1   /* a query entry standing for a site's node in one of its family's heaps */
#define IX_Q_TREE   2   /* …for a class treap subtree */
#define IX_Q_SELF   3   /* …for one member, keyed exactly */
#define IX_Q_FAM    4   /* …for the root site of a family, and for every family below it in its heap over families */

/* The heaps over families: one leftist heap per question the index answers (FAM_*), holding each family with a
   site in that question's site heap, ordered by the member there at the family's coordinate, so an ask enters only
   the families that could answer it. A family's coordinate is its own once it stands on its ledger (acct_on_ledger)
   and moves only where fam_refile is called. Before that it is the frontier's clock plus what the family has
   earned, and the clock moves for all of them at once. So each heap has three groups: families on their ledger;
   families whose coordinate is the clock itself, a common addend that leaves their order alone when it moves; and
   families before their ledger with something earned, whose different sums can round together, or parked above the
   clock (flow_restore_reward), re-filed when the clock moves (fam_refile_clock). */
enum { FG_LEDGER, FG_CLOCK, FG_EARNED, FG_N };
static FamNode *g_fam[FAM_K][FG_N];

#define SX_SITE(n, k) ((FlowSite *)((char *)(n) - offsetof(FlowSite, ix_sxb) - (size_t)(k) * sizeof(FlowIxNode)))
static FlowAcct *fam_of(FamNode *n, int k) {
    return (FlowAcct *)((char *)n - offsetof(FlowAcct, fam_n) - (size_t)k * sizeof(FamNode));
}

static int fam_group(const FlowAcct *a) {
    if (acct_on_ledger(a)) return FG_LEDGER;
    DCHECK(a->fam_work < FLOW_SERVICE_WORK, "a family that reads the frontier's clock has aged a notch — its first "
                                            "turn ends at the quantum the notch is counted in");
    return a->earned == 0.0 && a->base <= g_vt ? FG_CLOCK : FG_EARNED;
}

static FlowIxNode *fam_top(const FlowAcct *a, int k) {
    return k < FAM_NEVER ? a->ix_sites[k - FAM_MAX] : k < FAM_TAIL ? a->ix_nsites[k - FAM_NEVER]
         : k < FAM_SX ? a->ix_msites[k - FAM_TAIL] : a->sx_sites[k - FAM_SX];
}

/* The key family `a` stands at in heap `k`: its site heap's root composed at its coordinate, as the queries compose
   it (ix_q_push, ix_mq_push) and as flow_order_key composes a member. */
static FlowOrderKey fam_key(const FlowAcct *a, int k) {
    const FlowIxNode *t = fam_top(a, k);
    double c = acct_family_coord(a);
    FlowOrderKey o = { 0 };
    DCHECK(t != NULL, "a family is compared in a heap over families whose question it holds no site for");
    if (k >= FAM_SX) { o.w = c + t->key; o.x = t->key; o.ikey = t->ikey; o.turn = t->turn; o.seq = t->seq;
                       o.share = SX_SITE(t, k - FAM_SX)->share; }
    else if (k >= FAM_TAIL) { o.w = t->key - c; o.x = t->key; }
    else if (k >= FAM_NEVER) { o.w = c + t->key; o.x = t->key; }
    else { o.w = c + t->x; o.x = t->x; o.ikey = t->ikey; o.turn = t->turn; o.seq = t->seq; }
    return o;
}

/* Whether `a` stands nearer the root of heap `k` than `b`: the larger key, and for the pager's the lesser. */
static int fam_first(const FamNode *a, const FamNode *b, int k) {
    FlowOrderKey x = fam_key(fam_of((FamNode *)a, k), k), y = fam_key(fam_of((FamNode *)b, k), k);
    return k >= FAM_SX ? flow_residency_cmp(&x, &y) < 0 : flow_order_cmp(&x, &y) > 0;
}

/* Meld two of heap `k`'s, as ix_meld_by does; its depth is the two right spines', logarithmic in the heap. */
static FamNode *fam_meld(FamNode *a, FamNode *b, int k) {
    FamNode *t;
    if (!a) return b;
    if (!b) return a;
    if (fam_first(b, a, k)) { t = a; a = b; b = t; }
    a->r = fam_meld(a->r, b, k);
    a->r->up = a;
    if (!a->l || a->l->s < a->r->s) { t = a->l; a->l = a->r; a->r = t; }
    a->s = (a->r ? a->r->s : 0) + 1;
    return a;
}

/* Take a family out of the heap it is filed in. Its own key is not read, so it may have moved already; no other
   family's may have. */
static void fam_unfile(FlowAcct *a, int k) {
    FamNode *x = &a->fam_n[k], *p = x->up, *m = fam_meld(x->l, x->r, k), *t;
    if (m) m->up = p;
    if (!p) {
        DCHECK(g_fam[k][a->fam_in[k] - 1] == x, "a family with no parent left a heap over families it is not the "
                                               "root of");
        g_fam[k][a->fam_in[k] - 1] = m;
    } else if (p->l == x) p->l = m; else p->r = m;
    for (; p; p = p->up) {
        int s;
        if ((p->l ? p->l->s : 0) < (p->r ? p->r->s : 0)) { t = p->l; p->l = p->r; p->r = t; }
        s = (p->r ? p->r->s : 0) + 1;
        if (s == p->s) break;
        p->s = s;
    }
    a->fam_in[k] = 0;
    g_fam_n[k]--;
}

/* File a family in heap `k` by where it stands now, out of where it stood. */
static void fam_file(FlowAcct *a, int k) {
    if (a->fam_in[k]) fam_unfile(a, k);
    if (fam_top(a, k)) {
        int g = fam_group(a);
        a->fam_n[k] = (FamNode){ NULL, NULL, NULL, 1 };
        g_fam[k][g] = fam_meld(g_fam[k][g], &a->fam_n[k], k);
        g_fam[k][g]->up = NULL;
        a->fam_in[k] = (unsigned char)(g + 1);
        g_fam_n[k]++;
    }
}

static void fam_refile(FlowAcct *a) {
    for (int k = 0; k < FAM_K; k++)
        if (a->fam_in[k]) fam_file(a, k);
}

/* The families at the clock with a ledger of their own, taken off and filed again at the clock as it now reads. */
static void fam_refile_clock(void) {
    for (int k = 0; k < FAM_K; k++) {
        FamNode *old = NULL, *n;
        while ((n = g_fam[k][FG_EARNED]) != NULL) {
            fam_unfile(fam_of(n, k), k);
            n->l = old; old = n;
        }
        while ((n = old) != NULL) { old = n->l; fam_file(fam_of(n, k), k); }
    }
}

/* Re-file a site in its family's heaps after its treap or its service moved, and the family in the heaps over
   families where the root of its site heap is another site or this one. A site's key is the site-relative half of flow_order_key (its optimism at its treap's maximum,
   with that class's turn and age), so it bounds every member standing there. */
static void flow_ix_site_sync(FlowSite *st) {
    FlowAcct *fam = st->fam;
    const FlowShare s = st->share;
    const FlowIxNode *own[3] = { &st->ix_b, &st->ix_bn, &st->ix_bm };
    const int heap[3] = { FAM_MAX + (int)s, FAM_NEVER + (int)s, FAM_TAIL + (int)s };
    const FlowIxNode *was[3] = { fam->ix_sites[s], fam->ix_nsites[s], fam->ix_msites[s] };
    if (st->ix_bin) { ix_unlink(&fam->ix_sites[s], &st->ix_b); st->ix_bin = 0; }
    if (st->ix_bmin) { ix_unlink(&fam->ix_msites[s], &st->ix_bm); st->ix_bmin = 0; }
    if (st->ix_bnin) { ix_unlink(&fam->ix_nsites[s], &st->ix_bn); st->ix_bnin = 0; }
    if (st->ix_members) {
        const FlowIxTreap *t = st->ix_members;
        double x = site_key(st, t->max);
        ix_set(&st->ix_b, x, x, t->max, t->maxturn, t->floor);
        ix_push(&fam->ix_sites[s], &st->ix_b); st->ix_bin = 1;
        /* And in the tail heap, keyed on the negated site-relative half over the treap's smallest resident key,
           so the max-heap's order is the ascending order of the site's least resident member. */
        if (t->min < INFINITY) {
            ix_set(&st->ix_bm, -site_key(st, t->min), -site_key(st, t->min), -site_key(st, t->min), 0, 0);
            ix_push(&fam->ix_msites[s], &st->ix_bm); st->ix_bmin = 1;
        }
        if (t->nmax > -INFINITY) {
            ix_set(&st->ix_bn, site_key(st, t->nmax), 0.0, 0.0, 0, 0);
            ix_push(&fam->ix_nsites[s], &st->ix_bn); st->ix_bnin = 1;
        }
    }
    for (int k = 0; k < 3; k++)
        if (fam_top(fam, heap[k]) != was[k] || was[k] == own[k]) fam_file(fam, heap[k]);
}

/* splitmix64's finaliser: a class node's treap priority from its first member's sequence number, so the treap's
   shape is a function of which members it holds. A representative that hands its node on hands its priority. */
static uint64_t ix_t_prio(FlowBirth seq) {
    uint64_t z = (uint64_t)seq + 0x9e3779b97f4a7c15ull;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
    return z ^ (z >> 31);
}

/* The class whose tuple equals `probe`'s in this treap, or NULL. */
static FlowIxTreap *ix_t_find(FlowIxTreap *root, const FlowIxTreap *probe) {
    while (root) {
        int c = ix_t_cmp(probe, root);
        if (c == 0) return root;
        root = c < 0 ? root->l : root->r;
    }
    return NULL;
}

#define IX_CLASS_FLOW(n) ((Flow *)((char *)(n) - offsetof(Flow, ix_c)))

/* Hand a class's treap node from its representative `from` to `to`, a member of the same class: `to` takes the
   links, priority, member heap and counts, and its neighbours are re-pointed, so the treap's shape stands as it
   was; the caller repairs the aggregates, since `to`'s sequence number is not `from`'s. */
static void ix_t_hand_over(FlowIxTreap **root, Flow *from, Flow *to) {
    FlowIxTreap *n = &to->ix_t, *o = &from->ix_t;
    DCHECK(ix_t_cmp(n, o) == 0 && n->key == o->key,
           "a class's treap node was handed to a member with another tuple or key — a class is one tuple and the "
           "node's aggregates are its key's");
    n->l = o->l; n->r = o->r; n->up = o->up; n->prio = o->prio;
    n->cls = o->cls; n->ncls = o->ncls; n->nnever = o->nnever;
    if (n->l) n->l->up = n;
    if (n->r) n->r->up = n;
    if (!n->up) *root = n; else if (n->up->l == o) n->up->l = n; else n->up->r = n;
    o->l = o->r = o->up = NULL; o->cls = NULL; o->ncls = o->nnever = 0;
}

/* The representative of a class is the member at the top of its heap, its oldest, so the node's own sequence number
   is the class's tie-break. Returns the class's node, with every aggregate above it repaired. */
static FlowIxTreap *ix_class_crown(FlowIxTreap **root, Flow *rep) {
    Flow *top = IX_CLASS_FLOW(rep->ix_t.cls);
    if (top != rep) ix_t_hand_over(root, rep, top);
    ix_t_fix_up(&top->ix_t);
    return &top->ix_t;
}

/* The member's tuple and key, fresh from its fields: the class it belongs to and what the class weighs. */
static void ix_t_stamp(Flow *f) {
    f->ix_t.key = flow_index_key(f);
    f->ix_t.notch = flow_service_notch(f);
    f->ix_t.replay = f->cand_replay;
    f->ix_t.surv = f->cand_surv;
    f->ix_t.rung = f->cand_rung;
    f->ix_t.exempt = (unsigned char)flow_sale_exempt(f);
}

static void flow_ix_insert(Flow *f) {
    FlowSite *st;
    FlowIxTreap *c;
    DCHECK(f != NULL && !f->ix_in && !flow_host_owed(f) && f->family != NULL && (f->acct || f->acct_up) &&
           f->at != NULL && f->ix_t.seq != 0 && !f->held && !f->assembling &&
           (!f->cold || (f->bulk_released && f != g_sale_of)),
           "a member entered the order's index twice, while host-owed, held or assembling, as a stub still being "
           "sold, without the site and family its key is read against, or without the "
           "sequence number flow_new gives it — the index holds exactly the runnable order, each member once");
    st = f->at;
    DCHECK(st->fam == f->family,
           "a member stands at a site in another family's ledger — flow_stand_at and the fork resolve a site in the "
           "member's own family, so the index would file this member's bound under another family's coordinate");
    DCHECK(st->share == flow_share_of(f),
           "a member enters the order's index standing in the other share's class — a writer of a fact "
           "flow_observed_class reads did not report it (flow_observed_class_moved)");
    ix_t_stamp(f);
    c = ix_t_find(st->ix_members, &f->ix_t);
    if (!c) {
        f->ix_t.prio = ix_t_prio(f->ix_t.seq);
        f->ix_t.cls = NULL; f->ix_t.ncls = 0; f->ix_t.nnever = 0;
        ix_t_insert(&st->ix_members, &f->ix_t);
        c = &f->ix_t;
    }
    ix_set(&f->ix_c, 0.0, 0.0, 0.0, 0, f->ix_t.seq);
    ix_push(&c->cls, &f->ix_c);
    c->ncls++;
    if (f->picks == 0) c->nnever++;
    ix_class_crown(&st->ix_members, IX_TREAP_FLOW(c));
    f->ix_in = 1;
    g_ix_n[st->share]++;
    if (f->picks == 0) g_ix_never_n[st->share]++;
    flow_ix_site_sync(st);
}

static void flow_ix_remove(Flow *f) {
    FlowSite *st;
    FlowIxTreap *c;
    DCHECK(f != NULL && f->ix_in && f->family != NULL && (f->acct || f->acct_up) && f->at != NULL,
           "a member left the order's index without standing in it — the index holds the members not host-owed, so "
           "this member's mark and its index state came apart");
    st = f->at;
    c = ix_t_find(st->ix_members, &f->ix_t);
    DCHECK(c != NULL, "an indexed member's class is not in its site's treap — its stored tuple moved without a "
                      "re-key, or the class was removed while it still had members");
    ix_unlink(&c->cls, &f->ix_c);
    c->ncls--;
    if (f->picks == 0) c->nnever--;
    if (c->ncls == 0) ix_t_remove(&st->ix_members, c);
    else ix_class_crown(&st->ix_members, IX_TREAP_FLOW(c));
    f->ix_in = 0;
    g_ix_n[st->share]--;
    if (f->picks == 0) g_ix_never_n[st->share]--;
    flow_ix_site_sync(st);
}

static void flow_sx_rekey(Flow *f);
/* After a write to an operand of the member's key or tuple. A host-owed member is out of the index and is keyed
   afresh when it comes back, and a write that left them all standing moves nothing; the pager's index re-keys a
   stub it holds, host-owed or not. */
static void flow_ix_rekey(Flow *f) {
    FlowIxTreap fresh;
    flow_sx_rekey(f);
    if (!f->ix_in) return;
    fresh.key = flow_index_key(f); fresh.notch = flow_service_notch(f);
    fresh.replay = f->cand_replay; fresh.surv = f->cand_surv;
    fresh.rung = f->cand_rung;
    fresh.exempt = (unsigned char)flow_sale_exempt(f);
    if (fresh.key == f->ix_t.key && ix_t_cmp(&fresh, &f->ix_t) == 0) return;
    flow_ix_remove(f);
    flow_ix_insert(f);
}

/* The member's dispatch count left zero: its class counts it, and the class's `nmax` and its site's place in the
   never-dispatched heap follow. */
static void flow_ix_first_pick(Flow *f) {
    FlowIxTreap *c;
    if (!f->ix_in) return;
    c = ix_t_find(f->at->ix_members, &f->ix_t);
    DCHECK(c != NULL && c->nnever > 0, "a member's first dispatch reached a class counting none undispatched");
    c->nnever--;
    g_ix_never_n[f->at->share]--;
    ix_t_fix_up(c);
    flow_ix_site_sync(f->at);
}

/* The pager's two indexes over the written stubs on the written list with no sale or restore open on them,
   host-owed or not: SX_BYTES holds those whose bytes are here, for engine_reclaim_tail's first disk-tier move, and
   SX_CHAIN those the chain spill has not set aside, for its second; each answers the stub lowest in the order. Each
   has the order's index's shape over its population: each site's stubs in a leftist heap ordered by sx_first over
   (fitness key, turn, birth sequence), which is the order's ascending order inside one site since the optimism
   is non-decreasing in the key; each family's sites in a heap by their root's optimism, then the same fields,
   which is the ascending order inside one family since the family's coordinate is a common addend; and the
   families in heaps over families (the fam_* banner). A site's optimism moves with its code site's
   service (flow_code_charge re-files it); a member's key and turn with flow_ix_rekey's writers. The nodes are
   embedded, so no step allocates. */
#define SX_FLOW(n, k) ((Flow *)((char *)(n) - offsetof(Flow, ix_sx) - (size_t)sx_node(k) * sizeof(FlowIxNode)))

/* A node's share as a number, greater for the share kept in memory longer (flow_residency_cmp). */
static double sx_share(const FlowSite *st) { return (double)(FLOW_SHARES_N - 1 - (int)st->share); }

/* Index `k`'s node in a member: SX_SHED's populations and SX_BYTES's are disjoint, so they share the first. */
static int sx_node(int k) { return k == SX_SHED ? SX_BYTES : k; }

/* Whether `a` ranks strictly below `b` in the residency order, over a node's copy of the key: the share (`x`,
   sx_share), the optimism (`key`, for a member its fitness key, whose optimism is monotone in it), the fitness key,
   the greater turn, the younger member. */
static int sx_first(const FlowIxNode *a, const FlowIxNode *b) {
    if (a->x != b->x) return a->x < b->x;
    if (a->key != b->key) return a->key < b->key;
    if (a->ikey != b->ikey) return a->ikey < b->ikey;
    if (a->turn != b->turn) return a->turn > b->turn;
    return a->seq > b->seq;
}

/* Re-file a site in its family's heap of index `k` after its stubs or its code site's service moved, and the
   family in that index's heap over families after it. */
static void flow_sx_site_sync(FlowSite *st, int k) {
    FlowAcct *fam = st->fam;
    const FlowIxNode *was = fam->sx_sites[k];

    if (st->sx_bin[k]) { ix_unlink_by(&fam->sx_sites[k], &st->ix_sxb[k], sx_first); st->sx_bin[k] = 0; }
    if (st->sx_members[k]) {
        const FlowIxNode *r = st->sx_members[k];
        double x = site_key(st, r->ikey);

        ix_set(&st->ix_sxb[k], x, sx_share(st), r->ikey, r->turn, r->seq);
        ix_push_by(&fam->sx_sites[k], &st->ix_sxb[k], sx_first);
        st->sx_bin[k] = 1;
    }
    if (fam->sx_sites[k] != was || was == &st->ix_sxb[k]) fam_file(fam, FAM_SX + k);
}

/* Whether `f` is of index `k`'s population: a written stub on the written list, no sale or restore open on it,
   and its bytes here (SX_BYTES) or not set aside by the chain spill (SX_CHAIN). */
static int flow_sx_eligible(const Flow *f, int k) {
    return f->cold && f->sold != NULL && (f->rest_prev != NULL || g_rest_head == f) && f != g_sale_of &&
           f != g_restore_of &&
           (k == SX_BYTES ? f->sold->spill_key == 0 : k == SX_SHED ? f->sold->spill_key != 0 : !f->cx_wait.filed);
}

static void flow_sx_insert(Flow *f, int k) {
    double key;

    DCHECK(f != NULL && !f->sx_in[k] && flow_sx_eligible(f, k) && f->at != NULL && f->at->fam == f->family &&
               (k == SX_CHAIN || !f->sx_in[k == SX_SHED ? SX_BYTES : SX_SHED]),
           "a member entered one of the pager's indexes twice, or is not of its population, or stands at no site "
           "of its own family, or its first node is filed in the index it shares it with");
    key = flow_index_key(f);
    ix_set(&f->ix_sx[sx_node(k)], key, sx_share(f->at), key, flow_service_notch(f), f->ix_t.seq);
    ix_push_by(&f->at->sx_members[k], &f->ix_sx[sx_node(k)], sx_first);
    f->sx_in[k] = 1;
    g_sx_n[k]++;
    flow_sx_site_sync(f->at, k);
}

static void flow_sx_remove(Flow *f, int k) {
    DCHECK(f != NULL && f->sx_in[k] && f->at != NULL, "a member left one of the pager's indexes without standing in it");
    ix_unlink_by(&f->at->sx_members[k], &f->ix_sx[sx_node(k)], sx_first);
    f->sx_in[k] = 0;
    g_sx_n[k]--;
    flow_sx_site_sync(f->at, k);
}

static void flow_sx_rekey(Flow *f) {
    for (int k = 0; k < SX_N; k++) {
        if (!f->sx_in[k] || (f->ix_sx[sx_node(k)].ikey == flow_index_key(f) &&
                             f->ix_sx[sx_node(k)].turn == flow_service_notch(f)))
            continue;
        flow_sx_remove(f, k);
        flow_sx_insert(f, k);
    }
}

/* A stub leaves the pager's population (its restore begins, or it is released): out of both indexes, and its
   waiter unfiled. */
static void flow_sx_leave(Flow *f) {
    for (int k = 0; k < SX_N; k++)
        if (f->sx_in[k]) flow_sx_remove(f, k);
    if (f->cx_wait.filed) cow_chain_unwait(&f->cx_wait);
}

void flow_sold_spilled(Flow *f) {
    DCHECK(f != NULL && f->sx_in[SX_BYTES] && f->sold != NULL && f->sold->spill_key != 0,
           "a stub's bytes moved to the disk tier that the pager's index did not hold, or that did not move");
    flow_sx_remove(f, SX_BYTES);
    flow_sx_insert(f, SX_SHED);
}

/* The pager's asks' census (flow.h), and in a dev build the asks its oracles compared. */
static int64_t g_spick_asks, g_spick_reads, g_spick_fams, g_spick_standing_max, g_spick_oracle_asks;
static int64_t g_cpick_asks, g_cpick_slept, g_cpick_woken, g_cpick_oracle_asks;
int64_t flow_sold_pick_asks(void) { return g_spick_asks; }
int64_t flow_sold_pick_reads(void) { return g_spick_reads; }
int64_t flow_sold_pick_families(void) { return g_spick_fams; }
int64_t flow_sold_pick_standing_max(void) { return g_spick_standing_max; }
int64_t flow_sold_pick_oracle_asks(void) { return g_spick_oracle_asks; }
int64_t flow_chain_pick_asks(void) { return g_cpick_asks; }
int64_t flow_chain_pick_slept(void) { return g_cpick_slept; }
int64_t flow_chain_pick_woken(void) { return g_cpick_woken; }
int64_t flow_chain_pick_oracle_asks(void) { return g_cpick_oracle_asks; }

int flow_ranks_below(const Flow *a, const Flow *b) {
    FlowOrderKey ka, kb;

    DCHECK(a != NULL && b != NULL && a != b, "two members were compared in the order where one is absent or both "
                                            "are one member");
    ka = flow_order_key(a);
    kb = flow_order_key(b);
    return flow_residency_cmp(&ka, &kb) < 0;
}

static void sx_weigh(Flow *m, Flow **least, FlowOrderKey *lk, int64_t *reads) {
    FlowOrderKey key = flow_order_key(m);

    (*reads)++;
    if (!*least || flow_residency_cmp(&key, lk) < 0) { *least = m; *lk = key; }
}

/* The stub of index `k` lowest in family `n`. */
static Flow *sx_fam_least(FamNode *n, int k) {
    return SX_FLOW(SX_SITE(fam_of(n, FAM_SX + k)->sx_sites[k], k)->sx_members[k], k);
}

/* Index `k`'s stub lowest in the order other than `keep`: the lowest of each group's root family is its heap's
   root, or with `keep` there the next, which is a child of it in its site's heap, the root of a child of its site
   in the family's, or the lowest of a child of the family. */
static Flow *flow_sx_least(int k, const Flow *keep, int64_t *reads, int64_t *fams) {
    Flow *least = NULL;
    FlowOrderKey lk = { 0 };

    for (int g = 0; g < FG_N; g++) {
        FamNode *n = g_fam[FAM_SX + k][g];
        const FlowIxNode *top, *r;

        if (!n) continue;
        (*fams)++;
        top = fam_of(n, FAM_SX + k)->sx_sites[k]; r = SX_SITE(top, k)->sx_members[k];
        if (SX_FLOW(r, k) != keep) { sx_weigh(SX_FLOW(r, k), &least, &lk, reads); continue; }
        if (r->l) sx_weigh(SX_FLOW(r->l, k), &least, &lk, reads);
        if (r->r) sx_weigh(SX_FLOW(r->r, k), &least, &lk, reads);
        if (top->l) sx_weigh(SX_FLOW(SX_SITE(top->l, k)->sx_members[k], k), &least, &lk, reads);
        if (top->r) sx_weigh(SX_FLOW(SX_SITE(top->r, k)->sx_members[k], k), &least, &lk, reads);
        if (n->l) { (*fams)++; sx_weigh(sx_fam_least(n->l, k), &least, &lk, reads); }
        if (n->r) { (*fams)++; sx_weigh(sx_fam_least(n->r, k), &least, &lk, reads); }
    }
    return least;
}

#if APICLIENT_DEV
/* Index `k`'s answer against a walk of the written list in the order's own comparison over the stubs `ok`
   answers for, with every filing checked against the stub's mark and key: at every ask while the list is short,
   and past 256 stubs once per a quarter of its length in asks, so the walk costs each ask a constant amortized. */
static void flow_sx_oracle(int k, const Flow *keep, const Flow *least, bool (*ok)(const Flow *m)) {
    static int64_t asks[SX_N], due[SX_N];   /* the asks so far, and the one the next long walk is due at */
    Flow *walk = NULL;
    FlowOrderKey wk = { 0 };
    long n = 0;

    if (++asks[k] < due[k] && g_rest_n > 256) return;
    due[k] = asks[k] + g_rest_n / 4;
    if (k == SX_BYTES) g_spick_oracle_asks++; else if (k == SX_CHAIN) g_cpick_oracle_asks++;
    for (Flow *m = g_rest_head; m; m = m->rest_next) {
        FlowOrderKey key;

        DCHECK(m->sx_in[k] == flow_sx_eligible(m, k) &&
                   (!m->sx_in[k] || (m->ix_sx[sx_node(k)].ikey == flow_index_key(m) &&
                                     m->ix_sx[sx_node(k)].turn == flow_service_notch(m))),
               "a written stub's filing in one of the pager's indexes disagrees with its population mark, or its key "
               "or turn moved without flow_ix_rekey");
        DCHECK(!m->cx_wait.filed || !cow_chain_spillable(m->delta),
               "a written stub the chain index set aside stands on a loose segment — cow.c did not wake it when a "
               "segment of its chain became loose");
        n += m->sx_in[k];
        if (m == keep || !ok(m)) continue;
        key = flow_order_key(m);
        if (!walk || flow_residency_cmp(&key, &wk) < 0) { walk = m; wk = key; }
    }
    DCHECKF(walk == least && n == g_sx_n[k],
            "the pager's index %d answered the stub of birth sequence %llu where a walk of the written list answers "
            "%llu, or files %ld stubs against the walk's %ld", k,
            least ? (unsigned long long)least->ix_t.seq : 0ULL, walk ? (unsigned long long)walk->ix_t.seq : 0ULL,
            g_sx_n[k], n);
}
static bool sx_bytes_here(const Flow *m) { return m->sx_in[SX_BYTES]; }
static bool sx_bytes_out(const Flow *m) { return m->sx_in[SX_SHED]; }
static bool sx_chain_spillable(const Flow *m) {
    return m->cold && m->sold != NULL && m != g_sale_of && m != g_restore_of && cow_chain_spillable(m->delta);
}
#endif

Flow *flow_sold_least_resident(const Flow *keep) {
    Flow *least;

    DCHECK(g_sale_of == NULL, "the pager's disk-tier pick was asked inside a sale — the refusal edge is latched "
                              "while one runs");
    g_spick_asks++;
    if (g_rest_n > g_spick_standing_max) g_spick_standing_max = g_rest_n;
    least = flow_sx_least(SX_BYTES, keep, &g_spick_reads, &g_spick_fams);
#if APICLIENT_DEV
    flow_sx_oracle(SX_BYTES, keep, least, sx_bytes_here);
#endif
    return least;
}

/* A stub of the chain index's population was set aside at an ask (its chain held no loose segment) and a segment
   of its chain has since become loose: it is back in the index. */
void cow_chain_woken(CowWait *w) {
    Flow *f = (Flow *)((char *)w - offsetof(Flow, cx_wait));

    DCHECK(!f->sx_in[SX_CHAIN] && flow_sx_eligible(f, SX_CHAIN),
           "a waiter was woken whose stub stands in the chain index already, or is no written stub on the written "
           "list — flow_sx_leave unfiles it where it leaves");
    g_cpick_woken++;
    flow_sx_insert(f, SX_CHAIN);
}

Flow *flow_sold_shed_least(const Flow *keep) {
    Flow *least;
    int64_t reads = 0, fams = 0;

    DCHECK(g_sale_of == NULL, "the pager's shed pick was asked inside a sale — the refusal edge is latched while one "
                              "runs");
    least = flow_sx_least(SX_SHED, keep, &reads, &fams);
#if APICLIENT_DEV
    flow_sx_oracle(SX_SHED, keep, least, sx_bytes_out);
#endif
    return least;
}

Flow *flow_sold_chain_least(const Flow *keep) {
    Flow *least;
    int64_t reads = 0, fams = 0;

    DCHECK(g_sale_of == NULL, "the pager's chain pick was asked inside a sale — the refusal edge is latched while one "
                              "runs");
    g_cpick_asks++;
    for (;;) {
        least = flow_sx_least(SX_CHAIN, keep, &reads, &fams);
        if (least == NULL || cow_chain_spillable(least->delta)) break;
        flow_sx_remove(least, SX_CHAIN);
        cow_chain_wait(least->delta, &least->cx_wait);
        g_cpick_slept++;
    }
#if APICLIENT_DEV
    flow_sx_oracle(SX_CHAIN, keep, least, sx_chain_spillable);
#endif
    return least;
}

/* What one ask of the index answered: the maximum (`best`, `bw`) with the incumbent folded in, whether the
   incumbent was weighed, and the work: members weighed and queue entries taken. */
typedef struct {
    Flow *best;
    double bw;
    int seeded;
    int64_t weighed, entries;
} FlowIxAnswer;

/* Push a query entry: `n`'s key over the family coordinate `fc`, kept in `off` for the entries below it. */
static void ix_q_push(FlowIxNode **q, FlowIxNode *n, double fc, double x, double ikey, int64_t turn, FlowBirth seq,
                      unsigned char kind) {
    ix_set(n, fc + x, x, ikey, turn, seq);
    n->off = fc; n->kind = kind;
    ix_push(q, n);
}

/* A treap subtree as a query entry, bounded by its best class: its largest key, that key's least turn, and the
   oldest class at both. */
static void ix_q_push_tree(FlowIxNode **q, const FlowIxNode *parent, FlowIxTreap *n, const FlowSite *st) {
    FlowIxNode *e = &IX_TREAP_FLOW(n)->ix_qt;
    ix_q_push(q, e, parent->off, site_key(st, n->max), n->max, n->maxturn, n->floor, IX_Q_TREE);
    DCHECK(!ix_above(e, parent), "a treap subtree's bound in the order's index ranks above the entry it was opened "
                                 "from — a site's key or a parent's aggregates are stale against its treap");
}

/* A family as a query entry: its root site keyed at its coordinate, which bounds every member of the family and of
   every family below it in its heap. NULL is no family. */
static void ix_q_push_fam(FlowIxNode **q, const FlowIxNode *parent, FamNode *n, int k) {
    FlowIxNode *t, *e;
    FlowAcct *a;
    if (!n) return;
    a = fam_of(n, k); t = fam_top(a, k);
    e = k < FAM_NEVER ? &IX_SITE(t)->ix_q : &IX_NSITE(t)->ix_q;
    if (k < FAM_NEVER) ix_q_push(q, e, acct_family_coord(a), t->x, t->ikey, t->turn, t->seq, IX_Q_FAM);
    else ix_q_push(q, e, acct_family_coord(a), t->key, 0.0, 0, 0, IX_Q_FAM);
    DCHECK(!parent || !ix_above(e, parent), "a heap over families lost its order — a family's coordinate or its site "
                                            "heap's root moved without fam_refile or fam_file");
}

/* The runnable maximum of one share, best-first. `seed`, when given, is a live member and the incumbent: weighed first, it keeps
   the thread unless a member ranks strictly above it birth order aside (flow_order_unseats), so an entry bounded at
   or under it ends the ask. `exclude` is skipped. Since every entry's key is an upper bound in the order's own order
   on every member below it, and a member's own entry is its key exactly, the first member entry taken is the
   maximum of the members the ask admits. Pure: it writes only the queue nodes, which nothing reads outside one
   query. */
static FlowIxAnswer flow_ix_query(FlowShare share, const Flow *seed, const Flow *exclude) {
    FlowIxAnswer a = { NULL, 0.0, 0, 0, 0 };
    FlowIxNode *q = NULL, sk;
    double sw = 0.0;
    DCHECK(!(seed && exclude), "the runnable ask was given both an incumbent and a member to skip — the dispatch ask "
                               "seeds and the rival ask excludes, so a class needs at most one member passed over");
    DCHECK(!seed || seed->at->share == share, "the runnable ask of one share was seeded with a member of the other");
    if (seed && seed->ix_in) {
        FlowOrderKey o = flow_order_key(seed);
        sw = o.w; a.seeded = 1; a.weighed++;
        ix_set(&sk, o.w, o.x, o.ikey, o.turn, o.seq);
    }
    for (int g = 0; g < FG_N; g++) ix_q_push_fam(&q, NULL, g_fam[FAM_MAX + share][g], FAM_MAX + share);
    while (q) {
        FlowIxNode *e = q;
        if (a.seeded && !ix_above_level(e, &sk)) break;
        q = ix_meld(e->l, e->r);
        if (q) q->up = NULL;
        a.entries++;
        if (e->kind == IX_Q_SELF) {
            Flow *m = (Flow *)((char *)e - offsetof(Flow, ix_qs));
            FlowOrderKey o = flow_order_key(m);
            DCHECKF(e->key == o.w && e->x == o.x && e->ikey == o.ikey && e->turn == o.turn && e->seq == o.seq,
                    "the order's index keyed a member off its weight or turn (weight %.17g, index %.17g, key %.17g, "
                    "fresh key %.17g, turn %lld, fresh turn %lld) — the index and flow_order_key compose different "
                    "expressions, or a writer of the key's operands did not re-key",
                    o.w, e->key, e->ikey, o.ikey, (long long)e->turn, (long long)o.turn);
            a.best = m; a.bw = e->key;
            break;
        }
        if (e->kind == IX_Q_SITE || e->kind == IX_Q_FAM) {
            FlowSite *st = (FlowSite *)((char *)e - offsetof(FlowSite, ix_q));
            if (e->kind == IX_Q_FAM) {
                ix_q_push_fam(&q, e, st->fam->fam_n[FAM_MAX + share].l, FAM_MAX + share);
                ix_q_push_fam(&q, e, st->fam->fam_n[FAM_MAX + share].r, FAM_MAX + share);
            }
            DCHECK(st->ix_bin && st->ix_members != NULL && st->ix_b.key == site_key(st, st->ix_members->max) &&
                       st->ix_b.turn == st->ix_members->maxturn && st->ix_b.seq == st->ix_members->floor,
                   "a site in the order's index holds no member, or its key is not its optimism at its treap's "
                   "best class — flow_ix_site_sync files it from both, so a writer of either skipped the sync");
            ix_q_push_tree(&q, e, st->ix_members, st);
            for (int side = 0; side < 2; side++) {
                FlowIxNode *c = side ? st->ix_b.r : st->ix_b.l;
                FlowIxNode *ce;
                if (!c) continue;
                ce = &IX_SITE(c)->ix_q;
                ix_q_push(&q, ce, e->off, c->x, c->ikey, c->turn, c->seq, IX_Q_SITE);
                DCHECK(!ix_above(ce, e), "a site heap of the order's index lost its order — a child site ranks "
                                         "above its parent");
            }
        } else {
            Flow *r = (Flow *)((char *)e - offsetof(Flow, ix_qt)), *m = r;
            FlowSite *st = r->at;
            /* The class through its oldest member that is neither the seed nor the excluded one. */
            if (m == seed || m == exclude) {
                FlowIxNode *top = r->ix_t.cls, *l = top->l, *rt = top->r;
                FlowIxNode *n2 = !l ? rt : !rt ? l : (ix_above(l, rt) ? l : rt);
                m = n2 ? IX_CLASS_FLOW(n2) : NULL;
            }
            if (m) {
                FlowIxNode *se = &m->ix_qs;
                ix_q_push(&q, se, e->off, site_key(st, r->ix_t.key), r->ix_t.key, r->ix_t.notch, m->ix_t.seq,
                          IX_Q_SELF);
                a.weighed++;
                DCHECK(!ix_above(se, e), "a class's own key in the order's index ranks above its subtree's bound — "
                                         "a treap aggregate is stale");
            }
            if (r->ix_t.l) ix_q_push_tree(&q, e, r->ix_t.l, st);
            if (r->ix_t.r) ix_q_push_tree(&q, e, r->ix_t.r, st);
        }
    }
    if (a.seeded && !a.best) { a.best = (Flow *)seed; a.bw = sw; }
    return a;
}

/* Whether a never-dispatched member of `share` weighs exactly `bw`, the weight of the answer an ask just returned, so no
   never-dispatched member weighs more: the plateau and starvation rows' question (flow_count_plateau). Asked of the
   never-dispatched heaps and `nmax`, best-first by weight alone, so the first member entry taken is the heaviest
   never-dispatched member. Its work is the index's, counted into `entries`. */
static int flow_ix_never_at(FlowShare share, double bw, int64_t *entries) {
    FlowIxNode *q = NULL;
    for (int g = 0; g < FG_N; g++) ix_q_push_fam(&q, NULL, g_fam[FAM_NEVER + share][g], FAM_NEVER + share);
    while (q) {
        FlowIxNode *e = q;
        if (e->key < bw) return 0;
        q = ix_meld(e->l, e->r);
        if (q) q->up = NULL;
        (*entries)++;
        if (e->kind == IX_Q_SELF) {
            Flow *m = (Flow *)((char *)e - offsetof(Flow, ix_qs));
            DCHECKF(e->key == flow_weight(m) && e->key <= bw,
                    "the order's index keyed a never-dispatched member off its weight (weight %.17g, index %.17g), "
                    "or one outweighs the answer it was asked against (%.17g)", flow_weight(m), e->key, bw);
            return e->key == bw;
        }
        if (e->kind == IX_Q_SITE || e->kind == IX_Q_FAM) {
            FlowSite *st = (FlowSite *)((char *)e - offsetof(FlowSite, ix_q));
            FlowIxTreap *t = st->ix_members;
            if (e->kind == IX_Q_FAM) {
                ix_q_push_fam(&q, e, st->fam->fam_n[FAM_NEVER + share].l, FAM_NEVER + share);
                ix_q_push_fam(&q, e, st->fam->fam_n[FAM_NEVER + share].r, FAM_NEVER + share);
            }
            DCHECK(st->ix_bnin && t != NULL && t->nmax > -INFINITY && st->ix_bn.key == site_key(st, t->nmax),
                   "a site in the order's never-dispatched heap holds no never-dispatched member, or its key is not "
                   "its optimism at its treap's `nmax` — flow_ix_site_sync files it from both");
            ix_q_push(&q, &IX_TREAP_FLOW(t)->ix_qt, e->off, site_key(st, t->nmax), 0.0, 0, 0, IX_Q_TREE);
            if (st->ix_bn.l) ix_q_push(&q, &IX_NSITE(st->ix_bn.l)->ix_q, e->off, st->ix_bn.l->key, 0.0, 0, 0,
                                       IX_Q_SITE);
            if (st->ix_bn.r) ix_q_push(&q, &IX_NSITE(st->ix_bn.r)->ix_q, e->off, st->ix_bn.r->key, 0.0, 0, 0,
                                       IX_Q_SITE);
        } else {
            Flow *r = (Flow *)((char *)e - offsetof(Flow, ix_qt));
            FlowSite *st = r->at;
            FlowIxTreap *c[2] = { r->ix_t.l, r->ix_t.r };
            if (r->ix_t.nnever > 0) {
                Flow *m = IX_CLASS_FLOW(r->ix_t.cls);
                ix_q_push(&q, &m->ix_qs, e->off, site_key(st, r->ix_t.key), 0.0, 0, 0, IX_Q_SELF);
            }
            for (int i = 0; i < 2; i++)
                if (c[i] && c[i]->nmax > -INFINITY)
                    ix_q_push(&q, &IX_TREAP_FLOW(c[i])->ix_qt, e->off, site_key(st, c[i]->nmax), 0.0, 0, 0, IX_Q_TREE);
        }
    }
    return 0;
}

#define IX_MSITE(n) ((FlowSite *)((char *)(n) - offsetof(FlowSite, ix_bm)))

/* Push a tail-query entry: the max query's nodes, keyed on the negated lower bound `lb`, so the heap pops the
   smallest bound first. */
static void ix_mq_push(FlowIxNode **q, FlowIxNode *n, double lb, FlowBirth seq, unsigned char kind) {
    ix_set(n, -lb, -lb, -lb, 0, seq);
    n->off = 0.0; n->kind = kind;
    ix_push(q, n);
}

/* A treap subtree as a tail entry, bounded below by its smallest resident key at its family's coordinate; a
   subtree of written stubs alone holds nothing the pager sells and is not entered. */
static void ix_mq_push_tree(FlowIxNode **q, const FlowIxNode *parent, FlowIxTreap *n, const FlowSite *st) {
    FlowIxNode *e = &IX_TREAP_FLOW(n)->ix_qt;
    if (n->min == INFINITY) return;
    ix_mq_push(q, e, acct_family_coord(IX_TREAP_FLOW(n)->family) + site_key(st, n->min), 0, IX_Q_TREE);
    DCHECK(!ix_above(e, parent), "a treap subtree's lower bound in the order's tail query ranks below the entry it "
                                 "was opened from — a site's tail key or a parent's `min` is stale against its "
                                 "treap");
}

/* A family as a tail entry, as ix_q_push_fam's: its site of least smallest resident key, at its coordinate. A family
   whose every indexed member is a written stub stands in no tail heap. */
static void ix_mq_push_fam(FlowIxNode **q, const FlowIxNode *parent, FamNode *n, int k) {
    FlowIxNode *t, *e;
    if (!n) return;
    t = fam_top(fam_of(n, k), k); e = &IX_MSITE(t)->ix_q;
    ix_mq_push(q, e, acct_family_coord(fam_of(n, k)) - t->key, 0, IX_Q_FAM);
    DCHECK(!parent || !ix_above(e, parent), "the tail heap over families lost its order — a family's coordinate or "
                                            "its tail heap's root moved without fam_refile or fam_file");
}

/* The indexed resident minimum of one share: its lowest-weight resident member not host-owed, `exclude` skipped, best-first
   over lower bounds (a written stub is sold already, so its class is not entered).
   Every entry's key bounds every member below it from below, in flow_order_key's composition over operands no
   larger than any member's (rounding to nearest is monotone in each), and a member's own entry is its weight
   exactly, so the first member entry taken is the minimum. The pager's tail (flow_worst); `entries` counts the
   queue entries taken. Pure: it writes only the queue nodes, which no other query holds at once. */
static Flow *flow_ix_tail(FlowShare share, const Flow *exclude, int64_t *entries, int64_t *weighed) {
    FlowIxNode *q = NULL;
    for (int g = 0; g < FG_N; g++) ix_mq_push_fam(&q, NULL, g_fam[FAM_TAIL + share][g], FAM_TAIL + share);
    while (q) {
        FlowIxNode *e = q;
        q = ix_meld(e->l, e->r);
        if (q) q->up = NULL;
        (*entries)++;
        if (e->kind == IX_Q_SELF) {
            Flow *m = (Flow *)((char *)e - offsetof(Flow, ix_qs));
            DCHECKF(-e->key == flow_weight(m),
                    "the order's tail query keyed a member off its weight (weight %.17g, index %.17g) — the index "
                    "and flow_order_key compose different expressions, or a writer of the key's operands did not "
                    "re-key", flow_weight(m), -e->key);
            return m;
        }
        if (e->kind == IX_Q_SITE || e->kind == IX_Q_FAM) {
            FlowSite *br = (FlowSite *)((char *)e - offsetof(FlowSite, ix_q));
            FlowIxTreap *t = br->ix_members;
            FlowAcct *f = br->fam;
            if (e->kind == IX_Q_FAM) {
                ix_mq_push_fam(&q, e, f->fam_n[FAM_TAIL + share].l, FAM_TAIL + share);
                ix_mq_push_fam(&q, e, f->fam_n[FAM_TAIL + share].r, FAM_TAIL + share);
            }
            DCHECK(br->ix_bmin && t != NULL && t->min < INFINITY && br->ix_bm.key == -site_key(br, t->min),
                   "a site in the order's tail heap holds no resident member, or its key is not its negated optimism "
                   "at its treap's `min` — flow_ix_site_sync files it from both");
            ix_mq_push_tree(&q, e, t, br);
            for (int side = 0; side < 2; side++) {
                FlowIxNode *c = side ? br->ix_bm.r : br->ix_bm.l;
                FlowIxNode *ce;
                if (!c) continue;
                ce = &IX_MSITE(c)->ix_q;
                ix_mq_push(&q, ce, acct_family_coord(f) - c->key, 0, IX_Q_SITE);
                DCHECK(!ix_above(ce, e), "a tail heap of the order's index lost its order — a child site's least "
                                         "member ranks below its parent's");
            }
        } else {
            Flow *r = (Flow *)((char *)e - offsetof(Flow, ix_qt)), *m = r->ix_t.exempt ? NULL : r;
            /* The class through its oldest member that is not the excluded one; a class of written stubs only
               through its subtrees. */
            if (m && m == exclude) {
                FlowIxNode *top = r->ix_t.cls, *l = top->l, *rt = top->r;
                FlowIxNode *n2 = !l ? rt : !rt ? l : (ix_above(l, rt) ? l : rt);
                m = n2 ? IX_CLASS_FLOW(n2) : NULL;
            }
            if (m) {
                ix_mq_push(&q, &m->ix_qs, acct_family_coord(r->family) + site_key(r->at, r->ix_t.key), m->ix_t.seq,
                           IX_Q_SELF);
                (*weighed)++;
                DCHECK(!ix_above(&m->ix_qs, e), "a class's own weight in the order's tail query ranks below its "
                                                "subtree's bound — a treap `min` is stale");
            }
            if (r->ix_t.l) ix_mq_push_tree(&q, e, r->ix_t.l, r->at);
            if (r->ix_t.r) ix_mq_push_tree(&q, e, r->ix_t.r, r->at);
        }
    }
    return NULL;
}

/* The resident member lowest in the residency order but `exclude`, indexed and host-owed alike, with the work it
   took: the last share's first (flow_residency_cmp). A restoring stub on the host-owed list is no sale's. */
static Flow *flow_tail_of(const Flow *exclude, int64_t *entries, int64_t *weighed) {
    for (int i = FLOW_SHARES_N; i-- > 0;) {
        Flow *tail = flow_ix_tail((FlowShare)i, exclude, entries, weighed);
        double tw = tail ? flow_weight(tail) : 0.0;

        for (Flow *o = g_owed_head; o; o = o->owed_next) {
            double w;
            if (o == exclude || o->at->share != (FlowShare)i || flow_sale_exempt(o)) continue;
            w = flow_weight(o); (*weighed)++;
            if (!tail || w < tw) { tail = o; tw = w; }
        }
        if (tail) return tail;
    }
    return NULL;
}

/* The silence at which a flow is guaranteed to rank below any never-run sibling: the crossing the never-starved
   guarantee claims, computed from the flow's own reward rather than a fixed threshold that would fire falsely on a
   very productive flow. Compared against the family's work, the aging the weight carries.
   Derived from flow_weight, and redone whenever the formula moves. An unrun member (all its terms at zero, as
   flow_pick_walk's `unrun` tests) weighs its reward plus 1.0, at least 1.0, whatever its fitness, so the pick's
   maximum is at least 1.0. For the picked flow, with `x` its optimism (in [0, 1] at any fitness, site_optimism), `A`
   its silence notch in quanta and `Q` the price of one quantum (FLOW_AGE_QUANTUM): `val + x − A*Q >= 1`, and
   `x <= 1` forces `A*Q <= val`, so `A <= val / Q`, and since `A` is a floor of `fam_work / S` with `S` the
   cooperative quantum, `fam_work < val * FLOW_SILENCE_WORK + S`. `+ S` is the width of the aging's own step, below
   which no bound can resolve.
   It catches an edit, not a state: a clamped or capped aging term, an optimism term without a ceiling of 1 (a
   fitness added to it rather than weighting its service), a reward that grows with the work it is weighed against,
   or an optimism term keyed on something a never-run flow does not stand at zero of, each the shape a fix for a
   thrashing scheduler takes. `static inline` so release, where the DCHECK's condition is unevaluated, does not
   warn. */
static inline int64_t flow_silence_us_to_sink(const Flow *f, double floor) {
    /* The reward is the one flow_queue_weight reads, the family's, the account the silence on the other side is
       charged to; read off the flow, the bound would be on a quantity the weight does not contain. `floor` is the
       untouched member's optimism, 1.0 unless it is a drive of code explored elsewhere or rests on a priced decision;
       the derivation's `>= 1` becomes `>= floor`, which loosens the bound by `1 - floor`, under one point. */
    return (int64_t)((acct_family_val(f) + (1.0 - floor)) * (double)FLOW_SILENCE_WORK) + FLOW_SERVICE_WORK;
}


/* Published because it is flow_pick's own filter, the one place a member is kept out of the runnable order, and
   engine.c's yield decision asks the same question of the incumbent; a second spelling there would drift the day a
   second site learns to mark. */
int flow_host_owed(const Flow *f) { return f->owed; }

/* The members out of the order's index because they are host-owed (`g_owed_head`), linked so a wake reads the marked
   members and not the frontier. A member is on this list exactly when flow_host_owed says so. */
static void flow_owed_link(Flow *f) {
    f->owed_prev = NULL; f->owed_next = g_owed_head;
    if (g_owed_head) g_owed_head->owed_prev = f;
    g_owed_head = f;
}

static void flow_owed_unlink(Flow *f) {
    DCHECK(f->owed_prev != NULL || g_owed_head == f,
           "a member left the host-owed list without standing on it — a member is out of the order's index exactly "
           "while it is host-owed, so it is either indexed or on this list");
    if (f->owed_prev) f->owed_prev->owed_next = f->owed_next;
    else g_owed_head = f->owed_next;
    if (f->owed_next) f->owed_next->owed_prev = f->owed_prev;
    f->owed_prev = f->owed_next = NULL;
}

int flow_host_owed_count(void) {
    int n = 0;
    for (int i = 0; i < g_flows_n; i++) if (flow_host_owed(FLOW_AT(i))) n++;
    return n;
}

void flow_set_host_owed(Flow *f) {
    DCHECK(f != NULL, "a host-owed report arrived with no flow — the scheduler marks the flow it just stepped, "
                      "so this is a report about nobody, and the flow that made it is picked again immediately");
    /* A flow cannot report host-owed twice with no host event in between. A marked flow is out of the pick
       (flow_pick skips it as a candidate and refuses it as the seed), so it can be stepped again only if something
       cleared its mark, and the clears are the host's own events. A clear at the top of every slice would be wrong:
       a slice that ended because its work quantum was spent hands the thread to a host with nothing to answer, so a
       frontier that is wholly blocked would be re-admitted before the sweep reached its end, and the stall would be
       unreachable while the engine swapped deltas without finishing anything. */
    DCHECK(!flow_host_owed(f),
           "a flow reported host-owed again with no host event in between — a marked flow is out of the pick, so its "
           "mark was cleared by something that cannot have answered it");
    /* Out of the order's index, which holds the runnable members, and onto the list a clear re-admits from. */
    flow_ix_remove(f);
    flow_owed_link(f);
    f->owed = 1;
    /* And the ranking changed: the value yield fires "the moment a parked flow outranks", and the WFQ's answer is
       the best eligible flow, so the eligible set is a term of that answer. A mark takes a member out of the pick
       and a clear puts one back. The preempt hook caches its rival on this generation, and the value-yield
       assertion in engine.c's preempt_hook snapshots it to tell "the set changed" from "nothing changed". Raised
       through the existing generation, the one sentence that means the running flow's claim may have changed,
       rather than a second sentinel beside it. */
    frontier_rank_changed();
}

/* THE HOST ANSWERED THIS FLOW — see flow.h for why the clear is per flow and per EVENT. */
void flow_clear_host_owed(Flow *f) {
    DCHECK(f != NULL, "a host event cleared the mark of no flow at all");
    /* A clear reaches marked and unmarked members alike (the host answers whoever it reaches), and only a marked one
       comes back into the order's index. A stub is on neither list: its clear makes it pickable, in its
       stub class. A restoring stub rests on the host-owed list as a resident member does. */
    int was_owed = flow_host_owed(f) && (!f->cold || f->restore != NULL);
    int stub_owed = flow_host_owed(f) && f->cold && f->restore == NULL && f != g_sale_of;
    if (was_owed) flow_owed_unlink(f);
    if (stub_owed && f->holds) flow_holds_drop(f);
    f->owed = 0;
    if (was_owed || stub_owed) flow_ix_insert(f);
    /* And this direction needs it as much: a clear makes eligible a flow the scheduler's last pick could not
       consider, and the pick and the preempt hook do not run at the same instant. A clear landing during the picked
       flow's first step (flow_deliver_one_reply settles the shared document-script slot for every flow waiting on
       one address) would hand the hook a rival the pick was never shown, with the generation, both notches and the
       reward unchanged: the pick and the hook answering one state two ways, which the value-yield assertion
       catches. */
    frontier_rank_changed();
}

/* Does `f`'s register hold one of `recs`? A record is a JS object shared by the registers that name it, so
   identity is the question; the registers are the scheduler's, read from outside any flow's delta (pending.h). */
static int flow_register_holds(const Flow *f, const PendRecs *recs) {
    int hit = 0, m = pending_count(f->pending);

    for (int i = 0; i < m && !hit; i++) {
        JSValue e = pending_entry(f->pending, i);

        for (int k = 0; k < recs->n && !hit; k++) {
            if (JS_VALUE_GET_PTR(e) != JS_VALUE_GET_PTR(pend_recs_at(recs, k))) continue;
            DCHECK(pending_get_int(e, PEND_HAVE_VALUE) || pending_entry_declined(e),
                   "a host-owed member was woken by a record that carries neither an answer nor a refusal — the "
                   "wake is the write's own edge, so the record must already hold what it delivers");
            hit = 1;
        }
        JS_FreeValue(pending_ctx(), e);
    }
    return hit;
}

/* Does `f`'s written bytes read one of `recs` back as itself? A record something outside the stub names (a
   streamed body's waiting park, which its source lists) is one its sale's settle kept (JS_FlowGraphSettle), and
   no stand-in copies it, so it is asked of the bytes. */
static int flow_sold_names(const Flow *f, const PendRecs *recs) {
    for (int k = 0; k < recs->n; k++) {
        JSValueConst rec = pend_recs_at(recs, k);
        if (!JS_FlowGraphNames(f->sold->g, rec)) continue;
        DCHECK(pending_get_int(rec, PEND_HAVE_VALUE) || pending_entry_declined(rec),
               "a written stub was woken by a record its bytes name that carries neither an answer nor a refusal");
        return 1;
    }
    return 0;
}

#if APICLIENT_DEV
/* Whether `m` is a stub at rest whose register holds, or whose bytes name, one of `recs`. */
static bool flow_stub_rests_on(const Flow *m, const PendRecs *recs)
{
    return m->owed && m->cold && m->restore == NULL &&
           (flow_register_holds(m, recs) || (m->sold && flow_sold_names(m, recs)));
}
#endif

void flow_wake_owed_holding(const PendRecs *recs) {
    Flow *m = g_owed_head, *next;
    int woke = 0;

    DCHECK(recs != NULL && recs->n > 0, "a wake named no record — the writers call it only after writing at least one");
    for (; m; m = next) {
        next = m->owed_next;
        if (!flow_register_holds(m, recs)) continue;
        flow_owed_unlink(m);
        m->owed = 0;
        flow_ix_insert(m);
        woke++;
    }
    /* And the stubs that kept their mark: a stub's register is its stand-ins (pending_stand_ins), keyed
       under their pairs, so a fill or a refusal writes them as it writes every resident record; a record named
       outside the stub is its bytes' own (flow_sold_names), which the write answers in place. Both are filed in
       the record index at the sale's end, so the stubs are read off it by the records written. A woken stub
       stays on the written list and enters the order's index in its stub class; its restore moves each
       stand-in's answer onto the register it reads back (pending_restore). */
    DCHECK(g_sale_of == NULL, "a wake ran inside a sale — the sold member is filed in the record index only as its "
                              "sale ends, so its wake would be lost");
#if APICLIENT_DEV
    /* The index's answer against a walk of every member, at a sampled cadence (flow_pick's): the stubs the
       walk would wake, counted before the index wakes any. */
    static int64_t wakes;
    long want = -1;
    if (g_cold_n <= 256 || (++wakes & 15) == 0) {
        want = 0;
        for (int i = 0; i < g_flows_n; i++) want += flow_stub_rests_on(FLOW_AT(i), recs);
    }
#endif
    {
        Paged hit = PAGED_INIT(Flow *, calloc);
        int nh = 0;

        for (int k = 0; k < recs->n && g_holds.cap; k++) {
            JSValueConst rec = pend_recs_at(recs, k);
            const void *p;

            if (!JS_IsObject(rec)) continue;
            p = JS_VALUE_GET_PTR(rec);
            for (FlowHold *h = *FlowHoldBuckets_at(&g_holds, hold_slot(p, g_holds.cap)); h; h = h->next) {
                if (h->rec != p || !h->f->owed) continue;
                DCHECK(pending_get_int(rec, PEND_HAVE_VALUE) || pending_entry_declined(rec),
                       "a written stub was woken by a record that carries neither an answer nor a refusal");
                CHECK(paged_grow(&hit, (size_t)nh + 1), "flow: OOM listing the written stubs a wake reaches");
                h->f->owed = 0;   /* once per stub, however many of its records the wake names */
                *(Flow **)paged_at(&hit, (size_t)nh++) = h->f;
            }
        }
        for (int i = 0; i < nh; i++) {
            m = *(Flow **)paged_at(&hit, (size_t)i);
            DCHECK(m->cold && m->restore == NULL && !m->ix_in,
                   "the record index woke a member that is no stub at rest, or one already in the order's index");
            flow_holds_drop(m);
            flow_ix_insert(m);
            woke++;
        }
        paged_free(&hit);
#if APICLIENT_DEV
        if (want >= 0) {
            long left = 0;
            for (int i = 0; i < g_flows_n; i++) left += flow_stub_rests_on(FLOW_AT(i), recs);
            DCHECKF(nh == want && left == 0,
                    "the record index woke %d stub(s) where a walk of every member wakes %ld, and %ld "
                    "it names stay host-owed — a stub's register or bytes changed after it was filed, or a "
                    "transition filed or dropped it against its mark", nh, want, left);
        }
#endif
    }
    /* A re-admission changes the eligible set, the ranking change the preempt hook's rival cache keys on. */
    if (woke) frontier_rank_changed();
}

/* Held members (flow.h): out of the index for good and on no list, so neither a host event nor the pager reaches
   them; flow_ix_check and the pager's tail check skip them. */
static int g_held_n;

void flow_set_held(Flow *f) {
    DCHECK(f != NULL && f->ix_in && !f->held && !f->assembling && !flow_host_owed(f) && f != g_running,
           "a member was held that is not an indexed, assembled, runnable member — a snapshot is held the moment its "
           "assembly ends and never stepped");
    flow_ix_remove(f);
    f->held = 1;
    g_held_n++;
    /* The eligible set lost a member, which is a term of the pick's answer (flow_set_host_owed says why). */
    frontier_rank_changed();
}

int flow_held(const Flow *f) { return f->held; }

int flow_held_count(void) { return g_held_n; }

/* The image a member owes the host (@PERWORLD); flow.h says what the mark means and why it is a flag where the
 * host-owed mark is a generation. Neither setter nor clearer raises `frontier_rank_changed`, unlike the pair above:
 * a host-owed mark takes a member out of the eligible set, so the WFQ's answer changes when one is laid or lifted,
 * while this mark is not in the eligible set, flow_weight or flow_pick's filter, and a member owing an image is
 * picked exactly when it would have been without one. Raising the generation here would tell the preempt hook and
 * the value-yield assertion that the ranking moved when it did not. */
void flow_set_paint_owed(Flow *f) {
    /* The mark is laid on two roads (this entry's call sites) and a NULL means a different thing on each, so the
       message names both. */
    DCHECK(f != NULL, "an image was asked of no flow — paint_mark_standing_members walks the frontier's own members "
                      "and flow_new marks the flow it just allocated");
    f->paint_owed = 1;
}

void flow_clear_paint_owed(Flow *f) {
    DCHECK(f != NULL, "an image ask was discharged against no flow at all");
    /* A discharge never asked for is the scheduler handing the host a turn nobody bought. Every caller is inside
       engine_sched_slice and clears the mark it has just tested, so an unmarked flow here is that test and this
       clear having come apart, at the cost of a yield per pick for the rest of the session. The two sites are the
       two closing edges of a turn: the FLOW_STEP_DONE arm, which buys a return so a member's last world can be
       rendered before flow_finish unapplies it, and the slice-end yield, which hands the host that member
       standing. A mark is spent by whichever comes first, so there is at most one image per ask. */
    DCHECK(f->paint_owed,
           "an image ask was discharged on a member that owed none — every discharge tests the mark it clears, so "
           "this route never took the ask");
    f->paint_owed = 0;
}

void flow_paint_every_world(void) {
    g_paint_every_world = 1;
}

int flow_paint_owed(const Flow *f) {
    DCHECK(f != NULL, "whether a member owes the host an image was asked of no member");
    return f->paint_owed;
}

/* What asking the order costs; solver/flow.h's FLOW_SCANS says why the entries are counted apart, why the quantity
   is a count and not a clock, and why nothing may read these. Lifetime, never reset, and `long` because they are
   compared against `steps` and `forks`. */
static long g_scan_runs[FLOW_SCAN_N];
static int64_t g_scan_weights[FLOW_SCAN_N];   /* per member per scan — see FlowKeyChecks in flow.h */
/* And what the one assertion in that walk did with those weights; solver/flow.h states the partition, the kind, why
   the four are read through one call, and why all four at zero beside a nonzero scan row is a build that makes no
   check. Raised only in flow_pick_walk's dev block; the storage and accessor are unconditional because solver/result.c
   publishes them in every build. */
static FlowKeyChecks g_key_checks;
FlowKeyChecks flow_key_checks(void) { return g_key_checks; }
#if APICLIENT_DEV
static int64_t key_checks_total(void) {
    return g_key_checks.armed + g_key_checks.stale_gen + g_key_checks.first_seen + g_key_checks.running;
}
#endif
long flow_scan_runs(FlowScan s) {
    DCHECK((unsigned)s < (unsigned)FLOW_SCAN_N,
           "an order-scan count was asked for an entry not in solver/flow.h's FLOW_SCANS list");
    return g_scan_runs[s];
}
int64_t flow_scan_weights(FlowScan s) {
    DCHECK((unsigned)s < (unsigned)FLOW_SCAN_N,
           "an order-scan weight count was asked for an entry not in solver/flow.h's FLOW_SCANS list");
    return g_scan_weights[s];
}

/* The order asked by walking every member: the one question the index does not hold, flow_best (every member,
   host-owed or not, for the census). The runnable maximum, asked per dispatch, per preempt-hook rescan and per
   host report, is flow_pick's over the index, and the pager's tail is flow_worst's over the index read the other
   way, with the same comparator, so the pager has no ranking of its own. This walk is over both shares, so its answer
   is the heaviest member and not the next one dispatched (flow_share_dispatch says which share that is of). */
static Flow *flow_pick_walk(FlowScan why) {
    Flow *best = NULL; double bw = 0.0;
    /* The scan is counted here, not at its return, so every exit counts, including one added later. A CHECK
       rather than a DCHECK, for solver/cold.c's reason at its histogram: the increment is a write in every build,
       so a dev-only guard would vanish exactly where the store happens. */
    CHECK((unsigned)why < (unsigned)FLOW_SCAN_N,
          "engine: the order was asked through a scan entry not in solver/flow.h's list — the value is written only "
          "from that enum at a flow_pick call site, so this is a cast or an uninitialised read");
    g_scan_runs[why]++;
    /* The best member carrying the full bonus and no aging, every non-reward term of flow_weight at zero read
       through the weight's own functions: its weight is its reward + 1.0, at least 1.0, the premise of the two
       guards after the loop. The population empties once every family has burned one cooperative quantum
       (`fam_work` then exceeds FLOW_SERVICE_WORK for good), and an unplaced account refills it, so the guards are
       live while an arrival stands; the residual after them says what that leaves unasked. */
    const Flow *unrun = NULL;
    double unrun_w = 0.0;
#if APICLIENT_DEV
    /* The two sides of the identity that makes the arming count a measurement rather than a sum of its own
       summands, snapshotted here and compared where the loop ends (solver/flow.h's FlowKeyChecks). */
    int64_t kc_before = key_checks_total(), sw_before = g_scan_weights[why];
#endif
    for (int i = 0; i < g_flows_n; i++) {
        double w;
        /* The registry handle, checked over every member of every scan (flow.h's `reg_i`), since the loop holds `i`
           and the pointer, before the exclusion's `continue`. */
        DCHECK(FLOW_AT(i)->reg_i == i,
               "a flow's registry handle names a slot the registry does not hold it at — the frontier gains a "
               "member on exactly one line and loses one on exactly one line, so the two writers of this "
               "relation have come apart, and flow_remove will swap-remove at the handle's slot and drop "
               "whichever member is standing there");
        /* A held member is out of the order for good (flow_set_held): a front no dispatch can reach is not the
           order's front. A stub is out of this walk while it is cold (flow_sale_begin). */
        if (FLOW_AT(i)->held || FLOW_AT(i)->cold) continue;
        /* Counted where the weight is taken, so the count is what the scan cost. */
        w = flow_weight(FLOW_AT(i)); g_scan_weights[why]++;
        /* And the precondition of every sub-linear order, asked of every member: engine.c's preempt hook holds it
           over the one rival it caches, and its retirement clause says an index "will hold it at its own update
           site rather than at one cached rival". Between two frontier generations only a non-running member's
           family half may move, so its member half and its turn must stand still. Every writer of that half's quantities raises the generation:
           flow_observe_replay, flow_observe_survival and flow_observe_rung (distance),
           and flow_credit_emit through frontier_vt_serve (the emission
           that zeroes every turn). flow_age_running raises none and charges only the running flow, so the running
           flow is exempt; because the exemption is evaluated at the scan and `m == g_running` is false once
           flow_switch_out clears it, flow_age_running maintains the charged member's stamps itself: between two
           dispatches the turn moves for at most one member of the frontier.
           It raises no scan counter (flow.h's FLOW_SCANS counts only the scan's own flow_weight). Dev-only in check
           and stamp, for solver/flow.h's reason: a second evaluation of the member half and its remainder per member
           per scan is affordable in the build that checks and would change the run in the build that does not. */
#if APICLIENT_DEV
        {
            Flow *m = FLOW_AT(i);
            double ik = flow_index_key(m);
            int64_t mt = flow_service_notch(m);
            /* Which arm of the disjunction this member took, decided once and read by both the count and the
               check, so the exemptions are not spelled twice; `kind != &g_key_checks.armed` is the predicate. The
               count scores this check's prediction that it never fires: a predicted absence is satisfied equally by
               an invariant that holds and a walk that compared nothing, and `armed` is the comparisons made (see
               solver/flow.h). The selector is `int64_t *`, the counters' width: it is the one writer of all four
               rows, and a narrower pointer type is a compile error rather than a silent truncation. */
            int64_t *kind = m == g_running   ? &g_key_checks.running
                       : !m->key_stamped     ? &g_key_checks.first_seen
                       : m->key_gen != g_gen ? &g_key_checks.stale_gen
                       :                       &g_key_checks.armed;
            (*kind)++;
            DCHECKF(kind != &g_key_checks.armed
                        || (mt == m->turn_last && ik == m->ikey_last),
                    "a non-running member changed its own half of the WFQ's order at generation %u with no "
                    "generation bump — only the family's common half may move between generations, so a writer of "
                    "the distance or own silence skipped its bump (turn %lld -> %lld, member half %.17g -> %.17g)",
                    g_gen, (long long)m->turn_last, (long long)mt, m->ikey_last, ik);
            m->key_gen = g_gen; m->key_stamped = 1; m->turn_last = mt;
            m->ikey_last = ik;
        }
#endif
        if (FLOW_AT(i)->at->code->served == 0 && flow_family_notch(FLOW_AT(i)) == 0 && (!unrun || w > unrun_w)) {
            unrun = FLOW_AT(i); unrun_w = w;
        }
        if (!best || w > bw || (w == bw && flow_order_above(FLOW_AT(i), best))) {
            best = FLOW_AT(i); bw = w;
        }
    }
#if APICLIENT_DEV
    /* The partition against the counter it partitions, both deltas in one hand. The four buckets are raised on the
       statement after `g_scan_weights[why]++` with no branch between, so over one loop their total moves by what
       that counter moved; two statements maintain them, so this is a check. It catches a `continue` introduced
       between the weighing and the block, after which the arming count would describe a subset of the frontier
       the order walked. */
    DCHECKF(key_checks_total() - kc_before == g_scan_weights[why] - sw_before,
            "the member-key check ran on a different set of members than this scan weighed — the four buckets "
            "are raised on the statement after the scan's own weight counter with nothing between them, so "
            "over one loop the two deltas are the same number by adjacency. A difference is a branch that has "
            "been introduced between them, and `keyArmedLifetime` is then a count over a subset of the "
            "frontier the order walked while reading as a count over all of it. This scan weighed %lld "
            "member(s) and the check classified %lld",
            /* Cast, because int64_t is `long` natively and `long long` on wasm32, so no one specifier is right on
               both; this file's idiom for a 64-bit operand. */
            (long long)(g_scan_weights[why] - sw_before), (long long)(key_checks_total() - kc_before));
#endif
    /* "WORK AGING so a monopolizer that spends work without emitting sinks below productive+unrun flows", asserted
       where the choice is made. It catches an edit to flow_weight, not a state of the frontier: the bound is
       derived from that function (flow_silence_us_to_sink), so it is an identity under the formula as it stands
       and fires when an edit breaks the derivation (a clamped or capped aging term, an optimism ceiling no longer
       1, a reward allowed to grow with the work it is weighed against), each the shape a fix for thrash takes. */
    DCHECK(!best || !unrun ||
           acct_family_work(best) < flow_silence_us_to_sink(best, flow_optimism(unrun)),
           "the WFQ re-picked a flow whose family's work exceeds what its reward is worth while a never-run "
           "flow waited — the aging term is no longer commensurate with the reward (flow_silence_us_to_sink derives "
           "the bound)");
    /* And the other half of the pair: the UCB optimism bonus keeps a never-served site from starving.
       The bound above says a silent monopolizer sinks, not that the waiting flow is lifted, and the two can break
       separately. Also an identity derived from flow_weight: an untouched member weighs `val + 1.0` or more, and
       `best` is the maximum over the scan that set `unrun`. It is false once the optimism bonus is keyed on a
       quantity a never-run flow does not stand at zero of (work, say, since an arrival once stood at the
       running flow's service), given a range other than 1.0, or made to depend on anything the aging already
       prices; each lets "never starved" stop meaning anything while every other assertion passes. */
    DCHECK(!best || !unrun || flow_weight(best) >= flow_optimism(unrun),
           "the WFQ picked a flow worth less than an untouched member of its frontier — a never-run flow at an "
           "unserved site carries its whole optimism bonus (1.0, or 1/(1 + W*priced/Q + orphan_seen) for a drive "
           "explored elsewhere or a priced world) and no aging, so the pick's maximum must be at least that");
    /* The pairwise distance (`w(best) − w(unrun) <= R(best) − R(unrun) + 1.0`) is asked of one item at
       flow_nonreward, which needs no reference member. Its consequence remains: the inequality is tight in the
       reward and slack in everything else, so a frontier whose untouched members are unreachable has an
       unreachable reward gap, never an aging or optimism question. Members of one family read one reward, so within
       a family the gap is zero and the guarantee holds outright; a gap is between accounts (two documents, two
       searches, a resumed frontier's rebuilt recipes), and the census row that says which is `families` beside the
       reward spread, with `self_emit` saying whether the leading account earned its rank or was placed at it.

       Named residual. Not covered: the two guards above are gated on `unrun`, so they assert nothing on a frontier
       more than one cooperative quantum past its last emission in which every account has been placed (a long
       run's steady state once each arrival has had its first turn), nor on the picks inside that quantum at which
       the only member the silence clause admits has completed a unit. While an unplaced account stands it copies
       nothing and answers the test, so the guards are live. They are right where they fire and narrower than the
       sentence they cite: a claim about a pair needs a reference member whose weight is known without reading it,
       and the one such member is at zero silence, the population that empties. Next diff builds: a reference the
       frontier cannot lose, the weight a member would have at the family's own last emission, carried on FlowAcct
       beside `val` and `fam_work`, written once per family per emission and read by every arm. Absence shows as: a
       frontier whose census reports members at `turns:0` while `wTop` climbs, with every ordering assertion silent
       and nothing distinguishing it from a frontier served correctly. */
    return best;
}

static int64_t g_ix_entries;   /* lifetime: queue entries the index's asks took, published as `scanIndexEntries` */
static int64_t g_ix_asks;      /* lifetime: the runnable asks those entries were taken for, `scanIndexAsks` */

#if APICLIENT_DEV
/* Is `m` in the runnable order, read off its own fields and not off the index: a resident member neither held,
   assembling nor host-owed, or a stub not host-owed and not being sold. What the index holds, as the oracles below
   re-derive it. */
static int flow_in_order(const Flow *m) {
    if (m->held || m->assembling || flow_host_owed(m)) return 0;
    return !m->cold || m != g_sale_of;
}

/* The runnable ask answered by walking every member with the order's comparator: the maximum of the members in
   the order of one share but `exclude`, then the seed's rule (it keeps the thread unless that maximum ranks strictly above it
   birth order aside), the seed folded in only while it is in the order. flow_pick's oracle and flow_ix_check's. */
static const Flow *flow_pick_oracle(FlowShare share, const Flow *seed, const Flow *exclude, long *stubs) {
    const Flow *best = NULL;
    *stubs = 0;
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *m = FLOW_AT(i);
        if (m == exclude || flow_share_of(m) != share || !flow_in_order(m)) continue;
        if (m->cold) (*stubs)++;
        if (!best || flow_order_above(m, best)) best = m;
    }
    if (seed && flow_in_order(seed) && (!best || !flow_order_unseats(best, seed))) best = seed;
    return best;
}

/* What flow_pick's sampled oracle compared (`pickOracle*`, dev only): the asks, the most written stubs standing in
   the order at one of them, and FNV-1a over the birth sequence each side answered, so equal digests over armed
   asks say the index answered every sampled ask as the walk did. */
static int64_t g_oracle_asks, g_oracle_stubs_max;
static uint64_t g_oracle_ix_digest = 14695981039346656037ULL, g_oracle_walk_digest = 14695981039346656037ULL;
static void oracle_fold(uint64_t *d, const Flow *f) {
    uint64_t b = f ? (uint64_t)f->ix_t.seq : 0;
    for (int i = 0; i < 8; i++) { *d ^= (b >> (8 * i)) & 0xff; *d *= 1099511628211ULL; }
}
#endif
int64_t flow_pick_oracle_asks(void) {
#if APICLIENT_DEV
    return g_oracle_asks;
#else
    return 0;
#endif
}
int64_t flow_pick_oracle_stubs_max(void) {
#if APICLIENT_DEV
    return g_oracle_stubs_max;
#else
    return 0;
#endif
}
int64_t flow_pick_oracle_digest(int walk) {
#if APICLIENT_DEV
    return (int64_t)((walk ? g_oracle_walk_digest : g_oracle_ix_digest) & ((1ULL << 52) - 1));
#else
    (void)walk;
    return 0;
#endif
}

/* The dispatch ask's two rows of what the tie-break did (the plateau and starvation counters), over the index's
   answer, inside the share it was asked of. `never_tie` (a never-dispatched member stands at exactly `bw`) is asked of the index only where a row
   reads it, and `g_ix_never_n` (one stands at all) is the walk's `never != NULL`; the incumbent is not among them,
   having been dispatched, which is asserted, and neither is a dispatched answer. */
static void flow_count_plateau(FlowShare share, const Flow *seed, const FlowIxAnswer *a, int64_t *entries) {
    const Flow *best = a->best;
    const long never = g_ix_never_n[share];
    int starving, asked, never_tie;
    DCHECK(!a->seeded || seed->picks > 0,
           "the dispatch ask's incumbent was never dispatched — engine.c's incumbent is the member it switched in "
           "and credited, so a seed at `picks == 0` would count itself as the never-run member level with itself");
    starving = best && best != seed && best->picks > 0;
    asked = a->seeded && best && never > 0;
    never_tie = never > 0 && (starving || (asked && best == seed)) && flow_ix_never_at(share, a->bw, entries);
    /* Starvation, counted at the line that decides; the census's gauges say a tied tail exists, not that a pick
       passed over it. It counts the dispatch pick returning a member dispatched before while a never-dispatched one
       stood at the same weight, only where the pick displaces the incumbent (`best != seed`), and is raised where the
       pick becomes a dispatch (flow_credit_pick; a waiting drive is ranked again instead), so `starvedPicks <=
       picksLifetime` holds (result.c asserts it). Counted, not asserted: one such pick is legitimate (ties go to the
       incumbent), and starvation is a rate. It does not separate a framed flow finishing its program while an arm
       born at its weight stands tied from a pass over a member with nothing in front of it; `g_starved_picks_idle`,
       the subset whose member was between units (flow_between_units) with no parked continuation, does. Since
       `best != seed`, every member counted has its park queue on `Flow::parked`, which flow_holds_park reads
       exactly. The complement, the incumbent keeping the thread level with a never-run member, is the plateau rows
       below. Exact `==`: two members at one weight read one value twice. Lifetime counters off the flows, reset by
       nothing; both raised under one condition, so `idle <= starved` by construction. */
    g_pick_starves = starving && never_tie;
    g_pick_starves_idle = g_pick_starves && flow_between_units(best) && !flow_holds_park(best);
    /* And the complement, in one evaluation, so the identities hold by construction: `held` is decided by the same
       `best`, `seed` and `never_tie`, and every subset is raised inside its population's `if`, so
       `runs <= held <= asked` and `held_idle <= held` (asserted in result.c) fail only for a second writer. "A
       never-run member stood level with the incumbent" needs a member that is not the incumbent, which the assert
       above makes every never-dispatched member. Closed by any dispatch ask that did not hold, asked or not, so the
       write to `g_plateau_open` is unconditional here (see its banner). */
    {
        int held = asked && best == seed && never_tie;
        if (asked) g_plateau_asked++;
        if (held) {
            g_plateau_held++;
            if (!g_plateau_open) g_plateau_runs++;
            /* The one O(1) clause of the unit boundary, a field read rather than flow_between_units: this row
               fires on a retention, nearly every scan of a tied frontier, and flow_between_units' second clause
               (flow_job_microtask) walks the job queue taking and freeing a JSValue per entry, too costly on the
               hot path of a release build. `frame` is the boundary's primary clause, the one every job arm of
               flow_step is under; the row is an upper bound by the other two, as its residual says. */
            if (flow_frame(seed) == NULL) g_plateau_held_idle++;
        }
        g_plateau_open = held;
    }
}

/* One share's runnable maximum: its members not host-owed, asked once per dispatch (flow_next_to_run), once per preempt-hook
   rescan (flow_rival_of) and per host report (engine_runnable), answered by the index. The incumbent is the seed,
   not a candidate like the rest: the comparison is strict, so seeding it states the rule that the thread moves only
   for a strictly better flow, the rule the preempt hook's value clause applies at the other end. Without the seed
   the pick returns the oldest of the tied maximum, so a field of equal weights would hand the thread to that one
   every iteration and pay a COW swap for an unchanged ranking. There is no number in it: a strictly
   better flow takes the thread at the next opcode. The seed is a live member (engine.c drops an incumbent the
   seeding paged out before asking), so it is read through its handle. */
static Flow *flow_pick(FlowShare share, const Flow *seed, const Flow *exclude, bool turn, FlowScan why) {
    /* A drive row defends no tie: it has no turn, and one that kept the thread would make the choices of the world that
       ran last, one act deeper each time, ahead of every level row of an earlier world. */
    const Flow *const holds = seed && seed->row ? NULL : seed;
    FlowIxAnswer a;
    CHECK((unsigned)why < (unsigned)FLOW_SCAN_N,
          "engine: the order was asked through a scan entry not in solver/flow.h's list — the value is written only "
          "from that enum at a flow_pick call site, so this is a cast or an uninitialised read");
    g_scan_runs[why]++;
    DCHECK(!seed || (seed->reg_i >= 0 && seed->reg_i < g_flows_n && FLOW_AT(seed->reg_i) == seed),
           "the runnable ask was seeded with a flow that is not a member — the incumbent engine.c passes is the "
           "member holding the thread, or one it re-checked after the candidate seeding could page it");
    a = flow_ix_query(share, holds, exclude);
    g_scan_weights[why] += a.weighed;
    g_ix_entries += a.entries;
    g_ix_asks++;
#if APICLIENT_DEV
    /* The index's answer against a walk of every member, written stubs included, at a sampled cadence: one ask in
       1 + n/16 for a frontier of n members, so the walk costs at most about sixteen comparisons per ask amortized
       and a dev run stays near the index's cost at every size; a frontier of up to sixteen is checked at every
       ask. Uncounted, like flow_ix_check: no scan row moves. */
    if (g_ix_asks % (1 + g_flows_n / 16) == 0) {
        long stubs = 0;
        const Flow *want = flow_pick_oracle(share, holds, exclude, &stubs);
        DCHECKF(a.best == want,
                "the order's index answered a runnable ask differently from a walk of the order (index slot %d, walk "
                "slot %d, %ld written stub(s) in the order) — a stub class's key or aggregate is stale, or a "
                "transition left a member in or out of the index against flow_in_order",
                a.best ? a.best->reg_i : -1, want ? want->reg_i : -1, stubs);
        g_oracle_asks++;
        if (stubs > g_oracle_stubs_max) g_oracle_stubs_max = stubs;
        oracle_fold(&g_oracle_ix_digest, a.best);
        oracle_fold(&g_oracle_walk_digest, want);
    }
#endif
    if (why == FLOW_SCAN_NEXT) {
        DCHECK(exclude == NULL, "the dispatch ask skipped a member — its plateau rows count every never-dispatched "
                                "member, and only the rival ask excludes");
        /* A turn keeps its member against the order, so it answers neither of the plateau's questions. A seed that
           waits on the host is out of the order, and its turn with it. */
        if (turn && seed && seed->ix_in && a.best != seed && !flow_turn_yields(seed, a.best)) {
            g_plateau_open = 0;
            g_pick_starves = g_pick_starves_idle = false;
            return (Flow *)seed;
        }
        flow_count_plateau(share, seed, &a, &g_ix_entries);
    }
    return a.best;
}

int64_t flow_ix_entries(void) { return g_ix_entries; }
int64_t flow_ix_asks(void) { return g_ix_asks; }

#if APICLIENT_DEV
/* Is `tail` lowest in the residency order? flow_ix_check's oracle for the pager's tail, a scan independent of the index:
   it calls flow_weight and nothing else, so the order stays single while the scan is a re-derivation. Ties pass:
   the tail query may return either of two equal minima. O(members), so it runs per census and never on the
   reclaim path. */
static int flow_is_min_weight(const Flow *tail, const Flow *exclude) {
    double tw = flow_weight(tail);

    for (int i = 0; i < g_flows_n; i++) {
        const Flow *m = FLOW_AT(i);

        if (m == exclude || m == tail || m->held || flow_sale_exempt(m)) continue;
        if (m->at->share != tail->at->share) {
            if (tail->at->share < m->at->share) return 0;
            continue;
        }
        if (flow_weight(m) < tw) return 0;
    }
    return 1;
}

/* How many members the pager's tail may answer: neither held nor exempt from sale. */
static int flow_sellable_count(void) {
    int n = 0;
    for (int i = 0; i < g_flows_n; i++) n += !FLOW_AT(i)->held && !flow_sale_exempt(FLOW_AT(i));
    return n;
}

/* The next family of a heap over families, parents before children. */
static FamNode *fam_next(FamNode *n) {
    if (n->l) return n->l;
    while (n->up && (n->up->r == n || !n->up->r)) n = n->up;
    return n->up ? n->up->r : NULL;
}

/* Heap `k` over families: every family in the group it belongs to, holding a site, in order and leftist shape, and
   as many as were filed. */
static void fam_check(int k) {
    long n = 0;
    for (int g = 0; g < FG_N; g++)
        for (FamNode *x = g_fam[k][g]; x; x = fam_next(x), n++) {
            const FlowAcct *a = fam_of(x, k);
            DCHECK(a->fam_in[k] == g + 1 && fam_group(a) == g && fam_top(a, k) != NULL &&
                       (x->up ? !fam_first(x, x->up, k) : g_fam[k][g] == x) &&
                       (!x->l || x->l->up == x) && (!x->r || (x->r->up == x && x->l && x->l->s >= x->r->s)) &&
                       x->s == (x->r ? x->r->s : 0) + 1,
                   "a family stands in a heap over families in another group than its account's, with no site, or out "
                   "of order or leftist shape — its coordinate, its ledger or its site heap's root moved without "
                   "fam_refile or fam_file");
        }
    DCHECKF(n == g_fam_n[k], "heap %d over families holds %ld where %ld were filed", k, n, g_fam_n[k]);
}

/* The index against the frontier it indexes, asked at every census: the eager checks in flow_ix_query see only
   the entries a query takes, and a missed re-key or a stale aggregate is a fact about the entries it prunes. Every
   member is indexed exactly when it is not host-owed, under its fresh key, keyed by the index's composition at
   exactly its weight, in heaps and treaps whose order, aggregates and parent links hold, on its family's away list
   exactly when it is away; and the query's answers, runnable and never-dispatched, are a walk's. Each aggregate
   bounding its subtree, with each member's entry exact, is what makes every entry a query prunes bound what it
   holds. Dev-only and uncounted: no scan row moves, so two documents composed at one boundary still differ only in
   the rows main.c's qjs_emit_partial names. */
static void flow_ix_check(void) {
    long in = 0, never = 0, owed = 0, classes_n = 0, classes_never = 0;
    const Flow *refs[FLOW_SHARES_N] = { NULL }, *nrefs[FLOW_SHARES_N] = { NULL };
    double rws[FLOW_SHARES_N] = { 0.0 }, nws[FLOW_SHARES_N] = { 0.0 };
    int64_t never_entries = 0;
    FlowIxAnswer a;
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *m = FLOW_AT(i);
        const FlowSite *st = m->at;
        const FlowIxTreap *t = &m->ix_t;
        int away = flow_own_silence(m) > 0, on_list = m->away_prev != NULL || m->family->away_head == m;
        DCHECKF(away == on_list, "a member's away state and its family's away list disagree (own silence %lld, on "
                "the list %d) — the list and `away_n` move at the same four transitions",
                (long long)flow_own_silence(m), on_list);
        if (m->held) {
            DCHECK(!m->ix_in && !flow_host_owed(m), "a held member stands in the order's index or is marked host-owed — "
                                                   "it is out of the pick for good and on neither list");
            continue;
        }
        if (m->cold) {
            DCHECK(m->ix_in == flow_in_order(m) &&
                       m->bulk_released && (m->sold != NULL) == (m->rest_prev != NULL || g_rest_head == m),
                   "a stub stands in the order's index other than exactly while it is not host-owed, holds its bulk, "
                   "or stands on the written list exactly when it is not written");
            if (m->restore && flow_host_owed(m)) owed++;   /* on the host-owed list, as a resident member is */
            if (!m->ix_in) continue;
        } else if (flow_host_owed(m)) {
            DCHECK(!m->ix_in, "a host-owed member stands in the order's index — the runnable ask would offer it");
            owed++;
            continue;
        }
        DCHECK(m->ix_in, "a runnable member is missing from the order's index — the runnable ask can never name it");
        in++;
        {
            double w = flow_weight(m), k = flow_index_key(m);
            double bound = acct_family_coord(m->family) + site_key(st, t->key);
            DCHECKF(t->key == k && t->notch == flow_service_notch(m) && bound == w,
                    "the order's index holds a stale key or turn for a member, or its composition does not give the "
                    "member's weight (key %.17g, fresh %.17g, turn %lld, fresh %lld, weight %.17g, index %.17g) — a "
                    "writer of the key's operands skipped flow_ix_rekey, or flow_order_key and the index compose "
                    "different expressions", t->key, k, (long long)t->notch, (long long)flow_service_notch(m), w,
                    bound);
            const FlowShare s = st->share;
            DCHECK(s == flow_share_of(m), "an indexed member stands in the other share's class — a writer of a fact "
                                          "flow_observed_class reads did not report it (flow_observed_class_moved)");
            if (!refs[s] || w > rws[s] || (w == rws[s] && flow_order_above(m, refs[s]))) { refs[s] = m; rws[s] = w; }
            if (m->picks == 0) {
                never++;
                if (!nrefs[s] || w > nws[s]) { nrefs[s] = m; nws[s] = w; }
            }
        }
        {
            const FlowIxTreap *c = ix_t_find(st->ix_members, t);
            const Flow *r = c ? IX_TREAP_FLOW(c) : NULL;
            const FlowIxNode *x = &m->ix_c;
            DCHECK(c != NULL && c->key == t->key && x->seq == t->seq &&
                       (!x->l || (x->l->up == x && !ix_above(x->l, x))) &&
                       (!x->r || (x->r->up == x && !ix_above(x->r, x))) &&
                       ix_s(x->l) >= ix_s(x->r) && x->s == ix_s(x->r) + 1,
                   "a member of the order's index stands in no class of its tuple, under another key, or out of its "
                   "class heap's order, birth key or leftist shape");
            if (r == m) {
                FlowIxTreap fresh = *t;
                ix_t_fix(&fresh);
                DCHECK((!t->l || (t->l->up == t && ix_t_before(t->l, t) && t->l->prio <= t->prio)) &&
                       (!t->r || (t->r->up == t && ix_t_before(t, t->r) && t->r->prio <= t->prio)) &&
                       t->exempt == flow_sale_exempt(m) && t->max == fresh.max && t->maxturn == fresh.maxturn &&
                       t->min == fresh.min &&
                       t->floor == fresh.floor && t->nmax == fresh.nmax && (t->up != NULL || st->ix_members == t) &&
                       t->cls == x && x->up == NULL,
                       "a class treap of the order's index lost its search order, its heap order, its parent links, "
                       "an aggregate a query bounds a subtree by, or a representative that is not its class's oldest "
                       "member");
                classes_n += t->ncls; classes_never += t->nnever;
            }
        }
        {
            const FlowIxTreap *tr = st->ix_members;
            const FlowIxNode *n = &st->ix_b, *nn = &st->ix_bn;
            DCHECK(st->fam == m->family && st->ix_bin && n->key == site_key(st, tr->max) && n->x == n->key &&
                       n->ikey == tr->max && n->turn == tr->maxturn && n->seq == tr->floor &&
                       (!n->l || (n->l->up == n && !ix_above(n->l, n))) &&
                       (!n->r || (n->r->up == n && !ix_above(n->r, n))) &&
                       ix_s(n->l) >= ix_s(n->r) && n->s == ix_s(n->r) + 1 && m->family->fam_in[FAM_MAX + st->share],
                   "a site of the order's index is in another family's ledger, unfiled, keyed off other than its "
                   "optimism and treap, out of order or leftist shape in its family's heap, or its family is out of "
                   "the heap over families");
            DCHECK(st->ix_bnin == (tr->nmax > -INFINITY) &&
                       (!st->ix_bnin || (nn->key == site_key(st, tr->nmax) &&
                                         (!nn->l || (nn->l->up == nn && !ix_above(nn->l, nn))) &&
                                         (!nn->r || (nn->r->up == nn && !ix_above(nn->r, nn))) &&
                                         ix_s(nn->l) >= ix_s(nn->r) && nn->s == ix_s(nn->r) + 1)),
                   "a site of the order's index stands in its family's never-dispatched heap other than exactly "
                   "while it holds a never-dispatched member, under a key other than its optimism at `nmax`, or out "
                   "of order");
            {
                const FlowIxNode *mn = &st->ix_bm;
                DCHECK(st->ix_bmin == (tr->min < INFINITY) &&
                           (!st->ix_bmin || (mn->key == -site_key(st, tr->min) &&
                                             (!mn->l || (mn->l->up == mn && !ix_above(mn->l, mn))) &&
                                             (!mn->r || (mn->r->up == mn && !ix_above(mn->r, mn))) &&
                                             ix_s(mn->l) >= ix_s(mn->r) && mn->s == ix_s(mn->r) + 1)),
                       "a site of the order's index stands in its family's tail heap other than exactly while it "
                       "holds a resident member, under a key other than its negated optimism at its treap's `min`, "
                       "or out of order or leftist shape there");
            }
        }
    }
    for (const Flow *o = g_owed_head; o; o = o->owed_next) owed--;
    for (int k = 0; k < FAM_K; k++) fam_check(k);
    {
        const long ix_n = share_sum(g_ix_n), ix_never_n = share_sum(g_ix_never_n);

        DCHECKF(classes_n == ix_n && classes_never == ix_never_n,
                "the order's index classes count %ld member(s), %ld never dispatched, against %ld and %ld indexed — a "
                "class count moved without its member", classes_n, classes_never, ix_n, ix_never_n);
        DCHECKF(in == ix_n && never == ix_never_n && owed == 0,
                "the order's index counts disagree with the frontier (indexed %ld against %ld, never dispatched %ld "
                "against %ld, host-owed list off by %ld)",
                in, ix_n, never, ix_never_n, owed);
    }
    for (int k = 0; k < FLOW_SHARES_N; k++) {
        const FlowShare s = (FlowShare)k;
        const Flow *ref = refs[s], *ex = NULL, *se = NULL;
        double ew = 0.0, sew = 0.0;

        DCHECK((ref != NULL) == (g_ix_n[s] > 0) && (nrefs[s] != NULL) == (g_ix_never_n[s] > 0),
               "a share's member count or never-dispatched count is not its walk's");
        a = flow_ix_query(s, NULL, NULL);
        DCHECKF(a.best == ref,
                "the order's index answered a share's runnable maximum differently from a walk (index slot %d weight "
                "%.17g, walk slot %d weight %.17g)", a.best ? a.best->reg_i : -1, a.bw, ref ? ref->reg_i : -1, rws[s]);
        if (!ref) continue;
        /* And the never-dispatched question, against the walk's heaviest never-dispatched member. */
        DCHECK(flow_ix_never_at(s, rws[s], &never_entries) == (nrefs[s] != NULL && nws[s] == rws[s]),
               "the order's index answered whether a never-dispatched member stands at the maximum differently from a "
               "walk");
        /* And the two other shapes of the ask, against the walk's own folds: the reference member seeded (the
           dispatch ask keeps an incumbent unless a member ranks strictly above it birth order aside) and excluded
           (the preempt hook's rival). */
        for (int i = 0; i < g_flows_n; i++) {
            const Flow *m = FLOW_AT(i);
            double w;
            if (m == ref || m->at->share != s || !flow_in_order(m)) continue;
            w = flow_weight(m);
            if (!ex || w > ew || (w == ew && flow_order_above(m, ex))) { ex = m; ew = w; }
        }
        se = (!ex || !flow_order_unseats(ex, ref)) ? ref : ex; sew = se == ref ? rws[s] : ew;
        a = flow_ix_query(s, NULL, ref);
        DCHECKF(a.best == ex, "the order's index answered the runnable maximum excluding a member differently from "
                "a walk (index slot %d, walk slot %d)", a.best ? a.best->reg_i : -1, ex ? ex->reg_i : -1);
        a = flow_ix_query(s, ref, NULL);
        DCHECKF(a.best == se && a.bw == sew, "the order's index answered the runnable maximum seeded with a member "
                "differently from a walk (index slot %d, walk slot %d)", a.best ? a.best->reg_i : -1, se->reg_i);
        /* A seed tied with the maximum keeps the thread unless the maximum ranks strictly above it birth order
           aside: the case a class answers through a member other than the seed and then folds the seed back over
           it. */
        if (ex && ew == rws[s]) {
            const Flow *want = flow_order_unseats(ref, ex) ? ref : ex;
            a = flow_ix_query(s, ex, NULL);
            DCHECKF(a.best == want, "the order's index handed a tie away from its seed, or kept one the order "
                    "passes (index slot %d, seed slot %d, walk slot %d)", a.best ? a.best->reg_i : -1, ex->reg_i,
                    want->reg_i);
        }
    }
    /* And the pager's tail, against a scan: the member lowest in the residency order, then the next, the shape the
       pager asks with the switched-in flow excluded. Here, per census, rather than on the reclaim path, where a
       scan per ask would make every eviction O(members). */
    {
        int64_t te = 0, tw = 0;
        const Flow *t1 = flow_tail_of(NULL, &te, &tw), *t2 = t1 ? flow_tail_of(t1, &te, &tw) : NULL;
        DCHECK(t1 == NULL ? flow_sellable_count() == 0 : flow_is_min_weight(t1, NULL),
               "the pager's tail is not lowest in the residency order — the tail query and the order are "
               "two readings of one comparator, so a bound or a re-key is wrong");
        DCHECK(t1 == NULL || (t2 == NULL ? flow_sellable_count() == 1 :
                                            (t2 != t1 && flow_is_min_weight(t2, t1))),
               "the pager's tail with a member excluded is not the lowest of the rest in the residency order, or is the excluded "
               "member — the query's class walk passes over the excluded representative to the class's next member");
    }
}
#endif

/* How much of an order spread the census's own rows can account for: one term of flow_weight per line, each at most
   its reported range, since the range of a sum is at most the sum of the ranges. The bound flow_wfq_census's closing
   assertion holds the observed spread to, written term by term so that a term added to the weight without a range
   here is visible in one place and a fired assert in the other. `val` enters positively and contributes max−min.
   The unweighted optimism 1/(1+max(served,W*priced)/Q+orphan_seen) is decreasing, so its range is taken at the
   denominator's ends in that order; the fitness D weights the service it divides, which raises a member's reading
   to at most (1+D) times its unweighted one and so by at most D, and never lowers it, so `dist_max` bounds its part
   (the distance's floor is 0, flow.h). The aging enters negatively at FLOW_AGE_QUANTUM per family notch, the census's
   `svc_fam*` rows exactly; a member's own notch is its turn and no summand. */
static double wfq_accounted_spread(const WfqCensus *c) {
    return (c->val_max - c->val_min)
         + c->dist_max
         + ((double)ENGINE_PULL_WORK / (double)c->opt_den_min
            - (double)ENGINE_PULL_WORK / (double)c->opt_den_max)
         + (double)(c->svc_fam_max - c->svc_fam_min) * FLOW_AGE_QUANTUM;
}

/* The mark the census counts families with (FlowAcct's `census_gen`): a generation rather than a clear pass, for
   the host-owed marks' reason. */
static unsigned g_wfq_census_gen;

/* And the bucket the live maximum is owned by, retained across the walk so its own three numbers are read from one
   node rather than assembled from three extrema (flow.h's `br_crowd_live` says what that buys). A file static, not
   a census field, because `FlowAcct` is private here and the census struct is the public seam. It shares the
   generation mark's lifetime: set by branch_take and cleared by flow_wfq_census at both ends of one scan, during
   which nothing steps the engine, so no node is minted or freed while it is held. Cleared after it is read as well
   as before the walk, because between censuses the next departure may free the node it points at. */
static FlowAcct *g_wfq_census_crowd;

/* And the bucket the mint maximum is owned by, retained for the same reasons and under the same lifetime and
   clearing rules. A second pointer, not the crowd under another name: the crowd is selected by the live maximum and
   this by the mint maximum, and `sub_born = live + sub_gone` makes those one bucket only while nothing has been
   shed, so an arm that minted unboundedly and let each arm finish owns this maximum and not that one. flow.h
   states what the triple buys and why `br_born_max` alone cannot. */
static FlowAcct *g_wfq_census_minter;

/* Open one branch bucket into the census, once per scan however many doors reach it: the mark is the node's own, so
   this is idempotent within a scan and the sums are a partition. A function rather than a macro because nothing
   here can fail. Called with a node the caller has asserted is a bucket (`branch == self`). */
static void branch_take(WfqCensus *out, FlowAcct *br) {
    long live;
    if (br->branch_gen == g_wfq_census_gen) return;
    br->branch_gen = g_wfq_census_gen;
    live = br->sub_born - br->sub_gone;
    out->branches++;
    out->br_live_sum += live;
    out->br_work_sum += br->sub_work;
    /* The live extrema range over buckets that hold a member, the burn totals over every bucket taken: two
       populations through one walk. A bucket with zero live members is the ordinary state once a family's root
       flow has departed: the family-root door takes exactly such a node, deliberately, because its lifetime burn
       (boot's, on a real page) must stay inside the identity at the end of this function and nothing names it
       through `branch` any more. A minimum over an empty bucket describes the thinnest bucket nobody stands in.
       `br_work_max` and `br_work_min` keep
       every taken bucket: a departed root's subtree really did receive that work, and the burn identity is
       over the same population. `br_live_min == 0` means "no live bucket seen yet", since every assignment below
       writes at least one; flow_wfq_census's closing assert says a frontier with members cannot leave it at zero.
       The fixture and a real document read oppositely on this scope (a few percent of members in the most crowded
       of many buckets, against one bucket holding more than half of a one-family frontier), so a fixture reading is
       a hypothesis about real pages. */
    if (live > 0) {
        /* The held half of the burn split, with its twin in the arm below, so the two are raised by two
           accumulators under one condition rather than by one and a subtraction. The crowd triple's receipt is drawn
           from live buckets, so its honest denominator is the live buckets' receipt, not `br_work_sum`, which keeps a
           departed root's whole burn (the largest single term on a real page). Two rows, so
           `br_held_work + br_empty_work == br_work_sum` checks this guard. */
        out->br_held_work += br->sub_work;
        if (out->br_live_min == 0 || live < out->br_live_min) out->br_live_min = live;
        if (live > out->br_live_max) {
            out->br_live_max = live;
            /* And the bucket itself, retained rather than copied, so `br_crowd_live == br_live_max` compares a
               second reading of the bucket's pair (dereferenced once, after the walk) against this running maximum,
               rather than an assignment against itself. The membership pair is the selector, not the burn: the row
               is the crowd's receipt, and the hungriest bucket is already `br_work_max`. */
            g_wfq_census_crowd = br;
        }
        /* And the mint pair, over the same population and inside the same guard, because it is a membership
           reading, not a receipt: extrema over an empty bucket describe buckets nobody stands in; folded by separate
           statements, the two pairs are one population only through this guard. flow.h declares
           `br_born_max` as "the most members ever MINTED into one live bucket", paired with `br_live_max`. The
           `br_us_*` pair keeps every taken bucket, because receipt is a different question from membership. */
        if (out->br_born_min == 0 || br->sub_born < out->br_born_min) out->br_born_min = br->sub_born;
        if (br->sub_born > out->br_born_max) {
            out->br_born_max = br->sub_born;
            /* And the bucket itself, retained rather than copied, for the crowd pointer's reason:
               `br_minter_live + br_minter_gone == br_born_max` then compares a second reading of the bucket's pair
               (dereferenced once, after the walk) against this running maximum. The mint count is the selector, so
               this names the arm that has taken the most arms and the crowd the arm that holds the most; they are
               one bucket only while nothing has been shed. Strict `>`, as the crowd's, so the maximum and the
               pointer stay at the first of two equal buckets. */
            g_wfq_census_minter = br;
        }
    } else {
        /* The empty half, the ordinary state of a frontier whose boot flow has finished: the family-root door takes
           such a bucket to keep boot's burn, real receipt, inside the identity, which is why `br_work_sum` is the wrong
           denominator for a live arm's share.
           Which buckets may be here at all, asserted: the member door passes `f->acct->branch` for a live `f` whose
           own mint has not been shed, so it cannot reach this arm. Everything here came through the family-root
           door, where `Flow.family` names a root (`up == NULL`, asserted at the dispatch) whose bucket stands at the
           `sub_born == 1` flow_new wrote, so `live == 0` is its own flow having departed; acct_depart clears `owner`
           before raising `sub_gone`, so both halves are readable at one instant. Unlike `br_live_sum == members`,
           which compares two sums any compensating pair satisfies, this fires on a live member standing in a bucket
           whose count says nobody does. */
        DCHECK(br->up == NULL && br->owner == NULL,
               "the census took an empty branch bucket that is not a departed family root — the member door reaches "
               "only buckets with a live member, so a join raised `sub_born` on the wrong bucket, a departure raised "
               "`sub_gone` twice, or a root was forked into");
        out->br_empty_work += br->sub_work;
    }
    if (out->branches == 1 || br->sub_work > out->br_work_max) out->br_work_max = br->sub_work;
    if (out->branches == 1 || br->sub_work < out->br_work_min) out->br_work_min = br->sub_work;
}

/* What the ordering is made of; flow.h says what each row answers and why `val` alone cannot. A separate scan, not
 * a fifth question for flow_pick: flow_pick's four questions are all the order and share one comparator, while
 * this decides nothing and reads the order's inputs, so sharing that scan would give the pick accumulators it does
 * not need. It reports the terms and their sum (flow.h says why). `val_top` is flow_best's own reward, so the top
 * of the census and the top of the order are the same flow by construction. */
/* The order of the census's top never-dispatched sites: more members first, then the row's own printed fields, so
   the rows do not depend on the registry's order. */
static int never_top_above(const __typeof__(((WfqCensus *)0)->never_top[0]) *a,
                           const __typeof__(((WfqCensus *)0)->never_top[0]) *b) {
    if (a->members != b->members) return a->members > b->members;
    if (a->kind != b->kind) return a->kind < b->kind;
    if (a->key != b->key) return a->key < b->key;
    if (a->seen != b->seen) return a->seen < b->seen;
    return a->served < b->served;
}
/* WfqCensus's site rows (flow.h), asking the allocator for nothing, since a census is composed between steps where a
   refusal cannot sell. The distinct classes and identities over every member are the counts kept as classes are
   minted and freed, checked here against a stamped walk; over the never-dispatched members, each class and identity
   is counted at the first such member the walk meets, and each class's count is offered to the top five once, from a
   second walk. */
static void flow_site_census(WfqCensus *out) {
    const unsigned gen = g_wfq_census_gen;
    long walk_sites = 0, walk_codes = 0;

    out->never_top_n = 0;
    out->never_sites = out->never_codes = out->never_sites_unserved = 0;
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);
        FlowSite *st = f->at;

        if (!st) continue;
        if (st->census_gen != gen) { st->census_gen = gen; st->census_never = 0; walk_sites++; }
        if (st->code->id->census_all != gen) { st->code->id->census_all = gen; walk_codes++; }
        if (f->picks != 0 || f->held || f->cold || st->census_never++ > 0) continue;
        out->never_sites++;
        if (st->code->served == 0) out->never_sites_unserved++;
        if (st->code->id->census_never != gen) { st->code->id->census_never = gen; out->never_codes++; }
    }
    DCHECKF(walk_sites == g_sites_live && walk_codes == g_code_ids_standing,
            "the members stand in %ld classes over %ld identities, while %ld classes and %ld standing identities are "
            "counted — a class was minted or freed without its count, or one stands with no member in the registry",
            walk_sites, walk_codes, g_sites_live, g_code_ids_standing);
    for (int i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);
        FlowSite *st = f->at;

        if (!st || f->picks != 0 || f->held || f->cold || st->census_top == gen) continue;
        st->census_top = gen;
        __typeof__(out->never_top[0]) row = { .kind = st->code->kind, .key = st->code->key, .seen = st->seen,
                                              .served = st->code->served, .members = st->census_never };
        int full = out->never_top_n == 5, k = full ? 4 : out->never_top_n++;
        if (full && !never_top_above(&row, &out->never_top[4])) continue;
        out->never_top[k] = row;
        for (; k > 0 && never_top_above(&out->never_top[k], &out->never_top[k - 1]); k--) {
            __typeof__(out->never_top[0]) t = out->never_top[k];
            out->never_top[k] = out->never_top[k - 1]; out->never_top[k - 1] = t;
        }
    }
    out->all_sites = g_sites_live;
    out->all_codes = g_code_ids_standing;
}

void flow_wfq_census(WfqCensus *out) {
    Flow *top;
    int i;
#if APICLIENT_DEV
    flow_ix_check();   /* the order's index against the frontier, at the census's cadence */
#endif
    /* The census is composed between steps, where a refusal cannot sell, so it asks for no block the frontier
       sizes: one over a page, at the RAM floor, only new address space could answer. Watched from here. */
    const CAllocBlockWatch block_outer =
        c_alloc_block_watch_open(BUCKET_PAGE_BYTES, "the order's census: a block sized by the frontier; keep the count "
                                                    "as members join and leave, or page the structure");
    /* The best weight any ready job holder offers, held as a separate maximum because `job_w_gap` is a difference
       against a top known only when flow_best runs below, and "no ready holder" must differ from "a ready holder
       at weight zero". */
    double job_w_max = 0.0;
    int have_job_holder = 0;
    /* And the same pair for the reply backlog, for the same reason (`deliv_w_gap`). */
    double deliv_w_max = 0.0;
    int have_deliv_holder = 0;
    /* And the member itself, because `deliv_w_gap`'s reading needs a term and a weight is a sum (flow.h's
       `deliv_w_gap_vis`). A pointer rather than a copied count, written by the same `if` as the maximum. */
    const Flow *deliv_holder = NULL;
    /* The best weight any never-dispatched member offers, held as the job holder's is (`never_picked_gap`). */
    double never_w = 0.0;
    int have_never = 0;
    /* And how many never-dispatched members stand at that maximum: collected here and attributed to the front once
       flow_best runs below. It costs no weighing; the walk has this member's weight. */
    long never_at_w = 0;
    /* And the member offering it, the far end of `never_picked_gap`, for its operands (flow.h's
       `never_picked_ops`). */
    const Flow *never_holder = NULL;
    /* And the deepest row of the document's program table any member stands at, with the best weight there and how
       many stand with it, collected here for `cur_deep_w_gap` and attributed to the front below. The `have_` flag
       keeps "no member standing" apart from "a member at row 0", where every member of a fresh frontier is. */
    int cur_deep = 0;
    long cur_deep_live = 0;
    double cur_deep_w = 0.0;
    int have_cur_deep = 0;
    /* Whether the walk has met a member of the order yet, which `w_min`'s floor is taken over. */
    int have_ordered = 0;
    /* The best-weighted candidate (flow.h's `cand_ops`), recorded by the walk beside `cand_w_max`. */
    const Flow *cand_holder = NULL;
    /* The best-weighted member of the observed world (flow.h's `observed_ops`), recorded by the walk. */
    double observed_w = 0.0;
    const Flow *observed_holder = NULL;
    const Flow *oldest_holder = NULL;   /* the oldest observed-class member (flow.h's `observed_oldest`) */
    /* And of the assumed worlds (flow.h's `assumed_ops`). */
    double assumed_w = 0.0;
    const Flow *assumed_holder = NULL;
    /* And the member offering that weight, the gap's far end, for its operands (flow.h's `cur_deep_ops`). */
    const Flow *cur_deep_holder = NULL;

    /* The weighings flow_best performs below, read before it runs: FLOW_SCAN_OTHER is shared (the host's best-weight
       read and the pager's tail run under it), so bracketing is the only way to know what this call spent. The
       identity at the end of this function is stated against it. */
    long other_before;

    DCHECK(out != NULL, "the WFQ was asked to report its ordering into nothing");
    /* This walk, counted (flow.h's FLOW_SCANS), at the top for flow_pick's reason: every exit is one walk. */
    g_scan_runs[FLOW_SCAN_CENSUS]++;
    other_before = g_scan_weights[FLOW_SCAN_OTHER];
    out->members = g_flows_n;
    out->held_members = 0;
    out->val_min = out->val_max = out->val_top = 0.0;
    out->val_zero = out->self_emit = out->unrun = 0;
    out->val_arrived = out->val_unplaced = 0;
    /* The clock itself, not a reading of this walk: the frontier's virtual time at the census, where every unplaced
       account stands, assigned unconditionally as `nonreward_max` and `picks_lifetime` are. Without it a reader
       cannot tell a `valMin` tracking the clock from one left behind by it. */
    out->vt = frontier_vt();
    out->never_picked = 0;
    out->never_picked_gap = 0.0;
    out->assumed_members = out->assumed_sum = out->assumed_max = 0;
    out->never_picked_at_top = 0;
    out->picks_live = out->picks_max = 0;
    /* The lifetime half, not a reading of this walk: dispatches this instance has ever made, unconditional, and the
       only one of the three pick rows a reader may difference across two censuses. */
    out->picks_lifetime = g_picks_total;
    /* And the share of it that left: the half the two gauges cannot see, so publishing it makes their partition
       checkable from outside the process, where the DCHECK below is compiled out. */
    out->picks_departed = g_picks_departed;
    /* And its unframed subset, for the same reason: a count of dispatches, the same on an empty scan as a full one,
       published so the containment below is checkable on the document. */
    out->unframed_picks_lifetime = g_unframed_picks_total;
    /* And its ready subset, likewise, so both containments are checkable on the document. */
    out->ready_picks_lifetime = g_ready_picks_total;
    out->svc_max = out->svc_min = out->svc_fam_max = out->svc_fam_min = 0;
    out->families = 0;
    out->epoch_away_live = out->epoch_away_walk = 0;
    out->branches = 0;
    out->br_live_max = out->br_live_min = out->br_live_sum = 0;
    out->br_born_max = out->br_born_min = 0;
    out->br_work_max = out->br_work_min = out->br_work_sum = 0;
    out->br_crowd_live = out->br_crowd_born = 0;
    out->br_crowd_work = 0;
    out->br_minter_live = out->br_minter_gone = 0;
    out->br_minter_work = 0;
    out->br_held_work = out->br_empty_work = 0;
    /* And the retained buckets, cleared before the walk as well as after they are read: a pointer from the previous
       census may name a node this one does not reach and a later departure has freed. */
    g_wfq_census_crowd = NULL;
    g_wfq_census_minter = NULL;
    out->br_depth_max = 0;
    out->br_fan_max = out->br_fan_sum = 0;
    out->br_fan_depth = 0;
    /* The two instance totals, not readings of this walk, assigned unconditionally: the other two terms of the burn
       identity asserted at the end of this function, published so it is checkable from outside the process. */
    out->br_retired_work = g_branch_retired_work;
    out->charged_work = g_charged_work;
    out->compile_work = g_compile_work;
    out->frameless_work = g_frameless_work;
    out->site_work = g_site_work;
    /* A fresh mark for this scan, past zero, so a node minted since the last census (calloc'd to 0) reads as
       unmarked. The bucket walk shares this generation value with a mark of its own (`branch_gen`), because a root
       is both a family and a branch and one field cannot record being counted once as each. */
    if (++g_wfq_census_gen == 0) g_wfq_census_gen = 1;
    out->vis_min = out->vis_max = 0;
    out->opt_den_min = out->opt_den_max = ENGINE_PULL_WORK;
    out->cand_members = out->cand_unrun = out->cand_dec_max = 0;
    out->cand_svc_max = 0;
    out->dec_max = 0;
    out->dist_max = 0.0;
    out->w_top = out->w_min = out->cand_w_max = 0.0;
    out->top_svc = out->top_svc_fam = 0;
    out->top_forgiven = 0;
    /* The bound the gap rows are read against, the macro flow_nonreward asserts: a property of the formula, the same
       on an empty scan as a full one, which is why it can be the denominator of a reading about members. */
    out->nonreward_max = FLOW_NONREWARD_MAX;
    out->jobs_ready = out->jobs_framed = out->jobs_owed = out->vis_zero = 0;
    /* And the two halves of the ready row, zeroed on their own line so the partition is one statement; a half left
       un-zeroed would accumulate across censuses and fire the sum assert at the end of this scan. */
    out->jobs_ready_task = out->jobs_ready_micro = 0;
    out->mem_unframed = 0;
    out->job_w_gap = 0.0;
    out->deliv_ready = out->deliv_framed = out->deliv_owed = 0;
    out->deliv_w_gap = 0.0;
    /* And the two ends of that gap, zeroed beside it because they are only written beside it: a frontier with no
       ready holder states no gap and no counts. */
    out->deliv_w_gap_vis = out->w_top_vis = 0;
    /* And the same for the document-progress gap and its population, written in one branch below. */
    out->cur_deep = 0; out->cur_deep_live = 0; out->cur_deep_w_gap = 0.0;
    memset(&out->cur_deep_top_ops, 0, sizeof out->cur_deep_top_ops);
    memset(&out->cur_deep_ops, 0, sizeof out->cur_deep_ops);
    memset(&out->cand_top_ops, 0, sizeof out->cand_top_ops);
    memset(&out->cand_ops, 0, sizeof out->cand_ops);
    out->observed_members = 0;
    out->observed_env_members = 0;
    memset(&out->observed_oldest, 0, sizeof out->observed_oldest);
    for (int s = 0; s < FLOW_SHARES_N; s++) {
        out->share_work[s] = g_share_work[s];
        out->share_contended_work[s] = g_share_contended_work[s];
    }
    out->observed_picks = g_observed_picks_total;
    out->priced_first_picks = g_priced_first_picks;
    out->assumed_first_picks = g_assumed_first_picks;
    out->observed_w_gap = 0.0;
    memset(&out->observed_top_ops, 0, sizeof out->observed_top_ops);
    memset(&out->observed_ops, 0, sizeof out->observed_ops);
    out->assumed_w_gap = 0.0;
    memset(&out->assumed_top_ops, 0, sizeof out->assumed_top_ops);
    memset(&out->assumed_ops, 0, sizeof out->assumed_ops);
    memset(&out->never_picked_top_ops, 0, sizeof out->never_picked_top_ops);
    memset(&out->never_picked_ops, 0, sizeof out->never_picked_ops);
    for (i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);
        int64_t s = flow_service_notch(f);
        /* And the other side of the away population's identity, computed from the accessor while the maintained
           count is folded below from the family door: every member whose flow_own_silence is non-zero stands away
           from its family's epoch base. A different route from `epoch_away_live` (four incremental statements at
           four sites), so the assertion at the end is a check and a fifth transition site fires. */
        if (flow_own_silence(f) > 0) out->epoch_away_walk++;
        /* The sum the pick uses, not only its terms (flow.h says what went wrong without it). This scan decides
           nothing. */
        double w = flow_weight(f);
        /* And priced where it is taken, as flow_pick prices its own: weight evaluations, so the rows are one
           quantity. This walk skips nothing, so its count is the frontier's size per sample, which makes the
           identity below an assertion. */
        g_scan_weights[FLOW_SCAN_CENSUS]++;
        /* A held member is a snapshot out of the order for good (flow_set_held), and a stub is out of it while it
           is cold, so the front, the floor, every holder a gap is taken from and the never-dispatched population
           are the order's members; the held ones are counted apart. */
        const int ordered = !f->held && !f->cold;
        if (f->held) out->held_members++;
        /* And where this member stands in the document's program table, kept for the deepest row anybody is at
           (flow.h). Rewritten when a deeper member is met and accumulated on an equal one, because the population
           is the members at the maximum. It costs no weighing. `Flow.script_i`, the field cold.c's
           `program_cursors` histogram buckets on, so this maximum can be checked against that histogram's top
           non-empty index. */
        if (!ordered) {
        } else if (!have_cur_deep || f->script_i > cur_deep) {
            have_cur_deep = 1; cur_deep = f->script_i; cur_deep_live = 1; cur_deep_w = w; cur_deep_holder = f;
        } else if (f->script_i == cur_deep) {
            cur_deep_live++;
            if (w > cur_deep_w) { cur_deep_w = w; cur_deep_holder = f; }
        }
        /* How many decisions this flow stands on, read from where its decision state lives: a parked flow's blob,
           or decide.c's live globals for the flow switched in (cold.c's census makes the same split). Asked of every
           member, because the candidates' figure means nothing without it. */
        long dec = 0;
        /* And the position along it, a different number and the one `cand_dec_max` reports. `dec` is the chain's
           length (decide.c: "a caller that wants a DISTANCE TRAVELLED must not take this number: it is the
           denominator"), and an @S candidate is seeded with the whole detecting chain under a cursor of zero, so for
           a candidate only the cursor moves. Both come from where the state lives: `Flow.dec_blob` is NULL exactly
           while a flow runs (engine.c frees it at the switch-in), so a blob-only reading would report zero for the
           incumbent, under-reading whoever holds the thread. The running flow's cursor is decide_cursor(). */
        long cur = 0;

        if (f->dec_blob) { decide_blob_stats(f->dec_blob, &dec, NULL); cur = decide_blob_cursor(f->dec_blob); }
        else if (f == g_running) { decide_live_stats(&dec, NULL); cur = decide_cursor(); }
        if (dec > out->dec_max) out->dec_max = dec;
        /* A position cannot lie outside the path it is on, asserted where both are in one hand. Each source checks
           its own half (decide_blob_cursor against its blob, decide_live_stats and decide_cursor against the live
           vector), and neither sees the pair this loop composes from two calls. */
        DCHECK(cur >= 0 && cur <= dec,
               "the WFQ census composed a replay position outside the path it is a position on — the length and the "
               "cursor must come from the same member's decision state");

        /* The reward rows read the term the order is made of, the family's. Reached per member, so a family with N
           arms contributes its reward N times to these extrema, which is right for a spread (the range the pick sees
           across the members it ranks) and is why `families` is reported beside them: on a one-family frontier the
           spread is zero by structure, and a non-zero one is about several accounts.
           No member may hold more than its account: `Flow.val` is what this member emitted, every point of it
           credited to its family in the same call, so a member above its family is one whose two writers came apart,
           visible otherwise only as a `self_emit` row counting emissions the order never saw. */
        DCHECK(f->val <= acct_family_val(f) ||
               f->family == NULL,   /* departed members are not walked, but the read is stated as the pair */
               "a member of the frontier has emitted more than the fork family it is credited to holds — the "
               "two writers of one emission have come apart, so the order is ranking an account that is "
               "missing findings this member's own ledger already counted");
        if (i == 0 || acct_family_val(f) < out->val_min) out->val_min = acct_family_val(f);
        if (i == 0 || acct_family_val(f) > out->val_max) out->val_max = acct_family_val(f);
        if (acct_family_val(f) == 0.0) out->val_zero++;
        /* And accounts that have earned nothing, whatever coordinate they were placed at: an arrival stands at the
           frontier's virtual time (flow_arrive_at_virtual_time), so a verification or a rebuilt recipe can stand at
           the leader's reward having emitted nothing, outside the zero row and exactly the population a pinned
           `val_min` is about. One field read, because FlowAcct's reward is two quantities. */
        if (f->family && f->family->earned == 0.0) out->val_arrived++;
        /* And the subset whose coordinate is still a reading rather than a tag, which separates an arrival the
           order has never reached from one it served and passed: `valArrived - valUnplaced` is the population that
           held the thread and emitted nothing. Read off the account,
           since placement is a fact every arm reads through one pointer. */
        if (f->family && !f->family->placed) out->val_unplaced++;
        /* And what this member itself put there, the question the account cannot answer: nothing is inherited, so a
           member's ledger is what it emitted since birth. */
        if (f->val > 0.0) out->self_emit++;
        /* How many members stand at zero of the aging's own half, read through flow_own_silence, the quantity the
           order is made of, rather than `Flow.work`, which is that quantity only while its window mark is current. */
        if (flow_own_silence(f) == 0) out->unrun++;
        if (flow_assumed(f) > 0) {
            out->assumed_members++;
            out->assumed_sum += flow_assumed(f);
            if (flow_assumed(f) > out->assumed_max) out->assumed_max = flow_assumed(f);
            if (ordered && (!assumed_holder || w > assumed_w)) { assumed_w = w; assumed_holder = f; }
        }
        /* And the population the row above cannot name: zero own silence is also what an emission by any arm of the
           family produces. A member never handed the thread is the population starvation is about, and `picks` is
           the one field nothing resets. The best weight among them goes to the gap below: how far the most-favoured
           starved member stands behind the pick is the reading, which the count cannot make (flow.h). */
        DCHECK(f->at->share == flow_share_of(f),
               "a member stands in the other share's class — a writer of a fact flow_observed_class reads did not "
               "report it (flow_observed_class_moved)");
        if (flow_observed_class(f)) {
            out->observed_members++;
            if (ordered && (!observed_holder || w > observed_w)) { observed_w = w; observed_holder = f; }
            if (!out->observed_oldest.present || (uint64_t)f->ix_t.seq < out->observed_oldest.seq) {
                int64_t own = 0;

                for (int a = 0; a < f->n_agents; a++) own += (int64_t)f->agents[a].work;
                oldest_holder = f;
                out->observed_oldest.present = 1;
                out->observed_oldest.seq = (uint64_t)f->ix_t.seq;
                out->observed_oldest.cursor = f->script_i;
                out->observed_oldest.own_work = own;
                out->observed_oldest.picks = f->picks;
                out->observed_oldest.step_unit = f->step_unit;
                out->observed_oldest.host_owed = flow_host_owed(f);
                out->observed_oldest.indexed = f->ix_in;
                out->observed_oldest.cold = f->cold;
                out->observed_oldest.written = f->sold != NULL;
                out->observed_oldest.unit = f == g_running ? FLOW_UNIT_RUNNING
                                          : flow_frame(f) ? FLOW_UNIT_PROGRAM
                                          : flow_agent_running(f)->parked ? FLOW_UNIT_PARKED
                                          : flow_job_microtask(f) ? FLOW_UNIT_CHECKPOINT : FLOW_UNIT_BETWEEN;
            }
        } else if (!flow_path_forced(f) && flow_assumed(f) == 0 && flow_against_env(f) > 0 && !f->orphan &&
                   f->cand_src == NULL) {
            out->observed_env_members++;
        }
        if (f->picks == 0 && ordered) {
            out->never_picked++;
            /* The maximum and its width in one pass, without a second weighing: the width resets with the maximum,
               and every later member at exactly that weight joins it. Exact `==` with no epsilon, this file's idiom
               (two members at one weight read one value twice), so the plateau is one the order has. */
            if (!have_never || w > never_w) { never_w = w; have_never = 1; never_at_w = 1; never_holder = f; }
            else if (w == never_w) never_at_w++;
        }
        /* And how the dispatches that did happen were distributed over the members that got them, which
           `never_picked` cannot ask. `never_picked` climbing beside `members` is one answer covering three states.
           A frontier of M members, P of them ever chosen, and T dispatches spent is:
             T / P near 1   the thread reached a fresh member almost every time and the frontier grows faster
                            than one thread serves it: throughput, which no weight change reaches.
             T / P large,
             picks_max
             near T / P     a reachable cohort is swept repeatedly while the tail waits: the order returns members
                            it has served ahead of members it has not, which a weight term must answer for.
             picks_max
             near T         one member holds the thread and the switches are it and one rival trading: a
                            monopolizer the aging term fails to sink, a different repair.
           `picks_live` is the numerator (T over standing members) and `picks_max` tells the second state from the
           third; `members - never_picked` is P. A gauge; `g_picks_total` is the lifetime half, held off the flows,
           and flow.h's row states the identity that ties them. */
        out->picks_live += f->picks;
        if (f->picks > out->picks_max) out->picks_max = f->picks;
        /* Completed units, an observation (flow.h). `vis_max == 0` on a frontier of thousands says no member has
           reached the end of a program, so no queued job can have run, whatever the switch and fork counts say. */
        if (i == 0 || f->visits < out->vis_min) out->vis_min = f->visits;
        if (f->visits > out->vis_max) out->vis_max = f->visits;
        /* And the denominator the optimism term is read over, in work (flow_optimism_den). */
        if (i == 0 || flow_optimism_den(f) < out->opt_den_min) out->opt_den_min = flow_optimism_den(f);
        if (flow_optimism_den(f) > out->opt_den_max) out->opt_den_max = flow_optimism_den(f);
        /* And how many members stand at zero of it, which `vis_min` cannot say (flow.h). */
        if (f->visits == 0) out->vis_zero++;
        /* And how many hold no frame, taken here so it and `members` are one sample from one walk; it separates
           `jobs_ready`'s two zeroes. It is not the job arm's predicate: the split asks flow_stack_empty, which has a
           second half (a compile in progress, `in_compile`), while this row counts `frame == NULL`. The two are a containment, asserted per
           member: the tail's asserts are over totals (`jobs_ready == 0 || mem_unframed > 0`) and cannot see a
           re-spelling of `mem_unframed`, while here the assert and the count read one expression, so a predicate
           that stops containing flow_stack_empty's population fires at the member that breaks it. One-sided by
           design: a member holding no frame inside its row's compile is inside `mem_unframed` and refused by
           flow_stack_empty. A design invariant whose operands live in two functions far
           apart and are edited independently; its absence would show as `jobsReady` or `delivReady` above zero
           beside a `memUnframed` that no ready member is inside, which both tail asserts pass. */
        {
            const int unframed = (flow_frame(f) == NULL);
            DCHECK(!flow_stack_empty(f) || unframed,
                   "a member whose JavaScript execution context stack is empty was not counted as unframed — "
                   "flow_stack_empty refuses a live frame first, so this row's predicate must contain its "
                   "population");
            if (unframed) out->mem_unframed++;
        }
        /* The job backlog split by what it waits on, in the order the engine asks: flow_pick refuses a host-owed
           member, so that comes first; among the rest, HTML §8.1.4.4 "Calling scripts"' clean up after running
           script step 3 ("If the JavaScript execution context stack is now empty, perform a microtask checkpoint")
           is what every job arm of flow_step is under; whatever is left waits on rank, the one class the order can
           move. if/else-if/else, so the classes are disjoint and exhaustive. Asked through the arm's own guard:
           flow_run_one_job's two call sites are guarded on flow_checkpoint_due (`flow_job_microtask &&
           flow_stack_empty`) and the task arm, and flow_stack_empty is that sentence (a live frame or a
           compile in progress), so an edit to the checkpoint's precondition reaches this census.
           `job_w_gap` is `w_top` minus the best weight a ready holder offers, both through flow_weight from one
           walk, so zero says the front of the order is one of these members. Three readings then take opposite
           work: the dispatch does not take them; it takes them and flow_step's ladder declines the job at an arm
           above the one that would run it; or `w_top` and `job_w_max` are not what the dispatch compares.
           `ready_picks_lifetime`, beside `unframed_picks_lifetime`, separates the first two (zero with the superset
           non-zero is the first; above zero with `_jobsRun` flat the second; flow.h's legend at
           `unframed_picks_lifetime`).
           Named residual. Not covered: this row is exact for a microtask and narrower than the question for a task.
           A member satisfying flow_stack_empty that holds a task job while its cursor names a runnable row is
           reached only in arrival order (flow_task_precedes, engine.c's task ladder), so this row calls the job
           rank-ready while the ladder, not the rank, holds it; `jobs_ready_task` sizes that population. Next diff
           builds: the ladder's arm order settled at flow_step, after which reachability is answered there rather
           than inferred from this census. Absence shows as: a census with `jobsReady` above zero and `jobWGap` at
           zero on a run whose lifetime `_jobsRun` never leaves zero, the ordinary state on real documents. */
        {
            int jn = flow_job_pending(f);
            if (jn > 0) {
                if (flow_host_owed(f))         out->jobs_owed   += jn;
                else if (flow_frame(f) != NULL && JS_FlowAtCheckpoint(flow_frame(f))) {
                    /* A frame parked at a microtask checkpoint: flow_next_unit_pass's NEXT_MICROTASK takes its
                       microtasks, and its tasks wait on the frame. */
                    int jt, jm;

                    flow_job_kinds(f, &jt, &jm);
                    out->jobs_framed += jt;
                    out->jobs_ready += jm;
                    out->jobs_ready_micro += jm;
                    if (jm > 0 && ordered && (!have_job_holder || w > job_w_max)) {
                        job_w_max = w;
                        have_job_holder = 1;
                    }
                } else if (!flow_stack_empty(f)) out->jobs_framed += jn;
                else {
                    int jt, jm;

                    out->jobs_ready += jn;
                    /* And split again on the axis that decides which arm of flow_step can take the job (flow.h): a
                       microtask's arm (the checkpoint) stands above the program sequence and a task's below it, so
                       `jobs_ready` calls rank-ready two populations of which one also waits on the ladder. Taken
                       inside the arm that admitted this member, so the queue walk is paid only for the population
                       `mem_unframed` bounds. Both halves come from flow_job_kinds, neither is `jn` minus the
                       other, so the sum asserted at the end of this scan can fail. */
                    flow_job_kinds(f, &jt, &jm);
                    out->jobs_ready_task  += jt;
                    out->jobs_ready_micro += jm;
                    /* The best of them, against which `job_w_gap` is taken: how far the backlog's best claim stands
                       from the front of the queue. */
                    if (ordered && (!have_job_holder || w > job_w_max)) { job_w_max = w; have_job_holder = 1; }
                }
            }
        }
        /* And the same three questions of the reply backlog (flow.h), asked through the delivery arm's own guard
           (flow_stack_empty), the predicate engine.c's arm is written against, as the job rows are. Same
           if/else-if/else shape. `pending_ready` rather than `pending_deliverable_count`: cold_census walks the
           register once per report for the debt, and this needs only whether this member holds one. */
        if (pending_ready(f->pending)) {
            if (flow_host_owed(f))        out->deliv_owed++;
            else if (!flow_stack_empty(f)) out->deliv_framed++;
            else {
                out->deliv_ready++;
                /* The best of them, against which `deliv_w_gap` is taken, a maximum for the job holder's reason. */
                if (ordered && (!have_deliv_holder || w > deliv_w_max)) {
                    deliv_w_max = w; have_deliv_holder = 1; deliv_holder = f;
                }
            }
        }
        if (s > out->svc_max) out->svc_max = s;
        /* And the family this member belongs to, in the same notch, the one the aging reads, so `svc_fam_max`
           against `svc_max` is the order's denominator against one member's share. Read per member, since a family
           has no member of its own to ask; the maximum reaches every family as often as it has arms standing. */
        {
            int64_t fam = flow_family_notch(f);
            /* And which family this is, which the extrema cannot supply: `svc_fam_min == svc_fam_max` holds by
               structure on a one-family frontier (every member reads one `fam_work` through one pointer), where the
               family half can never order, and only contingently on several families, where it is ordering and
               momentarily level. Families can also be born level: a from-baseline flow founds its own family at zero
               work and diverges once charged (flow_age_running bills the running family alone). Counted by
               identity, not value. */
            DCHECK(f->family != NULL,
                   "a live member of the frontier belongs to no fork family — the aging term reads its "
                   "family's service, so this flow is charged zero for every unit its chain burns and "
                   "rides above every member that pays");
            if (f->family && f->family->census_gen != g_wfq_census_gen) {
                f->family->census_gen = g_wfq_census_gen;
                out->families++;
                /* And this family's maintained away count, folded at the one door that visits each family exactly
                   once: `census_gen` makes it a sum over distinct families. */
                out->epoch_away_live += f->family->away_n;
                /* And the root's own branch bucket, opened here where the root is in hand and guarded. A root's
                   bucket holds exactly one member, the root flow (every arm it forks opens a bucket of its own), so
                   once the root flow departs its node is held alive by its children's `up` references while nothing
                   names it through `branch`, and its burn (boot's, on a real page) would be in neither the live sum
                   nor the retired term: the one way the burn identity could fail on a healthy frontier. Once per
                   distinct family per census; the node's own mark makes it idempotent against the member door below,
                   which reaches the same node while the root flow stands. */
                DCHECK(f->family->branch == f->family,
                       "a family root is not its own branch bucket — flow_new points a root's `branch` at itself and "
                       "nothing moves it");
                /* A route's root whose last member left folded its bucket's work into the retired term then; a member
                   that joined it since stands in a bucket of its own (flow_acct_edge). */
                if (!f->family->bucket_folded) branch_take(out, f->family);
            }
            if (fam > out->svc_fam_max) out->svc_fam_max = fam;
            /* And its floor, which says whether the term orders or offsets (flow.h): the pair states how much of the
               family half any comparison can see, exactly zero on a one-family frontier. */
            if (i == 0 || fam < out->svc_fam_min) out->svc_fam_min = fam;
        }
        /* And the branch bucket this member's subtree is counted in, the scope between the member's silence
           (`svc_max`/`svc_min`) and the family root's (`svc_fam_*`, a common offset when everything descends from
           boot): how much of the thread each side of a branch received. Counted by identity with the same mark, each
           bucket opened once per census, so the sum is a partition of the frontier. `br_live_max` against `members`
           is how concentrated the frontier is in one side of one top-level branch; `br_work_max` against `charged_work`
           how concentrated the thread is; `br_born_max` against `br_live_max` separates a bucket that mints without
           bound from one that holds a lot now, which take opposite diffs. Each maximum belongs to whichever bucket
           owns it (the burn maximum is often a departed family root with no live member), so one bucket's
           membership, mint and receipt are read from the crowd rows after this walk. */
        {
            FlowAcct *br, *up;
            int depth;
            up = flow_acct_up(f, &depth, &br);
            DCHECK(br != NULL,
                   "a live member's fork-tree edge names no branch bucket — every mint points a node at one and "
                   "an arm with no node stands in its parent's, so this member's thread time is being charged to "
                   "no side of any branch");
            /* Through two doors, which is the burn identity's soundness: every live bucket must be reached or its
               lifetime burn is in neither the live sum nor the retired term. A non-root bucket is reached by its
               subtree (a node lives only while it has a live-owner descendant, and every descendant names it). A
               family root's is reached through `Flow.family` (it points at the root, whose `branch` is itself),
               opened in the family-root block above, which already tests `f->family` before dereferencing and fires
               once per distinct family; opening it here would dereference in release a pointer only a DCHECK
               guards. The node's own generation stops the root being counted twice while its flow stands. */
            branch_take(out, br);
            /* And how deep the deepest live member sits in the fork tree, taken where the node is in hand: whether
               the tree this engine builds is a star or a chain, a shape every other row is blind to. */
            if (depth > out->br_depth_max) out->br_depth_max = depth;
            /* And which fork minted this member, which the bucket sums away: a bucket is a top-level arm, so the
               rows above cannot say whether an arm minted the crowd at its first branch or four levels down. Keyed on
               `up`, the true fork parent: its writers are flow_acct_edge and flow_acct_own at the fork and acct_compress_dead, which
               runs only from acct_depart on the departing flow's own node, so a live member's edge is written once.
               The parent may be dead and retained by this member, the informative case (a walker that forked N arms
               and finished). Non-root parents only: a fork off a root opens its own bucket (flow_acct_edge's `br`
               expression), so the rows above separate it; the gate uses the same predicate. A gauge over standing
               members that may fall between samples; `br_born_max` is the lifetime question. */
            {
                /* The bucket a child inherits, read back where the children are counted: the write side is
                   flow_acct_edge's choice between its parent's bucket and one of its own, asked here at a
                   second instant. A compression that moved a live member's edge, or a `branch` re-pointed by
                   something other than the fork, separates them. This makes the fan identity at the end hold by
                   construction: a fan cannot outnumber the bucket holding it. The root arm is asserted where the
                   fork decides it, and root-parented members are excluded from the fan by the gate below. */
                DCHECK(up == NULL || up->up == NULL || br == up->branch,
                       "a live member's branch bucket is not its fork parent's — a fork off a non-root joins the "
                       "parent's bucket and nothing else re-points `branch`");
                if (up && up->up) {
                    if (up->fan_gen != g_wfq_census_gen) { up->fan_gen = g_wfq_census_gen; up->fan_n = 0; }
                    up->fan_n++;
                    out->br_fan_sum++;
                    /* The depth is taken with the maximum, since it is a fact about the node holding it; `>` keeps
                       the shallowest of two tied forks, the one nearer the bucket. */
                    if (up->fan_n > out->br_fan_max) {
                        out->br_fan_max = up->fan_n;
                        out->br_fan_depth = up->depth;
                    }
                }
            }
        }
        /* The floor, over every member (flow.h): a frontier holding one never-run flow reads 0, and that is the
           answer, the case the aging term was priced for. `svc_max` read the other way, same scan and unit. */
        if (i == 0 || s < out->svc_min) out->svc_min = s;
        if (ordered && (!have_ordered || w < out->w_min)) { out->w_min = w; have_ordered = 1; }
        /* The fitness term's range: its floor is 0 by the type (flow.h), so the maximum is the range. Over every
           member, because the bound below is over every member's weight. */
        { double d = flow_distance(f); if (d > out->dist_max) out->dist_max = d; }
        /* And the same questions of the candidates alone (flow.h). `cand_src` is what a candidate session is, and
           engine.c copies it to a sibling, so this counts the search's whole live population. */
        if (f->cand_src) {
            if (ordered && (!cand_holder || w > out->cand_w_max)) { out->cand_w_max = w; cand_holder = f; }
            out->cand_members++;
            if (flow_own_silence(f) == 0) out->cand_unrun++;   /* the order's quantity, as the row above */
            if (s > out->cand_svc_max) out->cand_svc_max = s;
            /* The cursor, not the length: the length is constant from the instant a candidate is seeded, so it
               cannot say how far the best of them has got (flow.h). */
            if (cur > out->cand_dec_max) out->cand_dec_max = cur;
        }
    }
    /* The conservation identity the pick rows are defined by, asserted: every dispatch is credited to exactly one
       member at flow_credit_pick, a member's count starts at 0 at flow_new and no fork carries it, and flow_remove
       moves it into `g_picks_departed` on the one line that can still read it, so the halves partition the total
       and flow.h's `(picks_lifetime - picks_live) / departures` divides a numerator by its own population. Both
       asserts stand: the equality holds with a negative departed total and the inequality does not, so the pair
       separates a lost credit from a fabricated one. Over the published fields (`out->`), so the dev build and the
       document check the same three integers. */
    DCHECKF(out->picks_live + out->picks_departed == out->picks_lifetime,
            "solver/flow.c: live members hold %lld dispatches and departed members took %lld, against %lld made — "
            "flow_credit_pick credits each dispatch to one member and flow_remove moves a departing member's share, "
            "so the two must partition the total",
            (long long)out->picks_live, (long long)out->picks_departed, (long long)out->picks_lifetime);
    DCHECK(out->picks_live <= out->picks_lifetime,
           "the frontier's live members hold more dispatches than the scheduler has made — flow_credit_pick raises "
           "both and is the only writer of either");
    /* And the same for the unframed subset: raised in one statement block of flow_credit_pick (an `if` beside a
       `++`), so the inequality fails only on an edit giving one of them a second writer, which would make every
       reading of the pair about two dispatch paths. */
    DCHECK(out->unframed_picks_lifetime <= out->picks_lifetime,
           "the scheduler dispatched an unframed member more often than it dispatched at all — flow_credit_pick "
           "raises the unframed count inside the block that raises the total");
    /* And the inner one: the ready count is raised inside the outer `if`, so this fails only on an edit that lifts
       it out, which would make `readyPicksLifetime` a count over a population `unframedPicksLifetime` is not drawn
       from. */
    DCHECK(out->ready_picks_lifetime <= out->unframed_picks_lifetime,
           "the scheduler dispatched a ready job holder more often than an unframed member — the ready count is "
           "raised inside the unframed count's `if` in flow_credit_pick");
    /* The most crowded live bucket's own three numbers, from the node the walk retained (flow.h says which three
       states they separate and why three extrema cannot). This is the second reading of that bucket's membership
       pair; branch_take folded the first into a running maximum, and the identity below compares them. Once per
       census: three loads and a subtraction off a pointer in hand. NULL means no live bucket was seen, which the
       assert below says cannot happen with members standing; the rows then keep the reset's zero, and
       `br_crowd_live` tells that zero from a standing crowd never charged. */
    if (g_wfq_census_crowd) {
        const FlowAcct *cr = g_wfq_census_crowd;
        out->br_crowd_live = cr->sub_born - cr->sub_gone;
        out->br_crowd_born = cr->sub_born;
        out->br_crowd_work = cr->sub_work;
    }
    g_wfq_census_crowd = NULL;
    /* And the biggest-minting bucket's three, from the other retained node (flow.h says why the crowd's selector
       cannot reach this arm). The same cost. `sub_gone` is read directly rather than derived, so live plus shed is
       this node's `sub_born` by a path the fold never took. NULL means no live bucket was seen: `sub_born >= 1` for
       every bucket and `br_born_max` starts at 0, so the first live bucket sets both the maximum and this pointer. */
    if (g_wfq_census_minter) {
        const FlowAcct *mn = g_wfq_census_minter;
        out->br_minter_live = mn->sub_born - mn->sub_gone;
        out->br_minter_gone = mn->sub_gone;
        out->br_minter_work = mn->sub_work;
    }
    g_wfq_census_minter = NULL;
    top = flow_best();
    /* The held count two ways: this walk's, against the one flow_set_held maintains. Every row above that
       excludes a held member is a reading of the order only while the two agree. */
    DCHECKF(out->held_members == flow_held_count(),
            "the WFQ census walked %ld held member(s) and flow_set_held counts %d — the held flag and its count "
            "have come apart, so the order's rows are taken over a population nothing else agrees on",
            out->held_members, flow_held_count());
    /* A frontier with a member of the order has a front. flow_best is flow_pick_walk over every member but the
       held ones, which no dispatch can reach; a NULL with such a member standing would be the pick hiding part of
       the order from its own maximum. Every row derived from `top` stays at zero without a top, and a zero turn is
       an ordinary reading for a leader that just emitted, so the assert makes the zeros below mean only an order
       with no member. The `if` stays because it keeps these reads off a NULL in release, where the DCHECK is
       compiled out. */
    DCHECK((top != NULL) == (g_flows_n > out->held_members + g_cold_n) && (top == NULL || !top->held),
           "the WFQ census's front is a held member, or it is absent while a member of the order stands — "
           "flow_best excludes exactly the held members, so every row derived from the top would describe a "
           "member no dispatch can pick, or silently read as a zero");
    if (top) {
        /* And the front of the order, in the order's quantity: the reward flow_queue_weight reads, the top flow's
           family's. `top->val` is one member's own ledger, which the pick never consults. */
        out->val_top = flow_reward(top);
        out->w_top = flow_weight(top);
        /* And the front's aging and turn, which `val_top` cannot say: `top_svc_fam` is the work the leading account
           has been given against its ledger, and `top_svc` the turn that orders members of one family (flow.h). Read
           through the aging term's notch functions, so the census and the weight share a unit. */
        out->top_svc = flow_service_notch(top);
        out->top_svc_fam = flow_family_notch(top);
        /* And how many times the front's account has emitted, each restarting its members' turns. Read off the account,
           since flow_credit_emit is that field's only writer, once per credit (flow.h has the sweep reading with
           `picks_max`). The cast narrows the uint64 field (wide so a wrap cannot alias a stale window mark) and is
           asserted, since a row gone negative would read as a leader change. */
        DCHECK(top->family != NULL && top->family->emit_gen <= (uint64_t)INT64_MAX,
               "the leading account's emission count does not fit the signed row that reports it");
        /* Guarded like its neighbours, so this is not a release-mode dereference of `top->family` guarded only by
           the DCHECK above: every other front row reaches the account through an accessor that answers 0 for a
           departed node (acct_family_val, acct_family_work, flow_own_silence), and a departed front reports the same
           0 here. The invariant is asserted one line up, where it names the site. */
        out->top_forgiven = top->family ? (int64_t)top->family->emit_gen : 0;
        /* And the identity that defines it, asked of the ledger: an account has been credited exactly when its
           generation has advanced, both ways, since flow_credit_emit raises `earned` and bumps `emit_gen` in one
           function with no return between. Asked of `earned`, not the reward (`base + earned`): an arrival is placed
           at the frontier's virtual time and holds a reward it did not emit with `emit_gen` at zero, so an identity
           over the sum would fire the first time an arrived account leads. It catches a second writer: a bump on an
           account that earned nothing, or earnings that never forgave their window. */
        DCHECK(top->family == NULL ||
               ((out->top_forgiven > 0) == (top->family->earned > 0.0)),
               "the leading account's `earned` ledger and its emission count disagree about whether it has "
               "emitted — flow_credit_emit raises both and is the only writer of either (an arrival's placed reward "
               "is not `earned`)");
    }

    /* The front is one of the members this scan walked, so its silence lies inside the extrema the walk collected.
       The extrema and these readings come from two traversals of what must be one population; a leader outside its
       frontier's range is a member the walk never visited, or flow_best returning a departed flow. */
    DCHECK(!top || (out->top_svc >= out->svc_min && out->top_svc <= out->svc_max),
           "the WFQ census reports the front of the order standing outside the own-silence range its own walk "
           "collected — flow_best returns a member of the frontier this scan just enumerated, so the leader "
           "cannot be outside its extrema unless the two are reading different populations");
    DCHECK(!top || (out->top_svc_fam >= out->svc_fam_min && out->top_svc_fam <= out->svc_fam_max),
           "the front of the order's family silence lies outside the range the census walk collected — the leader's "
           "account is one this scan reached through its members");

    /* How far the job backlog stands behind the front (flow.h), taken here because it is a difference against a top
       the scan cannot know, and left at 0 when nothing waits on rank; `jobs_ready` beside it tells the two apart. */
    if (have_job_holder && top) out->job_w_gap = out->w_top - job_w_max;

    /* And the same difference for the reply backlog, left at 0.0 when nothing waits on rank, so `deliv_ready` tells
       "nobody waits on the order" from "the front holds an undelivered reply" (flow.h). */
    if (have_deliv_holder && top) {
        out->deliv_w_gap = out->w_top - deliv_w_max;
        /* And the term the gap is made of, at both ends, set in the same branch as the gap and nowhere else, so a
           non-zero gap comes with two counts about its two members and a zero gap with two zeros (flow.h). */
        out->deliv_w_gap_vis = deliv_holder->visits;
        out->w_top_vis = top->visits;
        DCHECK(out->deliv_w_gap_vis >= 0 && out->w_top_vis >= 0,
               "a WFQ census read a negative visit count at one end of the delivery gap — `visits` is raised "
               "only by flow_credit_visit and reset by nothing, so a negative one is a count that cannot exist");
    }

    /* And the same difference for members the scheduler has never chosen, left at 0.0 when there are none, so
       `never_picked` tells "nobody is starved" from "the most-starved member stands at the front" (flow.h). */
    if (have_never && top) {
        out->never_picked_gap = out->w_top - never_w;
        /* And the plateau is the front's only when the best starved member stands on it, hence the exact equality:
           a member a hair behind the front is separated, which is the question. Left at 0 otherwise. */
        if (never_w == out->w_top) out->never_picked_at_top = never_at_w;
        flow_weight_operands(top, &out->never_picked_top_ops);
        flow_weight_operands(never_holder, &out->never_picked_ops);
        DCHECK(out->never_picked_top_ops.w == out->w_top && out->never_picked_ops.w == never_w,
               "the neverPickedGap operands were read off members whose weights are not the gap's two ends — the "
               "front and the best never-dispatched member are the two the walk recorded");
    }

    /* And the oldest observed-class member's operands, so a reader names the term that ranks the front over it. */
    if (oldest_holder && !oldest_holder->held && !oldest_holder->cold)
        flow_weight_operands(oldest_holder, &out->observed_oldest.ops);
    /* And how far the front stands ahead of the observed world's best member (flow.h's `observed_ops`). */
    if (observed_holder && top) {
        out->observed_w_gap = out->w_top - observed_w;
        flow_weight_operands(top, &out->observed_top_ops);
        flow_weight_operands(observed_holder, &out->observed_ops);
        DCHECK(out->observed_top_ops.w == out->w_top && out->observed_ops.w == observed_w,
               "the observedWGap operands were read off members whose weights are not the gap's two ends — the "
               "front and the observed world's best member are the two the walk recorded");
    }
    flow_site_census(out);
    if (cand_holder && top) {
        flow_weight_operands(top, &out->cand_top_ops);
        flow_weight_operands(cand_holder, &out->cand_ops);
        DCHECK(out->cand_top_ops.w == out->w_top && out->cand_ops.w == out->cand_w_max,
               "the candTerms operands were read off members whose weights are not `w_top` and `cand_w_max`");
    }
    if (assumed_holder && top) {
        out->assumed_w_gap = out->w_top - assumed_w;
        flow_weight_operands(top, &out->assumed_top_ops);
        flow_weight_operands(assumed_holder, &out->assumed_ops);
        DCHECK(out->assumed_top_ops.w == out->w_top && out->assumed_ops.w == assumed_w,
               "the assumedWGap operands were read off members whose weights are not the gap's two ends — the "
               "front and the assumed worlds' best member are the two the walk recorded");
    }

    /* And how far the front stands ahead of the members that have run furthest through the document, one branch so
       the cursor, its population and the distance are all about members this scan found or all zero (flow.h says
       what it separates and why no term may read it). */
    if (have_cur_deep && top) {
        out->cur_deep = cur_deep;
        out->cur_deep_live = cur_deep_live;
        out->cur_deep_w_gap = out->w_top - cur_deep_w;
        flow_weight_operands(top, &out->cur_deep_top_ops);
        flow_weight_operands(cur_deep_holder, &out->cur_deep_ops);
        DCHECK(out->cur_deep_top_ops.w == out->w_top && out->cur_deep_ops.w == cur_deep_w,
               "the curDeepWGap operands were read off members whose weights are not the gap's two ends — the front "
               "and the best member at the deepest row are the two the walk recorded");
    }

    /* What a sample cost: this function weighs every member in its own walk and the order's members again inside
       flow_best, so flow_best's weighings must equal the members enumerated less the held ones. Another filter added
       to flow_best or a `continue` added to the walk would make the census's price and population differ. A reader of `scanCensusWeights` alone prices a
       sample at one frontier; the second is charged to the shared OTHER entry (the host's read and the pager's tail
       run under it), which is why `other_before` brackets the call. */
    DCHECK(g_scan_weights[FLOW_SCAN_OTHER] - other_before == (long)(g_flows_n - out->held_members - g_cold_n),
           "the census and the flow_best inside it weighed different numbers of members — a sample weighs every "
           "member once and the order's members a second time, so one of the walks acquired a filter");
    /* And non-negative by the same construction: `w_top` is flow_best's maximum over the order's members, and a
       never-dispatched member is one, read through the same flow_weight in the same scan. The row answers whether a
       starved member is outranked or merely unchosen, which a wrong sign inverts. */
    DCHECK(out->never_picked_gap >= 0.0,
           "the census reports a never-dispatched member above the front of the queue — flow_best's maximum is over "
           "the members this scan walks, so the two are not reading one comparator");
    /* And the width counts within the gap's population: both are collected in the one branch that tests
       `picks == 0`, so a width above the count is a member the population never admitted. */
    DCHECK(out->never_picked_at_top <= out->never_picked,
           "the WFQ census reports more never-dispatched members standing at the front of the order than there "
           "are never-dispatched members at all — the width and the count are collected in one branch over one "
           "population, so they have stopped being about the same set and the plateau row is a fact about the "
           "instrument");
    /* And the two rows agree whether the starved tail touches the front: the width is non-zero exactly when the best
       starved weight is `w_top`, one comparison spelled twice, so a tolerance added to one row's notion of "at the
       front" fires here. Conditioned on a non-empty population, since both rows are zero when nothing is starved. */
    DCHECK(out->never_picked == 0 ||
           ((out->never_picked_at_top > 0) == (out->never_picked_gap == 0.0)),
           "the census's starvation width and gap disagree about whether the starved tail touches the front — the "
           "width is non-zero exactly when the best starved weight is the top");

    /* And non-negative by construction, an assertion and not a clamp: `w_top` is flow_best's maximum over every
       member, and a ready job holder is one of them read through the same flow_weight. It fires on an edit (a filter
       hiding a member from flow_best's maximum, or a second reading of the weight), either of which would make
       `job_w_gap` a number about the instrument. */
    DCHECK(out->job_w_gap >= 0.0,
           "the census reports a job backlog above the front of the queue — flow_best's maximum is over the members "
           "this scan walks, so the two are not reading one comparator");
    /* And the count and the gap are about one population: `job_w_gap` is written only under `have_job_holder`, which
       only the ready arm raises (solver/result.c's job-row banner pairs them). It catches a maximum widened to a
       framed or host-owed holder. One-sided: a non-zero count with a zero gap says the backlog's best claim stands
       at the front, the row's point. */
    DCHECK(out->jobs_ready > 0 || out->job_w_gap == 0.0,
           "the census states a job backlog's gap while counting no rank-ready job — the gap is written only for a "
           "holder the ready arm admitted");
    /* And the two kinds of ready job sum to the ready count, all three in one hand. The total accumulates the queue's
       `length` and the halves a walk of its records, so this can fail on an edit that moves one accumulation site or
       a reset that stopped covering one half. engine/build.mjs asserts it again, since this is compiled out of a
       release build its reader still runs over. */
    DCHECK(out->jobs_ready_task + out->jobs_ready_micro == out->jobs_ready,
           "the census's two kinds of rank-ready job do not sum to the ready count — the total is the queue's length "
           "and the halves a walk of its records, so the two are not one sample");
    /* And the reply backlog's gap is non-negative by the same construction. */
    DCHECK(out->deliv_w_gap >= 0.0,
           "the census reports a reply backlog above the front of the queue — flow_best's maximum is over the "
           "members this scan walks, so the two are not reading one comparator");
    /* And its count and the three fields written with it (the gap and the visit counts at its ends) are about one
       population: all three are written in the one branch `have_deliv_holder` guards, which only the ready arm
       raises, so any of them set with `deliv_ready` at zero is that branch with a second writer. */
    /* And the document-progress gap is non-negative, for `never_picked_gap`'s reason: the member it is from is one of
       the members flow_best maximises over. */
    DCHECK(out->cur_deep_w_gap >= 0.0,
           "the census reports a negative gap to the deepest member of the program table — `w_top` is the maximum "
           "over every member, including that one");
    /* And its population cannot exceed the frontier: both come out of one walk over `g_flows_n`, so this fails on a
       `continue` added above the collection or a second source of members. */
    DCHECK(out->cur_deep_live <= out->members,
           "a WFQ census counted more members standing at the deepest program row than the frontier holds — "
           "both numbers come out of one walk of the registry, so a count above the population is that walk "
           "having been given a second source of members");
    /* And the three are written together or not at all, the delivery triple's check one row over. The converse is
       not asserted: a frontier wholly at row 0 reports `cur_deep` 0 with `cur_deep_live` the whole frontier, a fresh
       document. */
    DCHECK(out->cur_deep_live > 0 || (out->cur_deep == 0 && out->cur_deep_w_gap == 0.0),
           "the census states a deepest program row or its gap with no member standing there — the cursor, its "
           "population and the gap are written in one branch");
    DCHECK(out->deliv_ready > 0 ||
           (out->deliv_w_gap == 0.0 && out->deliv_w_gap_vis == 0 && out->w_top_vis == 0),
           "the WFQ census states a reply backlog's distance from the front of the order, or the visit counts "
           "at its two ends, while counting no reply that waits on rank — all three are written in the one "
           "branch the ready arm opens, so a reading with no population under it means they have stopped "
           "being about the set `delivReady` counts");

    /* The family count is bracketed by the population it partitions: zero families with members standing is the mark
       not being taken (and would read "one family" for every frontier), and more families than members is a family
       counted twice, a stale generation aliasing a fresh node. */
    DCHECK((out->members == 0) == (out->families == 0),
           "the WFQ census counted families and members inconsistently — a frontier with members belongs to at "
           "least one family and an empty one to none, so this is the family mark not being taken, and the row "
           "that says whether the aging term's family half can order anything reads the same for every run");
    DCHECK(out->families <= out->members,
           "the WFQ census counted more fork families than there are flows to belong to them — a family is "
           "counted through its arms, so this is one node counted twice and the number is a property of the "
           "scan rather than of the frontier");

    /* The census accounts for the order it reports, which makes it a measurement of flow_weight rather than a
     * hand-kept list of fields. `w_top - w_min` is the observed spread; each term contributes at most its own
     * range, and the range of a sum is at most the sum of the ranges, so the spread is bounded by the ranges this
     * struct reports. Written over flow_weight, as flow_fork_inherit's equality is, so a term entering the weight
     * with no row here fires at the census. The 1e-9 covers the FPU. A function evaluated only inside the condition, side-effect-free, so release never
     * computes it. `top` NULL is an empty frontier, which has no spread. */
    DCHECK(!top || out->w_top - out->w_min <= wfq_accounted_spread(out) + 1e-9,
           "the WFQ census reports an order spread wider than the term ranges it reports can account for — "
           "flow_weight has a term this census cannot see, so every reading taken from it (which term is "
           "ordering the frontier, whether the aging is measuring one flow or all of them) is a statement "
           "about an instrument rather than about the run");
    /* And whether the order is deciding anything at all, which every row above presupposes: they describe the order
       over the members standing now, and a comparator schedules only a set something consumes. Lifetime counters
       (flow.h's rows), the frontier's arrival and departure processes, so `arrivals / picksLifetime` is what the
       census is conditional on. The banner at `g_arrivals` says why `rankChanges` is not this. */
    out->arrivals   = g_arrivals;
    out->departures = g_departures;
    /* And whether the order was ever offered anything to order by; the banner at `g_credit_calls` names the two
       states a zero reward band hides and why the dropped arm is correct. */
    out->credit_calls   = g_credit_calls;
    out->credit_paid    = g_credit_paid;
    out->credit_dropped = g_credit_dropped;
    /* The identity defining the partition, with all three in hand: the total is raised at flow_credit_emit's single
       entry and each arm on the line that decides it, so a third exit added later fires here. */
    DCHECK(out->credit_calls == out->credit_paid + out->credit_dropped,
           "the credit partition does not add up — flow_credit_emit's arms are supposed to be exactly two and "
           "the total is raised at its one entry, so a third exit has been added that leaves the order's own "
           "ledger unaccounted for, and `creditsDroppedLifetime` is about to be published as the count of "
           "findings no account could be given when it is a count of something narrower");
    /* The identity defining arrivals and departures, with all three terms in hand, which makes the pair checkable on
       the published document. Each has one writer (flow_new's append, flow_remove's swap-remove), so a second writer
       (a frontier trim, an eviction, a host reaching into the registry) fires here. */
    DCHECK(g_arrivals - g_departures == (int64_t)out->members,
           "the frontier's arrivals minus departures do not equal its members — flow_new and flow_remove are each "
           "count's only writer, so a member joined or left the registry another way");
    /* The two spellings of "unframed" are a containment, not an identity: the ready arm is reached through
       flow_stack_empty, whose first line is `if (flow_frame(f)) return 0;`, so every member it admits is inside
       `mem_unframed` (`flow_frame(f) == NULL`) by construction. What this still catches is a ready count with nothing
       unframed under it; a re-spelling of `mem_unframed` is caught per member in the walk. One-sided: `mem_unframed
       > 0` with no ready job is the second silence, the state this row was added to name (flow.h). */
    DCHECK(out->mem_unframed >= 0 && out->mem_unframed <= (long)out->members,
           "the count of members holding no frame is outside the frontier it was taken over — it is raised "
           "once per member on the same walk that sets `members`, so a figure outside [0, members] means the "
           "two are no longer one sample and the pair that separates `jobsReady`'s two zeroes is not a pair");
    DCHECK(out->jobs_ready == 0 || out->mem_unframed > 0,
           "the census reports rank-ready jobs while every member holds a frame — the ready arm is reached only "
           "through flow_stack_empty, which refuses a live frame, so `mem_unframed` was re-spelled");
    /* And the same containment for the reply backlog, which needs its own assert: a frontier holding a deliverable
       reply and no queued job (`jobsReady: 0`, `delivReady > 0`) is ordinary, and in it the job assert cannot fire
       whatever `mem_unframed` has become. */
    DCHECK(out->deliv_ready == 0 || out->mem_unframed > 0,
           "the census reports rank-ready replies while every member holds a frame — the ready arm is reached only "
           "through flow_stack_empty, which refuses a live frame, so `mem_unframed` was re-spelled");
    /* And the two identities that define the branch rows, exact because each event has one writer. Membership:
       every live member belongs to exactly one bucket (`branch`, or its parent's before its node is minted, is set
       once at its mint), and the walk opens each bucket once, so the live counts partition the frontier;
       a sum below `members` is a member counted nowhere and one above it a member counted twice. Burn: every
       unit of work charged in flow_age_running lands on one bucket's `sub_work`, and a bucket is freed only once nothing
       in its subtree is live, when acct_unref folds its total into the retired term, so the thread this instance
       spent
 is attributed at every instant (`brWorkLifeMax / chargedWorkLife` is the concentration reading). All terms
       are published, so both are checkable on the emitted document. */
    /* The away population counted two ways: four incremental statements at four sites summed over the distinct
       families, against this walk asking flow_own_silence of every member. A difference is a transition site the
       incremental side does not have, a fifth writer of `work`, `work_gen` or `family`. Asserted, not only published,
       because the four sites were enumerated by reading writers, and an enumeration cannot state its own
       completeness. Both sides are published. */
    DCHECK(out->epoch_away_live == out->epoch_away_walk,
           "the maintained away-from-base count disagrees with a direct walk — a writer of `Flow.work`, "
           "`Flow.work_gen` or `Flow.family` outside the four maintained sites moves members across the base, or one "
           "of the four counts the wrong family (acct_depart must read before clearing either pointer)");
    DCHECK(out->br_live_sum == (long)out->members,
           "the frontier's branch buckets do not partition its members — each live member belongs to one bucket and "
           "each bucket is opened once per census");
    /* And a frontier with members standing has a thinnest bucket somebody stands in: every live member's bucket is
       taken by the member door with a live count of at least one. The partition identity above cannot say it, since
       it is satisfied by any set of buckets whose live counts sum correctly, empty ones included. */
    DCHECK(out->members == 0 || out->br_live_min > 0,
           "the census reports members standing and no live branch bucket — every live member stands in a bucket "
           "with a live count of at least one");
    /* And the mint pair against the live pair it is folded beside, which makes the two pairs readings of one
       population: `sub_born = live + sub_gone` with `sub_gone >= 0`, so over one set of buckets each
       end of the mint pair dominates its opposite number. The two pairs are written by two statements in
       branch_take, kept to one population only by a shared guard: a minimum over every taken bucket would let a
       departed root's single-member bucket drag `br_born_min` to 1 beneath a `br_live_min` of 2, which fires here. */
    DCHECK(out->br_born_min >= out->br_live_min && out->br_born_max >= out->br_live_max,
           "a branch bucket's lifetime mint count is below its own live membership — `sub_born` is `live` "
           "plus everything that has ever departed the bucket, so this is the mint extrema and the live "
           "extrema ranging over two different sets of buckets");
    /* And the crowd triple against the row it is selected by, which says the three describe one bucket: the left is
       a dereference of the retained node after the walk, the right a running maximum folded during it, and they agree
       only while one statement moves both. Writing the rows at the maximum's assignment would compare a statement
       with itself. */
    DCHECK(out->br_crowd_live == out->br_live_max,
           "the bucket retained as the most crowded does not hold the live maximum — the pointer and the maximum are "
           "moved by one statement in branch_take");
    /* And that bucket inside the population the other extrema ranged over, a different break: the crowd going
       through the same folds as the mint and burn extrema. A bucket reached by one door and not the others would
       make every coincidence reading ("is the crowd also the hungriest arm, the one that took most arms") compare
       two populations. One-sided, because a maximum bounds the set the crowd belongs to. (Asserted after the
       minter pair below.)
       And the minter triple against its selector, the same form for the other pointer. Written as a sum, not a
       second `born` field: live (`sub_born - sub_gone`) plus shed (`sub_gone`) reaches `sub_born` by a path the
       fold never took, and it is the one check on `br_minter_gone`, which no extremum bounds. */
    DCHECK(out->br_minter_live + out->br_minter_gone == out->br_born_max,
           "the bucket retained as the biggest minter does not hold the mint maximum — live plus shed is the "
           "lifetime mint count, and the pointer and the maximum are moved by one statement in branch_take");
    /* And that bucket inside the populations the other rows ranged over, as the crowd's pair: the live extremum and
       the held-burn accumulator, so `br_minter_work / br_held_work`, the reading the triple exists for, is a fraction
       of a denominator its numerator is drawn from. One-sided: a maximum and a sum bound sets the minter is in. */
    DCHECK(out->br_minter_live <= out->br_live_max && out->br_minter_work <= out->br_held_work,
           "the biggest-minting live branch bucket holds more members than the live maximum, or more thread "
           "time than the live buckets hold between them — an extremum and a sum are upper bounds over a set "
           "this bucket belongs to, so this is the minter being reached through a door the live fold or the "
           "held-burn accumulator is not under, and its share of the thread is about to be published against "
           "a population it is not part of");
    DCHECK(out->br_crowd_born <= out->br_born_max && out->br_crowd_work <= out->br_work_max,
           "the fattest live branch bucket's own mint count or receipt is above the maximum the census took "
           "across the buckets it reached — an extremum is an upper bound over a set the crowd belongs to, so "
           "this is the crowd being reached through a door the extrema are not folded under, and the "
           "coincidence readings the crowd rows exist for are about to compare two different populations");
    /* And the burn split, the denominator half: two accumulators in the two arms of branch_take's one condition, so
       this fails if an arm stops firing or the live guard comes apart from the live extrema's. With the identity
       below, every charged unit lands in one of three published places (a bucket somebody stands in, a taken
       empty bucket, a bucket whose subtree departed), checkable on a release document. */
    DCHECK(out->br_held_work + out->br_empty_work == out->br_work_sum,
           "the work of live and empty branch buckets does not sum to the time attributed to buckets — "
           "branch_take raises the two in the two arms of one condition");
    DCHECKF(out->site_work - (g_running ? g_running->site_banked : 0) == out->charged_work,
            "the work charged to code sites (%lld, less what the open step banked) is not the work charged (%lld) — a "
            "charge left a share on the family alone, or bypassed flow_age_running", (long long)out->site_work,
            (long long)out->charged_work);
    DCHECKF(out->compile_work + out->frameless_work <= g_charged_retired,
            "the compile (%lld) and frameless (%lld) shares of the charged steps exceed what their paths retired (%lld)",
            (long long)out->compile_work, (long long)out->frameless_work, (long long)g_charged_retired);
    DCHECK(out->br_work_sum + out->br_retired_work == out->charged_work,
           "the work attributed to branch buckets plus the retired term does not equal the time charged — "
           "every unit lands on one bucket, and a freed bucket's total is folded into the retired term");
    /* And the fan against the bucket holding it, which makes `br_fan_max / br_fan_sum` a reading inside the buckets:
       every member the fan counts sits under a non-root parent, a fork off a non-root joins its parent's bucket, so
       one fan's members are live members of one bucket. The two sides have different writers (the member walk; the
       `sub_born - sub_gone` maintained at flow_acct_edge and acct_depart), so a missed `sub_gone` or a `branch`
       re-pointed by anything but the fork separates them. An identity `br_fan_sum + <root-parented> == members` is
       not written: both terms would be raised once per trip of this loop, a loop counter compared with itself. */
    DCHECK(out->br_fan_max <= out->br_live_max,
           "a fork's live children outnumber the branch bucket they were forked into — a fork off a non-root joins "
           "its parent's bucket, so a departure left `sub_gone` unraised or something other than the fork moved "
           "`branch`");
    /* And the depth against the fan it belongs to: `br_fan_depth` 0 is how a reader is told there is no fan, and a
       real fan never stands at 0, since its node has a parent (the door tests `up->up`) and flow_acct_edge wrote
       `depth = parent->depth + 1`. The two fields have two writers, and the compression moves `up` while leaving
       `depth`, so they can disagree. */
    DCHECK(out->br_fan_max == 0 || out->br_fan_depth > 0,
           "the census reports a deep fork at fork-tree depth 0 — a fan's node has a parent and flow_acct_edge "
           "wrote its depth, so `up` names a node no fork attached or `depth` was not written");
    (void)c_alloc_block_watch_take(block_outer);
}

/* The four questions, each a seed, a filter or a direction over the one scan above. */
Flow *flow_best(void) { return flow_pick_walk(FLOW_SCAN_OTHER); }

/* Which flow should hold the thread: the dispatch loop's pick, of the share that is due, defending the incumbent on a
   tie inside its own share and, while its turn lasts (`turn`), against a member above it by no more than
   FLOW_TURN_MARGIN. A question that is not a dispatch asks only whether any member can run, so it moves no share. */
Flow *flow_next_to_run(const Flow *incumbent, bool turn, FlowScan why) {
    const FlowShare share = why == FLOW_SCAN_NEXT ? flow_share_dispatch()
                          : g_ix_n[FLOW_SHARE_OBSERVED] > 0 ? FLOW_SHARE_OBSERVED
                          : g_ix_n[FLOW_SHARE_PROOF] > 0 ? FLOW_SHARE_PROOF : FLOW_SHARE_EXPLORED;

    return flow_pick(share, incumbent && incumbent->at->share == share ? incumbent : NULL, NULL, turn, why);
}

double flow_turn_margin(const Flow *held)
{
    return flow_short_of_park(held) ? INFINITY : held->row ? 0.0 : FLOW_TURN_MARGIN;
}

bool flow_turn_yields(const Flow *held, const Flow *rival) {
    return flow_weight(rival) - flow_weight(held) > flow_turn_margin(held) || (held->row && !flow_short_of_park(held));
}

/* Who the incumbent defends against: its own share's order with the incumbent taken out rather than seeded in, since
   the hook applies the strict comparison itself; seeded, it would answer `cur` and compare a flow with itself. The
   other share's turn comes where the quantum ends, at the pick. */
Flow *flow_rival_of(const Flow *cur) { return flow_pick(cur->at->share, NULL, cur, false, FLOW_SCAN_RIVAL); }


Flow *flow_worst(const Flow *exclude) {
    int64_t entries = 0, weighed = 0;
    Flow *tail;
    /* Every member, runnable or not, which is what eviction is about: a flow waiting on the host cannot use the
       thread, so the pick skips it, but it still occupies RAM and is the cheapest member to page, since its recipe
       re-issues the request it waits on. The indexed members answer through the index; the host-owed ones are out
       of it and are weighed on their list. The one inversion is `exclude`: the flow switched in cannot be written
       out (its decision state is live in decide.c, its delta applied), so if it is the lowest the tail outranks it;
       this corrects itself at the next context switch. flow_ix_check asserts the answer against a scan per census.
       Named residual. Not covered: the host-owed members are weighed one by one, O(host-owed) per ask. Next diff
       builds: the owed members in a tail structure of their own, re-keyed where their marks move. Absence shows as:
       `scanOtherWeights` per reclaim rising with the host-owed population on a page whose members wait on the
       host. */
    g_scan_runs[FLOW_SCAN_OTHER]++;
    tail = flow_tail_of(exclude, &entries, &weighed);
    DCHECK(!tail || (!tail->assembling && !tail->cold),
           "the pager's tail is a sibling still being assembled or a stub — both are out of every query by "
           "construction, so the index or the host-owed list still holds one");
    g_scan_weights[FLOW_SCAN_OTHER] += weighed;
    g_ix_entries += entries;
    return tail;
}

#if APICLIENT_DEV
/* flow_remove's visitor over flow_roots_each: a holding still present at the removal, which flow_release gives back
   for every kind but the functions the removal itself releases. */
static void flow_root_released_value(FlowRootKind k, JSValueConst v, void *arg)
{
    (void)arg;
    DCHECKF(k == FLOW_ROOT_FN || k == FLOW_ROOT_CLAIM_FN || k == FLOW_ROOT_HELD || JS_IsUndefined(v),
            "a flow was removed still holding its %s — flow_release gives every root but the functions back, so "
            "a kind flow_roots_each names has no release", flow_root_kind_name(k));
}
static void flow_root_released_frame(FlowRootKind k, void *held, void *arg)
{
    (void)held; (void)arg;
    DFAILF("a flow was removed still holding its %s — flow_release frees every frame and parked ring",
           flow_root_kind_name(k));
}
static void flow_root_released_realm(FlowRootKind k, JSContext *realm, void *arg)
{
    (void)realm; (void)arg;
    DFAILF("a flow was removed still holding its %s — flow_release gives back each worker realm it holds",
           flow_root_kind_name(k));
}
#endif

void flow_remove(JSContext *ctx, Flow *f) {
    /* What this function does not free, asserted. flow_release, the one caller, releases the fields that need the
       flow switched out first (its COW delta and DOM head) and everything else a Flow owns; this releases the rest.
       A second caller (an eviction, a cancelled candidate, a frontier trim) that skipped the release would leak the
       flow's delta, DOM head, queued jobs and suspended frame with nothing naming the owner, so a field added to Flow
       gets a line in flow_release and a line here, and the skipped release crashes at the removal. */
    DCHECK(f->holds == NULL && f->holds_n == 0 && !f->sx_in[SX_BYTES] && !f->sx_in[SX_CHAIN] &&
               !f->sx_in[SX_SHED] && !f->cx_wait.filed,
           "a flow was removed still filed in the written stubs' record index or the pager's index — its entries "
           "would dangle");
    flow_dispatch_due_set(f, 0);
    DCHECK(f->delta == NULL && f->dom == NULL && f->dom_base == NULL,
           "a flow was removed with its COW state still attached — flow_finish unapplies the heap delta and the DOM "
           "head before they can be freed");
    DCHECK(!flow_holds_frame(f) && !flow_holds_parks(f),
           "a flow was removed holding a live frame or parked continuations — its whole activation chain, and "
           "everything those frames close over, would be retained by a handle nothing will ever free");
    DCHECK(flow_jobs_held(f) == 0 && JS_IsUndefined(f->pending) && JS_IsUndefined(f->perform_q) &&
           JS_IsUndefined(f->deliver_q),
           "a flow was removed still holding queued jobs, pending host replies, unstarted cross-agent operations or "
           "routed messages — each is a work item, and the frontier may never drop one");
    /* And the one field beside them that is not work, asserted separately so its message is true (a commitment is
       nobody's work item), with the same structural half: a JSValue field added to Flow gets a line here. */
    DCHECK(JS_IsUndefined(f->deliver_world_q),
           "a flow was removed still holding the record of which sending timelines it was in — flow_release "
           "frees that Array and every [vector, taken, arm, at] row it names, so a flow reaching here with one was "
           "removed without being released");
    DCHECK(f->dyn == NULL && f->dyn_cand == NULL && f->dyn_type == NULL && f->dyn_url == NULL &&
           f->dyn_el == NULL && f->dyn_doc == NULL && f->dyn_realm == NULL && f->dyn_id == NULL &&
           f->dyn_run == NULL &&
           f->dyn_token == NULL && f->dec_blob == NULL && f->pin_blob == NULL &&
           f->orphan_walk == NULL && f->orphan_kept == NULL && f->orphan_list == NULL && f->act_walk == NULL,
           "a flow was removed with its lazily-loaded chunk bodies, its suspended decision/pin blobs, an orphan "
           "take or a resting walk still attached — the flow's own allocations, freed by nothing else");
    /* And the whole root list, which the release and a walk of the flow's world read alike: every holding but the
       functions this removal gives back below is gone. */
#if APICLIENT_DEV
    {
        static const FlowRootVisit released = { flow_root_released_value, flow_root_released_frame,
                                                flow_root_released_frame, flow_root_released_realm };
        flow_roots_each(f, &released, NULL);
    }
#endif
    /* The slot is read off the member (flow.h's `reg_i`), so a departure costs no scan of the frontier; the array is
       arrival order, the queue weight order, and no comparison reads a slot. The guard is a CHECK: `f->reg_i` decides
       which slot gets overwritten, a write into the registry in every build, and a swap-remove at a slot that does
       not hold this flow drops whichever member does, so the guard is data integrity in release. It reads one int
       through `f`: on a freed pointer that read is of freed memory, and every outcome but one aborts here by name;
       the one that would not (the array still holding this exact pointer at that slot) cannot arise, because the
       removal that freed it overwrote its slot. Under ASan the read is itself the report. */
    {
        int slot = f->reg_i;
        CHECK(slot >= 0 && slot < g_flows_n && FLOW_AT(slot) == f,
              "engine: a flow was removed at a registry slot that does not hold it — a double remove, a dangling "
              "Flow*, or a slot the swap did not re-key; swap-removing there would drop another member");
        JS_FreeValue(ctx, f->fn);
        /* A routed record's queue is released in flow_release beside the operation queue, and its emptiness is
           asserted above: freeing it here would make a dropped work item invisible. */
        /* The candidate it was verifying: the strings and the target's key are this flow's copies, freed nowhere
           else for a removed flow (the teardown walks the flows still there). */
        free(f->cand_src); free(f->cand_payload); fire_target_clear(&f->fire);
        delivery_compose_free(f->compose);
        free(f->cand_head);
        free(f->cand_serve_method); free(f->cand_serve_url); free(f->cand_serve_src);
        for (int k = 0; k < f->cand_dn; k++) { free(f->cand_dsrc[k]); free(f->cand_dval[k]); }
        free(f->cand_dsrc); free(f->cand_dval);
        for (int k = 0; k < f->cand_gn; k++) { free(f->cand_gsrc[k]); free(f->cand_gval[k]); }
        free(f->cand_gsrc); free(f->cand_gval);
        for (int k = 0; k < f->cand_con; k++) free(f->cand_co[k]);
        free(f->cand_co);
        for (int k = 0; k < f->orphan_chain_n; k++) free(f->orphan_acts[k]);
        free(f->orphan_acts);
        free(f->orphan_chain);
        free(f->orphan_chain_doc);
        free(f->orphan_again);
        free(f->agents);
        JS_FreeValue(ctx, f->orphan_claim_fn);
        JS_FreeValue(ctx, f->orphan_held);
        /* And its place in the fork tree. Its work is already on the family's account (flow_age_running
           charges as it is consumed), so there is nothing to hand up; what is left is the node's lifetime, the owner
           mark coming down so a compression can walk past it, and the reference going. This is a Flow's one exit.
           The dispatches it holds move from the gauge into the counter on the one line that can still read them:
           `f->picks` is unreachable two statements below, so this cannot stand beside `g_departures++` (see the
           banner at `g_picks_departed`). */
        g_picks_departed += f->picks;
        /* …and its stand series, for the same reason. */
        g_stand_digest_gone += f->pc.stand_digest;
        g_stand_moves_gone += f->pc.stand_moves;
        if (f->resume_armed && !f->resume_met && f->pc.stand_moves == f->resume_pc.stand_moves)
            flow_resume_meet(f, -1);
        if (f->resume_restored) flow_restored_add(&g_restored_gone, f);
        if (f->at->share == FLOW_SHARE_OBSERVED) g_page_run_left = "its end";
        /* And out of the order: the index if it is runnable, the host-owed list if it is not, the two exactly
           partitioning the members. Before acct_depart, which clears the bucket and family the index reads. */
        DCHECK(!f->assembling, "a sibling was removed from the frontier before its assembly ended");
        if (f->ix_in) flow_ix_remove(f);
        else if (!f->bulk_released && !f->held) flow_owed_unlink(f);   /* the bulk release or the sale took it out */
        if (f->held) g_held_n--;
        if (f->cold) { g_cold_n--; g_cold_departed++; }
        flow_site_leave(f);
        acct_depart(f);
        member_drop(f);
        flow_path_release(f);
        free(f);
        g_flows_n--;
        FLOW_AT(slot) = FLOW_AT(g_flows_n);   /* swap-remove; order is by weight, not position */
        /* And the one member the swap moved, its handle re-written on the line that moved it. A departure renumbers
           exactly one other member; the guard is `slot < g_flows_n` because the decrement has run, so removing the
           last member self-assigns and an unguarded write would dereference the slot the freed flow occupied. */
        if (slot < g_flows_n) FLOW_AT(slot)->reg_i = slot;
        /* And the departure counted, on the line that performs it. This decrement and the registry coming up are
           the only ways `g_flows_n` falls, and the second is asserted to happen only on a drained frontier, so the
           conservation identity is exact. */
        g_departures++;
        frontier_rank_changed();   /* frontier changed */
    }
}

int flow_count(void) { return g_flows_n; }

/* See flow.h. The chain holds standing members alone, so the walk compares addresses and never dereferences `f`,
   which may be a freed flow's; the registry handle is read only once the address is found. */
int flow_is_member(const Flow *f) {
    if (g_members.cap == 0) return 0;
    for (const Flow *m = *FlowMemberBuckets_at(&g_members, member_slot(f, g_members.cap)); m; m = m->member_next)
        if (m == f) {
            DCHECK(m->reg_i < g_flows_n && FLOW_AT(m->reg_i) == m,
                   "a flow's registry handle names a slot the registry does not hold it at — flow_new's append and "
                   "flow_remove's swap-remove, the two writers of the pair, have come apart");
            return 1;
        }
    return 0;
}

/* See flow.h. A started row is not counted: it is either finished, and the compile site never starts a row twice,
   or the row the flow stands on, whose document that flow's timeline presents and so keeps its realm alive. */
int flow_frontier_programs_unstarted_in_realm(uint64_t realm) {
    int n = 0;

    for (int i = 0; i < g_flows_n; i++) {
        const Flow *f = FLOW_AT(i);

        for (int k = 0; k < f->dyn_n; k++) n += f->dyn_realm[k] == realm && flow_row_unstarted(f, k);
    }
    return n;
}

/* Which row of `f`'s sequence is called `id` (flow.h's declaration says why it asserts nothing). A linear walk:
   it is asked once per external script reply and once per entry of a destroy walk, over a column as long as one
   document's program count, and an index beside it would be a second structure holding row identity. Zero is no
   row: `dyn_id` is minted from a counter starting at 1, so the register's default (solver/pending.h) cannot
   resolve, and an entry nobody wrote a row onto answers -1 rather than naming the first program. */
int flow_dyn_row_by_id(const Flow *f, uint64_t id) {
    DCHECK(f != NULL, "a flow's script sequence was searched for a row name with no flow to search");
    for (int k = 0; k < f->dyn_n; k++) if (f->dyn_id[k] == id) return k;
    return -1;
}

/* Is row `k` one HTML §7.5.10 "Destroying documents" step 5 takes: the criterion in one place, because the count
   and the removal below ask the same question, and two copies would let the count report a document clean while
   the removal left a row (or took one the count never promised). Every clause is argued at flow.h's declaration
   of the count. It reads three fields and writes none, so the removal can call it during its compaction, which
   writes slot `w <= k` while this is asked about `k`. */
static int prog_row_removed_by_destroy(const Flow *f, int k, uint32_t doc) {
    return f->dyn_doc[k] == doc && flow_row_unstarted(f, k);
}

/* See flow.h. */
int flow_row_unstarted(const Flow *f, int k) {
    DCHECKF(k >= 0 && k < f->dyn_n, "row %d was asked about in a sequence of %d rows", k, f->dyn_n);
    return k > f->last_compiled && k >= f->script_i;
}

/* See flow.h. The cursor and `last_compiled` are both read: `script_i` is the row the flow is at and
   `last_compiled` the highest row it has started, so between programs the cursor stands one past the last started
   row and during one it stands on it. A row is unstarted exactly when it is past both: past `last_compiled`
   because a started row is a program the flow may be suspended inside, at or past `script_i` because the cursor is
   where the sequence resumes. */
int flow_programs_unstarted_for_document(const Flow *f, uint32_t doc) {
    int n = 0;

    DCHECK(f != NULL, "the unstarted-program count was asked of no flow");
    DCHECK(doc != 0, "the unstarted-program count was asked about the NONE document — a handle is this "
                     "instance's index into its own name table and zero names nothing");
    DCHECK(f->script_i >= f->last_compiled,
           "a flow's cursor is behind the last program it compiled — the compile site advances `last_compiled` to "
           "`script_i` and never past it");
    for (int k = 0; k < f->dyn_n; k++)
        if (prog_row_removed_by_destroy(f, k, doc)) n++;
    return n;
}

/* See flow.h. HTML §7.5.10 step 5 on the one task queue `JS_DropJobsForContext` cannot reach, this flow's program
 * sequence: the rows go, the ten columns shrink together, and every index into the sequence comes down with them.
 *
 * The register is walked before the columns move, because each question asked of it is which row an entry
 * names, and after the compaction that row has changed identity.
 *
 * A removed row's ownership is given back as flow_release gives it back, and the two sites are read together:
 * the body column hands a reference back (a program's text is shared by every timeline holding it,
 * solver/dyn_body.h), the address and token columns are this flow's strings and are freed, and the element column
 * frees nothing because a row's `script` element is a borrowed node. A column added to the sequence is an
 * obligation at both.
 *
 * It is this flow's sequence and nobody else's. §7.5.10 runs per timeline, so a sibling arm that has not
 * destroyed this document keeps its rows and its own naming of every shared record, and this may never write a
 * field of a shared record. Dropping this register's naming of a record is a per-flow act (pending_remove gives
 * the naming back through pending_index_unname and the record survives for whoever else names it). */
int flow_programs_remove_for_document(Flow *f, uint32_t doc) {
    int removed, lowest = -1, w = 0;

    DCHECK(f != NULL, "§7.5.10 step 5's program removal was asked of no flow");
    DCHECK(doc != 0, "§7.5.10 step 5's program removal was asked about the NONE document — a handle is this "
                     "instance's index into its own name table and zero names nothing");
    /* Through the count, so the removal cannot run over a cursor pair the count would refuse: it asserts
       `script_i >= last_compiled`, from which every index below is derived. */
    removed = flow_programs_unstarted_for_document(f, doc);
    if (removed == 0) return 0;
    for (int k = 0; k < f->dyn_n; k++)
        if (prog_row_removed_by_destroy(f, k, doc)) { lowest = k; break; }
    DCHECK(lowest >= 0,
           "§7.5.10 step 5's removal counted rows to take and then could not find one — the count and this "
           "walk ask prog_row_removed_by_destroy over the same column with the same document, so they cannot "
           "disagree unless something wrote the sequence between them");
    /* Why the cursor pair survives untouched, asserted: `lowest` is the smallest index going, so this one comparison
       establishes that no removed row lies below `script_i` or at or below `last_compiled`, and neither can name a
       different row afterwards. Widening the criterion by one clause (taking a started row, or the row at the
       cursor) would rename every index's referent while staying in range, so this fires the moment the criterion
       stops holding it. */
    DCHECK(lowest > f->last_compiled && lowest >= f->script_i,
           "§7.5.10 step 5's removal is about to take a row at or below this flow's cursor — `script_i` and "
           "`last_compiled` are absolute positions this walk does not repair; to reach those rows, bring the cursor "
           "pair down here by the rows removed below it");

    /* The entries that name a row, first: engine_pending_docscript records the row's name on the register
       (PEND_SCRIPT_ROW) and flow_deliver_one_reply finds the row by it, the one structure outside this column that
       names a row. An entry whose row is going leaves with it, which §7.5.10 step 2's "Abort document." reaches:
       HTML §7.5.11 "Aborting a document load" step 2, "Cancel any instances of the fetch algorithm in the context
       of document, discarding any tasks queued for them, and discarding any further data received from the network
       for them". A reply that did land would be a destroyed Document's program compiled into a realm whose browsing
       context is null. Walked backwards because pending_remove is a swap-remove that moves the last entry into the
       hole, already visited.
       An entry whose row survives but shifts needs nothing: it names the row by `dyn_id`, the same name in every
       arm and unchanged by any shift, so the compaction carries it. A position would have needed correcting, a
       write to a record a forked sibling shares (solver/pending_index.h: one record is one member however many
       flows name it), and `pending_unshare` admits a copy only when no reply is coming, which an outstanding
       document script is not. */
    for (int k = pending_count(f->pending) - 1; k >= 0; k--) {
        JSValue e = pending_entry(f->pending, k);
        int docscript = (int)pending_get_int(e, PEND_KIND) == FLOW_PENDING_DOCSCRIPT;
        uint64_t rowid = (uint64_t)pending_get_int(e, PEND_SCRIPT_ROW);
        int slot;

        JS_FreeValue(pending_ctx(), e);
        if (!docscript) continue;
        slot = flow_dyn_row_by_id(f, rowid);
        DCHECK(slot >= 0,
               "an external document script's park names a row this flow does not hold — row names are carried by "
               "forks and compactions and retired only by this walk, so the park outlived its row");
        if (prog_row_removed_by_destroy(f, slot, doc)) { pending_remove(&f->pending, k); continue; }
    }

    /* And the columns, compacted in place. `w` never runs ahead of `k`, so the predicate is always asked about a
       slot no write has reached, and the criterion is re-asked rather than recorded into a side table. */
    flow_rows_own(f);
    for (int k = 0; k < f->dyn_n; k++) {
        if (prog_row_removed_by_destroy(f, k, doc)) {
            /* A row that owes an answer may not vanish: a non-NULL token is a peer instance suspended on this row's
               completion (flow.h: a CROSS_AGENT_OP row without one is "a peer suspended forever"), and dropping the
               row leaves the peer waiting for the session. The token is still freed below, since in release the
               only alternative is a leak. */
            DCHECK(f->dyn_token[k] == NULL,
                   "§7.5.10 step 5 removed a destroyed Document's program that still owes a cross-agent answer — a "
                   "peer is parked on this row's rendezvous token; answer it with a destroyed document's completion "
                   "before removing the row");
            dyn_body_unref(f->dyn[k]);
            free(f->dyn_token[k]);
            free(f->dyn_url[k]);
            continue;
        }
        if (w != k) {
            f->dyn[w]       = f->dyn[k];
            f->dyn_cand[w]  = f->dyn_cand[k];
            f->dyn_type[w]  = f->dyn_type[k];
            f->dyn_url[w]   = f->dyn_url[k];
            f->dyn_el[w]    = f->dyn_el[k];
            f->dyn_doc[w]   = f->dyn_doc[k];
            f->dyn_realm[w] = f->dyn_realm[k];
            /* The name travels with the row: its `dyn_id` does not change, so every register entry naming it still
               does. */
            f->dyn_id[w]    = f->dyn_id[k];
            /* And so does the arrival stamp: a compaction changes nothing about when a row became runnable, so a
               row older than a queued callback before §7.5.10 step 5 is older afterwards, and re-minting would let a
               destroy reorder a surviving row against this flow's own queue. */
            f->dyn_run[w]   = f->dyn_run[k];
            f->dyn_token[w] = f->dyn_token[k];
        }
        w++;
    }
    DCHECK(w == f->dyn_n - removed,
           "§7.5.10 step 5's compaction kept a different number of rows than the count said it would take — the "
           "count and the walk ask one predicate over one column");
    f->dyn_n = w;
    /* `script_i` and `last_compiled` are untouched; the proof is the `lowest` assert above, where the columns still
       hold the positions the claim is about. */
    DCHECK(flow_programs_unstarted_for_document(f, doc) == 0,
           "§7.5.10 step 5 left unstarted programs of the destroyed Document — the compaction uses the count's "
           "predicate, and no row can cross the cursor in this walk");
    return removed;
}

/* WHETHER A HOST RENDEZVOUS IS A FETCH: the zone answers `xhr.send` (XHR §3.5.6) and `document.fetch` (HTML
   §7.4.5) out of the network. Every other rendezvous is a cross-agent operation, which is no fetch. */
static int pend_rendezvous_is_fetch(JSValueConst e) {
    JSValue ov = pending_get(e, PEND_OP);
    const char *op = JS_ToCString(pending_ctx(), ov);
    int fetch;

    CHECK(op != NULL, "solver: OOM reading a host rendezvous's operation");
    fetch = !strncmp(op, "xhr.send\t", 9) || !strncmp(op, "document.fetch\t", 15);
    JS_FreeCString(pending_ctx(), op);
    JS_FreeValue(pending_ctx(), ov);
    return fetch;
}

/* WHETHER A REGISTER ENTRY IS A FETCH ISSUED IN THE CONTEXT OF `doc` — HTML §7.5.11 "Aborting a document load"
   step 2's population. Every park a document's code or algorithm makes records the asking document
   (PEND_DOC), and so does every host rendezvous. A document script's park also names its row and leaves with
   it (above). */
static int pend_entry_fetch_of_document(JSValueConst e, uint32_t doc) {
    int kind = (int)pending_get_int(e, PEND_KIND);
    uint32_t edoc = (uint32_t)pending_get_int(e, PEND_DOC);

    if (kind == FLOW_PENDING_DOCSCRIPT) return 0;
    if (kind == FLOW_PENDING_HOSTREQ && !pend_rendezvous_is_fetch(e)) return 0;
    DCHECK(edoc != 0,
           "a fetch on a flow's register names no asking document — every fetch park records "
           "document_doc at its push, so this record was pushed by a park that does not");
    return edoc == doc;
}

/* See flow.h. */
int flow_fetches_for_document(const Flow *f, uint32_t doc) {
    int n = 0;

    DCHECK(f != NULL && doc != 0, "the fetch count was asked of no flow or about the NONE document");
    for (int k = 0; k < pending_count(f->pending); k++) {
        JSValue e = pending_entry(f->pending, k);

        if (pend_entry_fetch_of_document(e, doc)) n++;
        JS_FreeValue(pending_ctx(), e);
    }
    return n;
}

/* See flow.h. The register is walked backwards because the cancel's removal is a swap-remove. A cancelled
   entry's record survives for any sibling register that names it (pending_index_unname), and a reply already
   received for it is discarded with it, which is step 2's "discarding any further data received from the
   network". Step 2's "Cancel any instances of the fetch algorithm" is engine_cancel_entry: a request already
   handed to the zone at its park is not taken back, and its reply reaches no flow that let go of it. */
void flow_abort_document_load(Flow *f, uint32_t doc) {
    DCHECK(f != NULL && doc != 0, "§7.5.11 was run for no flow or for the NONE document");
    flow_programs_remove_for_document(f, doc);
    for (int k = pending_count(f->pending) - 1; k >= 0; k--) {
        JSValue e = pending_entry(f->pending, k);
        int go = pend_entry_fetch_of_document(e, doc);

        JS_FreeValue(pending_ctx(), e);
        if (go) engine_cancel_entry(pending_ctx(), f, k);
    }
    DCHECK(flow_programs_unstarted_for_document(f, doc) == 0 && flow_fetches_for_document(f, doc) == 0,
           "§7.5.11 step 2 ran and this flow still holds an unstarted program or a fetch of the aborted "
           "document — both walks above ask the same predicates the counts do");
}
