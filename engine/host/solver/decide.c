/* The frame-agnostic decision — see decide.h. */
#include "solver/decide.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/engine.h"
#include "solver/solve.h"     /* where a candidate's recorded route ends; a re-fire member leaving its path */
#include "solver/reclaim.h"   /* the engine's own allocations ask for a flow back before they fail */
#include "check.h"
#include "core/json_buf.h"   /* json_buf_block: the fork census's block is counted in the census's footprint */
#include "core/timing/thread_work.h"   /* the analysis span the over-pinned count's probe runs in */
#include "solver/bookkeeping.h"   /* what a read and a search over the chain walk, in dev builds */
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <stdint.h>

static void *decide_fork_blob(int cursor, int arm, uint32_t asked, uint32_t roots);   /* the sibling's (below) */
static int dec_replay(uint32_t asked, uint32_t asked_sig);   /* the recorded arm at the cursor (below) */
static int dec_owed_take(uint32_t asked, int arm);   /* an owed arrival consumed where it lands (below) */
/* dec_replay's answer when a candidate passed slots over its own delivery and the next recorded program question
   still disagrees: the delivered bytes took an arm the recorded path did not. Below -1, the plain divergence. */
#define DEC_REPLAY_CONTRADICTED (-2)
/* Nothing the run observed says which arm is the real one: decide_real_arm's answer for an example-free value,
   which dec_fork_here and decide_note_forced_arm read as "make no claim". Named once because three functions
   spell it, and decide_arm already answers -1 for "not concolic" and decide_value_arm for "not decided". */
#define REAL_ARM_UNOBSERVED (-1)

/* The decision vector is a chain of cow.c's refcounted immutable segments, like CowSeg, DomSeg and ConsSeg. A
 * fork's sibling holds the parent's decisions up to the branch plus one byte, the other arm, and that prefix is
 * frozen (the cursor only moves forward, and a replayed slot is read, never written), so siblings share it
 * rather than each copying it: a copy is quadratic in the walk length, and paging it out would write the shared
 * prefix once per flow. What is per flow is the head, the decisions taken since the last freeze; everything
 * below is shared with ancestors, refcounted, and freed when the last flow standing on it goes.
 *
 * `g_c` is the cursor in whole-vector coordinates, so each segment stores `below`, the index of its first slot,
 * rather than re-deriving it. */
/* `park_id` is the segment's name in the park document, kept on the segment rather than in a pager table keyed
   by address: a partial self-park can free a segment between two runs, and the allocator may hand the same
   address to a segment on another path, which an address-keyed table would answer with the first one's
   ordinal. It is -1 until the pager assigns one, and every construction site sets it. */
/* `k` is the question each arm answers. A cold-resumed flow starts at cursor 0 and re-runs the document against
   current code and replies, so a question can appear, disappear or move; a replay that matched by position alone
   would hand each later branch another predicate's arm, in range and passing every range assert, and emit the
   same output as a clean resume. `k` makes the two distinguishable. It is a content hash of the constraint key,
   as JSStepHdr::fork_ask_key is, because the key string is freed after each ask, a rebuilt segment has no
   address, and the park document carries text; a hash can fail to catch a mismatch but never invent one.
   `r` is whose value each question was over (concolic_root_sig): a replaying candidate consumes, without asking,
   a slot over a source it delivers, because running the real predicate on the delivered bytes asked nothing.
   `h` is the history name's hash through each slot (dec_hist_fold), so decide_history_name reads one slot rather
   than folding the path. One allocation holds the four columns, `h` first (so malloc's alignment is the uint64
   array's), then `k`, `r` and `e`, so a fork costs one allocation; dec_seg_unref frees `s->h` only.
   `depth` is the segment's height in its chain, 1 at the bottom, and `jump` an ancestor chosen by Myers' skew-binary
   rule ("An applicative random-access stack", IPL 17(5), 1983; dec_seg_link), the bottom's own `jump` being
   itself, so dec_seg_find reaches the segment holding any slot in O(log depth) steps. `jump` is no reference: it
   names an ancestor, which `base` keeps alive. */
typedef struct DecSeg {
    uint64_t *h;        /* the history hash through each slot; owns the block, with `k`, `r` and `e` inside it */
    uint32_t *k;        /* the asked question per slot — points into `h`'s allocation */
    uint32_t *r;        /* the root signature of each question's subject — points into `h`'s allocation */
    signed char *e;     /* the arms — points into `h`'s allocation, after the three word columns */
    int n, below, depth; struct DecSeg *base, *jump; int refcount; long park_id;
    uint64_t dig;       /* dec_digest's fold of every slot from the bottom through this segment's last (the link's) */
} DecSeg;

/* What one slot costs in the frozen chain and in the head, stated once so the census subtracts exactly what the
   allocation added. */
#define DEC_SLOT_BYTES (sizeof(uint64_t) + 2u * sizeof(uint32_t) + 1u)

static DecSeg *g_dec_base = NULL;   /* the frozen prefix the running flow stands on (NULL = it has none) */
static int g_dec_below = 0;         /* slots in that chain — the head's index origin */
/* The head is two parallel buffers, unlike a frozen segment: it is one reusable buffer for the session
   (decide_free owns it), so its two reallocs cost nothing per fork, while one growing block would re-place `e`
   on every growth. */
static signed char *g_dec = NULL; static int g_dec_n = 0, g_dec_cap = 0;   /* the head: this flow's own */
static uint32_t *g_dec_k = NULL;   /* …and which question each of its slots answers */
static uint32_t *g_dec_r = NULL;   /* …and whose value each question was over (concolic_root_sig) */
static uint64_t *g_dec_h = NULL;   /* …and the history hash through each of its slots (dec_hist_fold) */
static int g_c = 0;
/* The names this timeline has minted at its current history (decide_history_name): `g_mints` of them, counted
   since the history was `g_mint_h`. Per flow, so it rides every blob a flow's decision state does. */
static uint64_t g_mint_h = 0;
static int g_mints = 0;
/* The arrival slots below the cursor that have not landed, in recorded order: a replay passed over them to answer
   a question recorded after them, and each is consumed where it lands (dec_owed_take). Per flow, so it rides every
   blob; a cold resume starts at cursor 0 with none. */
static int *g_owed = NULL;
static int g_owed_n = 0, g_owed_cap = 0;
/* A recipe member's forced arms (decide_blob_answer): a refcounted set shared by every blob of the member's
   family, and the running flow's own record of each answer, 0 not asked, 1 asked and met, 2 asked and refused by
   an arm the constraint or the facets had already decided. Per flow, so the record rides every blob. */
typedef struct { int refcount, n; char **key; uint32_t *asked; signed char *arm; } DecAnswers;
static DecAnswers *g_ans = NULL;
static unsigned char *g_ans_met = NULL;
static JSValue g_cur_fn = JS_UNDEFINED;   /* borrowed from the running Flow (alive for the run) */
static int g_running = 0;

/* The fork census's rows, two populations in two tables (see fork_key_count and decide.h). A mechanism row
 * is prose written at a call site in this tree (each reaches fork_key_count with its caller's name), so a
 * document cannot enlarge the set; it is counted exactly in a table that grows. A constraint key is the page's
 * and unbounded, so it gets a fixed table with Space-Saving admission (Metwally, Agrawal & El Abbadi, "Efficient
 * Computation of Frequent and Top-k Elements in Data Streams", ICDT 2005): an eviction hands the departing row's
 * mass to its replacement, so counters sum to arrivals, and `n - err` is a per-row floor, so a named row can only
 * understate. Misra-Gries is rejected: its decrement-all mixes mass from held and unheld sites into one number.
 * A question with no key forks nowhere (decide_arm), so it has no row. */
#define DECIDE_FORK_KEYS 64
/* One row shape for every admitted table, because Space-Saving is one algorithm. `err` is the mass inherited from
   the row displaced, so `n - err` is the floor a row may publish; a row admitted before its table filled carries
   0. */
typedef struct { char *key; long n, err; } ForkRow;
static ForkRow g_fork_keys[DECIDE_FORK_KEYS];
/* The displays of the values the page's own run (flow_observed) forked over with no example, so neither arm is forced
   and both stay its own: admitted as the predicates are, and published by decide_observed_splits_json. */
#define DECIDE_SPLIT_SHAPE_MAX 240   /* bytes of a display a row keeps */
#define DECIDE_SPLIT_GAP " ... "     /* what a row writes for the bytes it leaves out */
static ForkRow g_split_shapes[DECIDE_FORK_KEYS];
static ForkRow g_left_shapes[DECIDE_FORK_KEYS];   /* decide_note_observed_left's rows */
static const char *g_left_over;                   /* the display of the decision being marked, borrowed; NULL for none */
static struct { char *key; long n; } *g_fork_mech;   /* grows: bounded by this tree, never by a document */
static int  g_fork_mech_n, g_fork_mech_cap;
static long g_fork_total;

/* The replay ledger: what a replay did with the path it was handed. dec_replay consumes a recorded arm only when
   the branch's constraint key equals the key recorded beside it, which is the assertion half; this is the outcome
   half. solver/result.c's `resumed*` rows say what the document held, not what the replay did with it, and the
   `_wfq` census's `decMax`/`candDecMax` are gauges that read the same whether a flow followed or abandoned its
   recorded path, since an abandoning flow forks and regrows its vector.
   They are a report, never a verdict: a resumed flow re-derives values from current sources, so a divergence is
   permitted, and an assert on one would fire on the engine working.
   All three are lifetime counts over the session, released in decide_free as `g_fork_total` is, with the same
   lifetime as the `resumed` row read beside them; two samples of one session may be differenced. Units differ:
   `g_replay_hits` and `g_replay_left_arms` count arms (decision-vector slots), `g_replay_left` counts
   divergences, however many arms each abandoned. */
/* `g_replay_hits` nonzero with no cold resume is the ordinary state: an arm consumed here is a recorded question
   re-asked and matched, not re-execution. A forked sibling resumes over its parent's frame snapshot and an O(1)
   shared base segment (engine_sibling_assemble refuses the frameless case), so what it consumes is the arm it was
   forked to take. Read it beside `resumed`: hits with `resumed` at zero are siblings taking their own arms; with
   `resumed` above zero, the cold tier is rebuilding, and only that population re-executes anything. */
/* Forks taken over a subject this flow had already determined, an observation counted ahead of the refusal it is
   the precondition for. Concretize-on-pin reads a source this flow's equality proved back as the real value, which
   holds for the two mint arms (a bare primitive never reaches here); a source the page materialised before its
   gate keeps its concolic record (`concolic_example` leaves it intact), so in `var role = q("role"); if (role ===
   "admin") …` a second predicate such as `role.length > 3` arrives with a proved subject and forks, one arm a
   world the run contradicted. It counts forks taken (gated on `forked`), asking `concolic_src_pinned` about the
   subject's source, not the comparison result's pin bytes (concolic.h says why the two differ). A lifetime count,
   released in decide_free, reported beside `g_fork_total` in one call so `over_pinned <= total` holds of one
   moment. */
static long g_fork_over_pinned;   /* EVENTS: forks whose subject this flow had already pinned             */
/* The count's probe runs in an analysis span (core/timing/thread_work.h): whether a branch forks reads the
   decision record, which a replay of the same path consumes instead, so its constraint lookup is no function of
   the path and retires nothing on the flow's clock. */
static void decide_count_over_pinned(const char *src) {
    ThreadWorkAnalysis span;

    thread_work_analysis_begin(&span);
    if (concolic_src_pinned(src)) g_fork_over_pinned++;
    thread_work_analysis_end(&span);
}
/* The branch forks (dec_fork_here, the one site a predicate forks at), split by whether this
   session's own observation picked one of the two arms. An observed fork's other arm is chosen and marked forced
   (decide_note_forced_arm); an unobserved fork's two arms are both chosen and neither is marked, which is the
   population a page error on such an arm is still filed as the page's from. The rest of `g_fork_total` is the
   mechanism forks (decide_fork_same_path), whose arm each mechanism states itself. Lifetime counts, released in
   decide_free. */
static long g_fork_observed;      /* EVENTS: branch forks one of whose arms the session's observation took */
static long g_fork_unobserved;    /* EVENTS: branch forks no observation of this session decided          */
static long g_replay_hits;        /* ARMS consumed on a matching question (dec_replay)                  */
static long g_replay_left;        /* EVENTS: divergences (dec_leave_path)                               */
static long g_replay_left_arms;   /* ARMS abandoned by those divergences, summed                        */
/* The delivery half of the ledger (decide_delivery_stats): slots a candidate consumed without asking, because
   each was over a source it delivers (dec_replay), and the replays whose next question still disagreed after
   such a consumption, each of which pruned its candidate. Lifetime counts, released in decide_free. */
static long g_replay_delivered;   /* ARMS consumed by a delivery                                         */
static long g_replay_contradicted; /* EVENTS: candidates whose delivery contradicted their recorded path */

/* The third of decide_arm's three answers. A decision over a spellable question is refined from this flow's own
   constraint (no slot, no member, no cost), replayed from a recorded slot (g_replay_hits), or new (a fork,
   counted per predicate by fork_key_count, or dec_answer_here's site answer). `refined` counts the first, which
   is what a name buys. `asked` is its reachability witness, on the idiom flow.h's `index_asked` uses: `refined`
   at 0 means either no branch was re-asked inside one flow's constraint or no spellable question was reached. Both count at decide_arm only: concolic_branch_decided's other
   callers (decide_value_arm, outcome_settle) read the constraint without deciding, and must not consume a slot. */
static long g_branch_asked;       /* DECISIONS reached over a question this engine can spell (decide_arm)  */
static long g_branch_refined;     /* …of those, answered from this flow's own constraint (no slot, no fork) */

static void dec_ensure(int n) {
    if (n <= g_dec_cap) return;
    int nc = g_dec_cap ? g_dec_cap * 2 : 64;
    while (nc < n) nc *= 2;
    g_dec = reclaim_realloc(g_dec, (size_t)nc);
    CHECK(g_dec, "decide: OOM growing the decision vector — depth is bounded only by the RAM/disk floor");
    g_dec_k = reclaim_realloc(g_dec_k, (size_t)nc * sizeof *g_dec_k);
    CHECK(g_dec_k, "decide: OOM growing the decision vector's question keys — an arm whose question is not "
                   "recorded is an arm a replay cannot check itself against");
    g_dec_r = reclaim_realloc(g_dec_r, (size_t)nc * sizeof *g_dec_r);
    CHECK(g_dec_r, "decide: OOM growing the decision vector's root signatures");
    g_dec_h = reclaim_realloc(g_dec_h, (size_t)nc * sizeof *g_dec_h);
    CHECK(g_dec_h, "decide: OOM growing the decision vector's history hashes");
    g_dec_cap = nc;
}

/* The asked question's identity: 32-bit FNV-1a over the constraint key's bytes, as quickjs.c's step_fork_key
 * hashes an operation string for the same hazard one tier down ("A hash can only ever fail to CATCH a mismatch,
 * never invent one"). That one lives on JSStepHdr, which dies with the frame chain; this column crosses a park.
 *
 * 32 bits: the likeliest divergence is one inserted or deleted question, and the damage is done at the first
 * misaligned slot, where an 8-bit key would false-agree 1 in 256 to save 3 bytes per slot.
 *
 * Two namespaces share the column, so no two kinds of slot share a hash. A predicate (decide_key, solver_outcome_key)
 * clears DEC_KEY_ARRIVAL; a completion (decide_completion: a value another party delivered) is keyed by its
 * mechanism's name with it set. A position, a pc or a display shape cannot key a predicate, since that would claim
 * knowledge the identity layer lacks, so a question with no key records no slot (decide_arm). An arrival slot is
 * apart because its place among the program's own slots is where the delivery happened to land, which
 * decide_history_name must not read. 0 is in no namespace, so dec_append's `asked != 0` catches a slot written with
 * no key computed. */
#define DEC_KEY_ARRIVAL 0x40000000u

static uint32_t dec_fnv(uint32_t h, const void *bytes, size_t n) {
    const unsigned char *b = bytes;

    while (n--) {
        h ^= *b++;
        h *= 16777619u;
    }
    return h;
}

static uint32_t dec_key_hash(const char *key) {
    uint32_t h;

    DCHECK(key != NULL, "a predicate's question hash was asked of no key — a question with no key records no "
                        "slot (decide_arm), so no caller has one to hash");
    h = dec_fnv(2166136261u, key, strlen(key)) & ~DEC_KEY_ARRIVAL;
    return h ? h : 1u;   /* 0 is in no namespace, so a key that lands on it is nudged off */
}

/* An arrival's slot key: its mechanism name's hash, then the `n` bytes naming what arrived, in DEC_KEY_ARRIVAL's
   namespace. */
static uint32_t dec_arrival_hash(const char *why, const void *what, size_t n) {
    DCHECK(why != NULL && *why == '(', "a completion's slot key was asked of something that is not a mechanism's "
                                       "name — the census files those as synthetic rows, whose names open on `(`");
    return dec_fnv(dec_fnv(2166136261u, why, strlen(why)), what, n) | DEC_KEY_ARRIVAL;
}

static int dec_key_is_arrival(uint32_t asked) { return (asked & DEC_KEY_ARRIVAL) != 0; }

/* An order ask (solver_decide_order_at): which of a deadline and an arrival came first. Its slots carry this in place of
   their subject's root signature, a whole signature of no name, since they state the order one world's arrivals came
   in and no gate of the page's. */
#define DEC_ORDER_SIG CONCOLIC_ROOT_SIG_WHOLE
static int g_order_ask;
static uint32_t dec_subject_sig(JSValueConst subject) {
    return g_order_ask ? DEC_ORDER_SIG : concolic_root_sig(subject);
}

/* Whether a replay of `f` passes the slot (`asked`, `roots`) over, owing it in place: an arrival, or an order the recorded
   world decided where a candidate stands or another order is asked. The delivered bytes may send a request the recorded
   path never got to send, or have it answered where the recorded one was refused, so a candidate's arrivals are others
   in number and order; and a record may come to a flow before it re-asks the order it was forked at, which puts that
   arrival's order first and leaves the other's answer standing. */
static int dec_slot_owed(const Flow *f, uint32_t asked, uint32_t roots) {
    return dec_key_is_arrival(asked) || (roots == DEC_ORDER_SIG && (g_order_ask || (f && f->cand_payload)));
}

/* The history name's hash (decide_history_name) of an empty history, and the hash after one more slot: FNV-1a over
   each program slot's question and arm. An arrival slot leaves it as it was (decide_history_name says why). */
#define DEC_HIST_SEED 1469598103934665603ULL
static uint64_t dec_hist_fold(uint64_t h, uint32_t asked, signed char arm) {
    if (dec_key_is_arrival(asked)) return h;
    h = (h ^ asked) * 1099511628211ULL;
    return (h ^ (uint8_t)arm) * 1099511628211ULL;
}

/* The frozen chain's own census, counted at the two points a segment's lifetime begins and ends so the pair
   cannot drift from the thing it counts. */
static long g_dec_seg_live, g_dec_seg_entries_live, g_dec_seg_bytes_live;

/* Drop a chain reference: refcount--, free the segment at zero, continue into its base. A loop, not recursion —
   the chain's depth is the fork depth, and an unknown-length walk makes that as deep as the walk is long; the C
   stack cannot be parked. The twin of cow_seg_unref / dom_seg_unref / cons_seg_unref. */
static void dec_seg_unref(DecSeg *s) {
    while (s && --s->refcount <= 0) {
        DecSeg *base = s->base;
        /* The census's end point, matching the increments at construction, so the count is of live segments. */
        g_dec_seg_live--; g_dec_seg_entries_live -= s->n;
        g_dec_seg_bytes_live -= (long)sizeof *s + (long)((size_t)s->n * DEC_SLOT_BYTES);
        /* One free for the one block: `k`, `r` and `e` point inside `h`'s allocation (see the struct). */
        free(s->h); free(s);
        s = base;
    }
}

void decide_chain_stats(long *segs, long *entries, long *bytes) {
    if (segs) *segs = g_dec_seg_live;
    if (entries) *entries = g_dec_seg_entries_live;
    if (bytes) *bytes = g_dec_seg_bytes_live;
}

/* The running flow's decision state is over: release its chain and empty its head. `g_dec` is the one reusable
   head buffer and is not freed here; decide_free owns it. */
static void dec_answers_unref(DecAnswers *a) {
    if (!a || --a->refcount > 0) return;
    for (int i = 0; i < a->n; i++) free(a->key[i]);
    free(a->key); free(a->asked); free(a->arm); free(a);
}

static void dec_clear(void) {
    dec_seg_unref(g_dec_base);
    g_dec_base = NULL; g_dec_below = 0; g_dec_n = 0;
    dec_answers_unref(g_ans);
    g_ans = NULL;
    free(g_ans_met);
    g_ans_met = NULL;
}

static int dec_total(void) { return g_dec_below + g_dec_n; }

/* The frozen segment holding whole-vector slot `k`, which is below the head: the nearest segment from the top whose
   `below` is at most `k`. `below` falls toward the bottom, so every segment between one and its `jump` holds a slot
   above `k` when the `jump` does, and the walk takes the `jump` then; Myers' rule bounds the steps by O(log depth).
   The bottom segment has `below == 0` (dec_seg_link) and so ends every walk. */
static const DecSeg *dec_seg_find(int k) {
    const DecSeg *s = g_dec_base;
    long steps = 0;

    CHECK(k >= 0 && k < g_dec_below && s != NULL,
          "engine: a frozen decision was looked for outside the frozen chain — the slot read below is in every "
          "build, and on wasm an out-of-range load returns a value instead of trapping");
    while (k < s->below) {
        s = s->jump->below > k ? s->jump : s->base;
        steps++;
    }
    BOOK_COUNT(BOOK_DEC_READ, steps);
    return s;
}

/* The arm recorded at whole-vector index `k`, with the question that produced it through `asked` and its subject's
   root signature through `roots`, read from one slot so the columns cannot land on different ones. The head is
   read first, because a sibling resumes with its cursor at the branch it was forked over and replays the topmost
   slot. The range is a CHECK because the subscript is compiled into every build, and on wasm an out-of-range load
   returns a value rather than trapping; dec_replay would then compare a garbage `asked` against the branch's
   question, and either truncate real recorded arms as a divergence or take an arm nothing recorded. */
static int dec_at(int k, uint32_t *asked, uint32_t *roots) {
    const DecSeg *s;

    CHECK(k >= 0 && k < dec_total(),
          "engine: a decision was read outside the vector — a branch would take an arm this flow never "
          "recorded. The subscript below is in every build, so this index is dereferenced in release too, and "
          "on wasm an out-of-range load returns a value instead of trapping: the replay would then either "
          "truncate the flow's real recorded arms as a divergence or step over an arm nothing chose");
    if (k >= g_dec_below) {
        *asked = g_dec_k[k - g_dec_below]; *roots = g_dec_r[k - g_dec_below];
        return g_dec[k - g_dec_below];
    }
    s = dec_seg_find(k);
    *asked = s->k[k - s->below]; *roots = s->r[k - s->below];
    return s->e[k - s->below];
}

/* The history hash of the running flow's slots [0, k), the state decide_history_name folds from. */
static uint64_t dec_hist_below(int k) {
    const DecSeg *s;

    DCHECK(k >= 0 && k <= dec_total(), "a history hash was asked past the end of the decision vector");
    if (k == 0) return DEC_HIST_SEED;
    if (k - 1 >= g_dec_below) return g_dec_h[k - 1 - g_dec_below];
    s = dec_seg_find(k - 1);
    return s->h[k - 1 - s->below];
}

/* The history hash through the last slot of `base`'s chain: what a segment built over it folds its first slot
   onto. */
static uint64_t dec_seg_hist_top(const DecSeg *base) { return base ? base->h[base->n - 1] : DEC_HIST_SEED; }

/* FNV-1a 64 over one slot field's eight bytes, folded onto `h`: the decision state digest's step (dec_digest). */
static uint64_t dec_fold(uint64_t h, uint64_t v) {
    for (int i = 0; i < 8; i++) { h ^= (v >> (8 * i)) & 0xff; h *= 1099511628211ULL; }
    return h;
}
#define DEC_DIGEST_SEED 14695981039346656037ULL
/* One slot's arm, question and root signature folded onto `h`, in that order. */
static uint64_t dec_fold_slot(uint64_t h, signed char e, uint32_t k, uint32_t r) {
    return dec_fold(dec_fold(dec_fold(h, (uint64_t)(uint8_t)e), k), r);
}

/* Stand `s` over `base`: its origin, its height, its `jump` (Myers' rule: the parent's jump's jump when the
   parent's jump spans as far as the jump below it does, else the parent) and its digest prefix. Every construction
   site fills the columns first and links here. */
static void dec_seg_link(DecSeg *s, DecSeg *base) {
    s->base = base;
    s->below = base ? base->below + base->n : 0;
    s->depth = base ? base->depth + 1 : 1;
    if (!base) s->jump = s;
    else if (base->depth - base->jump->depth == base->jump->depth - base->jump->jump->depth) s->jump = base->jump->jump;
    else s->jump = base;
    DCHECK(s->jump->depth <= s->depth && (s->jump == s) == (base == NULL),
           "a decision segment's jump names no ancestor of it");
    s->dig = base ? base->dig : DEC_DIGEST_SEED;
    for (int i = 0; i < s->n; i++) s->dig = dec_fold_slot(s->dig, s->e[i], s->k[i], s->r[i]);
}

/* Append one decision to the head with the question it answers and its subject's root signature (0 for a
   mechanism's slot, which is over no value), written together so no slot has an arm without a question. Every slot is a boolean arm: an operation with N feasible completions is asked as N-1 two-armed
   questions (solver_outcome), and dec_replay normalises what it reads with `? 1 : 0`, so a wider value would come
   back as a real arm nothing chose. */
static void dec_append(int arm, uint32_t asked, uint32_t roots) {
    DCHECK(arm == 0 || arm == 1,
           "a decision vector slot was written with something that is not an arm — every slot is one branch "
           "taken or not taken, and a wider value is silently narrowed by the replay's own read");
    /* Every slot carries a question a later run can re-ask: a predicate's hash or a code site's (dec_key_hash).
       A slot under one shared value would agree with every other, and the replay over them would be positional. */
    DCHECK(asked != 0,
           "a decision vector slot was recorded with no question — 0 is in neither key namespace, so this slot "
           "would agree with every other unkeyed one and a resumed flow diverging there would consume another "
           "branch's arm, counted as a replay hit with dec_leave_path never reached");
    dec_ensure(g_dec_n + 1);
    g_dec_h[g_dec_n] = dec_hist_fold(g_dec_n ? g_dec_h[g_dec_n - 1] : dec_seg_hist_top(g_dec_base), asked,
                                     (signed char)arm);
    g_dec_k[g_dec_n] = asked;
    g_dec_r[g_dec_n] = roots;
    g_dec[g_dec_n++] = (signed char)arm;
}

/* An empty segment of `n` slots, counted into the census, with its columns in one block: the one speller of the
   layout for its four construction sites (a freeze, a cut, a sibling's arm, the cold tier's rebuild). The caller
   fills the columns, links it (dec_seg_link) and sets `refcount`. */
static DecSeg *dec_seg_alloc(int n) {
    DecSeg *s;

    DCHECK(n > 0, "a decision segment was allocated with no slots — the chain never freezes an empty head, so a "
                  "zero-length segment is one this file did not build and every flow standing on it would "
                  "replay its path one decision short");
    s = reclaim_malloc(sizeof *s);
    CHECK(s, "decide: OOM allocating a decision segment");
    s->h = reclaim_malloc((size_t)n * DEC_SLOT_BYTES);
    CHECK(s->h, "decide: OOM allocating a decision segment's slots");
    /* `k`, `r` and `e` live inside `h`'s block, after the uint64 column, so `h` carries malloc's alignment;
       dec_seg_unref frees `s->h` only. */
    s->k = (uint32_t *)(s->h + n);
    s->r = s->k + n;
    s->e = (signed char *)(s->r + n);
    s->n = n;
    s->park_id = -1;   /* unnamed: no park document has written this segment (see the struct) */
    g_dec_seg_live++; g_dec_seg_entries_live += n;
    g_dec_seg_bytes_live += (long)sizeof *s + (long)((size_t)n * DEC_SLOT_BYTES);
    return s;
}

/* This flow has left the path its vector describes, so the vector ends at the cursor. A replay against current
 * code and replies may diverge (a candidate's questions over its own delivery are consumed in dec_replay and never
 * reach here); this stops it consuming arms that answer questions it did not ask.
 * Nothing is dropped or pruned: the caller forks at this branch next, so both arms run from here.
 *
 * It freezes the surviving prefix as a new segment rather than lowering `g_dec_below`, because decide_resume
 * re-derives the origin as `base->below + base->n`, and dec_seg_arm places a sibling's slot there too. Only the
 * segment the cursor falls inside is copied; the chain below is shared by pointer. The tail above is released by
 * dropping this flow's reference, and stays alive for siblings standing on it. The head is empty by
 * construction (a slot is appended only by the forking branch, which leaves the cursor at the end); asserted,
 * because zeroing it would discard decisions this flow made. */
static void dec_cut_at_cursor(void);
static void dec_leave_path(void) {
    DCHECK(g_c < dec_total(),
           "a flow was taken off its recorded path while the cursor was already at the end of it — there is "
           "nothing above the cursor to leave behind, so this call is about a divergence that did not happen");
    DCHECK(g_dec_n == 0 && g_c < g_dec_below,
           "a flow diverged from its recorded path at a cursor inside its OWN head — the head holds only "
           "decisions this run took and appended, each of which it asked for itself, so a slot there cannot "
           "answer a different question than the branch consuming it");
    /* A rebuilt member below its parked coordinate re-executes the path it recorded (flow.c's flow_resume_meet
       asserts the series it reaches), so it leaves that path only on an input answered otherwise than in the
       recording. */
    DCHECK(flow_running() != NULL, "a flow's recorded path was left with no flow running");
    if (engine_below_coordinate(flow_running()))
        DFAIL("a rebuilt member left its recorded path below its parked coordinate — an input of its path was "
              "answered otherwise than in the recording (engine_provide's residual names the inputs a path keeps "
              "no record of). Build: that input answered from the recipe at the replay's park");
    /* Counted before anything moves and above the `g_c == 0` arm, which returns: a flow whose first branch
       disagreed abandons its whole vector. `dec_total() - g_c >= 1` by the assert above, so
       `replayLeftArms >= replayLeft` holds of the printed numbers. */
    g_replay_left++;
    g_replay_left_arms += dec_total() - g_c;
    flow_priced_truncate(g_c);   /* the slots above the cursor are no longer this flow's */
    flow_born_cut(g_c);
    dec_cut_at_cursor();
    solve_candidate_left(flow_running());
}

/* End the chain at the cursor: freeze the surviving prefix as dec_leave_path's comment says, and release this
   flow's reference on the tail. Requires the cursor inside the frozen chain with an empty head. */
static void dec_cut_at_cursor(void) {
    DecSeg *old = g_dec_base, *s, *ns;
    int n;

    DCHECK(g_dec_n == 0 && g_c < g_dec_below, "a chain was cut at a cursor that is not inside its frozen part");
    if (g_c == 0) {                      /* the very first branch disagreed: this flow stands on nothing */
        g_dec_base = NULL; g_dec_below = 0;
        dec_seg_unref(old);
        return;
    }
    s = (DecSeg *)dec_seg_find(g_c - 1);   /* a segment of the chain this flow holds; it stays alive below */
    n = g_c - s->below;                  /* s's own surviving slots; everything under s survives by pointer */
    ns = dec_seg_alloc(n);
    memcpy(ns->e, s->e, (size_t)n);
    memcpy(ns->k, s->k, (size_t)n * sizeof *ns->k);
    memcpy(ns->r, s->r, (size_t)n * sizeof *ns->r);
    memcpy(ns->h, s->h, (size_t)n * sizeof *ns->h);
    dec_seg_link(ns, s->base);
    ns->refcount = 1;                    /* the running flow's, and nobody else's: this prefix is new */
    /* Taken before the release, which may free `s` and cascade into the segment this one is based on. */
    if (ns->base) ns->base->refcount++;
    g_dec_base = ns;
    g_dec_below = g_c;
    dec_seg_unref(old);
}

/* Freeze the head into a shared immutable segment and hand the caller one reference on it, on top of the running
   flow's own. An empty head freezes to nothing: the caller takes another reference on the chain the flow stands
   on, so a park/resume pair with no decisions between pushes no empty segment (as concolic_pins_suspend guards),
   and the chain's depth counts forks, not switches. */
static DecSeg *dec_freeze(void) {
    DecSeg *s;

    if (g_dec_n == 0) {
        if (g_dec_base) g_dec_base->refcount++;
        return g_dec_base;
    }
    s = dec_seg_alloc(g_dec_n);
    memcpy(s->e, g_dec, (size_t)g_dec_n);
    memcpy(s->k, g_dec_k, (size_t)g_dec_n * sizeof *g_dec_k);
    memcpy(s->r, g_dec_r, (size_t)g_dec_n * sizeof *g_dec_r);
    memcpy(s->h, g_dec_h, (size_t)g_dec_n * sizeof *g_dec_h);
    dec_seg_link(s, g_dec_base);
    DCHECK(s->below == g_dec_below, "the head's origin is not the top of the chain it stands on");
    s->refcount = 2;   /* running flow + caller */
    g_dec_base = s; g_dec_below = s->below + s->n; g_dec_n = 0;
    return s;
}

/* One more decision over `base`, as its own segment: the sibling's arm at the branch. It takes the caller's
   reference on `base` (the fork's freeze produced exactly one). `asked` is the parent's own question, since a fork
   is two arms of one branch; the sibling re-executes that branch and must compute the key recorded here. */
static DecSeg *dec_seg_arm(DecSeg *base, int arm, uint32_t asked, uint32_t roots) {
    DecSeg *s = dec_seg_alloc(1);
    DCHECK(arm == 0 || arm == 1,
           "a sibling's one recorded slot was written with something that is not an arm — see dec_append: the "
           "vector is boolean throughout, and the replay's read narrows anything wider without saying so");
    DCHECK(asked != 0,
           "a sibling's one recorded slot carries no question — see dec_append for why 0 may not enter the "
           "vector: the sibling re-asks this branch and could not check the slot against what it asks");
    s->e[0] = (signed char)arm;
    s->k[0] = asked;
    s->r[0] = roots;
    s->h[0] = dec_hist_fold(dec_seg_hist_top(base), asked, (signed char)arm);
    dec_seg_link(s, base);
    s->refcount = 1;   /* the fork blob's, and nobody else's until the sibling resumes */
    return s;
}

/* A fresh flow stands on nothing: an empty vector, cursor 0, and every branch it reaches is a new decision. A flow
   that carries a recorded path resumes over the chain the cold tier rebuilt, at cursor 0, so the shared chain is
   the one representation of a decision vector. */
static void dec_enter_answers(Flow *f);   /* below DecideBlob */

void decide_enter(JSContext *ctx, Flow *f) {
    (void)ctx;
    dec_clear();   /* whatever the previous flow was standing on is not this one's */
    g_dec_n = 0;
    g_c = 0;
    g_mint_h = 0;
    g_mints = 0;
    g_owed_n = 0;
    g_cur_fn = f->fn;   /* borrowed */
    g_running = 1;
    concolic_clear_pins();   /* pins are per-flow: this run re-derives them as it replays its EQ gates */
    /* A recipe member enters fresh with its answers (decide_blob_answer), which become the running flow's. */
    if (f->dec_blob) dec_enter_answers(f);
}

void decide_leave(JSContext *ctx) {
    (void)ctx;
    /* The flow is done, so its reference on the chain goes with it; a finishing flow reaches neither
       decide_enter nor decide_resume, which clear before installing. */
    dec_clear();
    g_running = 0;
    g_cur_fn = JS_UNDEFINED;
}

/* The session's teardown. The head buffer and any chain the last flow left standing are this file's; the
   frontier's teardown frees the flows' blobs, which are a different reference. */
void decide_free(void) {
    int i;

    dec_clear();
    free(g_owed); g_owed = NULL; g_owed_n = g_owed_cap = 0;
    free(g_dec); g_dec = NULL;
    free(g_dec_k); g_dec_k = NULL;
    free(g_dec_r); g_dec_r = NULL;
    free(g_dec_h); g_dec_h = NULL;
    g_dec_cap = 0;   /* one capacity for the head buffers: dec_ensure grows them together */
    for (i = 0; i < DECIDE_FORK_KEYS; i++) {
        free(g_fork_keys[i].key);
        g_fork_keys[i].key = NULL; g_fork_keys[i].n = g_fork_keys[i].err = 0;
        free(g_split_shapes[i].key);
        g_split_shapes[i].key = NULL; g_split_shapes[i].n = g_split_shapes[i].err = 0;
        free(g_left_shapes[i].key);
        g_left_shapes[i].key = NULL; g_left_shapes[i].n = g_left_shapes[i].err = 0;
    }
    for (i = 0; i < g_fork_mech_n; i++) free(g_fork_mech[i].key);
    free(g_fork_mech); g_fork_mech = NULL; g_fork_mech_n = g_fork_mech_cap = 0;
    g_fork_total = 0;
    g_fork_observed = g_fork_unobserved = 0;
    /* The ledger goes with the session: it is read beside `resumed`, which describes this session's rebuild. */
    g_replay_hits = g_replay_left = g_replay_left_arms = 0;
    g_replay_delivered = g_replay_contradicted = 0;
    g_fork_over_pinned = 0;
    /* The refinement pair goes with it, for the same reason: it is read beside `replayHits` and `resumed`. */
    g_branch_asked = g_branch_refined = 0;
    /* A frozen segment has two kinds of holder: the flows forked below it (released by flow_registry_free's
       loop) and every open @S search, which freezes the path a candidate is re-injected at (solve.c's
       add_pending) and gives it back at solve_free. solver_agent_free calls solve_free before this. */
    DCHECK(g_dec_seg_live == 0,
           "the decision chain outlived the session — a frozen segment is referenced by the flows forked below "
           "it and by the @S searches that froze a re-injection path at it, and both are released before this "
           "line (flow_registry_free's loop, and solve_free from solver_agent_free), so one still live here is "
           "a blob one of those two did not give back");
}

int decide_cursor(void) { return g_c; }

/* Which predicate is growing the frontier (see decide.h). A count, not a last-seen: a frontier growing at one
 * branch forks there thousands of times and elsewhere once each, and the last fork before a sample is as likely
 * to be one of the rare ones. The table is keyed by the constraint key, so forks at one source and operation are
 * one row however many call sites spell it, and a chain (a source whose operation string carries a position)
 * shows as many one-hit rows, which is itself the answer. The admission policy is stated where the rows are
 * declared: an undercount that says so is a measurement. */
/* The row holds the whole key, because a census that truncates its key merges the rows it exists to tell apart.
   The table holds two namespaces, distinguished by first byte and asserted where every row converges: a
   constraint key is concolic_ident_compose's output, every field written `<len>:<bytes>`, so it opens on a decimal
   digit; a synthetic row is prose this file and engine.c write, opening on `(`. A collision would add two
   populations into one row that still sums into the total. The namespace is the caller's to state, not this
   function's to sniff: a predicate key opening on `(` would otherwise pass as synthetic, so each site names the
   population it files into. */
typedef enum { FORK_ROW_PREDICATE, FORK_ROW_SYNTHETIC } ForkRowKind;

/* The census's own arithmetic, walked rather than carried: the check that the rows account for every fork is
   computed from the rows at every row that changes, not from a running sum kept beside them. Both are pure and
   vanish with the asserts. */
static long ss_sum(const ForkRow *rows, int cap)
{
    long s = 0;
    int i;

    for (i = 0; i < cap; i++) s += rows[i].n;   /* an unclaimed row holds 0 */
    return s;
}
static long fork_census_sum(void)
{
    long s = ss_sum(g_fork_keys, DECIDE_FORK_KEYS);
    int i;

    for (i = 0; i < g_fork_mech_n; i++) s += g_fork_mech[i].n;
    return s;
}
/* Every row's own shape. A claimed row was claimed by an arrival and only grows, so it holds at least one hit,
   and an absent row is how the table says "not seen". `err <= n - 1` is Space-Saving's guarantee as the bound the
   publisher depends on: the published floor is `n - err`, and an error reaching the count would publish a site
   this table cannot prove took a fork. */
static int ss_rows_sane(const ForkRow *rows, int cap)
{
    int i;

    for (i = 0; i < cap; i++) {
        if (!rows[i].key) { if (rows[i].n || rows[i].err) return 0; continue; }
        if (rows[i].n < 1 || rows[i].err < 0 || rows[i].err > rows[i].n - 1) return 0;
    }
    return 1;
}
static int fork_rows_sane(void)
{
    int i;

    if (!ss_rows_sane(g_fork_keys, DECIDE_FORK_KEYS)) return 0;
    for (i = 0; i < g_fork_mech_n; i++)
        if (!g_fork_mech[i].key || g_fork_mech[i].n < 1) return 0;
    return 1;
}
/* The lightest claimed row's count: Space-Saving's eviction candidate and the bound on the hits of every key the
   table is not holding. -1 while a row is still unclaimed, when nothing is evicted. */
static long ss_min(const ForkRow *rows, int cap)
{
    long m = -1;
    int i;

    for (i = 0; i < cap; i++) {
        if (!rows[i].key) return -1;   /* rows fill left to right: a gap means the table is not full */
        if (m < 0 || rows[i].n < m) m = rows[i].n;
    }
    return m;
}

/* Space-Saving admission (see the rows' declaration). Three cases: the row already holding this key, a row never
   claimed, and a full table, where the lightest row gives up its name and keeps its mass. */
static void ss_admit(ForkRow *rows, int cap, const char *key)
{
    int i, light = 0;
    long inherited;
    char *name;

    for (i = 0; i < cap; i++) {
        if (!rows[i].key) {                 /* never claimed: this row starts exact and stays exact */
            rows[i].key = reclaim_strdup(key);
            CHECK(rows[i].key, "decide: OOM recording which predicate is growing the frontier");
            rows[i].n = 1;
            rows[i].err = 0;
            return;
        }
        if (!strcmp(rows[i].key, key)) { rows[i].n++; return; }
        if (rows[i].n < rows[light].n) light = i;
    }
    /* The mass is inherited and the name is not. The displaced key's hits stay in the table, so the rows still sum
       to the forks, and they are recorded as the new row's error, so they are never published as forks at the key
       that displaced it. */
    inherited = rows[light].n;
    DCHECK(inherited == ss_min(rows, cap),
           "a fork census eviction displaced a row that is not the lightest — Space-Saving bounds a row's error "
           "by the count of the row it displaced, so displacing anything heavier makes every floor this table "
           "publishes larger than the algorithm can prove and the census overstates a site");
    name = reclaim_strdup(key);
    CHECK(name, "decide: OOM recording which predicate is growing the frontier");
    free(rows[light].key);
    rows[light].key = name;
    rows[light].n   = inherited + 1;
    rows[light].err = inherited;
}

/* The mechanism rows, exact, in a table that grows (see the declaration). The strings are this tree's, so a
   document cannot add one, and a fixed size with an overflow arm would bound a set no page can enlarge. */
static void fork_mech_count(const char *key)
{
    int i;

    for (i = 0; i < g_fork_mech_n; i++)
        if (!strcmp(g_fork_mech[i].key, key)) { g_fork_mech[i].n++; return; }
    if (g_fork_mech_n == g_fork_mech_cap) {
        int nc = g_fork_mech_cap ? g_fork_mech_cap * 2 : 8;
        void *p = realloc(g_fork_mech, (size_t)nc * sizeof *g_fork_mech);
        CHECK(p, "decide: OOM recording which mechanism is growing the frontier");
        g_fork_mech = p; g_fork_mech_cap = nc;
    }
    g_fork_mech[g_fork_mech_n].key = reclaim_strdup(key);
    CHECK(g_fork_mech[g_fork_mech_n].key, "decide: OOM recording which mechanism is growing the frontier");
    g_fork_mech[g_fork_mech_n].n = 1;
    g_fork_mech_n++;
}

static void fork_key_count(const char *key, ForkRowKind kind)
{
    DCHECK(key != NULL && *key,
           "a fork census row was filed under no name at all — every row of this table is either a constraint "
           "key or a named mechanism that forks without one, and an empty name merges with nothing because it "
           "IS nothing: the row would sum into the total while describing no site a reader can go to");
    /* A constraint key opens on its own length prefix: concolic_ident_compose writes `<len>:<bytes>` per field, so
       `branch` composes to a key beginning "6:" and `outcome` to "7:". If this fires, the identity grammar changed
       and the prose rows can collide with it. */
    DCHECK(kind != FORK_ROW_PREDICATE || (*key >= '0' && *key <= '9'),
           "a fork census row was filed as a PREDICATE under a name that is not a constraint key — every key "
           "concolic_ident_compose produces opens on a decimal length prefix, and a name that does not is "
           "either prose filed through the wrong site or an identity grammar that no longer keeps the two "
           "namespaces disjoint. Either way the synthetic rows can now collide with a predicate and the "
           "largest row of this table stops naming a site");
    /* A synthetic row opens on `(`, so a mechanism row is never read as a branch the program took. */
    DCHECK(kind != FORK_ROW_SYNTHETIC || *key == '(',
           "a mechanism that forks without a predicate filed its row under a name that does not read as one — "
           "the prose rows are told apart from constraint keys by their leading `(` and by nothing else, so a "
           "name without it is a fabricated predicate: it merges with a real key the moment one spells the "
           "same way, and until then it reports a branch the program never took");
    g_fork_total++;
    if (kind == FORK_ROW_PREDICATE) ss_admit(g_fork_keys, DECIDE_FORK_KEYS, key);
    else                            fork_mech_count(key);
    DCHECK(fork_rows_sane(),
           "a fork census row is a shape this table cannot publish — every claimed row holds at least the one "
           "arrival that claimed it, and its inherited error is strictly below its count so the floor it "
           "publishes (`n - err`) names at least one fork. A row outside that is a census that can report a "
           "site as having taken no forks, which is a site the reader will go and look for");
    DCHECK(fork_census_sum() == g_fork_total,
           "the fork census rows stopped accounting for the forks counted into them — Space-Saving conserves "
           "mass by construction (a hit, a claim and an eviction each add exactly one), so a divergence here "
           "is a fork counted into the total and filed into neither table, and the frontier's provenance "
           "identity `created = 1 + forks + …` no longer closes over anything a reader can subtract");
}

/* The census serializes itself, as solver/result.c's rule says for every surface (endpoint.c its endpoints,
   solve.c its sinks): a constraint key carries control-character separators, so the escaping belongs with the
   table. It rides the result document as `_forkAt`. A predicate row publishes its floor `n - err`; the inherited
   mass is published once, summed, as an overflow row under prose no key can spell, so mechanism rows, floors and
   overflow partition the counters and still sum to the forks. The overflow row is absent exactly when nothing
   was evicted, and bounds how far any named row understates. The predicate table also publishes, as a `_`-prefixed member
   rather than a row (it is a bound on hits, not hits, and must not enter the sum), Space-Saving's bound on a key
   it is not holding: the lightest resident count, which separates an evicted site from one never reached. It is
   present on every object with rows, with value 0 when nothing was excluded, so its absence means a producer
   that predates it.
   Residual: each row's own error is not emitted. Next diff builds `key -> [floor, err]`, which
   a reader's finite-number assert and a generic `key x N` rendering refuse, so it lands with a reader of it. Its
   absence shows as exact rows quoted as though each might understate by the whole spill. Written at the end of `b`. */
int decide_fork_json(JsonBuf *b)
{
    static const char OVERFLOW_KEY[] = "(forks the named rows cannot prove are their own)";
    /* Space-Saving's bound on every key this table is not holding. It is named as a sentence because
       a generic rendering shows the object as `key x N`, and a terse name would read as a fork site.
       It is this file's literal, written unescaped; engine/build.mjs reads it to tell the member from a row and
       refuses an escaped spelling. */
    static const char LIGHTEST_KEY[] = "_the most any site this table is not holding can have taken";
    /* Members, not rows: the count places the separating commas, and this object has members that are not
       rows. */
    int i, phase, members = 0;
    long spill = 0, sum = 0, lightest;

    for (i = 0; i < DECIDE_FORK_KEYS; i++)
        if (g_fork_keys[i].key) spill += g_fork_keys[i].err;
    json_buf_raw(b, "{");
    /* The bound first, before the rows it qualifies, on every object that has rows, so its absence beside rows
       means only a producer that predates it. `spill == 0` means every key seen is resident (an eviction leaves
       `inherited >= 1` that no admission clears), so the bound is exactly 0; above zero it is Space-Saving's,
       which holds over the full table a non-zero spill proves. `{}` still says this document never forked. */
    lightest = spill ? ss_min(g_fork_keys, DECIDE_FORK_KEYS) : 0;
    if (g_fork_total) {
        DCHECK(lightest >= 0,
               "the fork census has mass it cannot attribute and yet reports an unclaimed predicate row — an "
               "eviction is the only thing that produces that mass and it only ever happens on a FULL table, "
               "so this pair says a row was displaced out of a table that still had a free slot. The bound "
               "about to be published is Space-Saving's, and it holds only over a table where every slot is "
               "claimed: published off a partial one it would understate what an excluded key can have taken "
               "and a reader would call an argmax safe that is not");
        DCHECK((lightest > 0) == (spill > 0),
               "the fork census's bound on its absent keys disagrees with its own overflow row about whether "
               "anything was ever excluded — those two are one fact stated twice (a spill is the residue of "
               "an eviction and an eviction is the only way a key leaves this table), so a reader that trusts "
               "one is contradicted by the other and the pair no longer separates `evicted` from `never seen`");
        DCHECK(LIGHTEST_KEY[0] == '_',
               "the fork census's own bound is named in a namespace a ROW can spell — a consumer tells this "
               "member from the rows by that leading `_` and by nothing else, so a name without it is summed "
               "into the forks as though it were mass, and every percentage this object supports is then "
               "taken against a denominator no fork produced");
        members++;
        json_buf_printf(b, "\"%s\":%ld", LIGHTEST_KEY, lightest);
    }
    for (phase = 0; phase < 3; phase++)
    for (i = 0; i < (phase == 0 ? g_fork_mech_n : phase == 1 ? DECIDE_FORK_KEYS : 1); i++) {
        const char *k;
        long hits;

        if (phase == 0) {                               /* the mechanisms: exact, and no error to publish */
            k = g_fork_mech[i].key; hits = g_fork_mech[i].n;
        } else if (phase == 1) {                        /* the predicates: the floor, never the counter */
            if (!g_fork_keys[i].key) continue;
            k = g_fork_keys[i].key; hits = g_fork_keys[i].n - g_fork_keys[i].err;
        } else {
            if (!spill) continue;
            k = OVERFLOW_KEY; hits = spill;
        }
        sum += hits;
        /* The namespace, asserted where the consumer reads it: a reader splitting predicates from mechanism rows
           tests exactly this first byte, so a third spelling would be read as one of the two. */
        DCHECK(*k == '(' || (*k >= '0' && *k <= '9'),
               "the fork census is emitting a row whose name opens on neither of its namespaces — a constraint "
               "key opens on concolic_ident_compose's decimal length prefix, a mechanism row and the overflow "
               "row on `(`, and the object is partitioned by that byte alone");
        if (members++) json_buf_raw(b, ",");
        json_buf_str(b, k);
        json_buf_printf(b, ":%ld", hits);
    }
    json_buf_raw(b, "}");
    DCHECK(sum == g_fork_total,
           "the fork census object's rows do not sum to the forks it counted, and the object is where that "
           "identity is actually READ — a consumer takes the total off these rows, so a partition that leaks "
           "hands back percentages of a denominator that is not the number of forks. The three phases are a "
           "partition of the counters (a mechanism's exact count, a predicate's floor `n - err`, and that "
           "table's errors summed once), so a mismatch is a phase that skipped a claimed row or "
           "double-counted an error. `sum` is over ROWS ONLY and the bound member is deliberately outside it — it is a bound "
           "on hits and not a count of them, and adding it here would make this identity close over mass no "
           "fork produced, which is the one way the check could pass while the object it checks is wrong");
    return !b->lost;
}

long decide_fork_total(void) { return g_fork_total; }

/* See decide.h. The total is reported with the pinned count in one call, so `over_pinned <= total` holds of one
   moment rather than of two getters read around a fork. */
void decide_fork_observation_stats(long *total, long *observed, long *unobserved, long *mechanism) {
    long mech = 0;
    int i;

    DCHECK(total && observed && unobserved && mechanism, "the fork observation census was asked to fill nothing");
    for (i = 0; i < g_fork_mech_n; i++) mech += g_fork_mech[i].n;
    /* The partition: every fork is filed at dec_fork_here (counted above by its observation) or at a mechanism
       row (decide_fork_same_path, dec_arrival_fork), and at no third site. */
    DCHECK(g_fork_observed + g_fork_unobserved + mech == g_fork_total,
           "the fork census's three populations do not sum to its total — a fork was counted into the total "
           "at a site that is neither dec_fork_here nor a mechanism row, so the observation split "
           "states a denominator it does not cover");
    *total = g_fork_total;
    *observed = g_fork_observed;
    *unobserved = g_fork_unobserved;
    *mechanism = mech;
}

void decide_fork_pinned_stats(long *total, long *over_pinned) {
    if (total) *total = g_fork_total;
    if (over_pinned) *over_pinned = g_fork_over_pinned;
}

/* See decide.h. The three are handed back in one call because the identity over them holds of one moment: three
   getters would let a caller sample `left` before a divergence and `leftArms` after it and publish a violation
   the engine never held. */
void decide_replay_stats(long *hits, long *left, long *left_arms) {
    if (hits) *hits = g_replay_hits;
    if (left) *left = g_replay_left;
    if (left_arms) *left_arms = g_replay_left_arms;
}

void decide_delivery_stats(long *consumed, long *contradicted) {
    if (consumed) *consumed = g_replay_delivered;
    if (contradicted) *contradicted = g_replay_contradicted;
}

/* See decide.h. Both in one call, for decide_replay_stats' reason: `refined <= asked` holds of one moment. */
void decide_refine_stats(long *asked, long *refined) {
    if (asked) *asked = g_branch_asked;
    if (refined) *refined = g_branch_refined;
}

/* Swap the running decision state when the scheduler interleaves flows. A paused flow keeps its whole vector and
   its cursor, so on resume it consumes the same decisions from where it left off; decide_suspend snapshots,
   decide_resume restores and re-binds cur_fn. The cold tier rebuilds a parked flow into the same shape. A blob is
   a pointer at a segment and a cursor, O(1) whatever the vector's depth. Every arm a flow owes is a slot in its
   chain under the question it answers, so the chain and cursor are the whole of what crosses the cold tier. */
typedef struct { DecSeg *seg; int c; uint64_t mint_h; int mints; int *owed; int owed_n; DecAnswers *ans;
                 unsigned char *ans_met; } DecideBlob;
/* `n` answer records copied, malloc'd; NULL for none. */
static unsigned char *dec_met_copy(const unsigned char *met, int n) {
    unsigned char *c;

    if (!met) return NULL;
    c = reclaim_malloc((size_t)n);
    CHECK(c != NULL, "decide: OOM copying a recipe member's answer record");
    memcpy(c, met, (size_t)n);
    return c;
}
/* What every blob a fork or suspend takes from the running flow besides its chain: the mint count at its history,
   which the sibling shares because it shares the history up to here, and the arrivals it owes behind the cursor. */
static void dec_blob_take_mints(DecideBlob *b) {
    b->mint_h = g_mint_h; b->mints = g_mints;
    b->owed_n = g_owed_n;
    b->owed = g_owed_n ? reclaim_malloc((size_t)g_owed_n * sizeof *b->owed) : NULL;
    CHECK(!g_owed_n || b->owed, "decide: OOM copying a flow's owed arrivals");
    if (g_owed_n) memcpy(b->owed, g_owed, (size_t)g_owed_n * sizeof *b->owed);
    b->ans = g_ans;
    if (g_ans) g_ans->refcount++;
    b->ans_met = g_ans ? dec_met_copy(g_ans_met, g_ans->n) : NULL;
}
/* Installs `n` owed arrival slots as the running flow's. */
static void dec_owed_set(const int *owed, int n) {
    if (n > g_owed_cap) {
        g_owed = reclaim_realloc(g_owed, (size_t)n * sizeof *g_owed);
        CHECK(g_owed, "decide: OOM growing a flow's owed arrivals");
        g_owed_cap = n;
    }
    if (n) memcpy(g_owed, owed, (size_t)n * sizeof *g_owed);
    g_owed_n = n;
}
void *decide_suspend(void) {
    DecideBlob *b = reclaim_malloc(sizeof *b); CHECK(b, "decide: OOM suspend blob");
    b->seg = dec_freeze();   /* the blob owns the reference the freeze hands back */
    b->c = g_c;
    dec_blob_take_mints(b);
    return b;
}
void decide_resume(void *blob, JSValueConst fn) {
    DecideBlob *b = blob;
    DCHECK(b != NULL, "a flow was resumed with no parked decision state — every branch it had already taken "
                      "would be re-decided, and it would re-fork every sibling it has already produced");
    dec_clear();                 /* the head and chain belong to the flow that just parked */
    g_dec_base = b->seg;
    if (g_dec_base) { g_dec_base->refcount++; g_dec_below = g_dec_base->below + g_dec_base->n; }
    g_c = b->c;
    DCHECK(g_c <= dec_total(), "a flow resumed with a cursor past the end of its own decision vector — the "
                               "next branch would read a slot nothing recorded");
    DCHECK(b->mints >= 0, "a flow resumed with a negative mint count — dec_blob_take_mints copies it from the "
                          "running flow, whose count only grows from 0");
    g_mint_h = b->mint_h;
    g_mints = b->mints;
    DCHECK(b->owed_n == 0 || b->owed[b->owed_n - 1] < g_c,
           "a flow resumed owing an arrival slot at or past its cursor — only a slot passed over is owed");
    dec_owed_set(b->owed, b->owed_n);
    g_ans = b->ans;
    if (g_ans) g_ans->refcount++;
    g_ans_met = g_ans ? dec_met_copy(b->ans_met, g_ans->n) : NULL;
    g_cur_fn = fn;   /* borrowed from the resuming Flow */
    g_running = 1;
}
void decide_blob_free(void *blob) {
    DecideBlob *b = blob;

    if (!b) return;
    dec_seg_unref(b->seg);
    free(b->owed);
    dec_answers_unref(b->ans);
    free(b->ans_met);
    free(b);
}

/* The cold tier's read and write of this chain (decide.h says why the segments, not a flattened vector, cross).
   The pointers are opaque to the caller, which names a segment by a park-local ordinal it assigns. */
const void *decide_blob_seg(const void *blob) {
    const DecideBlob *b = blob;
    DCHECK(b != NULL, "the cold tier asked for the decision chain of a flow that has none parked — a flow that "
                      "has run is switched OUT before the frontier is walked, so a missing blob here means the "
                      "walk is reading a flow the scheduler still holds");
    return b->seg;
}

const void *decide_seg_base(const void *seg) {
    DCHECK(seg != NULL, "the cold tier walked below the bottom of a decision chain — the walk ends at the "
                        "segment whose base is NULL, and asking that one for a base again is a walk that "
                        "cannot terminate");
    return ((const DecSeg *)seg)->base;
}

int decide_seg_arms(const void *seg, const signed char **arms) {
    const DecSeg *s = seg;
    DCHECK(s != NULL, "the cold tier asked for the arms of a segment that does not exist");
    DCHECK(s->n > 0, "a frozen decision segment holds no arms — dec_freeze refuses an empty head and an arm "
                     "segment is exactly one, so a zero-length one is a chain this file did not build");
    *arms = s->e;
    return s->n;
}

const uint32_t *decide_seg_keys(const void *seg) {
    const DecSeg *s = seg;
    DCHECK(s != NULL, "the cold tier asked which questions a segment's arms answer, for a segment that does "
                      "not exist");
    return s->k;
}

const uint32_t *decide_seg_roots(const void *seg) {
    const DecSeg *s = seg;
    DCHECK(s != NULL, "the cold tier asked whose values a segment's questions were over, for a segment that does "
                      "not exist");
    return s->r;
}

void *decide_seg_new(void *base, const signed char *arms, const uint32_t *keys, const uint32_t *roots, int n) {
    DecSeg *b = base, *s;

    DCHECK(n > 0, "a decision segment was rebuilt with no arms — every flow standing on it would replay its "
                  "path one decision short, and every branch after that would read the next flow's answer");
    DCHECK(keys != NULL,
           "a decision segment was rebuilt from a park document that recorded arms but not the questions they "
           "answer — a replay over it could not tell that it had left the recorded path, which is the whole "
           "reason the column crosses the park boundary. The document predates the key column; it is residue "
           "from a writer that could not have written one, not a document to read arms out of");
    DCHECK(roots != NULL, "a decision segment was rebuilt with no root signatures — the park writes the column "
                          "beside the keys, so a reader without it dropped a field it read");
    s = dec_seg_alloc(n);
    memcpy(s->e, arms, (size_t)n);
    memcpy(s->k, keys, (size_t)n * sizeof *keys);
    memcpy(s->r, roots, (size_t)n * sizeof *roots);
    for (int i = 0; i < n; i++) s->h[i] = dec_hist_fold(i ? s->h[i - 1] : dec_seg_hist_top(b), keys[i], arms[i]);
    dec_seg_link(s, b);
    /* One reference for the base link, as a freeze transfers one, and one for the rebuilder, which holds every
       segment it made until the whole park is decoded, because a segment's users are decoded after it. */
    if (b) b->refcount++;
    s->refcount = 1;
    /* A rebuilt segment is unnamed (dec_seg_alloc set -1): the ordinal a resume reads belongs to the document it
       read, while `park_id` names the segment in the document this session will write, so ordinals stay dense in
       one namespace. */
    return s;
}

void decide_seg_release(void *seg) { dec_seg_unref(seg); }

long decide_seg_park_id(const void *seg) {
    const DecSeg *s = seg;
    DCHECK(s != NULL, "the cold tier asked for the park name of a segment that does not exist");
    return s->park_id;
}

void decide_seg_set_park_id(const void *seg, long id) {
    DecSeg *s = (DecSeg *)seg;
    DCHECK(s != NULL, "the cold tier named a segment that does not exist");
    DCHECK(id >= 0, "a decision segment was given a negative park name — -1 is what says a segment is NOT in "
                    "the document, so writing one as a name makes an emitted segment indistinguishable from an "
                    "unemitted one and the next walk emits it a second time");
    DCHECK(s->park_id < 0,
           "a decision segment was named TWICE in one park document — the pager writes each segment once and "
           "the ordinals are dense, so a second name means the walk re-emitted a segment it had already "
           "written, and the flows standing on the two ordinals now share a chain that was written twice");
    s->park_id = id;
}

void *decide_blob_new(void *seg) {
    DecideBlob *b = reclaim_malloc(sizeof *b);
    CHECK(b, "decide: OOM rebuilding a parked flow's decision state");
    b->seg = seg;
    if (seg) ((DecSeg *)seg)->refcount++;
    /* Cursor 0 makes this a replay: the flow re-runs the document and consumes one recorded arm at each branch it
       re-reaches, and forks like any other flow once the cursor reaches the chain's end. It has minted nothing
       yet, so it re-mints every name its recorded run minted (decide_history_name). */
    b->c = 0;
    b->mint_h = 0;
    b->mints = 0;
    b->owed = NULL;
    b->owed_n = 0;
    b->ans = NULL;
    b->ans_met = NULL;
    return b;
}

void *decide_blob_rewound(void *blob) {
    DecideBlob *b = blob, *r = decide_blob_new(b->seg);

    r->ans = b->ans;
    r->ans_met = b->ans_met;
    b->ans = NULL;
    b->ans_met = NULL;
    decide_blob_free(b);
    return r;
}

void decide_blob_answer(void *blob, const char *const *keys, const int *arms, int n) {
    DecideBlob *b = blob;
    DecAnswers *a;

    DCHECK(n > 0, "a recipe member's answers were installed with none — a recipe with no forced arm stands on an "
                  "ordinary blob");
    DCHECK(b != NULL && b->c == 0 && b->mints == 0 && b->owed_n == 0 && b->ans == NULL,
           "a recipe's forced arms were installed on a decision state that has run or already answers a recipe — "
           "its met record would start part-way along a path it never asked from the start");
    a = reclaim_malloc(sizeof *a);
    CHECK(a != NULL, "decide: OOM installing a recipe's forced arms");
    a->refcount = 1;
    a->n = n;
    a->key = reclaim_malloc((size_t)n * sizeof *a->key);
    a->asked = reclaim_malloc((size_t)n * sizeof *a->asked);
    a->arm = reclaim_malloc((size_t)n);
    CHECK(a->key && a->asked && a->arm, "decide: OOM installing a recipe's forced arms");
    for (int i = 0; i < n; i++) {
        DCHECK(arms[i] == 0 || arms[i] == 1, "a recipe's forced arm is neither arm");
        a->key[i] = reclaim_strdup(keys[i]);
        CHECK(a->key[i] != NULL, "decide: OOM installing a recipe's forced arms");
        a->asked[i] = dec_key_hash(keys[i]);
        a->arm[i] = (signed char)arms[i];
    }
    b->ans = a;
    b->ans_met = reclaim_malloc((size_t)n);
    CHECK(b->ans_met != NULL, "decide: OOM installing a recipe's forced arms");
    memset(b->ans_met, 0, (size_t)n);
}

/* The running flow's recipe answer to `key` (whose question hash is `asked`), or -1 for none. */
static int dec_answer_of(const char *key, uint32_t asked) {
    for (int i = 0; g_ans && i < g_ans->n; i++)
        if (g_ans->asked[i] == asked && !strcmp(g_ans->key[i], key)) return i;
    return -1;
}

/* Records that the question `key` was asked and took `arm`, against the recipe answer it may have. The other arm
   is the member leaving its recipe's path, stated the moment it is taken. */
static void dec_answer_met(const char *key, uint32_t asked, int arm) {
    int i = dec_answer_of(key, asked);

    if (i < 0 || g_ans_met[i]) return;
    g_ans_met[i] = arm == g_ans->arm[i] ? 1 : 2;
    if (g_ans_met[i] == 2) solve_refire_left("a forced arm the recipe states was decided on the other arm");
}

static void dec_enter_answers(Flow *f) {
    DecideBlob *b = f->dec_blob;

    DCHECK(decide_blob_answers_only(b), "a flow that never ran carries a recorded decision path");
    g_ans = b->ans;
    g_ans_met = b->ans_met;
    b->ans = NULL;
    b->ans_met = NULL;
    decide_blob_free(b);
    f->dec_blob = NULL;
}

int decide_blob_answers_only(const void *blob) {
    const DecideBlob *b = blob;

    return b->seg == NULL && b->c == 0 && b->owed_n == 0 && b->ans != NULL;
}

int decide_blob_answers(const void *blob) {
    const DecideBlob *b = blob;

    return b->ans ? b->ans->n : 0;
}

int decide_answers_unmet(void) {
    int n = 0;

    DCHECK(g_running, "a recipe member's answers were counted with no flow's decision state loaded");
    for (int i = 0; g_ans && i < g_ans->n; i++) n += g_ans_met[i] != 1;
    return n;
}

/* An open-addressed table of question hashes (decide.h's DecideAsked); `cap` is a power of two at least twice
   the slots, and a 0 hash is an empty cell because no slot is written with question 0 (dec_append). */
struct DecideAsked { uint32_t *k, *r; uint32_t cap; };

/* Insert or overwrite: the walk below visits slots from the top down, so the last write is the lowest slot's. */
static void dec_asked_put(DecideAsked *ix, uint32_t k, uint32_t r) {
    uint32_t m = ix->cap - 1, i = (k * 2654435761u) & m;

    while (ix->k[i] && ix->k[i] != k) i = (i + 1) & m;
    ix->k[i] = k;
    ix->r[i] = r;
}

DecideAsked *decide_running_asked_index(void) {
    DecideAsked *ix;
    uint32_t cap = 16;
    BookSpan span;

    DCHECK(g_running, "the running flow's vector was indexed with no flow's decision state loaded");
    while (cap < 2u * (uint32_t)dec_total()) cap *= 2;
    ix = reclaim_malloc(sizeof *ix);
    CHECK(ix, "decide: OOM indexing a flow's asked questions");
    ix->cap = cap;
    ix->k = reclaim_calloc(cap, sizeof *ix->k);
    ix->r = reclaim_calloc(cap, sizeof *ix->r);
    CHECK(ix->k && ix->r, "decide: OOM indexing a flow's asked questions");
    BOOK_BEGIN(&span, BOOK_DEC_SCAN);
    BOOK_UNITS(&span, dec_total());
    for (int i = g_dec_n - 1; i >= 0; i--) dec_asked_put(ix, g_dec_k[i], g_dec_r[i]);
    for (const DecSeg *s = g_dec_base; s; s = s->base)
        for (int i = s->n - 1; i >= 0; i--) dec_asked_put(ix, s->k[i], s->r[i]);
    BOOK_END(&span);
    return ix;
}

int decide_asked_in(const DecideAsked *ix, const char *key, uint32_t *roots) {
    uint32_t h = dec_key_hash(key), m, i;

    DCHECK(ix != NULL, "an asked question was looked up in no index");
    m = ix->cap - 1;
    for (i = (h * 2654435761u) & m; ix->k[i]; i = (i + 1) & m)
        if (ix->k[i] == h) { *roots = ix->r[i]; return 1; }
    return 0;
}

void decide_asked_free(DecideAsked *ix) {
    if (!ix) return;
    free(ix->k); free(ix->r); free(ix);
}

void decide_blob_state(const void *blob, int *cursor, uint64_t *mint_h, int *mints, const int **owed, int *owed_n) {
    const DecideBlob *b = blob;

    DCHECK(b != NULL, "a parked decision state was read of a flow that has none");
    *cursor = b->c;
    *mint_h = b->mint_h;
    *mints = b->mints;
    *owed = b->owed;
    *owed_n = b->owed_n;
}

/* The digest of a decision state as its parts: the frozen chain under `seg` (its prefix, dec_seg_link), then `n`
   head slots, then the state beyond them. */
static uint64_t dec_digest(const DecSeg *seg, const signed char *e, const uint32_t *k, const uint32_t *r, int n,
                           int c, uint64_t mint_h, int mints, const int *owed, int owed_n,
                           const unsigned char *met, int met_n) {
    uint64_t h = seg ? seg->dig : DEC_DIGEST_SEED;
    BookSpan span;

    BOOK_BEGIN(&span, BOOK_DEC_DIGEST);
    for (int i = 0; i < n; i++) h = dec_fold_slot(h, e[i], k[i], r[i]);
    h = dec_fold(dec_fold(dec_fold(h, (uint64_t)c), mint_h), (uint64_t)mints);
    for (int i = 0; i < owed_n; i++) h = dec_fold(h, (uint64_t)owed[i]);
    for (int i = 0; i < met_n; i++) h = dec_fold(h, (uint64_t)met[i]);
    BOOK_UNITS(&span, n + owed_n + met_n);
    BOOK_END(&span);
    return h;
}
uint64_t decide_blob_digest(const void *blob) {
    const DecideBlob *b = blob;

    DCHECK(b != NULL, "a decision state's digest was asked of a flow that has none");
    return dec_digest(b->seg, NULL, NULL, NULL, 0, b->c, b->mint_h, b->mints, b->owed, b->owed_n, b->ans_met,
                      b->ans ? b->ans->n : 0);
}
uint64_t decide_running_digest(void) {
    DCHECK(g_running, "the running flow's decision digest was asked with no flow's decision state installed");
    return dec_digest(g_dec_base, g_dec, g_dec_k, g_dec_r, g_dec_n, g_c, g_mint_h, g_mints, g_owed, g_owed_n,
                      g_ans_met, g_ans ? g_ans->n : 0);
}

void *decide_blob_at(void *seg, int cursor, uint64_t mint_h, int mints, const int *owed, int owed_n) {
    DecideBlob *b = decide_blob_new(seg);
    int n = seg ? ((DecSeg *)seg)->below + ((DecSeg *)seg)->n : 0;

    DCHECK(cursor >= 0 && cursor <= n && mints >= 0 && owed_n >= 0,
           "a decision state was rebuilt with its cursor outside its chain or a negative count");
    for (int i = 0; i < owed_n; i++)
        DCHECK(owed[i] >= 0 && owed[i] < cursor && (i == 0 || owed[i] > owed[i - 1]),
               "a decision state was rebuilt owing a slot at or past its cursor, or out of order");
    b->c = cursor;
    b->mint_h = mint_h;
    b->mints = mints;
    b->owed_n = owed_n;
    b->owed = owed_n ? reclaim_malloc((size_t)owed_n * sizeof *b->owed) : NULL;
    CHECK(!owed_n || b->owed, "decide: OOM rebuilding a parked flow's owed arrivals");
    if (owed_n) memcpy(b->owed, owed, (size_t)owed_n * sizeof *b->owed);
    return b;
}

#if APICLIENT_DEV
/* Slot `i` of the chain under `top`: its arm and the question it answers. */
static void dec_chain_slot(const DecSeg *top, int i, signed char *arm, uint32_t *key) {
    const DecSeg *s = top;

    while (s && i < s->below) s = s->base;
    DCHECK(s != NULL && i < s->below + s->n, "a decision slot was read past its chain");
    *arm = s->e[i - s->below];
    *key = s->k[i - s->below];
}
#endif

void *decide_blob_on_path(const void *path) {
    const DecideBlob *p = path;
    DecideBlob *b;

    DCHECK(g_running, "a blob was built on a frozen path while no flow's decision state was loaded — its cursor is "
                      "the loaded flow's, so there is nothing to stand at");
    /* A path that decided nothing has no segment, and continues only a history that decided nothing. */
    DCHECK(p != NULL && g_c <= (p->seg ? p->seg->below + p->seg->n : 0),
           "a blob was built on a frozen path shorter than the loaded flow's history — the path must continue it");
#if APICLIENT_DEV
    for (int i = 0; i < g_c; i++) {
        signed char la, pa;
        uint32_t lk, pk;

        if (i >= g_dec_below) { la = g_dec[i - g_dec_below]; lk = g_dec_k[i - g_dec_below]; }
        else dec_chain_slot(g_dec_base, i, &la, &lk);
        dec_chain_slot(p->seg, i, &pa, &pk);
        DCHECKF(la == pa && lk == pk,
                "slot %d of a frozen path differs from the loaded flow's history it is meant to continue (arm %d "
                "against %d) — the path was not frozen by a descendant of this flow's instant", i, (int)pa,
                (int)la);
    }
#endif
    b = reclaim_malloc(sizeof *b);
    CHECK(b, "decide: OOM standing a flow on a frozen path");
    b->seg = p->seg;
    if (p->seg) p->seg->refcount++;
    b->c = g_c;
    dec_blob_take_mints(b);
    return b;
}

/* See decide.h. `entries` is how many decisions the flow stands on, a property of the chain shared with every
   ancestor; `bytes` is what the flow itself owns, the blob. Together they show the sharing. `entries` is where the
   recorded path ends, not how far the flow has got (decide_blob_cursor answers that): for a flow installed by
   decide_blob_new it is a whole path under a cursor of 0, fixed from the instant the blob is built. The parked
   cursor is asserted here as well as at decide_resume, because the frontier's census walks every parked blob, so
   a cursor that has come apart from its chain is caught while the member holding it can be named. */
void decide_blob_stats(const void *blob, long *entries, long *bytes) {
    const DecideBlob *b = blob;
    long n;

    /* An absent blob and a flow standing on nothing are different facts: 0 is the commonest true answer, so a
       default here would be invisible. CHECK, because the dereference below is in every build. */
    CHECK(b != NULL,
          "decide: the decision state of a flow that has none parked was asked for — a running flow's state is "
          "live (decide_live_stats answers that one) and a parked flow's is its blob, so a NULL here is a "
          "caller reading neither and about to record the answer as a flow standing on zero decisions");
    n = b->seg ? b->seg->below + b->seg->n : 0;
    DCHECK(b->c >= 0 && b->c <= n,
           "a parked flow's decision cursor is outside its own chain — the cursor names the slot the flow "
           "replays next and the chain is every slot it has, so on the resume this blob feeds decide_resume "
           "would install a position with no arm under it and the next branch would read a slot nothing "
           "recorded, or step over arms this flow really did take");
    if (entries) *entries = n;
    if (bytes) *bytes = (long)sizeof *b;
}
long decide_slot_bytes(void) { return (long)DEC_SLOT_BYTES; }

/* The cursor: how far along its chain a parked flow has got (see decide.h), which decide_blob_stats' `entries` is
   not. The range is asserted here too, because the census and a resume reach the two accessors at different
   moments, and each asserts rather than trusts. */
int decide_blob_cursor(const void *blob) {
    const DecideBlob *b = blob;
    long n;

    CHECK(b != NULL,
          "decide: the replay cursor of a flow with no parked decision state was asked for — a running flow's "
          "cursor is live (decide_cursor answers that one) and a parked flow's is its blob, so a NULL here is "
          "a caller reading neither and about to record a flow that has replayed nothing as one at slot zero");
    n = b->seg ? b->seg->below + b->seg->n : 0;
    DCHECK(b->c >= 0 && b->c <= n,
           "a parked flow's decision cursor is outside its own chain — the cursor names the slot the flow "
           "replays next and the chain is every slot it has, so a reading outside it is a distance along a "
           "path this flow does not stand on, and the fraction built from it would exceed one or go negative");
    return b->c;
}

/* See decide.h. FNV-1a over each consumed question slot and its arm, bottom of the chain first (dec_hist_fold),
   which each slot holds through itself, so the name is one slot's read; a replay consumes the same slots in the
   same order, so it hashes to the same value. An arrival slot is skipped: a delivery lands between two of the
   program's own slots wherever its sender's timing put it, so a creation made before it in one session is made
   after it in a replay, and the name would move with it. The count is per history, not per cursor, for the same
   reason: an arrival moves the cursor and leaves the history as it was. */
void decide_history_name(uint64_t *identity, int *ordinal) {
    uint64_t h;
    BookSpan span;

    DCHECK(g_running, "a name was minted from a timeline's history while no flow's decision state was loaded");
    DCHECK(identity != NULL && ordinal != NULL, "a history name was asked with nowhere to put it");
    BOOK_BEGIN(&span, BOOK_DEC_HISTORY);
    h = dec_hist_below(g_c);
    BOOK_END(&span);
    if (g_mints == 0 || g_mint_h != h) { g_mint_h = h; g_mints = 0; }
    *identity = h;
    *ordinal = ++g_mints;
    CHECK(g_mints > 0, "decide: the per-history mint ordinal wrapped — the next name collides with one already "
                       "minted");
}

static char *decide_key(JSValueConst cond);   /* the predicate's identity (below) */

/* Whether the point at which the running flow's record took the arrival slot `asked` on `arm` (-1 for either) is
   ahead of its cursor. One path can hold several slots of one key (a body taken again at a later page epoch), so a
   slot of the key on the other arm is a slot standing before it. `lead` is the question the arrival's own step
   asks before its slot (0 for none): recorded as the first question at the cursor, it is that step's, so it does
   not stand between. */
static int dec_arrival_ahead(uint32_t asked, uint32_t lead, int arm) {
    uint32_t k, r;
    int i;
    BookSpan span;

    DCHECK(g_running, "an arrival's recorded slot was asked while no flow's decision state was loaded");
    BOOK_BEGIN(&span, BOOK_DEC_SCAN);
    for (i = 0; i < g_owed_n; i++) {
        const int e = dec_at(g_owed[i], &k, &r) ? 1 : 0;

        BOOK_UNITS(&span, 1);
        if (k == asked && (arm < 0 || e == arm)) { BOOK_END(&span); return 0; }
    }
    /* A slot over a source the running candidate delivers is never reached by a question (dec_replay), so it does
       not stand between the cursor and the completion. */
    for (i = g_c; i < dec_total(); i++) {
        const int e = dec_at(i, &k, &r) ? 1 : 0;

        BOOK_UNITS(&span, 1);
        if (k == asked && (arm < 0 || e == arm)) { BOOK_END(&span); return 0; }
        if (concolic_root_sig_delivered(r) == CONCOLIC_ROOT_SIG_DELIVERED) continue;
        if (!dec_key_is_arrival(k) && dec_slot_owed(flow_running(), k, r)) continue;   /* and so is an order's */
        /* The arrival step's own question at the cursor is that step's; the first other slot stands between and
           answers the question, whatever stands past it. A key is never 0, so a spent `lead` matches nothing. */
        if (k == lead) { lead = 0; continue; }
        BOOK_END(&span);
        return 1;
    }
    BOOK_END(&span);
    /* Past its last slot a rebuilt member's record still runs to its parked coordinate, which its recording reached
       without taking the arrival, so below it the arrival is ahead. */
    DCHECK(flow_running() != NULL, "an arrival's recorded slot was asked with no flow running");
    return engine_below_coordinate(flow_running());
}

/* See decide.h. */
int decide_completion_ahead(const char *why, JSValueConst lead) {
    uint32_t lk = 0;

    /* A lead with no key records no slot (decide_arm), so it leaves `lk` 0, which matches no slot. */
    if (concolic_is(lead) && decide_value_arm(lead) < 0) {
        char *key = decide_key(lead);

        if (key) lk = dec_key_hash(key);
        free(key);
    }
    return dec_arrival_ahead(dec_arrival_hash(why, NULL, 0), lk, -1);
}

/* See decide.h. */
int decide_arrival_ahead(const char *why, uint64_t what) {
    return dec_arrival_ahead(dec_arrival_hash(why, &what, sizeof what), 0, -1);
}

/* See decide.h. */
int decide_arrival_taken_ahead(const char *why, uint64_t what) {
    return dec_arrival_ahead(dec_arrival_hash(why, &what, sizeof what), 0, 1);
}

void decide_live_stats(long *entries, long *bytes) {
    if (entries) *entries = dec_total();
    if (bytes) *bytes = (long)((size_t)g_dec_cap * DEC_SLOT_BYTES);   /* both head buffers; one capacity governs them */
}

/* The sibling's hot decision state at a fork: the parent's path so far, then `arm` at this branch. c = cursor, so
   on resume the sibling re-executes the OP_if and replays exactly this arm, never re-forking or re-running the
   prefix. `asked` is the branch's own question, which both arms answer. */
static void *decide_fork_blob(int cursor, int arm, uint32_t asked, uint32_t roots) {
    DecideBlob *b = reclaim_malloc(sizeof *b); CHECK(b, "decide: OOM fork blob");
    /* A fork is always at the end: decide_arm reaches the forking branch only when the cursor has caught up with
       the vector (a replay consumes a recorded slot; a constraint answer records none), so the frozen head ends
       at `cursor`. A fork at an interior cursor would hand the sibling decisions taken after the branch. */
    DCHECK(cursor == dec_total(),
           "a fork was prepared at a cursor that is not the end of the decision vector — the sibling would "
           "inherit decisions taken after the branch it is being forked at");
    b->seg = dec_seg_arm(dec_freeze(), arm, asked, roots);   /* the sibling's arm over the shared prefix; O(1) */
    b->c = cursor;
    dec_blob_take_mints(b);
    return b;
}

/* The other fork's blob (see decide.h). No arm, because no question was asked: the sibling's path is its parent's,
 * and it diverges over a value that arrived, not over a predicate. The freeze is the branch fork's (one shared
 * immutable prefix, O(1)); the cursor is the parent's own, which may be mid-replay.
 *
 * A parent mid-replay re-asks a read its record already answered, and its commitment rows (decide.h) admit only
 * the timeline it took, so no sibling is minted there. Where the rows cannot relate the peer's timelines to the
 * carried ones (the peer's session ended too, flow_answer_fork's residual), this mints siblings holding other
 * answers mid-replay, and they go on to consume arms the parent recorded under its own answer; decide_arm's key
 * assert is what sees that, and it stays unnarrowed. */
void *decide_fork_same_path(const char *why) {
    DecideBlob *b;

    DCHECK(why != NULL && *why,
           "a sibling was minted over a value that arrived with nothing naming what arrived — the census row "
           "this counts into is the frontier's PROVENANCE, and a row with no name merges every mechanism that "
           "forks without a predicate into one number that describes none of them");
    DCHECK(g_running, "a sibling's decision state was forked while no flow's was loaded — the blob would stand "
                      "on whatever chain the previously-switched-in flow left behind, and the sibling would "
                      "replay a path it never took");
    DCHECK(!JS_FlowInCompileStint(),
           "a sibling was minted inside a compile stint — a compile is no world's act and forks none");
    b = reclaim_malloc(sizeof *b); CHECK(b, "decide: OOM forking a flow's decision state");
    b->seg = dec_freeze();   /* the caller's reference, on top of the running flow's own */
    b->c = g_c;
    dec_blob_take_mints(b);
    /* Counted, because this mints a frontier member and @PROGRESS's `forks` is the frontier's growth: the
       provenance `created = 1 + forks + candidates + joined documents + cold resumes` closes only if every
       mechanism that mints one is counted. It gets its own row, named by the caller, not a fabricated predicate key,
       which would report a branch the program never took; each mechanism that forks without a predicate (a peer's
       answer, an orphan drive) is a different row, and the rows still sum to the total. */
    fork_key_count(why, FORK_ROW_SYNTHETIC);
    return b;
}

/* The two-armed arrival slot `asked`, counted under the census row `why`: the recorded arm on a replay that holds
   it, or 0 with `*sib_blob` the sibling's state on arm 1. A replay that reaches another question here diverges
   (dec_replay's key comparison) rather than consuming an arm recorded for another. */
static int dec_arrival_fork(const char *why, uint32_t asked, int held, void **sib_blob) {
    DecideBlob *b;
    int arm;

    DCHECK(g_running, "an arrival fork was asked while no flow's decision state was loaded");
    DCHECK(sib_blob != NULL, "an arrival fork was asked with nowhere to hand the sibling's decision state");
    DCHECK(!JS_FlowInCompileStint(),
           "an arrival fork was asked inside a compile stint — a compile is no world's act, so nothing in it "
           "arrives in one and no arm is taken");
    *sib_blob = NULL;
    if ((arm = dec_owed_take(asked, -1)) >= 0) return arm;
    if (g_c < dec_total()) {
        arm = dec_replay(asked, 0);
        if (arm >= 0) return arm;
        /* A replaying flow takes a host arrival only where its record took it. The caller holds the arrival
           while that point is ahead of the cursor, so a recorded slot still standing here is one the hold let
           through, and dec_leave_path below would discard the record for the flow to re-explore. */
        DCHECKF(!held || !dec_arrival_ahead(asked, 0, -1),
                "the held completion %s was taken at slot %d of a record of %d slot(s) that does not take it "
                "there — its caller holds it while decide_completion_ahead answers 1, or leaves the path itself "
                "(decide_leave_path) once nothing can reach the recorded slot", why, g_c, dec_total());
        if (g_c < dec_total()) dec_leave_path();
    }
    /* A new choice mints a sibling, and a session that does not fork mints none: each caller asks only where its
       session explores (engine_session_forks). */
    DCHECKF(engine_session_forks(), "the arrival `%s` minted a sibling in a session that explores nothing — the "
            "person's own world would hold a timeline nobody observed; gate the caller on the session forking", why);
    b = reclaim_malloc(sizeof *b); CHECK(b, "decide: OOM forking a flow's decision state at a completion");
    /* The sibling stands past its own slot: it is assembled already holding its completion and never re-asks
       this question, unlike a branch's sibling, which resumes at the branch and replays its slot there. */
    b->seg = dec_seg_arm(dec_freeze(), 1, asked, 0);
    b->c = g_c + 1;
    dec_blob_take_mints(b);
    fork_key_count(why, FORK_ROW_SYNTHETIC);
    dec_append(0, asked, 0); g_c++;
    *sib_blob = b;
    return 0;
}

/* See decide.h. Keyed by `why`, the mechanism's own name. */
int decide_completion(const char *why, void **sib_blob) {
    return dec_arrival_fork(why, dec_arrival_hash(why, NULL, 0), /*held*/ 0, sib_blob);
}

/* See decide.h. */
int decide_completion_held(const char *why, void **sib_blob) {
    return dec_arrival_fork(why, dec_arrival_hash(why, NULL, 0), /*held*/ 1, sib_blob);
}

/* See decide.h. */
int decide_fork_arrival(const char *why, uint64_t what, void **sib_blob) {
    return dec_arrival_fork(why, dec_arrival_hash(why, &what, sizeof what), /*held*/ 0, sib_blob);
}

/* See decide.h. */
void decide_arrival_landed(const char *why, uint64_t what) {
    uint32_t asked = dec_arrival_hash(why, &what, sizeof what);

    DCHECK(g_running, "an arrival landed while no flow's decision state was loaded");
    if (dec_owed_take(asked, -1) >= 0) return;
    if (g_c < dec_total()) {
        if (dec_replay(asked, 0) >= 0) return;
        /* What the record still holds here are slots over sources this candidate delivers, which no question of
           its asks: the path ends in front of them. */
        DCHECKF(!dec_arrival_ahead(asked, 0, -1),
                "the held arrival %s landed at slot %d of a record of %d slot(s) that does not take it there — "
                "its caller holds it while decide_arrival_ahead answers 1, or leaves the path itself "
                "(decide_leave_path) once nothing can reach the recorded slot", why, g_c, dec_total());
        if (g_c < dec_total()) dec_leave_path();
    }
    dec_append(1, asked, 0); g_c++;
}

/* See decide.h. The arrivals owed behind the cursor first, then dec_replay's scan of the run at it: arrivals
   that have not landed and slots over or touching a source the running candidate delivers, which no question
   re-asks under their recorded key. */
int decide_arrival_slot(const char *why, uint64_t what) {
    uint32_t asked = dec_arrival_hash(why, &what, sizeof what), k, r;

    DCHECK(g_running, "an arrival's recorded slot was asked while no flow's decision state was loaded");
    for (int i = 0; i < g_owed_n; i++) {
        (void)dec_at(g_owed[i], &k, &r);
        if (k == asked) return g_owed[i];
    }
    for (int i = g_c; i < dec_total(); i++) {
        (void)dec_at(i, &k, &r);
        if (k == asked) return i;
        if (!dec_slot_owed(flow_running(), k, r) && concolic_root_sig_delivered(r) == CONCOLIC_ROOT_SIG_NONE)
            return -1;
    }
    return -1;
}

int decide_arrival_recorded(const char *why, uint64_t what) {
    const int at = decide_arrival_slot(why, what);
    uint32_t k, r;

    return at < 0 ? -1 : dec_at(at, &k, &r) ? 1 : 0;
}

int decide_path_ahead(void) { return g_c < dec_total(); }

/* See decide.h. Every slot to the end, not only the run at the cursor: one arrival's slots at two task boundaries
   carry one key, so whether the record still speaks about it is a question about the whole remainder. */
int decide_arrival_held_at(const char *why, uint64_t what) {
    uint32_t asked = dec_arrival_hash(why, &what, sizeof what), k, r;
    int i;

    DCHECK(g_running, "whether an arrival is held was asked while no flow's decision state was loaded");
    for (i = 0; i < g_owed_n; i++) {
        (void)dec_at(g_owed[i], &k, &r);
        if (k == asked) return g_owed[i];
    }
    for (i = g_c; i < dec_total(); i++) {
        (void)dec_at(i, &k, &r);
        if (k == asked) return i;
    }
    return -1;
}

int decide_arrival_held(const char *why, uint64_t what) { return decide_arrival_held_at(why, what) >= 0; }

/* See decide.h. */
void decide_leave_path(void) {
    DCHECK(g_running && g_c < dec_total(), "a flow was taken off its recorded path with no recorded slot at its cursor");
    dec_leave_path();
}

/* See decide.h. */
bool decide_arrival_take_back(const char *why, uint64_t what) {
    uint32_t asked = dec_arrival_hash(why, &what, sizeof what), k = 0, r;
    int at = g_c;

    DCHECK(g_running, "an arrival was taken back while no flow's decision state was loaded");
    do {
        if (--at < 0 || dec_at(at, &k, &r) != 0 || !dec_key_is_arrival(k)) return false;
    } while (k != asked);
    for (int i = 0; i < g_owed_n; i++)
        DCHECK(g_owed[i] < at, "an arrival owed past the one taken back — the slots between are ones this flow answered");
    g_c = at;
    dec_leave_path();
    return true;
}

/* See decide.h. */
void decide_arrival_taken(const char *why, uint64_t what) {
    uint32_t asked = dec_arrival_hash(why, &what, sizeof what);

    DCHECK(g_running, "an arrival's sibling arm was taken while no flow's decision state was loaded");
    if (dec_owed_take(asked, 1) == 1) return;
    if (g_c < dec_total()) {
        int arm = dec_replay(asked, 0);

        DCHECK(arm != 0, "a flow took an arrival's sibling arm where its record holds the forking parent's arm");
        if (arm == 1) return;
        dec_leave_path();
    }
    dec_append(1, asked, 0); g_c++;
}

/* See decide.h. The freeze and reference are the fork's; the census entry is not, because no frontier member is
   made. A function of its own rather than a flag on the one above, so neither caller reads as the other's special
   case: one mints a flow, one records a path. */
void *decide_freeze_path(void) {
    DecideBlob *b;

    DCHECK(g_running, "a flow's path was frozen while no flow's decision state was loaded — the blob would "
                      "stand on whatever chain the previously-switched-in flow left behind, and every "
                      "candidate seeded from it would replay a path no flow ever took");
    b = reclaim_malloc(sizeof *b); CHECK(b, "decide: OOM freezing a flow's decision path");
    b->seg = dec_freeze();   /* the caller's reference, on top of the running flow's own */
    b->c = g_c;
    dec_blob_take_mints(b);
    return b;
}

/* The predicate's identity, which the flow's constraint is keyed by: the identity of the value the branch tests.
 * A comparison result is a derived value like any other, and concolic.c composes the operator and both operands
 * into its identity, so `if (x)`, `x < 700`, `x < 300`, `700 < x` and `x > 700` are five identities and five
 * independent facts. There is no producer field for a consumer to default, and a merged key would decide one
 * predicate from another and prune an arm the constraint does not contradict, which no gate could see. The
 * composition is sized from its members and cannot truncate, and its length-prefixed fields mean no member can
 * spell another's boundary.
 *
 * Returns a heap key the caller frees, or NULL when the value has no identity this engine can spell (uncertainty,
 * which keeps both arms). It is the branch identity, which differs from the value's own only for a negation:
 * §7.1.2 ToBoolean stands between value and branch in both `if (p)` and `if (!p)`, so they ask one question with
 * the arms swapped, and keying them apart would fork again at `!p` on a flow that has fixed `p`. The caller applies
 * the polarity to the arm, never to this key; concolic_branch_ident_c states it. */
static char *decide_key(JSValueConst cond) {
    const char *f[1];

    f[0] = concolic_branch_ident_c(cond);
    return concolic_ident_compose("branch", f, 1);
}

/* See decide.h. It reads the constraint without touching the decision vector or its cursor: a read is not a
   decision, so it must not consume a slot (a consumed slot would make the next branch read another's answer). */
int decide_value_arm(JSValueConst cond)
{
    bool negated;
    char *key = decide_value_question(cond, &negated);
    int arm;

    if (!key) return -1;
    arm = decide_question_arm(key, negated);
    free(key);
    return arm;
}

char *decide_value_question(JSValueConst cond, bool *negated)
{
    DCHECK(negated != NULL, "a branch question was spelled with nowhere to put its polarity");
    *negated = concolic_branch_neg(cond) != 0;
    return decide_key(cond);
}

/* The key is the predicate's and the answer is the value's: they differ by the polarity, the same XOR decide_branch
   applies to the arm it returns. -1 is not decided and has no complement. */
int decide_question_arm(const char *question, bool negated)
{
    const int arm = concolic_branch_decided(question);

    return arm < 0 ? arm : (arm ^ (negated ? 1 : 0));
}

/* The arrival slot `slot`, which a replay is passing over before it has landed, is owed in place: the record keeps
   it where it was recorded, and it is consumed where it lands (dec_owed_take). */
static void dec_owe_arrival(int slot) {
    if (g_owed_n == g_owed_cap) {
        g_owed_cap = g_owed_cap ? g_owed_cap * 2 : 8;
        g_owed = reclaim_realloc(g_owed, (size_t)g_owed_cap * sizeof *g_owed);
        CHECK(g_owed, "decide: OOM growing a flow's owed arrivals");
    }
    g_owed[g_owed_n++] = slot;
}

/* The owed arrival slot recorded for `asked`, consumed where it lands: its arm, or -1 when none is owed. */
static int dec_owed_take(uint32_t asked, int want) {
    int j, arm;
    uint32_t k, r;

    for (j = 0; j < g_owed_n; j++) {
        arm = dec_at(g_owed[j], &k, &r) ? 1 : 0;
        if (k != asked || (want >= 0 && arm != want)) continue;
        memmove(&g_owed[j], &g_owed[j + 1], (size_t)(g_owed_n - j - 1) * sizeof *g_owed);
        g_owed_n--;
        g_replay_hits++;
        return arm;
    }
    return -1;
}

/* Passes the cursor to the record's end, owing in place every slot it holds, where a replay passes each of them over; else
   nothing, for the record holds a question the running flow has left. */
static void dec_owe_rest(void) {
    uint32_t k, r;

    for (int at = g_c; at < dec_total(); at++) {
        (void)dec_at(at, &k, &r);
        if (!dec_slot_owed(flow_running(), k, r)) return;
    }
    for (; g_c < dec_total(); g_c++) dec_owe_arrival(g_c);
}

int decide_order_owed(void) {
    uint32_t k, r;

    for (int j = 0; j < g_owed_n; j++) {
        (void)dec_at(g_owed[j], &k, &r);
        if (r == DEC_ORDER_SIG && !dec_key_is_arrival(k)) return 1;
    }
    return 0;
}

/* A root signature as its Bloom set of base names: a whole signature's one hash is its one bit. */
static uint32_t dec_sig_bloom(uint32_t sig) {
    return (sig & CONCOLIC_ROOT_SIG_WHOLE) ? 1u << ((sig & ~CONCOLIC_ROOT_SIG_WHOLE) % 31u) : sig;
}

/* The recorded arm of an order the running candidate asks: an owed slot's, or one the scan at the cursor reaches past
   what a replay passes. -1 where its record decided no such order. */
static int dec_order_replay(uint32_t asked) {
    int arm = dec_owed_take(asked, -1);
    uint32_t recorded, roots;

    if (arm >= 0) return arm;
    for (int at = g_c; at < dec_total(); at++) {
        (void)dec_at(at, &recorded, &roots);
        if (recorded == asked) return dec_replay(asked, 0);
        if (!dec_slot_owed(flow_running(), recorded, roots) &&
            concolic_root_sig_delivered(roots) == CONCOLIC_ROOT_SIG_NONE)
            return -1;
    }
    return -1;
}

/* The slot that is a running candidate's question `asked_sig` spelled over its delivered source's unknown on the
 * recorded path, or -1. A question over a delivered source and another root is keyed from the delivered bytes in
 * the candidate (its read answers them as a String) and from the source's unknown on the path: one branch, two
 * keys. It is the first slot at the cursor past the arrivals and the slots over the delivery alone, which the
 * candidate answered by the real predicate on its bytes without asking, when that slot touches the delivery and
 * every base of the asked question, which touches none of it, is among the slot's. */
static int dec_respelled_at(uint32_t asked_sig) {
    uint32_t recorded, roots;
    int at, total = dec_total();

    if (!asked_sig || concolic_root_sig_delivered(asked_sig) != CONCOLIC_ROOT_SIG_NONE) return -1;
    for (at = g_c; at < total; at++) {
        (void)dec_at(at, &recorded, &roots);
        if (!dec_slot_owed(flow_running(), recorded, roots) &&
            concolic_root_sig_delivered(roots) != CONCOLIC_ROOT_SIG_DELIVERED)
            break;
    }
    if (at == total || concolic_root_sig_delivered(roots) != CONCOLIC_ROOT_SIG_TOUCHES) return -1;
    return (dec_sig_bloom(asked_sig) & ~dec_sig_bloom(roots)) == 0 ? at : -1;
}

/* The recorded arm for `asked`, whose subject's root signature is `asked_sig` (0 for an arrival or completion),
 * or -1 when the record does not answer it at the cursor (a divergence, which dec_leave_path ends the vector at
 * unless the cursor reached the end).
 *
 * The scan passes, in recorded order, a slot owed in place (dec_slot_owed) and one over or touching a source the
 * running candidate delivers: its question is spelled from delivered bytes, so the run answered it by the real
 * predicate or asks it under another key, and it is consumed with no arm.
 *
 * Any other slot there is a program question this run did not ask. With a delivered slot passed before it, no
 * touching one, over no delivered source, and a program question asked (an arrival lands when it lands), the
 * delivered bytes took an arm the recorded path did not: DEC_REPLAY_CONTRADICTED, and the caller prunes the
 * candidate, as it is past the record's end (solve_candidate_short_of_write). A touching slot that
 * dec_respelled_at finds is the asked question under its old key, and answers it.
 * Otherwise the delivery's slots at the cursor, over or touching it, are consumed as far as the first arrival or
 * program question, and what stands there diverges. */
static int dec_replay(uint32_t asked, uint32_t asked_sig) {
    uint32_t recorded, roots;
    int arm, respelled = -1;

    DCHECK(g_c < dec_total(), "the recorded arm was asked for from past the end of the vector — there is no "
                              "slot there to answer with");
    arm = dec_at(g_c, &recorded, &roots) ? 1 : 0;
    if (recorded != asked) {
        int total = dec_total(), at, own = 0, touched = 0, arrivals = 0, blocked = CONCOLIC_ROOT_SIG_NONE;
        Flow *f = flow_running();

        for (at = g_c; at < total; at++) {
            (void)dec_at(at, &recorded, &roots);
            if (recorded == asked) break;
            if (dec_slot_owed(f, recorded, roots)) { arrivals++; continue; }
            blocked = concolic_root_sig_delivered(roots);
            if (blocked == CONCOLIC_ROOT_SIG_TOUCHES) { touched++; continue; }
            if (blocked != CONCOLIC_ROOT_SIG_DELIVERED) break;
            own++;
        }
        DCHECK(!(own || touched) || (f && f->cand_payload),
               "a flow with no candidate payload delivers a source — concolic_set_candidate installs the delivery "
               "from the running flow's payload, so the two name different flows");
        if ((at == total || recorded != asked) && f && f->cand_payload &&
            (respelled = dec_respelled_at(asked_sig)) >= 0)
            at = respelled;
        else if (at == total || recorded != asked) {
            /* The asked question is not recorded past the run. A program question standing there with a
               delivery consumed before it, none touching, and over no delivered source, is the contradiction.
               Otherwise the delivery's slots at the cursor are consumed as far as the first arrival or program
               question: a touching slot the asked question is no respelling of was answered by the real
               predicate on the delivered bytes, and the rest diverges. */
            if (at < total && own && !touched && blocked == CONCOLIC_ROOT_SIG_NONE && !dec_key_is_arrival(asked))
                return DEC_REPLAY_CONTRADICTED;
            /* The record holds nothing past the delivery's slots, and it ends at the search's own write, which the
               recording flow reached asking no question and awaiting no arrival after them. A candidate asking a
               program question there, before it stands at that write, took on its delivered bytes an arm the
               record did not. A consumed slot touching the delivery may be the asked question under another key,
               so a tail holding one is not read as the contradiction. */
            if (at == total && own && !touched && !arrivals && !dec_key_is_arrival(asked) &&
                solve_candidate_short_of_write(f))
                return DEC_REPLAY_CONTRADICTED;
            while (g_c < total) {
                (void)dec_at(g_c, &recorded, &roots);
                if (dec_key_is_arrival(recorded) || concolic_root_sig_delivered(roots) == CONCOLIC_ROOT_SIG_NONE)
                    break;
                g_c++; g_replay_delivered++;
                flow_observe_replay(f, g_c, total);
            }
            return -1;
        }
        /* The asked slot stands past the run: each arrival in it is owed in place, each of the delivery's slots
           is consumed. */
        for (; g_c < at; g_c++) {
            (void)dec_at(g_c, &recorded, &roots);
            if (dec_slot_owed(f, recorded, roots)) dec_owe_arrival(g_c);
            else { g_replay_delivered++; flow_observe_replay(f, g_c + 1, total); }
        }
        arm = dec_at(g_c, &recorded, &roots) ? 1 : 0;
        DCHECK(recorded == asked || respelled == g_c,
               "a pass put the cursor at a slot that does not answer the question asked");
    }
    g_c++;
    /* Counted here, past the key comparison, because an arm consumed is exactly an arm whose recorded question the
       branch re-asked; above the comparison it would count attempts, which a divergence also is. dec_append
       refuses a slot with no question, so the comparison is an identity comparison for every slot. */
    g_replay_hits++;
    /* The runway rung, observed here because this is the only line that consumes a recorded arm: §@S requires an
       observation site strictly before what a rung measures, and a candidate's replay comes before its sink and
       its source read. The numerator `g_c` is honest only here: the cursor also advances on appends
       (dec_new_decision, dec_nonforking), and past the key comparison it counts exactly the recorded path consumed.
       The denominator is read live; the entry assert `g_c < dec_total()` means no reading is taken after a
       truncation, and the observer is monotone. Only a candidate (a flow with a payload) is asked, which
       flow_observe_replay asserts, as flow_observe_survival does. */
    {
        Flow *f = flow_running();
        if (f && f->cand_payload) flow_observe_replay(f, g_c, dec_total());
    }
    return arm;
}

/* The fork, reached by a branch this flow has never decided, or by one whose recorded answer belongs to another
   question (dec_leave_path having just ended the vector at the cursor). Frame snapshot: prepare the other arm's
   sibling hot state (its decision vector and the current constraint) and signal the interpreter (0x100 bit) to
   clone this frame at the branch; the sibling resumes there and replays its arm, never re-running from the start.
   The observation decides which arm this flow keeps. `real_arm` is §7.1.2 ToBoolean of the example the value
   carries, computed once by the caller and shared with the forced mark, so the primary flow is the one whose
   values a real session would compute (`if (cfg.admin)` over a loaded `false` keeps the false arm), as
   §Learning-from-replies states. The kept arm goes on running and becomes a population while its sibling stays one
   member, so this is a fairness choice too. With nothing observed (-1: external input, absent app state) it keeps
   arm 1, whose meaning the predicate's speller supplies: at the outcome seam the engine numbers its ordinary
   completion 0 and asks it first, so arm 1 ends the machine's walk, while a page's loop test over an unknown length
   reads arm 1 as keep going. Arm 0 would keep the skip arm of `if (__FLAGS.admin)` as the runner, so no constant
   is right for both spellings.
   The sibling's snapshot does not pre-record its arm: it resumes at this branch, re-asks it, takes its recorded
   slot and records the constraint itself. It inherits everything this flow knew before the branch. */
/* `*forked` comes back from the seam meaning "the caller must still snapshot", which differs from "a fork
   happened": a fork always happens here, and whether the caller has work left depends on who can build the
   sibling's resume point (engine_prepare_fork). The parent's own arm is constrained by decide_arm's tail, so
   the constraint is applied in one place for all three ways a decision is reached, and the seam, which may
   assemble the sibling before this returns, sees the parent's constraint as the sibling's frozen copy left it. */
/* A member of absent application state (concolic_source_precondition_absent: absent.c's injected-state misses, a
   localStorage key the area lacks, the cookies the jar lacks), or of the state the observed world holds beside it. */
static int dec_member_state(const char *p, size_t n) {
    return concolic_member_absent_state(p, n) || concolic_member_held_state(p, n);
}

/* Does an arm over `v` against its example take absent application state as present: is every root of `v` application
   state, some of it absent, its example the observed absence? A question over held state alone assumes nothing, since
   the observed state holds a value there; one over held and absent state together (document.cookie's whole string,
   the server's cookies beside the ones the jar lacks) asks of the absent part too and is the assumption. An attacker
   source's root is never a precondition row, so its arms assume nothing. */
static int dec_subject_assumed(JSValueConst v) {
    return concolic_root_every(v, dec_member_state) && concolic_root_some(v, concolic_member_absent_state);
}

/* A member that may stand in an environment unknown's root: an environment unknown itself (a value no party is
   declared to set, concolic_member_environment: Math.random, the clock, a device fact, a server's reply), an attacker
   source (whose own arms cost nothing, so it adds no price and takes none away) or application state. */
static int dec_member_beside_environment(const char *p, size_t n) {
    return concolic_member_environment(p, n) || concolic_member_delivered(p, n) || dec_member_state(p, n);
}

/* Is an arm over `v` against its example an arm against an environment unknown's example, whatever attacker sources
   and absent state share its root? Every root member is the world's (supplied from outside the served bytes, so not
   a served value or a hole this engine minted), some member is an environment unknown, and every member stands beside
   one (above); held state stands beside one only where absent state does too, as in dec_subject_assumed.
   It costs as an assumption does, so the example's world runs first. Asked only after dec_subject_assumed answered
   no, so a root of application state alone is priced as that and a mixed root once. */
static int dec_subject_environment(JSValueConst v) {
    return concolic_root_whose_all(v, CONCOLIC_WHOSE_WORLD) && concolic_root_some(v, concolic_member_environment) &&
           concolic_root_every(v, dec_member_beside_environment) &&
           (concolic_root_some(v, concolic_member_absent_state) ||
            !concolic_root_some(v, concolic_member_held_state));
}

/* The name a priced decision over `subject` is listed under: its root, and for an order the event loop asks for, the root
   behind FLOW_ORDER_NAME. Borrowed until the next call. */
static const char *dec_priced_name(JSValueConst subject) {
    static char *order;
    const char *root = concolic_root_c(subject);

    if (!g_order_ask) return root;
    free(order);
    order = reclaim_malloc(sizeof FLOW_ORDER_NAME + strlen(root));
    CHECK(order, "decide: OOM naming an order");
    strcpy(order, FLOW_ORDER_NAME);
    strcat(order, root);
    return order;
}

/* A decision asked with the cursor at `from` and answered on the arm its example contradicts (`forced_arm`), recorded
   where its subject prices it: the sibling replaying its own fork slot, or a resumed flow replaying its path. Its slot
   is the last one consumed, since a candidate's replay passes the slots of its delivery before it. */
static void dec_note_priced(JSValueConst subject, int forced_arm, int from) {
    const int slot = g_c - 1;

    if (!forced_arm || slot < from) return;
    if (dec_subject_assumed(subject)) flow_note_assumed_slot(slot, dec_priced_name(subject));
    else if (dec_subject_environment(subject)) flow_note_env_slot(slot, dec_priced_name(subject));
}

/* An arm over `v` that the path's own run did not take (`forced_arm`), or that nothing it read decides, is one an attacker's
   source in `v` is needed for. */
static void dec_note_needed(JSValueConst v, int forced_arm, int real) {
    const char *root = forced_arm || real == REAL_ARM_UNOBSERVED ? concolic_root_c(v) : NULL;

    if (root) concolic_note_needed(root);
}

/* What an arm over `v` assumes about, as concolic.h's ConcolicOver bits: a member of its root declaring a
   precondition the observed world does not hold (application state: absent.c's record members, served or
   missing, and the origin's own stores), a delivery (an attacker source), or a hole a drive minted (the drive's
   argument, receiver or closure binding, which no caller supplied). An environment unknown (a random value, a
   browser fact) and an observed precondition (a reply's bytes) are grounded by the world, so CONCOLIC_OVER_WORLD: a
   witness lists none of their arms (endpoint.h's `witness`). */
static unsigned dec_subject_over(JSValueConst v) {
    const char *root = concolic_root_c(v);
    unsigned over = 0;

    if (!root) return CONCOLIC_OVER_WORLD;
    if (concolic_root_assumable_any(root)) over |= CONCOLIC_OVER_STATE;
    if (concolic_root_delivered_any(root)) over |= CONCOLIC_OVER_ATTACKER;
    if (concolic_root_whose_any(v, CONCOLIC_WHOSE_INSTRUMENT)) over |= CONCOLIC_OVER_DRIVEN;
    return over ? over : CONCOLIC_OVER_WORLD;
}

/* The condition a proof states an arm over `v` by (concolic_conditions_each), or NULL where the priced decisions
   (dec_note_priced) or the path's acts (concolic_root_acts_only) state it, and for an order (flow.h's FLOW_ORDER_NAME): `forced_arm` where the arm goes against the example, else none was read. */
static const char *dec_condition_of(JSValueConst v, int forced_arm) {
    const char *root = concolic_root_c(v);

    if (forced_arm && (dec_subject_assumed(v) || dec_subject_environment(v))) return NULL;
    if (g_order_ask || (root && concolic_root_acts_only(root))) return NULL;
    if (root && concolic_root_delivered_any(root)) return "input-arm";
    return forced_arm ? "held-arm" : "unread-arm";
}

/* An arm no observation picked, by dec_condition_of's word: the attacker chooses an `input-arm`, and the path's priced
   slots or its acts state a NULL one. */
static void dec_note_supposed(const char *open) {
    if (open && strcmp(open, "input-arm")) flow_mark_supposed();
}

/* Files the display of `subject` as a value the running flow's own run split over: its source is at the start and the
   operation that lost the example at the end, so a long one keeps both, cut at character boundaries. */
static void split_shape_admit(ForkRow *rows, const char *why, const char *shape)
{
    char cut[DECIDE_SPLIT_SHAPE_MAX + sizeof DECIDE_SPLIT_GAP + 64];
    size_t n = shape ? strlen(shape) : 0, head = n, tail = n;

    if (n > DECIDE_SPLIT_SHAPE_MAX) {
        head = DECIDE_SPLIT_SHAPE_MAX / 3;
        tail = n - (DECIDE_SPLIT_SHAPE_MAX - head);
        while (head && ((unsigned char)shape[head] & 0xC0) == 0x80) head--;
        while (tail < n && ((unsigned char)shape[tail] & 0xC0) == 0x80) tail++;
    }
    snprintf(cut, sizeof cut, "%s%s%.*s%s%s", why, *why && n ? ": " : "", (int)head, shape ? shape : "",
             tail < n ? DECIDE_SPLIT_GAP : "", tail < n ? shape + tail : "");
    ss_admit(rows, DECIDE_FORK_KEYS, cut);
}

static void decide_note_observed_split(JSValueConst subject)
{
    split_shape_admit(g_split_shapes, "", concolic_shape_c(subject));
}

void decide_note_observed_left(const char *why)
{
    split_shape_admit(g_left_shapes, why, g_left_over);
}

/* {display: at least this many}, for the rows of one table. */
static int split_shapes_json(JsonBuf *b, const ForkRow *rows)
{
    int members = 0;

    json_buf_raw(b, "{");
    for (int i = 0; i < DECIDE_FORK_KEYS; i++) {
        if (!rows[i].key) continue;
        if (members++) json_buf_raw(b, ",");
        json_buf_str(b, rows[i].key);
        json_buf_printf(b, ":%ld", rows[i].n - rows[i].err);
    }
    json_buf_raw(b, "}");
    return !b->lost;
}

int decide_observed_splits_json(JsonBuf *b) { return split_shapes_json(b, g_split_shapes); }
int decide_observed_left_json(JsonBuf *b) { return split_shapes_json(b, g_left_shapes); }

static FlowForcedBy decide_forced_root(JSValueConst v);
static int dec_fork_here(JSContext *ctx, const char *key, JSValueConst subject, uint32_t asked,
                        int restartable, int real_arm, int *forked, const char *site) {
    int take = real_arm < 0 ? 1 : real_arm;
    /* The sibling's arm is the one the example contradicts, so over absent application state it is an
       assumption, and over an environment unknown a departure from the example's world; either is priced on the
       sibling from its birth at this slot. */
    int assumed_slot = real_arm != REAL_ARM_UNOBSERVED && dec_subject_assumed(subject) ? g_c : -1;
    int env_slot = real_arm != REAL_ARM_UNOBSERVED && assumed_slot < 0 && dec_subject_environment(subject) ? g_c : -1;
    void *dblob;
    void *pblob;

    DCHECK(real_arm == REAL_ARM_UNOBSERVED || real_arm == 0 || real_arm == 1,
           "a fork was told the real arm is a value that is neither arm nor the unobserved marker — it comes "
           "from one ToBoolean of one example, so a third value is a caller computing it somewhere else");
    DCHECK(key != NULL && asked == dec_key_hash(key),
           "a fork was asked over no key, or under a question hash that is not its key's — decide_arm forks "
           "only a question with a key, and records its slot under that key's hash");
    if (real_arm == REAL_ARM_UNOBSERVED && flow_running() && flow_observed(flow_running()))
        decide_note_observed_split(subject);
    if (real_arm == REAL_ARM_UNOBSERVED) g_fork_unobserved++;
    else                                 g_fork_observed++;
    dblob = decide_fork_blob(g_c, !take, asked, dec_subject_sig(subject));
    if (flow_running() && flow_running()->orphan) {
        size_t kn = strlen(key);
        char *ok = reclaim_malloc(kn + sizeof DECIDE_FORK_ORPHAN_FIELD);

        CHECK(ok != NULL, "decide: OOM naming a driven orphan's fork in the census");
        memcpy(ok, key, kn);
        memcpy(ok + kn, DECIDE_FORK_ORPHAN_FIELD, sizeof DECIDE_FORK_ORPHAN_FIELD);
        fork_key_count(ok, FORK_ROW_PREDICATE);
        free(ok);
    } else {
        fork_key_count(key, FORK_ROW_PREDICATE);
    }
    pblob = concolic_pins_suspend();
    *forked = engine_prepare_fork(ctx, dblob, pblob, key, restartable, site, assumed_slot, env_slot,
                                  assumed_slot >= 0 || env_slot >= 0 ? dec_priced_name(subject) : NULL,
                                  real_arm != REAL_ARM_UNOBSERVED ? (int)decide_forced_root(subject)
                                                                  : (int)FLOW_FORCED_NONE,
                                  g_order_ask ? FLOW_BRANCH_ORDER
                                  : real_arm != REAL_ARM_UNOBSERVED ? FLOW_BRANCH_EXAMPLE : FLOW_BRANCH_UNREAD);
    /* This flow's own arm, onto the head the freeze emptied, under the question both arms answer, so the sibling
       and every later replay of this path check the slot against what they ask and diverge on a mismatch. */
    dec_append(take, asked, dec_subject_sig(subject));
    g_c++;
    return take;
}

/* The same new decision in a session that explores nothing: the arm the site declared, recorded like any other,
 * and no sibling. Recording matters as much as the arm: a non-forking flow is still replay(baseline, decision
 * vector), and a browser component's invariants read back what its own ask decided (core/timing/event_loop.h's
 * monotonicity assert reads event_loop_before_decided, because over an unknown a comparison is an arm, not a
 * fact). So it goes through dec_append and decide_arm's one constraint statement; only the member is not minted.
 * Nothing is dropped: the other arm is a world the session declared it is not in. A site with no answer
 * (SOLVER_NO_NONFORKING_ARM) crashes here naming the predicate, because picking an arm for a question the site
 * cannot answer would delete a program at random; the fix is the caller that put an undecidable operand there.
 * It is a CHECK because the value is appended to the decision vector, which the cold tier writes and a later
 * session replays, so a release build would record a byte that is not an arm. */
static int dec_answer_here(const char *key, JSValueConst subject, uint32_t asked, int nonforking) {
    if (nonforking != 0 && nonforking != 1) {
        /* The key's field separators are control bytes (concolic_ident_compose), so the predicate's name is
           copied printable-only for the reader looking for an identifier, as engine.c's C-body fork does. */
        char name[192];
        size_t i;
        for (i = 0; i + 1 < sizeof name && key[i]; i++)
            name[i] = (key[i] >= 0x20 && key[i] < 0x7f) ? key[i] : '.';
        name[i] = '\0';
        CHECK_FAILF("a NEW decision was reached in a session that explores nothing, and the site that asked it "
                    "declared no non-forking answer (SOLVER_NO_NONFORKING_ARM) — so there is one world to be in "
                    "and no way to say which. The seam will not pick: a two-armed question its own site cannot "
                    "answer is a program deleted at random. Fix the CALLER that put an undecidable operand in "
                    "front of this site in a non-forking session, not the site. The question was: %s", name);
    }
    /* Recorded under the question decide_arm computed, as in dec_fork_here. */
    dec_append(nonforking, asked, dec_subject_sig(subject));
    g_c++;
    return nonforking;
}

/* A decision over a value whose identity is absent: one DFAIL per reason the value records, so a release result
   states which name source each crossing lacks. */
static void dec_keyless_gap(JSContext *ctx, JSValueConst subject) {
    const char *tag;
    const char *shape = concolic_shape_c(subject);
    char cls[96];

    switch (concolic_nameless(subject, &tag)) {
    case CONCOLIC_NAMELESS_SYMBOL:
        DFAILF("a decision was reached over a value composed from a Symbol no name source names, so its question "
               "has no key and can be neither recorded nor forked (the predicate `%s`; %s). Build: a creation "
               "name for a page's `Symbol(\"x\")`", shape, concolic_nameless_class(ctx, subject, cls, sizeof cls));
        break;
    case CONCOLIC_NAMELESS_NO_COMPOSER:
        DFAILF("a decision was reached over a value composed from an object of a class JS_CreationName composes "
               "no site for, so its question has no key (the predicate `%s`; %s). Build: that class's site "
               "composer", shape, concolic_nameless_class(ctx, subject, cls, sizeof cls));
        break;
    case CONCOLIC_NAMELESS_UNBUILT:
        DFAILF("a decision was reached over a value composed from a RegExp its constructor had not attached to "
               "its pattern, so its question has no key (the predicate `%s`; %s). Build: the name at the attach",
               shape, concolic_nameless_class(ctx, subject, cls, sizeof cls));
        break;
    case CONCOLIC_NAMELESS_NO_ORDINAL:
        DFAILF("a decision was reached over a value composed from an object made where no creation ordinal is "
               "minted (a compile stint, a realization, a fork's assembly or host time), so its question has no "
               "key (the predicate `%s`; %s, tag %s). Build: a name for what that creation is", shape,
               concolic_nameless_class(ctx, subject, cls, sizeof cls), tag ? tag : "none");
        break;
    case CONCOLIC_NAMELESS_UNSPELLED:
        DFAILF("a decision was reached over a value composed from a primitive §7.1.19 ToString did not spell, so "
               "its question has no key (the predicate `%s`; %s). Build: its spelling", shape,
               concolic_nameless_class(ctx, subject, cls, sizeof cls));
        break;
    case CONCOLIC_NAMELESS_UNNOTED:
        DFAILF("a decision was reached over a value a mint handed no identity that no operand explains, so its "
               "question has no key (the predicate `%s`). Build: that mint's identity", shape);
        break;
    case CONCOLIC_NAMED:
        DFAIL("a keyless decision's subject states it has a name");
        break;
    }
}

/* The decision itself, over a predicate identified by `key` (NULL when the tested value has no identity this
   engine can spell). Its two callers are the two places control flow turns on
   unknown input: a bytecode branch and a native operation whose completion depends on it. They share the same
   vector slot, constraint and replay; only what the interpreter does with the arm differs.
   A decision is reached one of three ways: refined from the constraint, replayed from a recorded slot (the one
   place a slot is consumed, so its question is compared here), or new. `nonforking` (the site's answer for a
   session that explores nothing; see decide.h) and `real_arm` (what the run observed) are consulted only for a
   new decision, since the other two are answers this flow already has, and re-deciding them from an example
   would be a second evaluator. Both entries assert `subject` is a concolic (decide_branch's guard,
   solver_outcome's DCHECK). */
/* Whether the running candidate asks of a reply its recorded path never had: its delivered bytes completed the address
   of a request that path had refused, so the page reads an answer there and asks what no slot of the record from the
   cursor on answers. The record still stands, since what it asks next is asked when the run comes to it.
   Named residual. Not covered: a reply both worlds have, asked about only on an arm the delivery took against the
   record; it is read as such a reply, so the contradiction is met at the next question over anything else. Next diff
   builds: the replies of the requests whose address the delivery completed, noted on the flow as they are answered,
   asked here. Absence shows as: a candidate retired as contradicted some questions after the arm it left at. */
static int dec_reply_unrecorded(JSValueConst subject, uint32_t asked) {
    uint32_t recorded, roots;

    if (!flow_running() || !flow_running()->cand_payload || !concolic_root_reply_any(concolic_root_c(subject)))
        return 0;
    for (int at = g_c; at < dec_total(); at++) {
        (void)dec_at(at, &recorded, &roots);
        if (recorded == asked) return 0;
    }
    return 1;
}

/* Whether the running candidate's delivered bytes ask `key` themselves, run as code by another sink on the way: the
   question is over a name those bytes spell, which the page's recorded path never held. */
static int dec_delivery_asks(const char *key) {
    const Flow *f = flow_running();

    return key && f && f->cand_payload && *f->cand_payload && strstr(key, f->cand_payload) != NULL;
}

static int decide_arm(JSContext *ctx, const char *key, JSValueConst subject, int restartable, int nonforking,
                      int real_arm, int refined, int *forked, const char *site) {
    uint32_t asked = key ? dec_key_hash(key) : 0;
    const int c0 = g_c;
    int arm = -1;
    *forked = 0;
    DCHECK(!flow_running() || (!flow_running()->delivery_contradicted && !flow_running()->cand_measured),
           "a candidate whose delivery contradicted its recorded path, or that emitted its measurement, asked "
           "another decision before it parked — "
           "the contradiction raises the yield request and the preempt policy parks it at the next dispatch, so "
           "a second ask means C code ran on between the two");
    /* The ask, counted above all three arms so a zero `branchRefined` beside a zero `branchAsked` says no
       spellable question was reached. */
    if (key) g_branch_asked++;
    if (key && (arm = concolic_branch_decided(key)) >= 0) {
        g_branch_refined++;   /* the ask above was answered without a slot or a fork; see the declaration */
        /* One key names one value, and a value holds one example along a path. A flow standing on no assumption
           took every seen truth on its example's arm, so the example answering the other arm here is a second
           value composed under the first one's key: the constraint decides it, the flow leaves its example's
           arm with no fork, and no member stands on the page's own run. A forced or pinned path is exempt: its
           assumption may have replaced the example the truth was seen on. */
        if (real_arm != REAL_ARM_UNOBSERVED && real_arm != arm && concolic_branch_seen(key) && flow_running() &&
            !flow_path_forced(flow_running()) && !flow_path_pinned(flow_running()))
            DFAILF("a flow standing on no assumption took arm %d of a predicate on its example's answer, and the "
                   "example now answers %d under the same key — the key names two values. Build: the identity "
                   "the key is composed from holds every operand the value is a function of, by value where the "
                   "operation reads the operand's value. The key is %s", arm, real_arm, key);
        /* Feasible refinement, asked first. This flow has already decided this predicate, so the other arm is
           contradicted, and forking again would add a flow that explores nothing. It consumes no slot, because it
           adds no decision. The order (constraint, then recorded arm, then a new fork) is what makes a replay
           reproduce the original run: the vector holds one slot per branch the flow had not already decided, so a
           cold-tier flow replaying its whole path from cursor 0 with an empty constraint consumes exactly the
           recorded slots, and repeat tests of a decided flag cost none. A fork never pre-records the sibling's arm
           into its constraint, so the constraint is never ahead of the cursor. */
    } else if (refined >= 0) {
        /* The constraint's facets leave this predicate one arm (decide_branch's `refined`), so the other is a
           world no value produces, keyed or not. Asked before the vector for the reason above: a replay reaches
           it with the same facets filed and consumes no slot either. */
        arm = refined;
        if (key) g_branch_refined++;
    } else if (!key) {
        /* A question no key names can be neither recorded nor refined, and a slot keyed by anything else (a code
           site, a display shape) would let two operands answer one question. The release arm takes the example's
           arm with no fork and no slot, which a replay reproduces because it reads the same example. */
        dec_keyless_gap(ctx, subject);
        arm = real_arm < 0 ? 1 : real_arm;
    } else if (g_order_ask && flow_running() && flow_running()->cand_payload && g_c < dec_total()) {
        /* A candidate's order its record decided takes that arm, and one of its own arrivals' its example's, with no
           slot: the order is no part of the path that reaches the sink. */
        if ((arm = dec_order_replay(asked)) < 0) arm = real_arm < 0 ? 1 : real_arm;
    } else if (g_order_ask && (arm = dec_owed_take(asked, -1)) >= 0) {
        /* The order was passed over where another's ask came first, and is answered now by the slot it left. */
    } else if (g_c < dec_total() && real_arm != REAL_ARM_UNOBSERVED && dec_reply_unrecorded(subject, asked)) {
        arm = real_arm;   /* and one of a reply only its world has, with no slot for the same reason */
    } else if (g_c < dec_total() && (arm = dec_replay(asked, dec_subject_sig(subject))) >= 0) {   /* REPLAY */
        /* the cursor moved inside dec_replay, and only because the slot answered this question */
    } else if (arm != DEC_REPLAY_CONTRADICTED && dec_answer_of(key, asked) >= 0) {
        /* A recipe's forced arm: an input of the run this member re-executes, recorded as a slot as an answered
           decision is, so the path it stands on holds every arm it took. */
        if (g_c < dec_total()) dec_leave_path();
        arm = g_ans->arm[dec_answer_of(key, asked)];
        dec_append(arm, asked, dec_subject_sig(subject));
        g_c++;
    } else if (arm == DEC_REPLAY_CONTRADICTED || (g_c < dec_total() && dec_delivery_asks(key))) {
        /* The delivery took an arm the recorded path did not, or left it for code of its own, so this candidate's timeline does not exist from
           here: no slot, no fork, and the flow parks before its arm (engine.c's preempt policy answers yes for it)
           to be retired at its next step. A branch's arm parks at its first dispatch; a machine's outcome parks
           at the offer quickjs.c's step driver and its two argument-list chains make after every answer, before
           the machine is stepped with it. The arm returned is the observed one, and none of it runs. */
        Flow *f = flow_running();

        g_replay_contradicted++;
        f->delivery_contradicted = 1;
        JS_RequestFlowYield();
        arm = real_arm < 0 ? 1 : real_arm;
    } else {
        /* A new decision, or one this flow's vector no longer describes; after dec_leave_path those are the same
           state, so there is one fork. A slot answering another question is a divergence, not an abort: the
           recorded tail is left behind and this branch forks like any other.
           A candidate's delivery may not be what makes it ask another question here: an observation that
           falsifies its path's premise (an arrival or completion its record does not hold) leaves the path at
           that site first (decide_completion, decide_arrival), after which no slot stands at the cursor. One at its
           search's write is past the end of its record: what is left there is arrivals that came first on the recorded
           path and have not come to it. */
        if (g_order_ask) dec_owe_rest();
        if (g_c < dec_total()) {
            DCHECKF(!flow_running() || flow_running()->cand_payload == NULL || flow_running()->cand_at_write ||
                        flow_running()->cand_write.probes,
                    "a candidate's delivery made the page ask `%s` at slot %d of its recorded path of %d, where the "
                    "path asked another question and no observation had left it — the delivery contradicts the "
                    "path; compose the delivery from the path's facets on the delivered source (concolic_compose_head) "
                    "or prune the arm as DEC_REPLAY_CONTRADICTED does", key, g_c,
                    dec_total());
            dec_leave_path();
        }
        /* Whether that means a fork is the session's to say, asked here only. Leaving the path happens either way;
           a session that explores mints the sibling, and one that does not takes the arm the site declared. */
        arm = engine_session_forks() ? dec_fork_here(ctx, key, subject, asked, restartable, real_arm, forked,
                                                     site)
                                     : dec_answer_here(key, subject, asked, nonforking);
    }
    /* One place for all three arms: a replayed or refined arm narrows this flow exactly as a forked one does.
       `*forked` says only whether the caller owes a snapshot. It is applied after the fork's freeze, so the
       sibling's frozen constraint does not carry this flow's arm. */
    if (key) concolic_constrain_branch(key, arm, real_arm != REAL_ARM_UNOBSERVED && real_arm == arm);
    if (key && g_ans) dec_answer_met(key, asked, arm);
    /* The arm a slot records beside the page's own run, whose own is the first (dec_fork_here). A refined arm takes no slot
       and is no choice: what the path decided before entails it. */
    if (g_c != c0 && arm == 0 && real_arm == REAL_ARM_UNOBSERVED && !g_order_ask && engine_session_forks())
        flow_mark_beside();
    DCHECK(g_c <= dec_total(), "the decision cursor ran past the vector — a branch answered without consuming "
                               "its recorded slot, so the next one will read that slot as its own");
    /* A slot made or consumed (a candidate's replay may consume several, its delivery's among them) is where the
       recorded run forked, so the member stands there on every pass over it; a refined arm takes no slot and makes
       no move on either pass. */
    if (g_c != c0 && engine_session_forks()) engine_stand_at_decision(ctx, *forked);
    return arm;
}

/* Which arm a session carrying real values would take: the one observation this file makes about a branch, read by
 * dec_fork_here (which arm is the parent's continuation) and by flow.h's `path_forced`. It is computed once, at the
 * top of decide_branch, so the two cannot disagree about one branch.
 *
 * It is an observation, not an invention: where a concolic carries a concrete example (a loaded config field, a
 * modelled viewport's `matches`, an AbortSignal's state, `location.search`'s bytes, or a comparison over any of
 * them, which `concolic_cmp_hook` computes by running §7.2.13 or §7.2.14 on the examples), §7.1.2 ToBoolean of
 * that computed value answers the question. Nothing is solved or re-decided from a stored expression.
 *
 * Absent server state read through a property holds `undefined`, the session's own answer (absent.c), so the
 * arm of `if (window.__FLAGS)` the session does not take contradicts it and is marked forced. A branch with no
 * example answers -1: no observation picked an arm, and neither is marked.
 * `JS_ToBool` runs no page code (§7.1.2 has no ToPrimitive step), so it can be asked inside a branch hook. */
static int decide_real_arm(JSContext *ctx, JSValueConst cond) {
    ConcolicExState st;
    JSValue ex;
    int real;

    /* concolic_example answers JS_UNDEFINED for an absent example too, so presence is the state's: HELD (an
       example, `undefined` included — a member the served record lacks) and DETERMINED (a pin, which may be of
       `undefined`) are bytes, and a falsy one makes the false arm primary. NONE (no bytes) and CONTRADICTED
       (bytes this path disproved) answer unobserved, the sound direction. */
    st = concolic_example_state(cond);
    if (st != CONCOLIC_EX_HELD && st != CONCOLIC_EX_DETERMINED) return REAL_ARM_UNOBSERVED;
    ex = concolic_example(ctx, cond);
    real = JS_ToBool(ctx, ex);
    JS_FreeValue(ctx, ex);
    /* §7.1.2 ToBoolean's only failure is an exception VALUE, which an example can never be: an example rides
       the value the interpreter actually produced, and a throw produces none. */
    DCHECK(real == 0 || real == 1,
           "a concolic value's example coerced to neither true nor false — §7.1.2 ToBoolean answers -1 only "
           "for an exception value, so a producer has attached a pending throw to a value as its example");
    return real;
}

/* The arm this flow ended on, against the same observation: a request that exists only because a gate was forced.
 * It fires for the arm this flow ends on however it was reached (a fork's, a replayed one, a refined one), so a
 * cold-resumed flow keeps its provenance. A sibling marks itself: it re-executes this branch on resume and
 * reaches this line switched in, so no fact is written about one flow while another runs.
 * It makes the two clauses of §Learning-from-replies' sentence together, from one comparison: the forced mark is
 * about the request this flow builds, and dropping the contradicted example is about the values it reads. The
 * drop is keyed by the value's identity and skipped where there is none (filing under anything shared would
 * silence that value in flows that proved nothing); the mark needs no key.
 * It drops the predicate's subject too, where the @H value lives: `x === 'admin'` over an example of `'admin'`
 * taken false would otherwise go on emitting `"/api/" + x` with bytes this path disproved. That is exact for an
 * equality, and for an ordering against a known side: the comparison's example was computed from the operand's,
 * so a contradicted result about operand O contradicts O's example, the inference `concolic_pin` and
 * `concolic_exclude` make. concolic_example asks the pin first under `src_self`, so the holding
 * arm concretizes the value wherever the page holds it and the failing arm degrades it. The subject is named by
 * its identity, as the exclusion's is. */
/* It is asked of an outcome fork's operand too: a machine's `real` (quickjs.h) is the completion reached when run
 * on the operand's example, so a flow on another completion (`JSON.parse` threw where the example parses, §8.7's
 * timeout negative where the example is 500) contradicts that observation in the same sense. An operand carries no
 * `cmp_subj_ident`, so the second contradiction stays silent; the operand is already named by its own identity. */
/* It answers whether it marked, the one spelling of "this arm contradicts its example" the rest of decide_branch
   reads, so the pin below records `path_pinned` off the same fact rather than re-deriving it. An unobserved
   arm is not marked: its values are computed from inputs and stay `derived`, and only a pin on it is the
   engine's choice. */
/* The class of a forced branch's subject root, in the order the pricing asks it (dec_note_priced), for the flow's
   `forced_by`: no root, a member not the world's, absent state, an environment unknown, attacker sources alone, and
   otherwise a root holding a held precondition or a principal, whose arms are free. */
static FlowForcedBy decide_forced_root(JSValueConst v) {
    if (!concolic_root_c(v)) return FLOW_FORCED_BRANCH_ROOTLESS;
    if (!concolic_root_whose_all(v, CONCOLIC_WHOSE_WORLD)) return FLOW_FORCED_BRANCH_SERVED;
    if (dec_subject_assumed(v)) return FLOW_FORCED_BRANCH_ABSENT;
    if (dec_subject_environment(v)) return FLOW_FORCED_BRANCH_ENV;
    if (concolic_root_every(v, concolic_member_delivered)) return FLOW_FORCED_BRANCH_ATTACKER;
    return FLOW_FORCED_BRANCH_HELD;
}

static int decide_note_forced_arm(JSValueConst v, int real_arm, int arm) {
    const char *ident;

    DCHECK(arm == 0 || arm == 1,
           "an arm that is neither taken nor not-taken was compared against an example — the contradiction is "
           "between TWO booleans, so a third value here is a decision seam that answered something else");
    if (real_arm == REAL_ARM_UNOBSERVED || arm == real_arm) return 0;
    g_left_over = concolic_shape_c(v);
    flow_mark_forced_arm(decide_forced_root(v));
    g_left_over = NULL;
    ident = concolic_ident_c(v);
    if (ident) concolic_contradict_example(ident);
    ident = concolic_cmp_subject_ident(v);
    if (ident) concolic_contradict_example(ident);
    return 1;
}

/* The one body behind both branch entries (see decide.h). `restartable` is the caller's declaration about where
   its sibling comes back, the only thing that differs between them. */
static int decide_branch(JSContext *ctx, JSValueConst cond, int restartable, int nonforking,
                         const char *site) {
    const char *src = NULL, *tok = NULL;
    ConcolicLit tok_kind = CONCOLIC_LIT_NONE;
    char *key, *pread;
    int op, forked = 0, arm, real, neg, eq_holds, eq_fails, forced_arm, pinned = 0, refined, slot, pfacets;

    if (!g_running || !concolic_is(cond)) return -1;   /* not a forced-exec branch on a concolic value */
    DCHECK(!JS_FlowInCompileStint(),
           "a branch over a concolic value was asked inside a compile stint — a compile reads no input of any "
           "world, so the parse or the code generation was handed a world's value");

    /* The polarity between the value this branch tests and the predicate it is about, read once and applied
       twice: to the observation on the way in and to the arm on the way out. Between those lines the function
       works in the predicate's terms, so the pin, exclusion, loose-equality domain, bound and call predicate
       need no case for a negation: `arm` means "the page's own gate answered true". */
    neg = concolic_branch_neg(cond);
    DCHECK(neg == 0 || neg == 1,
           "a branch condition carries a polarity that is neither itself nor its complement — the arm below "
           "is XORed with this, so a third value would return an arm the interpreter reads as forked");

    /* If the condition is a comparison result (`x === 'admin'`), the taken arm may pin the source to a concrete
       value (concretize-on-pin), so later reads compute the real @H value. The token's kind comes back with it,
       because §7.1.19 ToString flattens `undefined`, `null`, `0` and `false` onto legal string text: a pin of
       `x === undefined` taken off the spelling would make `x` the truthy nine characters "undefined". */
    op = concolic_cmp(cond, &src, &tok_kind, &tok);

    /* The observation, made once before anything is decided, and read by both decisions that depend on it: which
       arm this flow keeps if the branch is new, and whether the arm it ends on is forced. */
    real = decide_real_arm(ctx, cond);
    /* In the predicate's terms, since `arm` below is. `!p`'s example is the real `!` run on `p`'s, so un-flipping
       reads the same observation from the other end. UNOBSERVED has no complement. */
    if (real != REAL_ARM_UNOBSERVED) real ^= neg;
    key = decide_key(cond);
    /* The arm the compared value's type facet leaves an equality, in the predicate's terms (-1 when both). */
    refined = tok && op != OPCMP_NONE ? concolic_equality_outcome(ctx, cond) : -1;
    /* A branch on the String itself (`s || d`, `if (s)`) is §7.1.2 ToBoolean over it, which its length facet
       can leave one arm. A String carries no polarity: only a ToBoolean result does.
       Named residual. Not covered: `s.length` ordered against a constant, the same fact. Next diff builds: the
       length derivation carries the facet as its lower end and the ordering arm below refines from it. Absence
       shows as: a length test over a concatenated unknown forking an arm the concatenation contradicts. */
    if (op == OPCMP_NONE && concolic_string_nonempty(cond)) {
        DCHECK(neg == 0, "a String-typed branch condition carries a negation's polarity — only a ToBoolean result "
                         "does, and that is a Boolean");
        refined = 1;
    }
    if (refined < 0 && op == OPCMP_NONE) refined = concolic_strpred_outcome(cond);
    if (refined < 0 && op == OPCMP_NONE) refined = concolic_ordinal_outcome(cond);
    /* The address component whose string domain answers this question, and the facets its read held before it. */
    pread = concolic_propose_read(cond);
    pfacets = pread ? concolic_read_facets(pread) : 0;
    slot = g_c;
    arm = decide_arm(ctx, key, cond, restartable, nonforking, real, refined, &forked, site);
    /* Whether that fork was taken over a subject this flow had already proved (see the counter). Raised here,
       the one line holding both `forked` (decide_arm's answer) and `src` (the subject's source as concolic_cmp
       read it); the pin consulted is from an earlier branch, since this branch's `concolic_pin` is below. */
    if (forked) decide_count_over_pinned(src);

    forced_arm = decide_note_forced_arm(cond, real, arm);
    dec_note_priced(cond, forced_arm, slot);
    dec_note_needed(cond, forced_arm, real);

    /* The source equals tok on the arm that makes the equality true (arm 1; `!==` arrives as `===`). The root
       travels with the pin, read off the comparison result (pred_new gives it the tested operand's root): whose
       bytes this arm demanded, which §Attacker-sources' origin rule needs and no later reader can recover. Which
       equality held travels too: §7.2.13 IsLooselyEqual ( x, y )'s holding arm leaves the operand as either of
       two values (steps 2 and 3), so concolic_pin splits its writes on the algorithm. `eq_holds`/`eq_fails` are
       spelled once for the pin, the exclusion and the loose-equality domain, so the three cannot disagree about
       which arm proved what. */
    eq_holds = op == OPCMP_EQ && arm == 1;
    eq_fails = op == OPCMP_EQ && arm == 0;
    DCHECK(op == OPCMP_NONE ? (!eq_holds && !eq_fails) : (eq_holds != eq_fails),
           "an equality's two arms are neither exclusive nor exhaustive over one branch — a comparison result "
           "that is not an equality must stand on NEITHER (an ordering and a call predicate determine no "
           "value), and one that is must stand on exactly one, or a pin and the exclusion that contradicts it "
           "are recorded off the same run of the same gate");
    /* Every equality arm narrows the compared source's type facet by the algorithm the page wrote
       (concolic_equality_facet); a typeof outcome is a fact about its operand only, so it is never pinned or
       excluded under its own spelling. */
    if (tok && (eq_holds || eq_fails) && concolic_equality_facet(ctx, cond, eq_holds)) {
    }
    else if (src && tok && eq_holds) {
        /* concolic_pin pins `src` only where the compared value is that source; a derivation of it pins nothing. */
        pinned = concolic_pin(cond);
        /* The path records that it has chosen a witness on an arm no example of this run confirmed: one the
           example contradicts, or one over a source with no example (`location.hash`, server state read as a
           bare identifier), where the fork and not an observation chose the arm. From here concolic_new's pin
           arm answers every read of `src` with `tok`, so addresses composed from that source carry bytes this
           engine picked, which the trusted zone's firing decision must tell apart from observed ones. It is
           recorded at the choice because the composed URL is a bare string by then (`pin_mint` answers with a
           primitive and `concolic_add_hook` derives nothing from two); solver/flow.h's field has the full
           reading. Gated on `pinned`: a loose equality or a derived subject determined no value. */
        if (pinned && (forced_arm || real == REAL_ARM_UNOBSERVED)) {
            flow_mark_pinned_value();
            concolic_pin_note_assumed(cond);
        }
    }
    /* The other arm, which is an observation, not an absence: forced execution runs both arms of every
       `x === "admin"`, and the sibling has proved the value is not the token. Without this it would emit its
       parameter with the same bytes as one never tested, which §Solver-half calls a wrong report. It invents
       nothing: `tok` is the side the page wrote and `arm` the arm this run took. A NULL subject is an operand
       this engine cannot name, so no row about it could be read back. It is sound under both equalities: §7.2.14 IsStrictlyEqual
       ( x, y ) step 1 makes `x === tok` imply SameType, and §7.2.13 IsLooselyEqual ( x, y ) step 1 then returns
       the same answer, so `x === tok` implies `x == tok`, and a failed loose equality proves the operand is not
       the token as strictly as a failed strict one. */
    else if (tok && eq_fails) {
        const char *subj = concolic_cmp_subject(cond);
        if (subj) concolic_exclude(subj, tok);
    }
    /* The holding arm of a loose equality: concolic_pin refuses a value here (§7.2.13's holding arm leaves a set,
       and writing a member would pick a witness), but the observation is still recorded as a domain, so both arms
       of one `==` gate reach the report. It is a sibling of the branches above, not an `else`, because it branches
       on the algorithm the page wrote rather than the arm. It is keyed by the operand's identity, as a domain is,
       not by `src` (concolic_cmp_subject). `concolic_cmp_algo` aborts on a non-equality, so `eq_holds`, false
       for every OPCMP_NONE, is evaluated first. No value is determined by a predicate answering true. */
    if (tok && eq_holds && concolic_cmp_algo(cond) == JS_CONCOLIC_EQ_LOOSE && !concolic_cmp_is_typeof(cond)) {
        const char *subj = concolic_cmp_subject(cond);
        DCHECK(tok_kind != CONCOLIC_LIT_NONE,
               "an equality reached the loose-domain record with an operand this engine cannot spell — "
               "pred_new asserts that a token and its kind are written together, so a spelling with no kind "
               "would file `x == undefined` and `x == \"undefined\"` under one row, and §7.2.13 steps 2 and 3 "
               "give those two gates holding sets with nothing in common");
        if (subj) concolic_looseeq(subj, tok_kind, tok);
    }
    /* The ordering: the same observation over an ordered domain, with a bound on each arm and no value on
       either. A sibling, not an `else`: a comparison result is an equality or an ordering, never both, which
       concolic_rel asserts. The false arm's relation is §13.10.1's paired production (rel_op_negate states what
       the pairing does with §7.2.12's `undefined`), so `x < 5` taken false records `x >= 5`. Nothing picks a
       member of the interval: the emission stays a domain-annotated shape. */
    {
        const char *rtok = NULL, *rsubj = NULL;
        double rnum = 0;
        RelOp rel = concolic_rel(cond, &rtok, &rnum, &rsubj);
        if (rel != REL_NONE) {
            DCHECK(op == OPCMP_NONE,
                   "one comparison result answered as an equality AND as an ordering — the two are minted by "
                   "different hooks over different operands, so a value carrying both is one predicate whose "
                   "two records would state two different domains for one value");
            DCHECK(arm == 0 || arm == 1,
                   "a bound was about to be recorded for an arm that is neither taken nor not-taken — the "
                   "relation a flow stands on is decided by WHICH arm it took, so an undecided one would "
                   "file the true arm's constraint under a path that may run the false one");
            concolic_bound(rsubj, arm ? rel : rel_op_negate(rel), rnum, rtok);
            concolic_ordering_facet(cond, arm);
            concolic_ordinal_file(cond, arm);
        }
    }
    /* The third class: a method call over an unknown whose result is the boolean tested, §@H's headline shape
       (`{startsWith:/api}`). A sibling, not an `else`, for the ordering's reason. The arm is the fact, carried
       rather than folded into the predicate: a method has no paired method, and inventing one would decide what the
       method means. The method is the name the page wrote and the arguments the literals it passed. */
    {
        ConcolicCallPred sp;
        if (concolic_strpred(cond, &sp)) {
            DCHECK(op == OPCMP_NONE,
                   "one condition answered as an equality AND as a call predicate — an equality result is "
                   "minted by the comparison hook and a call result by the call handler, so a value carrying "
                   "both is one predicate whose two records would state two different domains for one value");
            DCHECK(concolic_rel(cond, NULL, NULL, NULL) == REL_NONE,
                   "one condition answered as an ordering AND as a call predicate — the same two-records "
                   "defect the equality assert above names, reached from the other side");
            DCHECK(arm == 0 || arm == 1,
                   "a call predicate was about to be recorded for an arm that is neither taken nor "
                   "not-taken — the arm IS the fact here, so an undecided one would file `startsWith` held "
                   "under a path that may have proved it did not");
            concolic_strpred_file(sp.subject, sp.method, sp.test, sp.args, sp.nargs, arm);
        }
    }
    /* A comparison over an occurrence index narrows that index's set, whatever operator spelled it. */
    concolic_search_facet(cond, arm);
    concolic_type_test_facet(cond, arm);
    /* A branch over a RegExp match's result files what the match fixes on its subject. */
    concolic_match_facet(cond, arm);
    if (real == REAL_ARM_UNOBSERVED || arm != real) concolic_state_asked(cond, arm);
    concolic_pieces_asked(ctx, cond, real == REAL_ARM_UNOBSERVED || arm != real, eq_holds);
    concolic_cut_facet(ctx, cond, arm);
    /* An arm the component's observed example contradicts, over a question whose answer this path filed on the
       component's read (an equality's failing arm, the read's own truthy arm, a substring or program facet), has
       the read's string domain propose the component's example before the flow's next opcode (CLAUDE.md's solver
       half: the domain proposes an example for each arm at the unknown's source).
       Named residual. Not covered: a ToBoolean over the read's negation (`if (!location.hash)`), whose subject is
       the negation's value. Next diff builds: the negation's operand named as the read. Absence shows as: an
       address over the read on that arm answers no example. */
    if (pread) {
        const char *sid = concolic_cmp_subject_ident(cond), *vid = concolic_ident_c(cond);
        int truthy = op == OPCMP_NONE && neg == 0 && arm == 1 && vid && !strcmp(vid, pread);
        int on_read = (eq_fails && sid && !strcmp(sid, pread)) || truthy || concolic_read_facets(pread) > pfacets;

        if (forced_arm && on_read) {
            concolic_propose(pread, truthy);
            if (concolic_propose_pending()) JS_RequestFlowYield();
        }
        free(pread);
    }
    /* Named residual: a bare truthiness gate narrows and is recorded under a key the @H surface cannot look up.
       Not covered: a condition that is the unknown itself (`if (cfg.admin)`), for which concolic_cmp,
       concolic_rel and concolic_strpred all answer nothing, though §7.1.2 "ToBoolean ( arg )" narrows it. The
       observation is kept: decide_arm files it through concolic_constrain_branch under decide_key's `branch`
       identity, so N tests of one flag cost no forks; but `kv_add`'s four reads are keyed `excl`, `bound`,
       `strpred` and `looseeq` over the value's identity, and none spells it.
       Next diff builds: a fifth recorder keyed by the tested value's identity (concolic_ident_c(cond)), filed on
       both arms (ToBoolean determines no value on either), read at `kv_add` under the same identity, merged by
       intersection as `intersectLooselyEquals` is, with its name added to
       `AST_PARAM_KEYS` in the same diff; it states the arm, never a member of the false arm's set.
       How its absence would show: a param with `valueClass` "unknown" and all four domain keys absent, on a path
       whose flow forked at the gate (witnessed by the forked arm's own endpoint) and was later refined by it. */
    /* What this flow assumed here, when no observation established the arm (its example contradicts it, or
       there is none) and the arm determined no value: the pin above states an arm that did, and an endpoint's
       witness reads both (solver/endpoint.c). */
    if (real == REAL_ARM_UNOBSERVED || arm != real) {
        const char *open = refined >= 0 ? NULL : dec_condition_of(cond, forced_arm);

        dec_note_supposed(open);
        if (!pinned && key)
            concolic_note_assumed_branch(key, concolic_shape_c(cond), arm, neg, dec_subject_over(cond), open);
    }
    free(key);
    /* Back into the value's terms: everything above recorded facts about the predicate, and the interpreter asked
       about the condition, which for a negation is the complement. The forked bit is about the branch, not its
       reading. */
    concolic_note_principal_branch(cond);
    arm ^= neg;
    return forked ? (arm | SOLVER_FORKED_BIT) : arm;   /* the bit tells the interpreter to snapshot-fork this frame */
}

int solver_decide_at(JSContext *ctx, JSValueConst cond, int nonforking, const char *site) {
    DCHECK(site != NULL, "a branch decision was asked for with no ask site — the site is captured at the "
                         "CALLER by SOLVER_SITE_HERE and threaded by every intermediate, so a NULL here is "
                         "a chain that dropped it and an abort that cannot name what to convert");
    return decide_branch(ctx, cond, 0, nonforking, site);
}

int solver_decide_order_at(JSContext *ctx, JSValueConst cond, int nonforking, const char *site) {
    int r;

    DCHECK(!g_order_ask, "an order was asked while another stood unanswered");
    g_order_ask = 1;
    r = solver_decide_restartable_at(ctx, cond, nonforking, site);
    g_order_ask = 0;
    return r;
}

int solver_decide_restartable_at(JSContext *ctx, JSValueConst cond, int nonforking, const char *site) {
    int r = decide_branch(ctx, cond, 1, nonforking, site);
    DCHECK(r < 0 || !SOLVER_FORKED(r),
           "a restartable branch was told to snapshot a frame — the seam assembles this sibling itself "
           "(there is no activation to clone), so the bit can only mean the seam took the other path and the "
           "caller is about to strand a prepared blob");
    return r;
}

/* JSFlowControlHooks.outcome: the same decision asked from a C builtin, which has no OP_if. `JSON.parse(x)` over
 * unknown text completes with a value or a SyntaxError, both feasible, and picking one would delete the arm a
 * `catch` lives on; the machine states the question and this answers it from the decision vector, so a parked
 * sibling resumed next session takes the same arm. The key composes the operand's identity, the operation and the
 * completion through the engine's one encoding, so `x === "a"` and `JSON.parse(x)` are two facts about one value;
 * a machine asking at successive positions (an iteration over an unknown collection) puts the position in `op`.
 *
 * `real` is the machine's own statement of which completion a session carrying real values reaches, a parameter
 * for `nonforking`'s reason: §7.1.2 ToBoolean of the operand's example answers a different question, and this
 * seam holds the operation's name, never its semantics, so deciding from the name would be a recognizer.
 * JS_OUTCOME_REAL_UNSTATED is the machine's "I cannot say", mapped onto REAL_ARM_UNOBSERVED. A stated `real` is
 * read twice: by decide_arm (a new decision keeps the real completion) and by decide_note_forced_arm (the
 * completion this flow ends on, however reached, is compared against it, so a contradicted flow marks itself
 * forced). */
/* N completions are N-1 binary decisions, so there is no N-way slot and no sibling queue. engine_prepare_fork's
 * handoff holds one sibling and the step driver takes one JS_FlowClone per JS_STEP_FORK, so each ask asks "is it
 * c?" for successive completions: the parent answers yes at the first question it reaches as new and returns; the
 * sibling carries the no, resumes at the ask (fork_phase still FORK_PH_ASK), replays its no, reaches the next
 * question as new and forks once itself. N flows, N-1 forks, drawn lazily one link per time the scheduler picks a
 * sibling. Each sibling is an ordinary fork from a parent standing at its own branch (rank-neutral); the chain's
 * state is the decision vector, which parks and replays; N is uncapped; and the questions partition [0, n).
 * The order asks about `real` first, because the parent must answer yes at its first new question and
 * §Learning-from-replies makes the real arm primary; the rest follow ascending. `real` is dropped after the first
 * question, since a flow past it has contradicted the example, and an unobserved real makes dec_fork_here take arm
 * 1, so a new question always ends the walk. With `real` unstated, completion 0 is asked first, so the parent
 * keeps the ordinary completion, which is also the release arm of an ask no seam answered. A replay asks in the order
 * its record did (outcome_next).
 * The walk answers N questions while asking N-1, so it settles at its exit (outcome_settle): which completions get
 * slots depends on `real`, so one fact could otherwise sit under two keys (at n == 2, "is it 1" and "is it 0"), and
 * the sibling this seam mints, whose example it contradicts, would compose the other spelling and re-fork it. */

/* decide.h's solver_outcome_key: the one speller of an outcome question's key, used by the walk and by the settle,
 * which must file facts under the names the walk looks up. */
char *solver_outcome_key(JSValueConst over, const char *op, int c) {
    return solver_outcome_key_of(concolic_ident_c(over), op, c);
}
char *solver_outcome_key_of(const char *ident, const char *op, int c) {
    /* Sized from the bound on `c`: solver_outcome asserts `n <= SOLVER_FORKED_BIT` (0x100) and outcome_next
       answers below n, so the widest value is `255`. A truncated completion would file two completions under one
       key; the DCHECKF fails if the bound and this size stop agreeing. */
    char which[4];
    const char *f[3];
    int wrote = snprintf(which, sizeof which, "%d", c);

    DCHECKF(wrote > 0 && (size_t)wrote < sizeof which,
            "the outcome seam could not spell the completion its question is about (%d) — `which` is sized "
            "from SOLVER_FORKED_BIT, which bounds every completion a machine may declare, so a completion that "
            "does not fit means that bound and this buffer have stopped agreeing", c);
    f[0] = ident; f[1] = op; f[2] = which;
    return concolic_ident_compose("outcome", f, 3);
}

/* The walk's answer, written down for every question it answered. `c` is the completion the walk ended on, and
 * the questions partition [0, n), so "the completion is c" settles "is it d" for every d: entailment, not
 * observation, asking nothing, consuming no slot and forking nothing. It runs after the fork, and dec_fork_here
 * freezes the sibling's constraint before decide_arm applies the parent's arm, so these entries land in the
 * parent alone; the sibling settles its own when it re-walks. The assert reads before it writes: a recorded truth
 * that disagrees with the returned completion is a flow standing in a world its own path denies, and overwriting
 * it would hide that. `seen` is whether `c` is the completion the machine's run on the example reached, which
 * every entry here then follows from. */
static void outcome_settle(JSValueConst over, const char *op, int n, int c, int seen) {
    int d;

    DCHECK(c >= 0 && c < n, "the outcome walk settled on a completion the machine never declared");
    for (d = 0; d < n; d++) {
        char *key = solver_outcome_key(over, op, d);
        int want = (d == c), had;

        /* No key means nothing is recorded, the settle's analogue of the walk keeping both arms for an operand
           with no identity. A `return`, because the operand is the same at every d. */
        if (!key) return;
        had = concolic_branch_decided(key);
        DCHECKF(had < 0 || had == want,
                "an outcome walk ended on completion %d over an operand whose own path had already answered "
                "\"is it %d\" the other way — the questions partition the completions, so one flow holding "
                "both is standing in a world no completion satisfies, and the operation it is about is `%s`. "
                "The cause is a question filed under two keys: the walk asks about `real` first, so the "
                "completion in the key is the machine's EXAMPLE, and this seam's own decide_note_forced_arm "
                "contradicts that example on the sibling it mints — after which the same fact composes the "
                "other spelling", c, d, op);
        concolic_constrain_branch(key, want, seen);
        free(key);
    }
}

int solver_outcome_settled(JSValueConst over, const char *op, int n) {
    int c;

    DCHECK(op != NULL && n >= 2, "a settled completion was asked of no operation or of fewer than two");
    if (!g_running || !concolic_is(over)) return -1;
    for (c = 0; c < n; c++) {
        char *key = solver_outcome_key(over, op, c);
        int had;

        if (!key) return -1;
        had = concolic_branch_decided(key);
        free(key);
        if (had == 1) return c;
    }
    return -1;
}

/* The completion this walk ended on, filed as an assumed decision under its settled key when it is not the
   completion the machine declared real (`forced_arm`, or 0 where the machine declared none). An operand with no identity has no key, as outcome_settle
   answers for it. */
static void outcome_note_assumed(JSValueConst over, const char *op, int c, int forced_arm) {
    char *key = solver_outcome_key(over, op, c);
    const char *open = dec_condition_of(over, forced_arm);

    dec_note_supposed(open);
    if (!key) return;
    concolic_note_assumed_outcome(key, op, concolic_shape_c(over), c, dec_subject_over(over), open);
    free(key);
}

/* The completion this ask's record questions next, or -1 when the record at the cursor asks none of the `left`
   completions of `op` over `over`. An arrival that has not landed and a slot over or touching the running
   candidate's delivery are read past, as dec_replay passes them. */
static int outcome_recorded(JSValueConst over, const char *op, int n, const bool *left) {
    int total = dec_total(), hit = -1;
    uint32_t *hash;

    if (g_c >= total) return -1;
    hash = malloc((size_t)n * sizeof *hash);
    CHECK(hash != NULL, "decide: OOM reading an outcome's recorded question");
    for (int d = 0; d < n; d++) {
        char *key = left[d] ? solver_outcome_key(over, op, d) : NULL;

        hash[d] = key ? dec_key_hash(key) : 0;
        free(key);
    }
    for (int at = g_c; at < total && hit < 0; at++) {
        uint32_t recorded, roots;

        (void)dec_at(at, &recorded, &roots);
        for (int d = 0; d < n && hit < 0; d++)
            if (hash[d] != 0 && hash[d] == recorded) hit = d;
        if (!dec_slot_owed(flow_running(), recorded, roots) &&
            concolic_root_sig_delivered(roots) == CONCOLIC_ROOT_SIG_NONE)
            break;
    }
    free(hash);
    return hit;
}

/* Which of the `left` completions is asked next: the one the path's record asks here, since the run that recorded
   it may have stood on another example (a candidate's delivery is one); else the machine's own, `real`, whose arm is
   the parent's; else the lowest. */
static int outcome_next(JSValueConst over, const char *op, int n, int real, const bool *left) {
    int c = outcome_recorded(over, op, n, left);

    if (c >= 0) return c;
    if (real != JS_OUTCOME_REAL_UNSTATED && left[real]) return real;
    for (c = 0; !left[c]; c++) {}
    return c;
}

int solver_outcome_at(JSContext *ctx, JSValueConst over, const char *op, int n, int real,
                      const char *site) {
    int i, forked = 0, slot;
    bool left[SOLVER_FORKED_BIT];   /* the completions this walk has not eliminated */

    if (!g_running) return -1;
    /* The operation and the site go in the message, so a reader can tell which of the interpreter's callers
       asked. `op` is the operation string the caller composes with its cursor in it; `site` is the asking
       opcode's `__FILE__`/`__LINE__`, which begins at quickjs.h's `JS_FLOW_SITE_HERE` and is forwarded by every
       hop. The two readings take opposite work: the caller's entry condition admits an operand with one
       completion, or a pin determined the operand between the chain's decision to ask and this call. `op` may be
       NULL here, since its own assert is further down. */
    DCHECKF(concolic_is(over),
            "the outcome seam was asked about a value that is not unknown — a native operation forks only "
            "where its operand's domain permits more than one completion. The operation is `%s` and the ASK "
            "is at %s, which is the opcode's own site and not this seam's. TWO READINGS, and they take "
            "opposite work: either that caller's entry condition admits an operand with one completion, which "
            "is a guard owed where the chain decides to ask, or a pin DETERMINED the operand between the "
            "decision and this call, which is a fact about that chain's sequence instead",
            op ? op : "(the caller named none, which the assert below reports)",
            site ? site : "(no site was threaded)");
    DCHECK(n >= 2, "an outcome fork declaring fewer than two feasible completions — one completion is not a "
                   "fork, it is the answer, and a machine that reached this seam with one has handed the flow "
                   "a decision it had already made itself");
    /* The only limit on N, the return protocol's: the arm crosses back in the low byte of one int and
       SOLVER_FORKED_BIT owns the next, so a larger completion would arrive at `harm &= 0xff` as another
       completion with the fork bit set. Widen SOLVER_FORKED_BIT and the driver's mask together to move it. */
    DCHECK(n <= SOLVER_FORKED_BIT,
           "an outcome fork declared more completions than the seam's return value can name — the arm crosses "
           "back to the step driver in the bits below SOLVER_FORKED_BIT, so a completion at or above it would "
           "be delivered as another completion carrying the fork bit");
    /* The shape of the machine's declaration, asserted at the consumer: a value that merely looks like an arm
       would order the walk and be compared against by decide_note_forced_arm. */
    DCHECK(real == JS_OUTCOME_REAL_UNSTATED || (real >= 0 && real < n),
           "an outcome fork's REAL completion is neither one of the completions the machine declared nor the "
           "positive 'this machine cannot say' — the seam cannot compute this one, so a third value is a site "
           "spelling its declaration wrong rather than a fact this file can repair");
    DCHECK(concolic_src_c(over) != NULL,
           "an unknown operand with no source identity reached the outcome seam — its completions cannot "
           "be constrained, so two asks about it would be one fact");
    DCHECK(op != NULL,
           "a native operation asked the outcome seam to decide a completion without naming ITSELF — the "
           "operation is half the predicate, and two operations over one operand would be one fact");
    for (i = 0; i < n; i++) left[i] = true;
    for (i = 0; i < n - 1; i++) {
        int c = outcome_next(over, op, n, real, left);
        /* The machine's declaration answers "is the completion `c`" until this walk eliminates `real`; past that,
           this flow has recorded that the example does not hold. */
        int real_arm = real == JS_OUTCOME_REAL_UNSTATED || !left[real] ? REAL_ARM_UNOBSERVED : c == real;
        char *key;
        int arm;

        key = solver_outcome_key(over, op, c);
        /* A NULL key is decided exactly as decide_branch decides it: decide_arm's keyless arm. */
        /* Not restartable: an outcome ask comes from a C body mid-algorithm, so the sibling's resume point can only
           be the step driver's snapshot of the machine. No non-forking arm: a session that does not fork installs
           no outcome hook, and an unknown reaching the driver there crashes at the ask, so
           SOLVER_NO_NONFORKING_ARM makes reaching here in such a session crash naming the question. */
        slot = g_c;
        arm = decide_arm(ctx, key, over, 0, SOLVER_NO_NONFORKING_ARM, real_arm, -1, &forked, site);
        free(key);
        /* The arm this flow ends on, against the machine's declaration, as decide_branch does, before the forked
           bit (a message to the driver, not part of the arm) is composed. Only a question asked before `real` is
           eliminated can fire it. */
        {
            const int forced_arm = decide_note_forced_arm(over, real_arm, arm);

            dec_note_priced(over, forced_arm, slot);
            dec_note_needed(over, forced_arm, real_arm);
        }
        if (arm == 1) {
            /* The answer, written under every name it has (see outcome_settle), after decide_note_forced_arm,
               which may have taken this operand's example away, and on the arm that ended the walk, which also
               proved "not d" for every completion it never reached. */
            outcome_settle(over, op, n, c, c == real);
            if (c != real) outcome_note_assumed(over, op, c, real >= 0);
            return forked ? (c | SOLVER_FORKED_BIT) : c;
        }
        left[c] = false;
        /* One fork per ask: a new question passes 1 or UNOBSERVED (only the record asks past `real`), and
           dec_fork_here keeps arm 1 for both, so it always returns above. A sibling prepared here would precede a
           second prepare into engine_prepare_fork's one-occupant slot, dropping the first sibling's blobs. */
        DCHECK(!forked,
               "an outcome question that ELIMINATED a completion still minted a sibling — the walk is about to "
               "ask a second new question inside one ask, and the step driver takes exactly ONE clone per "
               "JS_STEP_FORK, so the sibling prepared here has no frame coming and the next prepare overwrites "
               "its blobs");
    }
    /* The last candidate needs no question, since N-1 answers determine it, so the fall-through mints nothing and
       claims no slot; `forked` is 0 here by the assert above. It still needs a record: the settle writes the
       completion this walk proved, so a later ask that composes this completion's key finds it. */
    {
        int last = outcome_next(over, op, n, real, left);
        outcome_settle(over, op, n, last, last == real);
        if (last != real) outcome_note_assumed(over, op, last, real >= 0);
        return last;
    }
}
