/* The cold tier — the snapshot census, and the recipe that crosses the tier. See cold.h. */
#include "solver/cold.h"
#include "solver/flow.h"
#include "solver/cow.h"
#include "solver/dom_cow.h"
#include "solver/decide.h"
#include "solver/concolic.h"
#include "solver/world.h"
#include "solver/solve.h"     /* …and the @S sink table a parked candidate's class is re-bound through */
#include "solver/witness_verify.h"   /* …and the queue a rebuilt witness verification registers its key in */
#include "solver/delivery_compose.h" /* …and the delivery a composing flow carries as its recipe */
#include "solver/pending.h"   /* the session's context, which a flow's JS-valued queues are read through */
#include "solver/pending_index.h"   /* whether a register record was in flight at the zone at the park */
#include "solver/dyn_body.h"  /* …and the program text, which is SHARED and so is counted once, not per flow */
#include "solver/engine.h"    /* the one entry a rebuilt routed delivery goes back through — see the 'm' arm */
#include "core/fetch/reply_source.h"  /* the attacker-server source a parked candidate names */
#include "core/loader/script_type.h"   /* the script types an 'l' record's row takes */
#include "core/timing/hr_time.h"   /* the session start the current time's example is built on — the 'g' record */
#include "core/dom/document_name_index.h"   /* the name index recounted after a resume */
#include "core/dom/node.h"   /* node_of and node_wrap: a wrapper is named by its node */
#include "solver/dom_seal.h"   /* …and the node by the seal's name for it */
#include "solver/source_cut.h" /* a member's read sources and cuts, the 'z' and 't' records */
#include "solver/reply_record.h"   /* the reply records a member's register names, the 'R' records */
#include "solver/act_replay.h"   /* the person's acts a path re-executes, the 'L' and 'A' records */
#include "solver/recipe.h"   /* the digest a re-fire's 'F' record is named by */
#include "solver/reply_bytes.h"   /* …and the store a decoding body's reply is read from, the 'Y' record */
#include "core/crypto/secure_hash.h"   /* …and the digest confirming two bodies' bytes equal, a 'y' record's `=` */
#include "solver/rest_unit.h"   /* the stint a decoding body is driven in */
#include "core/timing/thread_work.h"   /* …as residency work */
#include "check.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"
#include "solver/ram_limit.h"   /* the sizes a refused map growth is read against */
#include "solver/c_alloc.h"     /* …and the allocator footprint the limit is read with */
#include "solver/paged.h"
#include "solver/buckets.h"

/* A decision slot in a park document: an arm character, eight hex digits of its question, eight of its root
   signature. The generation record states it, so a document written at another width is refused whole. */
#define PARK_DEC_SLOT_CHARS 17

/* The census of the frontier as it stood when the open park, or the one this session ended in, began to write. */
static ColdCensus g_park_stood;
static bool g_park_stood_read;

/* A histogram of the stood census, copied for a reader that releases its own; false where the allocator refuses. */
static bool stood_rows(long **rows, int n)
{
    long *own = reclaim_calloc((size_t)n, sizeof *own);

    if (own) memcpy(own, *rows, (size_t)n * sizeof *own);
    *rows = own;
    return own != NULL;
}

static bool cold_stood_census(ColdCensus *out)
{
    bool cursors, ahead;

    *out = g_park_stood;
    cursors = stood_rows(&out->program_cursors, out->program_cursor_n);
    ahead = stood_rows(&out->programs_ahead, out->programs_ahead_n);
    if (cursors && ahead) return true;
    cold_census_release(out);
    return false;
}

static void cold_stood_drop(void)
{
    if (g_park_stood_read) cold_census_release(&g_park_stood);
    g_park_stood_read = false;
}

/* THE WALK IS OVER THE FRONTIER, not over an allocator. Every row below is asked of the component that owns
   that part of a snapshot, because that is the only place the size is known without restating a private
   `sizeof` — and a restated one drifts silently the next time an entry kind is added, which is exactly the
   class of wrong-answer-that-looks-like-a-measurement this exists to avoid. */
bool cold_census(ColdCensus *out)
{
    const Flow *f;
    int i;

    DCHECK(out != NULL, "the snapshot census was asked to fill nothing");
    if (g_park_stood_read && (engine_parking() || engine_frontier_paged())) return cold_stood_census(out);
    memset(out, 0, sizeof *out);

    flow_shares_census_begin();   /* a table or paid list several members share is counted once */
    journal_census(&out->journal_rows, &out->journal_bytes);
    for (i = 0; (f = flow_at(i)) != NULL; i++) {
        long e = 0, b = 0, entries = 0;

        out->flows++;
        for (int k = 0; k < JOURNAL_KINDS; k++) entries += journal_n(&f->journal, (JournalKind)k);
        out->journal_entries += entries;
        if (entries > out->journal_entries_max) out->journal_entries_max = entries;
        if (flow_frame(f)) out->framed++;
        if (flow_blocked(f)) out->blocked++;
        if (f->dispatch_due) {
            out->drives_undispatched++;
            if (flow_frame(f)) out->drives_undispatched_framed++;
        }
        if (f->timers_at_step_end < 0) out->timer_holders_unread++;
        else if (f->timers_at_step_end > 0) {
            if (flow_frame(f)) out->timer_holders_framed++;
            else out->timer_holders_unframed++;
        }
        /* …AND WHICH ARM OF flow_step THIS MEMBER LAST RETURNED THROUGH. Asserted in range rather than
           trusted: the field is written at one place from an enum, so a value outside the list is a cast or a
           corrupted Flow, and indexing on it would then scribble past the histogram inside the census that
           exists to explain the frontier.
           WHICH IS WHY IT IS A `CHECK` AND WAS A `DCHECK`, AND THE REASON IS THE SENTENCE ABOVE IT RATHER THAN
           THE RARITY OF THE STATE. The message already named the consequence — "the index below would write
           outside the census" — and named it for a build the assert is not compiled into: `out->step_units[…]`
           is a WRITE in every build, so a dev-only guard vanishes in exactly the build where the store
           happens. check.h's own header states what that costs here: a WebAssembly store past the end of an
           object does not fault, it lands in whatever the link put after it, so the scribble is silent and the
           field it corrupts belongs to a different question entirely. This is not a wrong number in a
           diagnostic; it is an out-of-bounds write, and there is no build in which proceeding past it is
           better than stopping. */
        CHECK((unsigned)f->step_unit < (unsigned)STEP_UNIT_N,
              "engine: a member carries a step unit that is not one of solver/step_unit.h's arms — the field "
              "is only ever written from that enum at the scheduler's convergence point, so this is a "
              "corrupted Flow and the index below would write outside the census in every build");
        out->step_units[f->step_unit]++;
        /* …AND WHERE IN ITS DOCUMENT THIS MEMBER IS STANDING — see cold.h for why `deepest` and `completed`
           structurally cannot answer this and why the zeroes between the mass and the deepest member are the
           whole of the reading. Asserted in range for the same reason the arm above is: the histogram indexes
           on it, so a cursor outside the sequence would write past the census that exists to explain the
           frontier.
           THE ROW SET GROWS TO THE CURSOR IN HAND rather than being sized before the walk, because there is no
           list to size it from: the extent is the population's own. A member standing past a fixed end is the
           one thing that would silently truncate this back into the maximum `deepest` already is. */
        /* `CHECK`, FOR THE STORE RATHER THAN FOR THE CURSOR, and this one is sharper than the arm above
           because the grow beneath it CANNOT catch a negative: `f->script_i >= out->program_cursor_n` is FALSE
           for every negative cursor, so the realloc is skipped, the histogram is never widened, and
           `program_cursors[f->script_i]` stores BEFORE the allocation the CHECK on that realloc protects. The
           two asserts are therefore not layered — the bounds one is the only thing standing there, and in a
           release build it was standing there compiled out. */
        CHECK(f->script_i >= 0,
              "engine: a member of the frontier stands at a NEGATIVE program cursor — `script_i` is a position "
              "in the flow's own program sequence and is only ever advanced upward from 0, so a value below it "
              "is a corrupted Flow; the grow below tests only the UPPER end, so the histogram store would land "
              "before its own allocation in every build");
        /* …AND THE OTHER END OF ITS RANGE, WHICH IS CLOSED. `dyn_n` is a legal cursor and is what a member
           holds between two programs at the tail (solver/flow.h), so the bound here is `<=` and not `<`;
           anything ABOVE it is the defect flow.c's flow_programs_unstarted_for_document describes, a cursor
           ahead of the slot every append takes, and the row queued next would be written behind it and never
           run. engine.c asserts this at the line that ADVANCES the cursor; this is the same contract read at
           the census, which is where a member that got there some other way is seen. */
        DCHECK(f->script_i <= f->dyn_n,
               "a member of the frontier stands PAST the end of its own program queue — the cursor's range is "
               "closed at `dyn_n` (one past the last row, which is where a member between two programs "
               "stands), so a value above it is ahead of the slot the next append takes and every program "
               "queued onto this flow from here on is written behind the cursor, never compiled and never "
               "counted as unstarted");
        /* …AND WHETHER THIS MEMBER HAS ANY ROW LEFT AT ALL, which the bucket it lands in cannot say: one
           cursor value holds both "inside the program at this index" and "past the last row of this sequence",
           and `dyn_n` is per-flow and crosses no boundary. See cold.h for what turns on the difference. */
        if (f->script_i == f->dyn_n) {
            out->out_of_programs++;
            /* …AND WHICH OF THE THREE THINGS THAT CAN BE HOLDING IT — the partition cold.h declares, in the
               order that makes it one. NEVER STEPPED is asked FIRST because it is not exclusive of the other
               two by anything structural: a member forked out of a parent's live call is born WITH a frame and
               WITHOUT ever having been dispatched, so both arms are true of it and only an order decides which
               row it lands in. The zeroth conjunct wins, because "was never handed the thread" is the stronger
               statement — none of flow_step's conditions was asked of this member at all, so nothing about its
               frame is evidence of anything. Then the frame, which is what flow_step's own `if (!flow_frame(f))`
               tests; then what is left, which is the only population any rung of that ladder can be holding.
               THE IDENTITY IS ASSERTED BELOW THE WALK rather than here, where only one member is in hand. */
            if (f->step_unit == STEP_UNIT_NONE) out->out_of_programs_unrun++;
            else if (flow_frame(f))                  out->out_of_programs_framed++;
            else {
                out->out_of_programs_at_the_ladder++;
                /* …AND WHICH ARM THIS ONE LAST RETURNED THROUGH, which is the only row that says whether a
                   member standing here is one the PICK has not returned to or one a rung ABOVE the orphan
                   seed takes on every round. cold.h carries the two readings and why the count alone cannot
                   choose between them.
                   NO SECOND RANGE GUARD, DELIBERATELY. The `CHECK` at the top of this iteration already
                   established `f->step_unit` is in range and the `step_units` store above already indexed on
                   it — same field, same member, same pass — so a guard here would be an assert whose two
                   sides cannot disagree, which is a non-check that reads as diligence. */
                out->at_the_ladder_units[f->step_unit]++;
            }
        }
        if (f->script_i >= out->program_cursor_n) {
            int want = f->script_i + 1;
            long *grown = realloc(out->program_cursors, (size_t)want * sizeof *grown);
            /* A histogram that stopped short would report every member past its end as standing nowhere, so
               the census is absent instead. */
            if (grown == NULL) { cold_census_release(out); return false; }
            memset(grown + out->program_cursor_n, 0,
                   (size_t)(want - out->program_cursor_n) * sizeof *grown);
            out->program_cursors = grown;
            out->program_cursor_n = want;
        }
        out->program_cursors[f->script_i]++;

        /* …AND HOW MANY ROWS THIS MEMBER STILL HAS AHEAD OF IT, on the same walk and from the same two fields.
           See cold.h for why this is not derivable from the bucket above: that one is `script_i` alone and
           `dyn_n` is per-flow, so the distance to the end of a member's own sequence appears in no other row.
           NO RANGE GUARD OF ITS OWN, DELIBERATELY. The `DCHECK(f->script_i <= f->dyn_n)` above and the
           `CHECK(f->script_i >= 0)` above it establish `0 <= dyn_n - script_i` for this member on this pass —
           same two fields, same member, same iteration — so a guard here would be an assert whose two sides
           cannot disagree, which is a non-check that reads as diligence. What the grow below still owes is the
           UPPER end, exactly as the cursor's does, because the store is what indexes the buffer. */
        {
            int ahead = f->dyn_n - f->script_i;

            if (ahead >= out->programs_ahead_n) {
                int want = ahead + 1;
                long *grown = realloc(out->programs_ahead, (size_t)want * sizeof *grown);
                if (grown == NULL) { cold_census_release(out); return false; }
                memset(grown + out->programs_ahead_n, 0,
                       (size_t)(want - out->programs_ahead_n) * sizeof *grown);
                out->programs_ahead = grown;
                out->programs_ahead_n = want;
            }
            out->programs_ahead[ahead]++;
        }

        /* THE DECISION VECTOR, in BOTH of the two places one flow's can be. A parked flow's lives in its
           suspend blob — which is where a COLD-RESUMED flow's rebuilt chain lives too, so a resumed flow is
           counted exactly like a forked one; the RUNNING flow's is live in decide.c and in no blob at all.
           Counting one and not the other would report the running flow as free. */
        e = b = 0;
        if (f->dec_blob) decide_blob_stats(f->dec_blob, &e, &b);
        else if (f == flow_running()) decide_live_stats(&e, &b);
        out->dec_entries += e;
        out->dec_bytes += b;
        /* THERE IS NO SECOND ROW FOR A BIRTH VECTOR, and the row that used to stand here counted a field no
           caller ever set: `Flow.dec` was the flat from-baseline replay vector, always NULL, so this branch was
           unreachable and the two @COLD numbers it fed are unchanged by its deletion. It is worth saying what
           it WOULD have measured, because that is why the field is gone rather than renamed: it added
           `dec_n` to BOTH totals, i.e. one byte per entry, which is true of a private array and false of the
           shared chain that replaced it. `dec_entries` deliberately counts the whole chain once per flow that
           STANDS on it — the sharing multiplied back out, which is the honest answer to "how many decisions is
           this flow's path", and the pair with `dec_seg_*` below (counted once for the frontier) is exactly
           what says the sharing is real. `dec_bytes` is what the flow itself owns for it: one blob header. */

        cow_delta_head_stats((const CowDelta *)f->delta, &e, &b);
        out->head_entries += e;
        out->head_bytes += b;

        /* The running flow's DOM head is dom_cow's, as its decisions are decide.c's. */
        int dom_n = f->dom_n, dom_cap = f->dom_cap;

        if (f == flow_running()) (void)dom_buf_current(&dom_n, &dom_cap);
        out->dom_head_entries += dom_n;
        out->dom_head_bytes += dom_cow_head_bytes(dom_cap);

        out->job_count += flow_jobs_held(f);
        /* THE REGISTER'S LENGTH AND ITS BYTES — a FOOTPRINT row of this memory walk, not a debt, which is what
           this comment used to call it. `pending_count` is the array's length whatever state its entries are
           in, and the overwhelming majority of them on a document that fetches are entries the host has
           ALREADY ANSWERED and the flow has not yet delivered. cold.h states what that cost a reader and names
           the two functions that answer the debt and the rate instead.
           Its bytes here are its slots; the records it shares with its siblings are counted below the walk. */
        out->pend_count += pending_count(f->pending);
        /* Each row awaiting bytes has its park on the member's register. A written stub's register is in its
           bytes, its live one only the keyed stand-ins, so its rows are bounded by the length the sale recorded;
           an unwritten stub released its rows with its bulk. */
        DCHECKF(f->bulk_released ? engine_flow_rows_awaiting(f) <= (f->sold ? f->sold->track_n : 0)
                                 : engine_flow_rows_unparked(f) == 0,
                "a member (stub %d, written %d) stands on %d rows owed their bytes, %d of them with no park "
                "naming them on a register of %d records — a row and its park are created and retired together, "
                "so this member will wait at that row on a reply nothing asks for",
                f->bulk_released, f->sold != NULL, engine_flow_rows_awaiting(f),
                f->bulk_released ? -1 : engine_flow_rows_unparked(f),
                f->sold ? f->sold->track_n : pending_count(f->pending));
        /* …AND THE DEBT INSIDE THAT LENGTH, IN THE UNIT THE DELIVERY ARM CONSUMES — see cold.h. Asked of the
           register itself for the same reason its bytes are: the predicate that decides what
           flow_deliver_one_reply may take belongs beside the register's other questions and not restated here,
           where the next kind added would silently be counted as deliverable. */
        const int ready = pending_deliverable_count(f->pending);
        out->pend_ready += ready;
        /* …AND THE SAME TWO QUESTIONS IN MEMBERS RATHER THAN IN ENTRIES — the reply-delivery arm's own guard,
           asked through the very predicate that arm is guarded on (solver/flow.h's flow_stack_empty) rather
           than restated here. See cold.h for why `framed` above cannot answer the first of them and why the
           two rows are what separates a debt that is not being drained from a debt that CANNOT be. The second
           read is short-circuited behind the first, so a member with a live frame costs one field test —
           pending_deliverable_count is a walk of its register and this walk is over every member. */
        if (flow_stack_empty(f)) {
            out->stack_empty++;
            if (ready) out->can_deliver++;
        }
        /* THE PROGRAM TEXT IS NOT A PER-FLOW ROW ANY MORE — see the shared block below. What this walk used to
           add here was `strlen` over every row of every flow, which both multiplied the sharing back out and
           made the census itself a pass over every byte of every bundle the frontier holds. */

        out->flow_bytes += (long)sizeof(Flow);
        out->rows_bytes += (long)flow_rows_bytes(f);
        if (f->cand_src) out->misc_bytes += (long)strlen(f->cand_src) + 1;
        if (f->cand_payload) out->misc_bytes += (long)strlen(f->cand_payload) + 1;
        /* THE ROUTED DELIVERIES ARE NOT COUNTED HERE, and the two `strlen` rows that were are gone with the
           two `char *` they measured. The queue is a JS Array of [record, senderOrigin, due, sent] entries now, so its
           bytes are quickjs's and its strings are shared with everything else that names them — the same
           reason the unstarted-operation queue beside it contributes nothing to this walk, and the same rule
           the pending records are counted by (pending_records_bytes).
           THE QUEUED JOBS ARE OFF IT TOO, with the `jobcap * sizeof(FlowJob)` row that used to measure them:
           the queue is a JS Array of records now, so its bytes are quickjs's and its arguments are the same
           values everything else in the heap names. `job_count` above is unchanged and is what the pager
           actually reads. */
    }

    out->pend_bytes = out->pend_count * (long)sizeof(JSValue) + pending_records_bytes();

    /* THE PARTITION HOLDS — asserted here, where the whole population is in hand and one member was not.
       cold.h states the three rows sum to `out_of_programs` and that identity is the entire reason a reader
       may treat them as an answer to "which of the four rungs is holding these members": it says the walk
       classified every one of them and left none over. The arms above are an if/else chain, so the only way
       this can fail is a fourth arm added without a row — which is exactly the edit that would make the
       partition silently a selection. */
    DCHECK(out->out_of_programs_unrun + out->out_of_programs_framed + out->out_of_programs_at_the_ladder
               == out->out_of_programs,
           "the census's out-of-programs breakdown does not sum to the count it partitions — the three rows "
           "are raised on one if/else chain over the same members, so a disagreement means an arm was added "
           "without a row and the breakdown is a SELECTION being read as a partition");

    /* THE SHARED ROWS, ONCE. A frozen segment is referenced by every flow forked below it, so adding it to each
       flow's own total would report the structural sharing as if it did not exist — which is precisely the
       mistake a pager makes when it writes one flow's snapshot without knowing what its siblings already
       wrote. */
    /* THE PROGRAM TEXT, ONCE FOR THE INSTANCE. A body is referenced by every flow whose sequence holds that
       program — the document's own bundle by every timeline of the document — so it belongs here for the same
       reason a frozen segment does. The component keeps the total rather than this walk deriving it, because
       deriving it means walking the rows again and the rows do not know which of them share a buffer. */
    out->dyn_bytes = dyn_body_total_bytes();
    out->dyn_count = dyn_body_live_count();
    /* THE TWO CHAINS THAT ALREADY REPORT THEMSELVES CONTRIBUTE ONLY THEIR BYTES — see cold.h. Their segment
       and entry counts reach the @SWAP line from cow_chain_stats and dom_cow_chain_stats directly, so a second
       copy of them here was a number this walk computed and nothing ever read. */
    out->seg_bytes = cow_chain_bytes();
    out->dom_seg_bytes = dom_cow_chain_bytes();
    concolic_chain_stats(&out->pin_seg_count, &out->pin_seg_entries, &out->pin_seg_bytes);
    decide_chain_stats(&out->dec_seg_count, &out->dec_seg_entries, &out->dec_seg_bytes);

    /* THE CURSOR HISTOGRAM'S ROW SET IS NEVER EMPTY, AND THAT IS A STATEMENT RATHER THAN A COURTESY. An empty
       frontier stands at no cursor at all, so the walk above grew nothing — and an EMPTY OBJECT is what every
       reader of this census refuses BY NAME, because for the fixed-list histogram beside it `{}` can only be
       the composer having stopped listing its rows. Program 0 is a position every document's sequence has and
       every flow starts at, so `{"0":0}` is not a fabricated row: it is the true count of the members standing
       there, and it states "nobody is anywhere" in the same shape a populated frontier states where its
       members are. The alternative — teaching three readers that one histogram's `{}` is legitimate and
       another's is a break — is a second rule they would each have to hold about a shape they cannot tell
       apart from the outside. */
    if (out->program_cursor_n == 0) {
        out->program_cursors = reclaim_calloc(1, sizeof *out->program_cursors);
        if (out->program_cursors == NULL) { cold_census_release(out); return false; }
        out->program_cursor_n = 1;
    }
    DCHECK(out->program_cursors != NULL && out->program_cursor_n > 0,
           "the frontier's program-cursor histogram left this walk with no rows — the block above gives an "
           "empty frontier program 0 precisely so that this cannot happen, so reaching here means the walk "
           "was entered on a record it did not clear");

    /* AND THE REMAINING-ROWS HISTOGRAM'S ROW SET IS NEVER EMPTY EITHER, for the reason directly above and with
       a different row standing in for the empty frontier's answer. Distance 0 is what a member with no rows
       left has, so `{"0":0}` says "nobody is anywhere, and nobody is at the end" in the same shape a populated
       frontier states its distances — and it is the bucket the identity below ties to `out_of_programs`, which
       is 0 on an empty frontier, so the pair agrees there rather than having one half absent. */
    if (out->programs_ahead_n == 0) {
        out->programs_ahead = reclaim_calloc(1, sizeof *out->programs_ahead);
        if (out->programs_ahead == NULL) { cold_census_release(out); return false; }
        out->programs_ahead_n = 1;
    }
    DCHECK(out->programs_ahead != NULL && out->programs_ahead_n > 0,
           "the frontier's remaining-rows histogram left this walk with no rows — the block above gives an "
           "empty frontier distance 0 precisely so that this cannot happen, so reaching here means the walk "
           "was entered on a record it did not clear");
    return true;
}

/* See cold.h. WHAT A CENSUS OWNS is the two population-sized histograms — the cursor one and the
   remaining-rows one — whose extents are the frontier's and so cannot be fixed arrays on the record;
   everything else here is a scalar the walk fills in place. THE SENTENCE SAID "THE ONLY THING" AND NAMED ONE,
   which was true when written and is exactly the shape that goes wrong silently: a second buffer added to the
   walk and not to this line leaks per census rather than failing, so the count is stated here and the
   record's own field pairs are the list.
   WRITTEN TO LEAVE A READABLE RECORD rather than a poisoned one — a released census reads as a walk that
   found nothing, which is what a caller that releases early and then reads has actually got. */
void cold_census_release(ColdCensus *out)
{
    DCHECK(out != NULL, "a snapshot census was released through no record at all — there is nothing to free "
                        "and nothing to leave readable, so the caller is holding a census this did not touch");
    free(out->program_cursors);
    out->program_cursors = NULL;
    out->program_cursor_n = 0;
    free(out->programs_ahead);
    out->programs_ahead = NULL;
    out->programs_ahead_n = 0;
}

/* ─────────────────────────────────────────────────────────────────────────────────────────────────────────
   THE RECIPE — what crosses the tier. See cold.h for what it carries and what it deliberately does not.
 *
 * THE PARK DOCUMENT is one per session, read by the host page by page (main.c's qjs_park_next) and stored as one
 * value under its bundle's key, however many times the engine parks into it: a later park's records land in the
 * same document as the first, or whichever half the host does not store is a set of flows nothing will resume. So
 * the document is appended to, record by record, and nothing that terminates it is ever written into it.
 * It is accumulated in the form its own reader parses, ';'-joined records, so a host stores the bytes it read and
 * hands them back to qjs_begin unchanged. */
/* The document is a sequence of sealed blocks and one open block. A block that fills, and the open block at the
 * end of every park, is sealed: written to the disk tier (engine.h's engine_spill_write) and its bytes reused, or
 * kept resident where the tier refused it, so what the document holds in RAM is one block whatever its length. A
 * record may span blocks: every reader takes the bytes in block order (cold_park_write, cold_park_page), so the
 * document is the same byte string a contiguous form would hold. */
#define PARK_BLOCK_BYTES ((size_t)64 << 10)
typedef struct { uint64_t key; size_t len; char *resident; } ParkSealed;   /* key 0: `resident` holds the bytes */
static ParkSealed *g_park_sealed;
static long g_park_sealed_n, g_park_sealed_cap, g_park_spilled;
/* The block being appended to, PARK_BLOCK_BYTES and a terminator; between parks it is empty and is the page a
   read fills. */
static char *g_park_open;
static size_t g_park_open_len;
static size_t g_park_len;
static long  g_park_recs;
#if APICLIENT_DEV
/* FNV-1a over the bytes in the order park_raw appended them, the contiguous form's own digest, which
   cold_park_write checks the chain against. */
static uint64_t g_park_stream_digest = 0xcbf29ce484222325ull;
static uint64_t park_fnv(uint64_t h, const char *s, size_t n) {
    for (size_t i = 0; i < n; i++) { h ^= (unsigned char)s[i]; h *= 0x100000001b3ull; }
    return h;
}
#endif
/* …AND THE RENDERED TRANSPORT, rebuilt from the records on every ask rather than accumulated beside them. Two
   accumulated copies would be two things to keep in step, and result.c asks twice (once to size its buffer,
   once to fill it) — so this is idempotent by construction: the same records render the same bytes. */

/* The open block, made once per session. Plain malloc, never the reclaim edge: the session's park writes with its
   walk of the registry open.
   Named residual. Not covered: a member write at the RAM floor once no written stub's bytes and no loose frozen
   segment are left to move (engine_park_fund_begin, `_parkUnfunded`, `pagedParkSpent`). Next diff builds: the release,
   inside the park, of a member whose record it has written, which no later write reads. Absence shows as:
   an OOM CHECK inside cold_park with `pagedParkSpent` above zero. */
static char *park_block_new(void)
{
    char *b = malloc(PARK_BLOCK_BYTES + 1);

    CHECK(b != NULL, "the cold tier could not extend its own park document — the record being written would be "
                     "lost with the flow it describes");
    return b;
}

/* Seals the open block: to the disk tier, or resident where the tier refused it. The disk tier allocates nothing
   (engine.h), so a park at the floor seals as it goes. */
static void park_seal(void)
{
    ParkSealed e = { 0, g_park_open_len, NULL };
    EngineSpillPart part = { (const uint8_t *)g_park_open, g_park_open_len };

    if (g_park_open_len == 0) return;
    if (g_park_sealed_n == g_park_sealed_cap) {
        long cap = g_park_sealed_cap ? g_park_sealed_cap * 2 : 64;
        ParkSealed *grown = realloc(g_park_sealed, sizeof *grown * (size_t)cap);

        CHECK(grown != NULL, "the cold tier could not grow its park document's block index");
        g_park_sealed = grown;
        g_park_sealed_cap = cap;
    }
    if (engine_spill_write(&part, 1, &e.key) == 0) {
        g_park_spilled++;
    } else {
        e.key = 0;
        e.resident = g_park_open;
        g_park_open = park_block_new();
    }
    g_park_sealed[g_park_sealed_n++] = e;
    g_park_open_len = 0;
}

/* Set while park_restorable_count runs the writers over a copy of the document's names: no record reaches the
   document. */
static bool g_park_dry;

static void park_raw(const char *s, size_t n)
{
    if (g_park_dry) return;
#if APICLIENT_DEV
    g_park_stream_digest = park_fnv(g_park_stream_digest, s, n);
#endif
    if (!g_park_open) g_park_open = park_block_new();
    while (n) {
        size_t k;
        if (g_park_open_len == PARK_BLOCK_BYTES) park_seal();
        k = PARK_BLOCK_BYTES - g_park_open_len;
        if (k > n) k = n;
        memcpy(g_park_open + g_park_open_len, s, k);
        g_park_open_len += k; g_park_len += k; s += k; n -= k;
    }
}

static void park_str(const char *s) { park_raw(s, strlen(s)); }

/* ONE RECORD BEGINS. The separator is written BEFORE the record rather than after it, so the document never
   carries a trailing byte a later append has to reach back and unwrite — the property the rendered closing
   bracket used to buy, now true of the accumulation itself. */
/* THE DOCUMENT'S TOTAL AGAINST ITS CENSUS — defined beside the counters it reads, declared here because the
   record that opens below is where the two can first disagree. */
static void park_doc_agrees(void);

/* AND THE CENSUS IS ASKED AT EVERY RECORD, BEFORE THE COUNT MOVES, WHICH IS THE ORIGIN EVERY RECORD IN THIS
   FILE PASSES THROUGH: at this instant every record already in the document is finished and counted, so a
   kind written without counting itself cannot survive past the NEXT record instead of surviving to whoever
   reads the census. What this ask cannot see is a document's LAST record, which is why cold_park_flow and
   cold_park ask again at their ends rather than relying on it alone. */
static void park_open_rec(void)
{
    if (g_park_dry) return;
    park_doc_agrees();
    if (g_park_recs++) park_str(";");
}

/* ONE RECORD. The charset is asserted rather than escaped: a record is built from digits, the two arm
   characters and the punctuation below, so nothing in it can need JSON escaping on the way to the transport
   and nothing in it can be the ';' THIS FILE joins records with. An escape path here would be a second encoder
   for text this file produces itself — and the failure it would hide (a record that splits into two on the way
   back) is exactly the one that must never be silent. */
static void park_rec(const char *s)
{
    const char *p;

    for (p = s; *p; p++)
        DCHECK((*p >= '0' && *p <= '9') || *p == ',' || *p == '-' || *p == '+' || *p == '.' ||
               *p == 'e' || *p == 'E' || *p == 'f' || *p == 'g',
               "a park record holds a character the recipe grammar does not have — it would need JSON escaping "
               "on the way out, or (a ';') would split into two records on the way back in");
    park_open_rec();
    park_str(s);
}

/* THE WORLD-NAME GENERATION THIS DOCUMENT IS WRITTEN UNDER — see cold.h, and solver/world.h for what a name
   without one does to a peer that never left memory. Written by whichever park runs FIRST, which is why it is
   here and not in cold_park: a PARTIAL self-park writes a tail while the engine keeps running, and the tail is
   as much of a residue as the whole frontier is. Once per document, and first in it, because cold_resume has
   to install the generation before it rebuilds a flow — a flow rebuilt under the old namespace is exactly the
   collision this record exists to prevent, so the ordering is asserted at both ends. */
static int g_park_gen_written;

/* This session's build (cold.h's cold_set_binary_digest): each digest and whether it was stated. The binary's
   is the process's; the baseline's is the session's seal, forgotten by cold_free with the session's document.
   The writer is the host's record of the binary that parked the residue the next cold_resume reads, consumed
   by that resume. */
static uint64_t g_build_binary, g_build_baseline, g_residue_writer;
static int g_build_binary_stated, g_build_baseline_stated, g_residue_writer_stated;

void cold_set_binary_digest(uint64_t digest)
{
    DCHECK(!g_build_binary_stated || digest == g_build_binary,
           "the engine binary's digest was stated twice with two values — a process runs one binary");
    g_build_binary = digest;
    g_build_binary_stated = 1;
}

void cold_set_residue_writer(uint64_t digest)
{
    DCHECK(!g_residue_writer_stated, "the residue's writer was stated twice before one resume read it");
    g_residue_writer = digest;
    g_residue_writer_stated = 1;
}

void cold_set_baseline_digest(uint64_t digest)
{
    DCHECK(!g_build_baseline_stated, "the pre-boot baseline's digest was stated twice — a process seals one");
    g_build_baseline = digest;
    g_build_baseline_stated = 1;
}

static void park_hex_text(const char *s);   /* defined with its decoder below */
/* A text field of a record. park_unhex refuses an empty one as truncated, so a writer whose text may be empty or
   absent spells that `-` and its reader admits it; asserted at the caller's line, before the document leaves. */
#define DCHECK_PARK_TEXT(s) \
    DCHECK((s) != NULL && *(s) != '\0', "a park record's text field is empty, which its reader refuses — spell the " \
                                        "empty value `-` here and read it back in the record's reader")
#define park_hex(s) do { const char *pt_ = (s); DCHECK_PARK_TEXT(pt_); park_hex_text(pt_); } while (0)
#define park_put_hex(put, arg, s) \
    do { const char *pt_ = (s); DCHECK_PARK_TEXT(pt_); park_put_hex_text((put), (arg), pt_); } while (0)
/* The same for a text that may be absent: `s` NULL is `-`. */
#define park_put_name(put, arg, s) \
    do { const char *pn_ = (s); if (pn_) park_put_hex((put), (arg), pn_); else (put)(",-", 2, (arg)); } while (0)

static void park_gen_rec(void)
{
    char rec[128], bin[24];

    if (g_park_gen_written) return;
    DCHECK(g_park_recs == 0,
           "the generation record is not the first in the park document — every record after it is named under "
           "the generation above it, so a reader that met a flow first would rebuild it in the ended session's "
           "namespace and hand a peer a name it already holds a segment for");
    /* And the spelling every cross-session name in this document is folded in, after a comma, so a later build
       that folds names otherwise refuses the document whole (cold_resume) rather than meeting names no body has. */
    /* And the session start the current time's example is built on (hr_time_wall_now), so a resumed flow
       replays the example its first session computed rather than one from this session's clock. */
    /* And the decision slot's width, so a document whose slots carry fewer columns is refused whole too. */
    /* And the build that wrote it, the binary's digest (`-` when the host stated none) and the baseline's. */
    /* And the last task handle its runtime issued, so a resume raises its own counter past every handle the
       records below name, a queued job's and a tracker's (JS_TaskHandlesPast). */
    /* And the root document's name, in hex: every document name in the records below nests under it, so the
       instance that resumes them is named by it (cold_resume checks the host did so). */
    DCHECK(g_build_baseline_stated, "a park document was written before its session sealed the pre-boot baseline");
    if (g_build_binary_stated) snprintf(bin, sizeof bin, "%llu", (unsigned long long)g_build_binary);
    else snprintf(bin, sizeof bin, "-");
    snprintf(rec, sizeof rec, "g%u,%d,%.0f,%d,%s,%llu,%llu,", world_session(), JS_ORPHAN_LOCATOR_SPELLING,
             hr_time_session_start(), PARK_DEC_SLOT_CHARS, bin, (unsigned long long)g_build_baseline,
             (unsigned long long)JS_LastTaskHandle(JS_GetRuntime(pending_ctx())));
    park_rec(rec);
    park_hex(world_doc_name(world_local_doc()));
    /* THE FLAG GOES UP AFTER THE WRITE, SO IT IS A COUNT AND NOT AN INTENTION. park_doc_agrees reads it as the
       number of 'g' records in this document, and one raised BEFORE park_rec would make that identity false
       for exactly the length of a call that now asserts inside itself. Safe in this order because nothing
       park_rec reaches can re-enter here, and the early return above is what keeps it one. */
    g_park_gen_written = 1;
}

/* TEXT THIS FILE DID NOT COMPOSE CROSSES AS HEX, and it is the one thing in this document whose charset the
   grammar cannot state. Every other field is composed of digits by this file and park_rec asserts exactly
   that. Two kinds reach here and neither has a charset: an @S BREAKOUT, and a ROUTED RECORD with the TABs of
   its own transport fields and a peer's base64 payload in it. A BREAKOUT can contain anything: `';W//` holds
   the ';' this file joins records with, an HTML breakout holds the '"' the transport quotes each record with,
   and a payload that survives a filter may be any byte at all. So the choice is a charset PREDICATE that three
   separate consumers would have to be kept in step with — this grammar, the JSON render, and cold_resume's
   split — or an ENCODING with no predicate in it. Hex has none: two characters per byte, both inside every one of
   those alphabets, and park_unhex is the only thing that ever reads one back. It costs a doubling on two short
   fields, which is the price of never having to be right about a set of bytes again. */
static void park_hex_text(const char *s)
{
    static const char H[] = "0123456789abcdef";
    const unsigned char *p;

    for (p = (const unsigned char *)s; *p; p++) {
        char pair[2];
        pair[0] = H[*p >> 4];
        pair[1] = H[*p & 15];
        park_raw(pair, 2);
    }
}

static int park_hexval(char c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    return -1;   /* including upper case: this file writes lower, so anything else is not our document */
}

/* …AND BACK, as a malloc'd NUL-terminated string the caller owns. It is the decoder's job to refuse a field
   the encoder cannot have produced, because the failure it would otherwise cause is silent: half a breakout is
   a string that injects nothing and reports as a candidate that did not fire. */
static char *park_unhex(const char *p, const char *end)
{
    size_t n = (size_t)(end - p), i;
    char *out;

    CHECK(n > 0 && (n & 1) == 0,
           "a hex field of the park document is empty or has an odd number of digits — it was truncated on the "
           "way out or split on the way back. Half an @S breakout substitutes nothing while still reporting as "
           "a candidate that was tried; half a routed record is a message that decodes to bytes no peer sent");
    out = reclaim_malloc(n / 2 + 1);
    CHECK(out, "the cold tier could not rebuild a parked candidate's text");
    for (i = 0; i < n; i += 2) {
        int hi = park_hexval(p[i]), lo = park_hexval(p[i + 1]);
        CHECK(hi >= 0 && lo >= 0,
               "a hex field of the park document is not lower-case hex — this file wrote it and nothing else "
               "may, so the document did not come from this engine's park");
        out[i / 2] = (char)((hi << 4) | lo);
    }
    out[n / 2] = 0;
    return out;
}

/* A composition park_compose_hex wrote at `[p, end)`, standing at its recipe. */
static DeliveryCompose *park_compose_unhex(const char *p, const char *end)
{
    size_t n = (size_t)(end - p);
    uint8_t *bytes;
    DeliveryCompose *dc;

    CHECK(n > 0 && (n & 1) == 0, "a parked flow's composition is not whole bytes");
    bytes = reclaim_malloc(n / 2);
    CHECK(bytes, "the cold tier could not rebuild a parked flow's composition");
    for (size_t i = 0; i < n; i += 2) {
        int hi = park_hexval(p[i]), lo = park_hexval(p[i + 1]);

        CHECK(hi >= 0 && lo >= 0, "a parked flow's composition is not lower-case hex — this file wrote it and "
                                  "nothing else may");
        bytes[i / 2] = (uint8_t)((hi << 4) | lo);
    }
    dc = delivery_compose_from_recipe(bytes, n / 2);
    free(bytes);
    return dc;
}

/* AN @S CANDIDATE SESSION'S RECIPE. It is an 'f' record — a flow standing on a decision chain, carrying its
   reward — PLUS the four things that make it a candidate rather than an exploration flow: the SOURCE its
   payload replaces, the DELIVERY ROOT those bytes reach the victim by, the PAYLOAD, and the SINK CLASS its
   fire is recorded against. It needs both halves: a candidate is an ordinary member of the one frontier, so it
   can branch and be preempted like anything else, and a record holding only the substitution would resume it
   from the baseline having lost every arm it took.
   THE ROOT IS THE FIELD THIS RECORD WAS MISSING, and it did not degrade — it aborted. A resumed candidate
   opens its sink search through solve_resume_candidate, and a verifying flow does not DETECT, so nothing else
   in the resuming session had a value to read a root off: every emit of that search hit solve.c's
   emit_delivery assert and took the whole @RESULT down with it. In release the same record rendered the
   silence that MEANS "no component carries or transforms these bytes on the way in" over a payload whose
   delivery the ended session knew exactly, and a fire-verified PoC took the NULL with it into the finding.
   IT IS ASKED OF solve.c AND NOT READ OFF THE FLOW, because the root belongs to the SEARCH: it is inherited
   unchanged through every derivation, so one sink's N candidates have one root between them and a copy on each
   Flow would be N owned strings whose only content is that they are equal. The document still writes one per
   record, and that is a different thing — a record is rebuilt alone, so it has to be whole.
   THE PAYLOAD CROSSES AS BYTES, NEVER AS AN INDEX. Today solve.c seeds from fixed literal tables, so a
   candidate's payload is one of a small closed vocabulary and an ordinal into that table would round-trip
   perfectly and be shorter. It is still the wrong record: §@S says the breakout is DERIVED from the real parse
   context, and the day that derivation lands the payload becomes a computed string and every index written by
   an older session names a row that no longer exists — silently, because an index is always a valid index.
   Text costs a hex doubling of a few dozen bytes and is correct in both worlds.
   THE SINK CROSSES AS ITS NAME, because `fire.sink` is a pointer into solve.c's static table and a pointer has
   no identity outside the session that minted it. solve_resume_candidate is what binds the name back to that
   table's own pointer, which is what keeps solve.c's identity compare exact on a resumed flow.
   AND TWO CANDIDATE FIELDS DELIBERATELY DO NOT CROSS, which is a decision and not an omission:
     - `cand_verifying` is not state at all. solve_flow_begin sets it from `cand_src` on EVERY switch-in, so it
       is a restatement of "this flow has a candidate" that the scheduler re-derives before the flow runs an
       opcode. Carrying it would be carrying a duplicate of a field already here.
     - What its own writes said (`cand_eval_owned` and the marks beside it) is the 'u' record's for a same-build
       restore, and a rebuilt candidate re-runs those writes. A fire is never carried either: it is recorded
       where the marker runs, so a rebuilt flow records one only by observing it. */
static void park_compose_hex(const DeliveryCompose *dc);

/* The world's further deliveries (flow_deliveries_text), `-` for none, and a comma: inputs the candidate or the
   verification runs under, so a record without them would resume another world. */
static void park_deliveries(const Flow *f)
{
    char *dl = flow_deliveries_text(f);

    if (dl) park_hex(dl);
    else park_str("-");
    park_str(",");
    free(dl);
}

/* The derived rows a delivery is composed through (concolic_source_chain; consumed), `-` for none, and the
   separator after them: a resume declares them before it installs the delivery (park_chain_declare). */
static void park_chain(char *chain)
{
    if (chain) park_hex(chain);
    else park_str("-");
    park_str(",");
    free(chain);
}

static void park_rec_cand(const Flow *f, long id)
{
    char head[96];
    const char *p;
    const char *root;

    DCHECK(f->cand_src && *f->cand_src && f->cand_payload && *f->cand_payload && f->fire.kind == FIRE_SINK,
           "an @S candidate was parked missing part of its substitution — the source, the payload and the sink "
           "class are one identity, and a record holding two of the three resumes a flow that injects nothing "
           "or cannot say what it fired");
    /* AND THE FOURTH FIELD, which this writer does not hold and asks for — see above for why it lives on the
       search. solve_candidate_root asserts that the search is there and knows its route; this asserts that
       what came back is a field the grammar can carry, so a record short of the whole identity cannot be
       written. */
    root = solve_candidate_root(f);
    DCHECK(root && *root,
           "an @S candidate was parked with no delivery ROOT — the source, the root, the payload and the sink "
           "class are ONE identity, and a record holding three of the four resumes a flow that fires and then "
           "cannot say how the attacker's bytes reach the victim");
    /* THE DISJOINTNESS OF THE THREE IDENTITIES IS NOT ASSERTED HERE ANY MORE — it moved to park_kind_of, which
       is the one place that CHOOSES between them and is therefore the one place asked about every flow rather
       than only about the flows that already reached this writer. */
    /* THE SINK NAME IS THE ONE VARIABLE FIELD LEFT IN THE GRAMMAR'S OWN CHARSET, so it is asserted rather than
       hexed: it comes from solve.c's closed table and stays readable at the one point a human ever looks at
       this document. A ',' in it would move every field after it; a ';' would split the record in two. */
    for (p = fire_target_sink(&f->fire); *p; p++)
        DCHECK((*p >= 'a' && *p <= 'z') || (*p >= 'A' && *p <= 'Z'),
               "a sink class name holds something other than letters — it is a field of the recipe grammar, so "
               "a ',' in it shifts every field after it and a ';' splits the record in two");
    /* THE REWARD FIELD IS THE ONE THE ORDER IS MADE OF — flow_reward, this flow's fork FAMILY's accumulated
       value (solver/flow.h). `f->val` is one member's own ledger and ranks nothing, so parking it would write a
       recipe whose reward is not the quantity the resumed frontier is ordered by. */
    if (id < 0) snprintf(head, sizeof head, "c-,%.17g,", flow_reward(f));
    else        snprintf(head, sizeof head, "c%ld,%.17g,", id, flow_reward(f));
    park_open_rec();
    park_str(head);
    park_str(fire_target_sink(&f->fire));
    park_str(",");
    park_hex(f->cand_src);
    park_str(",");
    /* THE ROOT CROSSES AS HEX FOR park_hex's OWN REASON and not because anybody has looked at what a root
       spells today. It is a source identity like `cand_src` beside it, minted by whichever component declared
       the source, and the grammar's promise is that no field needs a charset predicate three consumers have to
       be kept in step with. Two characters a byte is the price of never being right about a set of bytes. */
    park_hex(root);
    park_str(",");
    /* The request its server answers, `<method>:<url>:<source>` in hex, `-` for none: the search's link is a fact of
       the session that found it, and the replay's request must meet the same answer. Before the rows below, whose
       base the source is where it has any. */
    if (f->cand_serve_url) {
        park_hex(f->cand_serve_method);
        park_str(":");
        park_hex(f->cand_serve_url);
        park_str(":");
        park_hex(f->cand_serve_src);
    } else {
        park_str("-");
    }
    park_str(",");
    park_chain(concolic_source_chain(root, f->cand_gsrc, f->cand_gn));
    {
        char *in = solve_candidate_inputs(f);

        if (in) park_hex(in);
        else park_str("-");
        park_str(",");
        free(in);
    }
    park_deliveries(f);
    /* Its gates (flow_gates_text), `-` for none: fixed at its seed, so the rebuild delivers what the parked path
       delivered whatever its search learned since. */
    {
        char *gt = flow_gates_text(f);

        if (gt) park_hex(gt);
        else park_str("-");
        park_str(",");
        free(gt);
    }
    /* Its lead in decimal and its co-sources (flow_cosources_text), `-` for none, fixed at its seed as its gates
       are. */
    {
        char lead[24], *ct = flow_cosources_text(f);

        snprintf(lead, sizeof lead, "%d,", f->cand_lead);
        park_str(lead);
        if (ct) park_hex(ct);
        else park_str("-");
        park_str(",");
        free(ct);
    }
    /* Its head (`-` for none), fixed as its gates are, and the composition it still composes first
       (park_compose_hex), whose values join its head and gates once composed. */
    if (f->cand_head) park_hex(f->cand_head);
    else park_str("-");
    park_str(",");
    park_compose_hex(f->compose);
    park_str(",");
    /* The write its route ends at (flow.h's FlowCandWrite), `<frames>:<path>:<route>:<end>`. */
    {
        char at[96];

        snprintf(at, sizeof at, "%d:%016llx:%d:%u,", f->cand_write.frames, (unsigned long long)f->cand_write.path,
                 f->cand_write.route, (unsigned)f->cand_write.end);
        park_str(at);
    }
    /* The re-fire the candidate is a member of (Flow.cand_refire) by its recipe digest and marker, `-` for none:
       both are hex and decimal digits, so the field needs no hex of its own. */
    if (f->cand_refire) {
        const char *digest, *marker;

        solve_refire_name(f->cand_refire, &digest, &marker);
        park_str(digest);
        park_str(marker);
    } else {
        park_str("-");
    }
    park_str(",");
    /* THE PAYLOAD IS LAST AND STAYS LAST. The 'c' arm reads it to the record's `end` and not to a separator,
       which is what makes it the field a new one goes BEFORE: appended after, its hex would be read as the
       payload's own and every resumed candidate would inject a string no session ever built. */
    park_hex(f->cand_payload);
}

/* A witness verification (solver/witness_verify.h): `v<seg>,<reward>,<hex src>,<hex key>,<hex head>|-,<hex
   further sources>,<hex rows>|-,<hex composition>|-,<hex payload>`. Its substitution crosses as bytes for
   park_rec_cand's reason, its key as hex because it is length-prefixed text holding a page's path, its URL head (`-` for none)
   and its further sources (witness_verify_gates_text) because the facets and the delivery they were composed from
   belong to the flow that queued it, and the payload stays last for the same reason it does there. A flow still
   composing its delivery writes its composition's recipe (delivery_compose_recipe) and no head and no
   payload, its further sources' heads empty: the rebuild composes again from it, below its recorded coordinate
   uncharged. It carries no sink and no root: it is no search's, and the delivery root is the source itself.
   Named residual. Not covered: the recipe holds the page's programs compiled, so a build whose program format
   differs refuses it (lre_check_bytecode). Next diff builds: each program member as the pattern and flags the page
   compiled, compiled again at the rebuild. Absence shows as: a cold resume across builds aborting at a recorded
   composition's program check. */
static void park_hex_bytes(const uint8_t *b, size_t n);

/* A composing flow's delivery (Flow `compose`) as its recipe in hex, `-` for none: the rebuild composes again from
   it (delivery_compose_from_recipe), below its recorded coordinate uncharged. */
static void park_compose_hex(const DeliveryCompose *dc)
{
    uint8_t *b = NULL;
    size_t n = 0;

    if (!dc) { park_str("-"); return; }
    delivery_compose_recipe(dc, &b, &n);
    park_hex_bytes(b, n);
    free(b);
}

static void park_rec_vfy(const Flow *f, long id)
{
    char head[96];

    DCHECK(f->cand_src && *f->cand_src && f->fire.kind == FIRE_REQUEST &&
               (f->compose ? f->cand_payload == NULL : f->cand_payload && *f->cand_payload),
           "a witness verification was parked missing its substitution or its key, or with neither a payload nor "
           "a composition of one");
    if (id < 0) snprintf(head, sizeof head, "v-,%.17g,", flow_reward(f));
    else        snprintf(head, sizeof head, "v%ld,%.17g,", id, flow_reward(f));
    park_open_rec();
    park_str(head);
    park_hex(f->cand_src);
    park_str(",");
    park_hex(fire_target_key(&f->fire));
    park_str(",");
    {
        const char *vh = f->compose ? NULL : witness_verify_head(fire_target_key(&f->fire));

        if (vh) park_hex(vh);
        else park_str("-");
    }
    park_str(",");
    {
        char *gt = witness_verify_gates_text(fire_target_key(&f->fire));

        park_hex(gt);
        free(gt);
    }
    park_str(",");
    park_chain(witness_verify_chain(fire_target_key(&f->fire), f->cand_src));
    park_compose_hex(f->compose);
    park_str(",");
    park_deliveries(f);
    if (f->cand_payload) park_hex(f->cand_payload);
}

/* A FOREIGN WORLD'S SEGMENT — the one record in this document that names nothing of this frontier. See cold.h
   for the grammar and solver/world.h for why a VECTOR is the whole of such a segment's recipe. It is written
   like park_rec_cand's text fields and not through park_rec: a world vector holds the colons and commas
   world_serialize writes and whatever the host called the root document, so it crosses as hex rather than as a
   fifth charset this grammar has to be kept in step with. */
static void park_rec_world(const char *vector)
{
    DCHECK(vector != NULL && *vector,
           "a foreign segment was written to the park document with no vector — the vector IS the segment's "
           "recipe, so a record without one names a peer timeline the resume cannot rebuild");
    park_open_rec();
    park_str("w");
    park_hex(vector);
}

/* A driven orphan's function: the one thing about such a flow a decision vector cannot reproduce, written right
 * after the 'f' or 'c' record of the flow it belongs to and bound to it by position, as an unmade delivery is. It
 * is a field and not a record kind because being a drive is a fact about an exploration flow or a candidate
 * session, which a drive inside a candidate session is both of ('c' then 'o').
 *
 * The locator is JS_OrphanHash: the script's content and the body's position in it, stable across sessions
 * because the same bytes compile the same way (a heap reference or a take's index is not). The position keeps
 * it one member's name where a minified bundle repeats a body's text.
 *
 * Grammar: sixteen lower-case hex digits, fixed width so a reader refuses a short name, written outside
 * park_rec, whose charset has no 'a' to 'd'; then ',' and the member's document name (world_doc_name of flow.h's
 * `orphan_chain_doc`) in lower-case hex, as an 'l' record names a program's document, inside the same record. */
/* A locator's spelling: sixteen lower-case hex digits, most significant first, NUL-terminated. */
static void park_orphan_hex(uint64_t hash, char out[17])
{
    static const char H[] = "0123456789abcdef";
    int d;

    for (d = 0; d < 16; d++) out[d] = H[(hash >> (60 - 4 * d)) & 15u];
    out[16] = 0;
}

/* WHAT THIS SESSION'S PARK DOCUMENT HOLDS, PER KIND — see cold.h for why a total cannot answer the question a
   reader of a round trip is actually asking. Counted at the WRITE, so it cannot disagree with the records. */
static ColdParked g_parked_census;

/* The path's counters (flow.h's FlowPathCounters), one 'k' record written immediately after the flow's own record
   and bound to it by position as 'o' is: every counter in FLOW_PATH_COUNTERS' order, unsigned decimal. A rebuilt
   flow replays its path from the baseline and re-derives them, so the reader hands them to flow_resume_arm as the
   point the replay's stand series is compared against, never as the flow's own counters. */
static const FlowPathCounters *park_reached(const Flow *f);
static void park_rec_counters(const Flow *f)
{
    const FlowPathCounters *pc = park_reached(f);
    char rec[32];
    int first = 1;

    park_open_rec();
    park_str("k");
#define PARK_COUNTER_WRITE(type, name)                                                       \
    snprintf(rec, sizeof rec, "%s%llu", first ? "" : ",", (unsigned long long)(uint64_t)pc->name); \
    park_str(rec);                                                                           \
    first = 0;
    FLOW_PATH_COUNTERS(PARK_COUNTER_WRITE)
#undef PARK_COUNTER_WRITE
    g_parked_census.counters++;
}

/* The record's scalars (flow.h's FLOW_RECORD_SCALARS), one 'u' record immediately after the 'k' record and bound to
   the same flow by position: every field in that list's order, signed decimal. The reader refuses a value outside
   the field's bounds, writes the values again and compares them with the record's bytes. */
#define PARK_SCALAR_N (0 FLOW_RECORD_SCALARS(PARK_SCALAR_ONE))
#define PARK_SCALAR_ONE(type, name, lo, hi) + 1
static void park_scalars_text(const int64_t *v, char *buf, size_t cap)
{
    size_t w = 0;

    for (int i = 0; i < PARK_SCALAR_N; i++) {
        int n = snprintf(buf + w, cap - w, "%s%lld", i ? "," : "", (long long)v[i]);

        CHECK(n > 0 && (size_t)n < cap - w, "cold: a flow record's scalars outgrew their text");
        w += (size_t)n;
    }
}
static void park_rec_scalars(const Flow *f)
{
    int64_t v[PARK_SCALAR_N];
    char rec[24 * PARK_SCALAR_N + 2];
    int i = 0;

#define PARK_SCALAR_WRITE(type, name, lo, hi)                                                                  \
    DCHECKF((int64_t)f->name >= (int64_t)(lo) && (int64_t)f->name <= (int64_t)(hi),                            \
            "a member's `" #name "` holds %lld, outside the bounds FLOW_RECORD_SCALARS states for it",         \
            (long long)(int64_t)f->name);                                                                      \
    v[i++] = (int64_t)f->name;
    FLOW_RECORD_SCALARS(PARK_SCALAR_WRITE)
#undef PARK_SCALAR_WRITE
    rec[0] = 'u';
    park_scalars_text(v, rec + 1, sizeof rec - 1);
    park_open_rec();
    park_str(rec);
    g_parked_census.scalars++;
}

/* The re-fires this document holds an 'F' record for, by Flow.cand_refire. */
static unsigned char *g_park_refires;
static int g_park_refires_n;

/* A re-fire a member's 'c' record names, once per document (cold.h's 'F'): `F<marker>,<leaner>,<hex recipe text>`,
   `leaner` 1 or 0 (solve_refire_leaner). */
static void park_rec_refire(int refire)
{
    const char *digest, *marker;
    char *text;
    size_t len;

    if (refire <= g_park_refires_n && g_park_refires[refire - 1]) return;
    if (refire > g_park_refires_n) {
        g_park_refires = realloc(g_park_refires, (size_t)refire);
        CHECK(g_park_refires != NULL, "cold: OOM noting a park document's re-fires");
        memset(g_park_refires + g_park_refires_n, 0, (size_t)(refire - g_park_refires_n));
        g_park_refires_n = refire;
    }
    solve_refire_name(refire, &digest, &marker);
    text = solve_refire_text(refire, &len);
    DCHECK(strlen(text) == len, "a recipe's text holds a NUL, which its grammar refuses and park_hex would cut at");
    park_open_rec();
    park_str("F");
    park_str(marker);
    park_str(solve_refire_leaner(refire) ? ",1," : ",0,");
    park_hex(text);
    free(text);
    g_park_refires[refire - 1] = 1;
    g_parked_census.refires++;
}

/* The member's decision state beyond its chain (decide.h's decide_blob_state), one 'x' record after its 'u' when it
   holds a blob: `x<cursor>,<mint history>,<mints>,<owed>`, then each owed arrival slot. The chain is the 's'
   records' and the flow record's ordinal. */
static void park_decision_text(int cur, uint64_t h, int mints, const int *owed, int n, char *buf, size_t cap)
{
    size_t w = (size_t)snprintf(buf, cap, "x%d,%016llx,%d,%d", cur, (unsigned long long)h, mints, n);

    for (int i = 0; i < n && w < cap; i++) w += (size_t)snprintf(buf + w, cap - w, ",%d", owed[i]);
    CHECK(w < cap, "cold: a member's decision state outgrew its text");
}
static size_t park_decision_cap(int n) { return 64 + 12 * (size_t)n; }
static void park_rec_decision(const Flow *f)
{
    int cur, mints, n;
    uint64_t h;
    const int *owed;
    char *rec;

    /* A recipe's answers are not in it: they are the recipe's 'F' record's, and a re-fire member is a candidate,
       which always replays (its gap `record candidate`), so its met record is reset at the rebuild. */
    DCHECK(!decide_blob_answers(f->dec_blob) || (f->cand_refire && f->cand_src),
           "a decision state answering a recipe was parked for a flow that is no re-fire's candidate — its "
           "answers are written nowhere, and a restore would resume it without them");
    decide_blob_state(f->dec_blob, &cur, &h, &mints, &owed, &n);
    rec = malloc(park_decision_cap(n));
    CHECK(rec != NULL, "cold: OOM writing a member's decision state");
    park_decision_text(cur, h, mints, owed, n, rec, park_decision_cap(n));
    park_open_rec();
    park_str(rec);
    free(rec);
    g_parked_census.decisions++;
}

/* The assumed application state and environment arms the path rests on (flow.h's `assumed_slots` and `env_slots`), one
   'a' record after the flow's 'u' record when it holds any: `a<slots>,<envs>`, then each slot and each environment
   slot as `<slot>,<hex name>`, ascending. The writer and the reader's comparison render through one function, so the
   two cannot spell it differently. */
typedef void (*ParkPut)(const char *s, size_t n, void *arg);
typedef struct { char *b; size_t n, cap; } ParkBuf;
static void park_put_buf(const char *s, size_t n, void *arg)
{
    ParkBuf *w = arg;

    if (w->n + n + 1 > w->cap) {
        w->cap = (w->n + n + 1) * 2;
        w->b = realloc(w->b, w->cap);
        CHECK(w->b != NULL, "cold: OOM rendering a park record");
    }
    memcpy(w->b + w->n, s, n);
    w->n += n;
    w->b[w->n] = 0;
}
static void park_put_doc(const char *s, size_t n, void *arg) { (void)arg; park_raw(s, n); }
static void park_put_num(ParkPut put, void *arg, long long v)
{
    char b[24];
    int n = snprintf(b, sizeof b, ",%lld", v);

    put(b, (size_t)n, arg);
}
static void park_put_hex_text(ParkPut put, void *arg, const char *s)
{
    static const char H[] = "0123456789abcdef";

    put(",", 1, arg);
    for (const unsigned char *c = (const unsigned char *)s; *c; c++) {
        char pair[2] = { H[*c >> 4], H[*c & 15] };
        put(pair, 2, arg);
    }
}
static void park_assumed_render(ParkPut put, void *arg, int ns, const int *sl, const char *const *sn, int ne,
                                const int *el, const char *const *en)
{
    char head[48];
    int n = snprintf(head, sizeof head, "a%d,%d", ns, ne);

    put(head, (size_t)n, arg);
    for (int i = 0; i < ns; i++) { park_put_num(put, arg, sl[i]); park_put_hex(put, arg, sn[i]); }
    for (int i = 0; i < ne; i++) { park_put_num(put, arg, el[i]); park_put_hex(put, arg, en[i]); }
}
static void park_rec_assumed(const Flow *f)
{
    for (int i = 0; i < f->assumed_slots_n; i++)
        DCHECK(f->assumed_slot_names[i] && *f->assumed_slot_names[i] && f->assumed_slots[i] >= 0 &&
                   (i == 0 || f->assumed_slots[i] > f->assumed_slots[i - 1]),
               "an assumed slot has no name, or the slots are not ascending");
    for (int i = 0; i < f->env_slots_n; i++)
        DCHECK(f->env_slot_names[i] && *f->env_slot_names[i] && f->env_slots[i] >= 0 &&
                   (i == 0 || f->env_slots[i] > f->env_slots[i - 1]),
               "an environment slot has no name, or the slots are not ascending");
    park_open_rec();
    park_assumed_render(park_put_doc, NULL, f->assumed_slots_n, f->assumed_slots, f->assumed_slot_names,
                        f->env_slots_n, f->env_slots, f->env_slot_names);
    g_parked_census.assumed++;
}

/* One 'o' record per member of `f`'s chain of drives, oldest first, which is the order a resumed claimant builds
   their calls in: `o<locator>,<r or t><, or +><document name hex>,<act hex, or - for none>` (flow.h's
   `orphan_chain`, `orphan_seat_n`, `orphan_again`, `orphan_chain_doc`, `orphan_acts`), `r` for a member a seat
   opened, which a route handed the recording, `t` for one a take minted, and `+` for a listener's later event. A replay reads the act from the body it is handed; a restore keeps it. */
static void park_rec_orphan(const Flow *f)
{
    char rec[17];
    int k;

    DCHECK(f->orphan && f->orphan_chain_n > 0,
           "the cold tier was asked to name the functions of a flow that is not a driven orphan, or of a drive "
           "with no chain — the record would tell a later session to call something this flow never called");
    for (k = 0; k < f->orphan_chain_n; k++) {
        /* THE LOCATOR EXISTS, asserted where it is written: sixteen zeros is a valid name for no body. */
        DCHECK(f->orphan_chain[k] != 0,
               "a driven orphan was parked with a chain member naming no body — the resumed drive would wait for "
               "a function that is never handed to it");
        park_orphan_hex(f->orphan_chain[k], rec);
        park_open_rec();
        park_str("o");
        park_str(rec);
        park_str(k < f->orphan_seat_n ? ",r" : ",t");
        park_str(f->orphan_again[k] ? "+" : ",");
        park_hex(world_doc_name(f->orphan_chain_doc[k]));   /* the document the member's body belongs to */
        park_str(",");
        if (f->orphan_acts[k]) park_hex(f->orphan_acts[k]);   /* the act that calls it, which a restore keeps */
        else park_str("-");
        g_parked_census.orphans++;   /* per record, since the next record's open checks the census */
    }
}


/* An unmade routed delivery: one record per [record, senderOrigin, due, sent] entry still on the flow's queue, written
   immediately AFTER the 'f' or 'c' record of the flow that holds it and belonging to it. A message a peer sent
   is the one work item on this frontier that NO REPLAY can re-derive: the asking side of a host request
   re-issues it and a reaction is re-enqueued by the code that queued it, but nothing in the receiving document
   re-sends someone else's message. So it crosses as what it is — the record and the origin as TEXT, which is
   exactly what the refusal this replaces named as the way out, and the due point as a decimal.
   BOUND BY POSITION AND NOT BY AN ORDINAL, unlike the segments: a segment is SHARED (a base is named by every
   chain above it) and so needs a name, while a delivery belongs to exactly one flow and is written with it.
   The reader binds each to the flow it last rebuilt and refuses an 'm' that has no flow before it, which is
   the whole of what the binding can get wrong.
   ORDER IS THE QUEUE'S ORDER, because it is the order the page must observe (HTML §9.3.3 "Posting messages"
   queues each post on the posted message task source, which §8.1.7.1 "Definitions" serializes) — so the
   records are written front-first and the reader appends in the order it reads them.
   BOTH FIELDS CROSS AS HEX for park_hex's own reason: a routed record holds the TABs of its own transport
   fields and a base64 payload, and a serialized origin is whatever origin_serialize wrote — neither is a
   charset this grammar can state, and a ';' in either would split the record in two on the way back. */
/* Which sending timeline a receiving one is in: one record per [vector, taken, arm, at] row of the flow's
   commitment record (solver/flow.h), written immediately AFTER the 'f' or 'c' record of the flow it belongs to
   and bound to it by POSITION, exactly as the orphan locator and the unmade delivery are.
   IT IS NOT DERIVABLE FROM THE 'm' RECORDS BESIDE IT and that is the whole reason it crosses. Those are the
   messages this timeline has NOT yet delivered; a commitment is a message it already DID (or an arm of a
   branch it foreclosed), and both are gone from the queue. A resumed flow rebuilt without them starts as a
   receiver that has committed to nothing, so the first pair of contradictory arms it is handed is delivered in
   sequence — which is the state the delivery-time fork exists to make impossible, re-created by the park.
   THE VECTOR CROSSES AS HEX for park_hex's reason: a world vector holds the colons and commas world_serialize
   writes and whatever the host called the root document, none of which this grammar states. The FLAG is one
   digit and needs no encoding, and it is written rather than inferred because the two kinds refuse different
   things — a record whose flag was dropped would be read as whichever kind the first test asked for.
   …AND THE MINTING MECHANISM IS THE THIRD FIELD, BY THE SAME SENTENCE ONE LEVEL UP. Both kinds refuse by
   DEFERRING to a flow on the other side of the branch the row names, and whether such a flow exists is a fact
   about the mechanism that pushed the row rather than about the vector (flow.h's FlowCommitArm). A resumed
   row that lost it would be read as FLOW_COMMIT_ARM_NONE — the member that ABORTS — so the distinction is
   carried rather than defaulted, which is also why a two-field 'r' is refused by NAME on the way back in.
   It is one digit for the FLAG's reason, and asserted to be one here: the reader splits on commas, so a
   member that needed two characters would come back as a value this vocabulary has no member for. The row's
   point follows as a decimal, the sender's clock the relation reads (world.h's world_vec_relate). */
static void park_rec_commit(const char *vector, int taken, FlowCommitArm arm, int64_t at)
{
    DCHECK(vector != NULL && *vector,
           "a receiving timeline's commitment was written to the park document with no world vector — the "
           "vector IS the commitment, so a record without one constrains nothing on the way back in");
    DCHECK(taken == 0 || taken == 1,
           "a receiving timeline's commitment was written with neither RECEIVED nor FORECLOSED — the two are "
           "the whole vocabulary and a third value would come back as one of them");
    DCHECK((int)arm >= 0 && (int)arm <= 9,
           "a receiving timeline's commitment was written with a minting mechanism that is not one digit — "
           "this field is read back by splitting on commas, so a wider value comes back as a number "
           "FlowCommitArm has no member for, or splits the record. The vocabulary is flow.h's and its width "
           "is this grammar's, so a member past nine is a grammar change and not a new constant");
    park_open_rec();
    park_str("r");
    park_hex(vector);
    park_str(taken ? ",1" : ",0");
    {
        char f[3];
        f[0] = ','; f[1] = (char)('0' + (int)arm); f[2] = '\0';
        park_str(f);
    }
    {
        char p[24];

        snprintf(p, sizeof p, ",%lld", (long long)at);
        park_str(p);
    }
}

static void park_rec_deliver(const char *record, const char *sender_origin, FlowArrival at)
{
    char at_s[96];

    DCHECK(record != NULL && *record && sender_origin != NULL && *sender_origin,
           "a routed delivery was written to the park document missing its record or the sender ORIGIN the "
           "trusted zone stamped — the origin is the one field every `event.origin` check in every bundle is "
           "written against, and this zone may not invent one on the way back in");
    park_open_rec();
    park_str("m");
    park_hex(record);
    park_str(",");
    park_hex(sender_origin);
    DCHECKF(at.sent >= 0, "a routed delivery was written to the park document at sender point %lld — the edge "
                          "refused a negative clock, and the queue carries the point it accepted", (long long)at.sent);
    snprintf(at_s, sizeof at_s, ",%lld,%lld,%lld,%d", (long long)at.due, (long long)at.sent, (long long)at.came,
             at.came_slot);
    park_str(at_s);
}

/* THE SEGMENT ORDINALS — the cross-tier NAME of a frozen decision segment, valid only inside one park document
   (which is the whole of what has to agree about it). The name lives ON THE SEGMENT (decide.h's
   decide_seg_park_id), and the only thing kept here is which ordinal comes next.
   IT USED TO BE A POINTER-KEYED HASH INDEX HERE, and that is a table this file must not own once the park can
   run more than once in a session: a partial park RELEASES the tail it just wrote, so a segment nothing stands
   on is freed between two parks and the allocator may hand its address back for a segment on an entirely
   different path. The index would answer the new one with the dead one's ordinal — every flow standing on it
   resuming onto a path nothing ever took, with no crash anywhere to say so. An identity that dies with the
   thing it identifies cannot be re-used, so the fifty lines of open addressing are gone rather than guarded. */
static long g_park_segs;   /* the next ordinal — dense and ascending across the WHOLE document */

void cold_parked(ColdParked *out)
{
    DCHECK(out != NULL, "the cold tier was asked to report a park into nothing");
    *out = g_parked_census;
}

/* THE TOTAL AND ITS PARTS ARE ONE NUMBER READ TWO WAYS — cold_park_records() is one 'g' plus every kind the
   census counts, which is cold.h's own sentence about where the generation lives, asserted instead of said.
   EIGHT KINDS, EIGHT COUNTERS, ONE TOTAL, and the total moves at park_open_rec whatever a writer forgets: the
   eight summands here are the eight park_open_rec callers in this file, so a ninth added without a row is
   caught by the next record rather than by a reader noticing the numbers look small.
   WHAT IT IS FOR IS NOT TIDINESS. Nothing counted an 'r' or an 'm', so a census of this residue could be
   STATED — by hand, by a summary, by a recollection — and no instrument here could contradict it. That is
   §a-count-that-cannot-be-true with the parts already counted and the sum asserted nowhere, and the RESUMED
   half has had exactly this assertion since it had counters at all (cold_resume's `flows + cands +
   cands_withdrawn == flows`, whose own comment says it exists so that "an arm added to the grammar without a
   counter is caught here"). The writing half did not.
   A DCHECK AND NOT A CHECK, and the release arm is what decides it rather than the taxonomy alone. This is the
   engine's arithmetic about its OWN writing — §Offensive-programming's first category — and the records are
   accumulated by park_str independently of these counters, so a disagreement MISREPORTS the residue and does
   not corrupt it: the document still holds every record and cold_resume still reads them. A CHECK would abort
   the park at the one moment the cold tier exists for, losing a whole suspended frontier over a reporting
   discrepancy, which is strictly worse than storing a correct document under a wrong description.
   FORMATTED, BECAUSE THE ADDRESS IS PART OF THE ASSERT: this is a helper with eight record writers above it
   and §AN-ASSERT-THAT-NAMES-A-REMEDY would otherwise stamp one line for all of them. The eight numbers are
   what localize it — the kind whose counter is short is the one whose row does not account for the gap. */
static void park_doc_agrees(void)
{
    long gen = g_park_gen_written ? 1 : 0;
    long sum = gen + g_parked_census.segs + g_parked_census.flows + g_parked_census.cands +
               g_parked_census.worlds + g_parked_census.orphans + g_parked_census.commits +
               g_parked_census.delivers + g_parked_census.counters + g_parked_census.born +
               g_parked_census.heapsegs + g_parked_census.heads + g_parked_census.scripts +
               g_parked_census.pinsegs + g_parked_census.pinblobs + g_parked_census.registers +
               g_parked_census.scalars + g_parked_census.assumed + g_parked_census.program_bodies +
               g_parked_census.cuts + g_parked_census.program_rows + g_parked_census.sources +
               g_parked_census.gapsets + g_parked_census.decisions + g_parked_census.paid +
               g_parked_census.replies + g_parked_census.chains + g_parked_census.trails +
               g_parked_census.trail_rows +
               g_parked_census.performed + g_parked_census.joins + g_parked_census.declines +
               g_parked_census.dom_blocks + g_parked_census.blobs + g_parked_census.refires + g_parked_census.acts;

    DCHECKF(g_park_recs == sum,
            "the park document holds %ld record(s) and its census accounts for %ld — g %ld, s %ld, f %ld, "
            "c %ld, w %ld, o %ld, r %ld, m %ld, k %ld, b %ld, h %ld, p %ld, j %ld, q %ld, n %ld, e %ld, u %ld, "
            "a %ld, y %ld, z %ld, l %ld, t %ld, i %ld, x %ld, P %ld, R %ld, W %ld, T %ld, V %ld, M %ld, J+Q %ld, D %ld, N %ld, "
            "B %ld, F %ld, L+A %ld. A record kind was written without counting itself, so every host "
            "that asks what this residue carries is told a kind that ran did not, and a census nobody can check "
            "is a census anybody can state",
            g_park_recs, sum, gen, g_parked_census.segs, g_parked_census.flows, g_parked_census.cands,
            g_parked_census.worlds, g_parked_census.orphans, g_parked_census.commits,
            g_parked_census.delivers, g_parked_census.counters, g_parked_census.born, g_parked_census.heapsegs,
            g_parked_census.heads, g_parked_census.scripts, g_parked_census.pinsegs, g_parked_census.pinblobs,
            g_parked_census.registers, g_parked_census.scalars, g_parked_census.assumed,
            g_parked_census.program_bodies, g_parked_census.cuts, g_parked_census.program_rows,
            g_parked_census.sources, g_parked_census.gapsets, g_parked_census.decisions, g_parked_census.paid,
            g_parked_census.replies, g_parked_census.chains, g_parked_census.trails, g_parked_census.trail_rows, g_parked_census.performed,
            g_parked_census.joins, g_parked_census.declines, g_parked_census.dom_blocks, g_parked_census.blobs,
            g_parked_census.refires, g_parked_census.acts);
}

/* EMIT `seg` AND EVERY UNEMITTED SEGMENT BELOW IT, base first, and answer its ordinal. Iterative and not
   recursive for the reason every other walk of these chains is: the chain's depth is the fork depth, an
   unknown-length walk makes that as deep as the walk is long, and the C stack cannot be parked. */
static const void **g_walk; static long g_walk_n, g_walk_cap;

/* Each written segment's decision vector from the root through its last slot, hashed, by park ordinal: the hash of
   the vector its base ends carried over its own slots, so equal vectors hash equal however their segments split
   them and a segment costs its own slots, never its depth. */
#define PARK_PATH_EMPTY 1469598103934665603ull
PAGED_DEFINE(ParkPathHashes, uint64_t)
static ParkPathHashes g_park_paths = { PAGED_INIT(uint64_t, reclaim_calloc) };

static uint64_t park_path_step(uint64_t h, signed char arm, uint32_t key, uint32_t root)
{
    h ^= (uint64_t)key << 32 | root;
    h *= 0xbf58476d1ce4e5b9ull;
    h ^= h >> 29 ^ (uint64_t)(uint8_t)arm;
    return h * 1099511628211ull;
}

static long park_emit_chain(const void *seg)
{
    const void *s;
    long id = decide_seg_park_id(seg);

    if (id >= 0) return id;                     /* a sibling already wrote this prefix — that IS the sharing */
    g_walk_n = 0;
    for (s = seg; s && decide_seg_park_id(s) < 0; s = decide_seg_base(s)) {
        if (g_walk_n >= g_walk_cap) {
            g_walk_cap = g_walk_cap ? g_walk_cap * 2 : 64;
            g_walk = realloc(g_walk, (size_t)g_walk_cap * sizeof *g_walk);
            CHECK(g_walk, "the cold tier could not grow its chain walk — the park would write a segment whose "
                          "base it never wrote");
        }
        g_walk[g_walk_n++] = s;
    }
    while (g_walk_n) {                          /* pop deepest-first: a base is always written before its user */
        const void *cur = g_walk[--g_walk_n];
        const void *base = decide_seg_base(cur);
        const signed char *arms;
        const uint32_t *keys = decide_seg_keys(cur), *roots = decide_seg_roots(cur);
        int n = decide_seg_arms(cur, &arms), k;
        long bid = base ? decide_seg_park_id(base) : -1;
        uint64_t path = PARK_PATH_EMPTY;
        char head[64];

        DCHECK(!base || bid >= 0,
               "a decision segment is being written before the one it stands on — the rebuild is a single "
               "forward pass, so a base that has no ordinal yet is a chain this walk descended wrongly");
        if (base) path = *ParkPathHashes_at(&g_park_paths, (size_t)bid);
        snprintf(head, sizeof head, "s%ld,", g_park_segs);
        park_open_rec();
        park_str(head);
        if (bid < 0) park_str("-");
        else { char b[32]; snprintf(b, sizeof b, "%ld", bid); park_str(b); }
        park_str(",");
        /* A SLOT IS PARK_DEC_SLOT_CHARS CHARACTERS: the arm, the eight lower-case hex digits of the question it
           answers, then eight of its subject's root signature (decide.h's decide_seg_roots). Fixed-width and
           separator-free, so the field stays one field and the reader divides. The key is decide.c's 32-bit
           FNV-1a of the constraint key: the divergence it catches is a resumed flow asking a different question
           here than the run that recorded this arm, a comparison no session can make against the other
           session's heap. Lower case because park_hexval refuses anything else (see park_hex). */
        for (k = 0; k < n; k++) {
            static const char H[] = "0123456789abcdef";
            char slot[PARK_DEC_SLOT_CHARS];
            int d;
            DCHECK(arms[k] == 0 || arms[k] == 1,
                   "a decision slot holds something that is not an arm — the vector records 0 or 1 per branch, "
                   "and anything else resumes a flow onto a path it never took");
            slot[0] = (char)('0' + arms[k]);
            for (d = 0; d < 8; d++) {
                slot[1 + d] = H[(keys[k] >> (28 - 4 * d)) & 15u];
                slot[9 + d] = H[(roots[k] >> (28 - 4 * d)) & 15u];
            }
            park_raw(slot, sizeof slot);
            path = park_path_step(path, arms[k], keys[k], roots[k]);
        }
        CHECK(ParkPathHashes_grow(&g_park_paths, (size_t)g_park_segs + 1),
              "the cold tier could not keep a written segment's path hash");
        *ParkPathHashes_at(&g_park_paths, (size_t)g_park_segs) = path;
        decide_seg_set_park_id(cur, g_park_segs++);
        g_parked_census.segs++;
    }
    id = decide_seg_park_id(seg);
    DCHECK(id >= 0, "a decision chain was walked and the segment it started from still has no ordinal");
    return id;
}

/* WHICH RECORD KIND A FLOW IS — asked in ONE place, because the park and the preview both have to answer it and
   a second copy of a two-way choice is a third answer waiting to happen. The two identities are the whole of
   what a flow can be to this file. It was a THREE-way choice while an engine-seeded discovery probe was a
   member of the frontier (PARK_KIND_PROBE, grammar letter 'd'); active discovery is the trusted zone's again
  , so there is no such flow to write and the letter is gone from BOTH ends
   of the round trip — a grammar that can still emit a kind it can no longer parse fails only on a resume in a
   later session. */
typedef enum { PARK_KIND_CAND, PARK_KIND_VFY, PARK_KIND_FLOW } ParkKind;

static ParkKind park_kind_of(const Flow *f)
{
    if (f->fire.kind == FIRE_REQUEST) return PARK_KIND_VFY;
    if (f->cand_src) return PARK_KIND_CAND;
    return PARK_KIND_FLOW;
}

/* A chain's whole decision vector, oldest slot first: its arms and the questions they answer. Returns the slot
   count; `*arms` and `*keys` are malloc'd and the caller's (NULL for an empty chain). */
static int park_path_flatten(const void *seg, signed char **arms, uint32_t **keys, uint32_t **roots)
{
    const void *s;
    int n = 0, at;

    for (s = seg; s; s = decide_seg_base(s)) {
        const signed char *e;
        n += decide_seg_arms(s, &e);
    }
    *arms = n ? malloc((size_t)n) : NULL;
    *keys = n ? malloc((size_t)n * sizeof **keys) : NULL;
    *roots = n ? malloc((size_t)n * sizeof **roots) : NULL;
    CHECK(!n || (*arms && *keys && *roots), "the cold tier could not copy a decision vector to compare two recipes");
    for (s = seg, at = n; s; s = decide_seg_base(s)) {
        const signed char *e;
        int k = decide_seg_arms(s, &e);

        at -= k;
        memcpy(*arms + at, e, (size_t)k);
        memcpy(*keys + at, decide_seg_keys(s), (size_t)k * sizeof **keys);
        memcpy(*roots + at, decide_seg_roots(s), (size_t)k * sizeof **roots);
    }
    return n;
}

/* Whether two parked flows stand on the same decision vector: the same arms answering the same questions in the
   same order, which is what a recipe replays, whichever segments hold them. */
static int park_path_equal(const Flow *a, const Flow *b)
{
    signed char *ea, *eb;
    uint32_t *ka, *kb, *ra, *rb;
    int na = park_path_flatten(a->dec_blob ? decide_blob_seg(a->dec_blob) : NULL, &ea, &ka, &ra);
    int nb = park_path_flatten(b->dec_blob ? decide_blob_seg(b->dec_blob) : NULL, &eb, &kb, &rb);
    int eq = na == nb &&
             (!na || (memcmp(ea, eb, (size_t)na) == 0 && memcmp(ka, kb, (size_t)na * sizeof *ka) == 0 &&
                      memcmp(ra, rb, (size_t)na * sizeof *ra) == 0));

    free(ea); free(eb); free(ka); free(kb); free(ra); free(rb);
    return eq;
}

/* `*buf` (length `*len`) with `kind`, `a`, `b` and a record separator appended; grown with realloc. */
static void park_rows_put(char **buf, size_t *len, char kind, const char *a, const char *b)
{
    size_t need = 1 + strlen(a) + 1 + strlen(b) + 1;
    char *grown = realloc(*buf, *len + need + 1);

    CHECK(grown, "the cold tier could not compose a flow's rows to compare two recipes");
    *buf = grown;
    *len += (size_t)sprintf(grown + *len, "%c%s\x01%s\x02", kind, a, b);
}
static int park_row_cmp(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }

/* A person's act as a path took it (flow.h's PathPoint and ActHold), into `out`, which holds PARK_ACT_MAX bytes: the
   point `at`, `,<work>,<reply clock>,<decision cursor>`, or none where it is NULL, for the act not taken yet, and the
   hold for it, `,<landed>` and the points it stands from and until. */
#define PARK_ACT_MAX 192
static void park_act_taken(char *out, const PathPoint *at, const ActHold *h)
{
    const PathPoint *const points[] = { at, &h->from, &h->until };
    size_t len = 0;

    for (size_t i = 0; i < 3; i++) {
        if (points[i])
            len += (size_t)snprintf(out + len, PARK_ACT_MAX - len, ",%lld,%lld,%d", (long long)points[i]->work,
                                    (long long)points[i]->clock, points[i]->cursor);
        if (i == 0) len += (size_t)snprintf(out + len, PARK_ACT_MAX - len, ",%lld", (long long)h->landed);
        CHECK(len < PARK_ACT_MAX, "cold: an act outgrew its bytes");
    }
}

/* One flow's 'r' rows, sorted since their order carries nothing, then its 'm' rows in queue order, which the
   reader keeps, then its 'M' rows in take order and its 'J' and 'D' rows in the order they came.
   malloc'd, the caller's. */
static char *park_rows_text(const Flow *f)
{
    JSContext *qctx = pending_ctx();
    int n = flow_world_commits(f), q = flow_deliver_pending(f), k;
    char **rows = n ? reclaim_calloc((size_t)n, sizeof *rows) : NULL;
    char *out = NULL;
    size_t len = 0;

    CHECK(!n || rows, "the cold tier could not list a flow's commitments to compare two recipes");
    for (k = 0; k < n; k++) {
        JSValue e = flow_world_commit_at(f, k), vv = JS_GetPropertyUint32(qctx, e, 0);
        JSValue tv = JS_GetPropertyUint32(qctx, e, 1), av = JS_GetPropertyUint32(qctx, e, 2);
        const char *vec = JS_ToCString(qctx, vv);
        char flags[48];
        size_t l = 0;

        CHECK(vec != NULL, "the cold tier could not read a commitment to compare two recipes");
        snprintf(flags, sizeof flags, "%d,%d,%lld", JS_VALUE_GET_INT(tv), JS_VALUE_GET_INT(av),
                 (long long)flow_world_commit_point(e));
        park_rows_put(&rows[k], &l, 'r', vec, flags);
        JS_FreeCString(qctx, vec);
        JS_FreeValue(qctx, vv); JS_FreeValue(qctx, tv); JS_FreeValue(qctx, av); JS_FreeValue(qctx, e);
    }
    if (n) qsort(rows, (size_t)n, sizeof *rows, park_row_cmp);
    park_rows_put(&out, &len, '-', "", "");
    for (k = 0; k < n; k++) {
        park_rows_put(&out, &len, '+', rows[k], "");
        free(rows[k]);
    }
    free(rows);
    for (k = 0; k < q; k++) {
        JSValue e = flow_deliver_entry(f, k), rv = JS_GetPropertyUint32(qctx, e, 0);
        JSValue ov = JS_GetPropertyUint32(qctx, e, 1);
        const char *rec = JS_ToCString(qctx, rv), *org = JS_ToCString(qctx, ov);

        CHECK(rec && org, "the cold tier could not read a delivery to compare two recipes");
        {
            const FlowArrival at = flow_deliver_entry_at(e);
            char *od = reclaim_malloc(strlen(org) + 96);

            CHECK(od != NULL, "the cold tier could not name a delivery's due point to compare two recipes");
            snprintf(od, strlen(org) + 96, "%s,%lld,%lld,%lld,%d", org, (long long)at.due, (long long)at.sent,
                     (long long)at.came, at.came_slot);
            park_rows_put(&out, &len, 'm', rec, od);
            free(od);
        }
        JS_FreeCString(qctx, rec); JS_FreeCString(qctx, org);
        JS_FreeValue(qctx, rv); JS_FreeValue(qctx, ov); JS_FreeValue(qctx, e);
    }
    for (k = 0; k < f->op_log_n; k++) {
        char at[48];

        snprintf(at, sizeof at, "%lld,%lld", (long long)f->op_at[k], (long long)f->op_sent[k]);
        park_rows_put(&out, &len, 'M', f->op_log[k], at);
    }
    for (k = 0; k < f->op_back_n; k++) park_rows_put(&out, &len, 'M', f->op_back[k], "back");
    for (k = 0; k < journal_n(&f->journal, JOURNAL_JOIN); k++) {
        const JournalEntry *e = journal_at(&f->journal, JOURNAL_JOIN, k);
        char due[24];

        snprintf(due, sizeof due, "%lld", (long long)e->due);
        park_rows_put(&out, &len, 'J', world_doc_name((uint32_t)e->name), due);
    }
    for (k = 0; k < journal_n(&f->journal, JOURNAL_REFUSAL); k++) {
        const JournalEntry *e = journal_at(&f->journal, JOURNAL_REFUSAL, k);
        char at[48];

        snprintf(at, sizeof at, "%lld,%lld", (long long)e->name, (long long)e->due);
        park_rows_put(&out, &len, 'D', at, e->text[0]);
        park_rows_put(&out, &len, 'D', at, e->text[1]);
    }
    for (k = 0; act_replay_parked(f) && k < f->person.n; k++) {
        char list[16], taken[PARK_ACT_MAX];
        ActHold hold;
        const PathPoint at = act_replay_point(&f->person, k, &hold);

        snprintf(list, sizeof list, "%d", f->person.list);
        park_act_taken(taken, &at, &hold);
        park_rows_put(&out, &len, 'A', list, taken);
    }
    return out;
}

/* Whether two parked flows write the same 'r', 'm', 'M', 'J', 'D' and 'A' rows: the rest of what a recipe replays
   beside its path. */
static int park_rows_equal(const Flow *a, const Flow *b)
{
    char *ta = park_rows_text(a), *tb = park_rows_text(b);
    int eq = strcmp(ta, tb) == 0;

    free(ta); free(tb);
    return eq;
}

/* The cheap half of two recipes' equality: drive mark, chain length, chain, and the path's length. Equal here is
   necessary for equal recipes, so only equal runs are compared whole. */
static int park_recipe_cmp(const void *pa, const void *pb)
{
    const Flow *a = *(const Flow *const *)pa, *b = *(const Flow *const *)pb;
    int ca = a->dec_blob ? decide_blob_cursor(a->dec_blob) : -1;
    int cb = b->dec_blob ? decide_blob_cursor(b->dec_blob) : -1;

    if (a->orphan != b->orphan) return a->orphan < b->orphan ? -1 : 1;
    if (a->orphan_chain_n != b->orphan_chain_n) return a->orphan_chain_n < b->orphan_chain_n ? -1 : 1;
    if (a->orphan_chain_n) {
        int c = memcmp(a->orphan_chain, b->orphan_chain, (size_t)a->orphan_chain_n * sizeof *a->orphan_chain);
        if (c) return c;
        c = memcmp(a->orphan_chain_doc, b->orphan_chain_doc, (size_t)a->orphan_chain_n * sizeof *a->orphan_chain_doc);
        if (c) return c;
        c = memcmp(a->orphan_again, b->orphan_again, (size_t)a->orphan_chain_n * sizeof *a->orphan_again);
        if (c) return c;
    }
    return ca < cb ? -1 : ca > cb;
}

/* The cheap half's hash: equal under park_recipe_cmp hashes equal. */
static uint64_t park_recipe_hash(const Flow *f)
{
    uint64_t h = 1469598103934665603ull;
    const int64_t head[3] = { f->orphan, f->orphan_chain_n, f->dec_blob ? decide_blob_cursor(f->dec_blob) : -1 };
    const unsigned char *p = (const unsigned char *)head;

    for (size_t i = 0; i < sizeof head; i++) h = (h ^ p[i]) * 1099511628211ull;
    for (int k = 0; k < f->orphan_chain_n; k++)
        h = (h ^ f->orphan_chain[k] ^ (uint64_t)f->orphan_chain_doc[k] << 32) * 1099511628211ull;
    return h;
}

/* The hash of the decision vector park_path_equal compares (g_park_paths): its record is written, so its top
   segment has an ordinal. */
static uint64_t park_path_hash(const Flow *f)
{
    const void *top = f->dec_blob ? decide_blob_seg(f->dec_blob) : NULL;

    return top ? *ParkPathHashes_at(&g_park_paths, (size_t)decide_seg_park_id(top)) : PARK_PATH_EMPTY;
}

/* One paged flow in park_twins_check's table, chained by `hash`, its cheap half's with its path's. */
typedef struct ParkTwin { const Flow *f; uint64_t hash; struct ParkTwin *next; } ParkTwin;
PAGED_DEFINE(ParkTwins, ParkTwin)
BUCKETS_DEFINE(ParkTwinBuckets, ParkTwin, calloc)

/* A record is a recipe, so two records with equal recipes are one flow written twice: each resumes and re-runs the
   same path, a drive to the same call. Asked once a whole-frontier park has written every member, over the members
   written (`paged`), chained by a hash of the cheap half of the comparison and of the path, so only equal runs are
   compared whole, since members forked from one point share the cheap half: no walk of a path but of two that
   hash equal, and every block a page (solver/paged.h). A partial park releases each flow
   it writes at once, so no written member stands in the registry for it to be compared with.
   An invariant of the solver and not of the store: the document parses and resumes either way, and twins cost
   repeated work, never a wrong record. So it is a DFAIL, and its release arm keeps both records (dropping one on
   the strength of this comparison would shed the only copy of a flow the comparison could not tell apart) and
   reports the site as a gap the session crossed. A path that left its recording (journal.h's `left`) goes on as the
   member would whose path was refused there from the start, which may stand beside it: no error of either. */
static void park_twins_check(void)
{
    const Flow *f;
    ParkTwins v = { PAGED_INIT(ParkTwin, calloc) };
    ParkTwinBuckets t = { 0 };
    size_t n = 0, cap = 16;

    for (int i = 0; (f = flow_at(i)) != NULL; i++) n += f->paged && park_kind_of(f) == PARK_KIND_FLOW;
    if (n < 2) return;
    while (cap < n) cap *= 2;
    CHECK(ParkTwins_grow(&v, n) && ParkTwinBuckets_make(&t, cap),
          "the cold tier could not gather the paged flows to compare their recipes");
    n = 0;
    for (int i = 0; (f = flow_at(i)) != NULL; i++) {
        ParkTwin *e, **head;

        if (!f->paged || park_kind_of(f) != PARK_KIND_FLOW) continue;
        e = ParkTwins_at(&v, n++);
        e->f = f;
        e->hash = park_recipe_hash(f) ^ park_path_hash(f);
        head = ParkTwinBuckets_at(&t, (size_t)(e->hash ^ e->hash >> 32) & (cap - 1));
        e->next = *head;
        *head = e;
    }
    for (size_t j = 0; j < n; j++)
        for (const ParkTwin *x = ParkTwins_at(&v, j), *y = x->next; y; y = y->next) {
            const Flow *a = x->f, *b = y->f;
            char loc[17] = "-";

            if (a->journal.left || b->journal.left) continue;
            if (x->hash != y->hash || park_recipe_cmp(&a, &b) != 0) continue;
            if (a->orphan_chain_n) park_orphan_hex(a->orphan_chain[a->orphan_chain_n - 1], loc);
            if (!(park_path_equal(a, b) && park_rows_equal(a, b))) continue;
            DFAILF("the park document holds two records of a chain of %d drive(s) ending in body o%s on one path "
                   "(cursor %d) with the same %d commitment(s) and %d undelivered message(s) — two records that "
                   "say the same thing resume as two copies of one flow. One is waiting %d, driving %d; the other "
                   "is waiting %d, driving %d",
                   a->orphan_chain_n, loc, a->dec_blob ? decide_blob_cursor(a->dec_blob) : -1,
                   flow_world_commits(a), flow_deliver_pending(a), a->orphan_want, !JS_IsUndefined(a->fn),
                   b->orphan_want, !JS_IsUndefined(b->fn));
        }
    ParkTwinBuckets_free(&t);
    ParkTwins_free(&v);
}

/* DOES THIS FLOW'S RECORD NAME A SEGMENT — i.e. is it one of the flows that makes a park write 's' records at
   all. It is the same question cold_park_flow asks one line before it writes (`f->dec_blob ? decide_blob_seg
   : NULL`), asked of the RUNNING flow as well, and that second half is the reason a host may not write this
   loop itself: decide.c keeps the running flow's evolving vector in its own globals and flow_switch_in FREES
   its blob, so at the instant the host is consulted exactly one member has a NULL `dec_blob` for a reason that
   has nothing to do with its path. cold_census makes the identical split for the identical reason. */
static int park_flow_deep(const Flow *f)
{
    long e = 0, b = 0;

    if (f->dec_blob) return decide_blob_seg(f->dec_blob) != NULL;
    if (f == flow_running()) { decide_live_stats(&e, &b); return e > 0; }
    return 0;   /* a flow that has not run, or ran and froze an empty chain: its record carries `-` */
}

/* DOES A PARK TAKEN NOW PRODUCE A DOCUMENT AT ALL — the one question both ends of this tier have to answer the
   same way, so it is asked in one place like the record-kind selection beside it.
   A PARK DOCUMENT NAMES A FLOW OR IT DOES NOT EXIST. Everything else in it — the generation, a peer's segment,
   a frozen decision chain — is there to SERVE the flows named in it, so a document holding only those is one
   the reader refuses (cold_resume: "a parked frontier rebuilt no flows at all") and, worse, one the host has no
   way to tell from a residue: a non-empty recipe string is stored, and the next session then takes the residue
   branch over the boot flow (engine_sched_begin) and opens on an EMPTY frontier. The origin is then dead for
   every session after it, and each of those parks the same nothing back over it. So the emptiness cold.h calls
   the positive answer has to be REACHABLE: an engine with no members writes no bytes at all, the host's own
   "delete this origin's entry" rule reads that, and the frontier re-seeds from boot next visit.
   A FRONTIER WITH NO MEMBERS IS NOT THE SAME CLAIM AS A FULLY-EXPLORED DOCUMENT, and this predicate
   deliberately does not make the second one. The pick seeds @S candidates before it declares anything
   exhausted, so zero members at a slice boundary is a transient state that a park may legitimately be taken
   over — a peer holding a reference into this document keeps the session live across exactly that state, and
   an engine that sold its whole tail at the RAM floor reaches it with a document already full of records. What
   this asks is only what the WRITER has: whether anything it is about to write, or has already written, names
   a flow. */
static int park_writes_document(void)
{
    return g_park_recs > 0 || flow_count() > 0;
}

/* THE ASK CENSUS — raised by the preview below, read back by cold_preview_census, and reset with the document
   in cold_free for the reason the outcome census is: the frontier it describes is the document's. See cold.h
   for why the ASK and not the OUTCOME is what a park that never happened is attributable from. */
static ColdPreviewCensus g_preview_census;

void cold_preview_census(ColdPreviewCensus *out)
{
    DCHECK(out != NULL, "the cold tier was asked how often a park had been previewed, into nothing");
    *out = g_preview_census;
    /* AND THE ONE ROW THAT IS NOT A COUNT OF ASKS IS READ HERE AND NOT LATCHED AT AN ASK, WHICH IS WHAT MAKES
       cold.h's FIRST TWO STATES DISTINGUISHABLE AT ALL — and the proof needs no run, which is why the retired
       spelling is stated rather than merely removed: every other row of this struct is raised by the preview,
       so storing this one beside them (`g_preview_census.commit_rows_written = flow_world_commit_rows_written()`,
       on the ask line below) reads as consistency. `asks_after_commit` is raised at an ask exactly when the
       ledger stood above 0 THERE, so a value sampled at the LAST ask is positive only if some ask saw it
       positive — published `commit_rows_written > 0` IMPLIED `asks_after_commit > 0`, and cold.h's second
       state (written, `asks_after_commit == 0`) could never be published. A document in it published the
       FIRST, whose prescription is the opposite work: ROUTING where the answer is the MOMENT.
       THE LEDGER IS MONOTONE WITHIN A DOCUMENT, which is what makes reading it later sound rather than merely
       fresher: solver/flow.c raises it at one line and zeroes it at one, on the line after the cold_free that
       zeroes this census, so the two describe ONE document and neither can fall inside it. */
    out->commit_rows_written = flow_world_commit_rows_written();
    /* AND THE IMPLICATION cold_park_preview DECLINES TO ASSERT IS ASSERTABLE HERE, BECAUSE THE MOVE IS WHAT
       STOPS IT BEING A COMPARISON OF A THING WITH ITSELF: there the raise and the check would be one sample,
       and here the operands are the ledger at an EARLIER instant (some ask) and the ledger NOW. So this is the
       monotonicity claim above and nothing else, and it is the one way the pair can go back to carrying a
       single bit without either number looking wrong.
       RETIREMENT: this check goes when the ledger is no longer a free-standing counter a second file samples —
       when an ask records its own row count, there is no later reading for this to be a claim about. */
    DCHECKF(g_preview_census.asks_after_commit == 0 || out->commit_rows_written > 0,
            "the park preview recorded %ld ask(s) taken after a commitment row had been written, and the "
            "ledger now says %ld row(s) exist. That ledger is raised once per flow_world_commit_push and "
            "zeroed once, in solver/flow.c, on the line after the cold_free that zeroes this census — so it "
            "cannot fall inside one document and a fall means a row stopped being counted. Fix the count, "
            "never this check: it is the only thing standing between cold.h's three states and two of them "
            "reading alike again",
            g_preview_census.asks_after_commit, out->commit_rows_written);
}

void cold_park_preview(ColdPreview *out)
{
    const Flow *f;
    long rows_now;
    int i;

    DCHECK(out != NULL, "the cold tier was asked what a park would write into nothing");
    memset(out, 0, sizeof *out);
    for (i = 0; (f = flow_at(i)) != NULL; i++) {
        int deep = park_flow_deep(f);

        switch (park_kind_of(f)) {
        case PARK_KIND_CAND:  out->cands++;  if (deep) out->deepcands++;  break;
        /* A witness verification is a candidate session (it carries a substitution), so it is counted with
           them; only its record letter differs. */
        case PARK_KIND_VFY:   out->cands++;  if (deep) out->deepcands++;  break;
        case PARK_KIND_FLOW:  out->flows++;  break;
        }
        if (deep) out->deep++;
        /* AND THE DRIVES AMONG THEM, which is a row of its own for the reason park_rec_orphan gives: it is not
           a KIND, so it is not counted by the switch above and a host reading only the two kinds would be
           shown a residue one record per drive smaller than the one it is about to be handed. */
        if (f->orphan) out->orphans += f->orphan_chain_n;
        /* …AND THE TWO ROWS OF THE FLOW RECORD THAT ARE ABOUT A PEER, for the orphan locator's reason exactly:
           neither is a KIND, so neither is counted by the switch, and a host shown only the kinds is shown a
           residue smaller than the one it is handed by one record per commitment and one per unmade delivery.
           READ THROUGH THE SAME TWO ACCESSORS cold_park_flow WRITES FROM, never off `deliver_world_q` and
           `deliver_q` here — a second walk of a flow's own Arrays is the second speller this file's preview
           exists not to be, and cold_park's two-sided check can only catch a disagreement between the two
           SELECTIONS, not between two readings of one queue. */
        out->commits  += flow_world_commits(f);
        /* A delivery already turned into its task counts too: both parks hand it back to `deliver_q` before
           they write (flow_job_retract_external), so it is an 'm' the park will write. */
        out->delivers += flow_deliver_pending(f) + flow_job_external(f);
    }
    /* AND THE ROW THAT IS NOT A MEMBER OF THE FRONTIER. A foreign segment belongs to a PEER's flow, so no walk
       of this registry can find it and the host would otherwise be shown a residue smaller than the one it is
       about to be handed. Asked of the LIVE table (world.h's world_segments_held), never of the
       materialization history beside it — the two agree only until a world dies.
       ZERO WHEN THERE IS NO DOCUMENT TO CARRY THEM IN, which is the same answer the park gives and is why the
       question is asked through the one predicate rather than restated: a segment written into a document that
       names no flow is a record nothing will ever read back, and the preview promising one the park does not
       write is precisely the disagreement cold_park's two-sided check exists to catch. */
    out->worlds = park_writes_document() ? world_segments_held() : 0;
    /* AND THE ASK ITSELF IS RECORDED HERE, WHICH IS BEFORE THE CALLER'S CONJUNCTION RATHER THAN AFTER IT.
       §AN-INVARIANT-OVER-A-GATED-OPERATION: the host's moment is a gate that legitimately declines, so a
       census taken on the OUTCOME cannot tell a moment that was never met from a host that never asked, and
       those take opposite work. Every row below is a count of ASKS — see cold.h for the kinds and the
       identity. */
    g_preview_census.asks++;
    /* THE TIER'S OWN VERDICT ON THIS ASK, IN TWO MUTUALLY EXCLUSIVE ARMS. EMPTY is asked through the one
       predicate the row above is asked through, never restated, so the two cannot disagree about what a
       document with no flow in it is. */
    if (!park_writes_document()) g_preview_census.asks_empty++;
    else                         g_preview_census.asks_writable++;
    /* …AND WHICH ROWS STOOD NON-ZERO, one per row of the struct and not one per conjunct any host names. */
    if (out->flows     > 0) g_preview_census.asks_with_flows++;
    if (out->cands     > 0) g_preview_census.asks_with_cands++;
    if (out->deep      > 0) g_preview_census.asks_with_deep++;
    if (out->deepcands > 0) g_preview_census.asks_with_deepcands++;
    if (out->worlds    > 0) g_preview_census.asks_with_worlds++;
    if (out->orphans   > 0) g_preview_census.asks_with_orphans++;
    if (out->commits   > 0) g_preview_census.asks_with_commits++;
    if (out->delivers  > 0) g_preview_census.asks_with_delivers++;
    /* …AND WHAT THE LEDGER BEHIND `commits` HAD DONE BY THIS ASK, which is a different question from what the
       FRONTIER is holding at it and is the only way that row's 0 can be read. The row above walks MEMBERS, so
       a commitment written onto a flow that has since finished is not there to be counted; this is asked of
       solver/flow.h's own count of rows STATED, which no departure can lower. See cold.h for the three states
       the pair separates and for the measurement that made them worth separating. */
    /* READ INTO A LOCAL AND NOT INTO THE CENSUS, which is the whole of the fix and is stated at
       cold_preview_census, where the published value is taken instead. What this ask owes the census is the
       BIT — whether the ledger stood above 0 when it was taken — and storing the VALUE here published a
       sample of somebody else's lifetime counter under a key a reader reads as that counter. */
    rows_now = flow_world_commit_rows_written();
    if (rows_now > 0) g_preview_census.asks_after_commit++;
    /* THE CONSERVATION IDENTITY, ASSERTED WHERE ALL THREE ARE IN ONE HAND AND AT EVERY ASK. The two arms are
       one `if` over one ask, so a break here is a third arm added without a row — which is exactly the edit
       that would publish a total no part of it accounts for. */
    DCHECKF(g_preview_census.asks_empty + g_preview_census.asks_writable == g_preview_census.asks,
            "the park preview's ask census stopped partitioning itself — empty %ld + writable %ld is not asks "
            "%ld, so a park moment that never fired is about to be explained from parts that no longer describe "
            "one population",
            g_preview_census.asks_empty, g_preview_census.asks_writable, g_preview_census.asks);
    /* AND THE CONTAINMENT, WHICH IS ONE FAILURE MODE AND SO ONE ASSERT: a per-row counter above `asks` is a
       raise that reached this census from somewhere other than an ask, after which every row here is a count
       of something else. Every number is printed because they share the message. */
    DCHECKF(g_preview_census.asks_with_flows     <= g_preview_census.asks &&
            g_preview_census.asks_with_cands     <= g_preview_census.asks &&
            g_preview_census.asks_with_deep      <= g_preview_census.asks &&
            g_preview_census.asks_with_deepcands <= g_preview_census.asks &&
            g_preview_census.asks_with_worlds    <= g_preview_census.asks &&
            g_preview_census.asks_with_orphans   <= g_preview_census.asks &&
            g_preview_census.asks_with_commits   <= g_preview_census.asks &&
            g_preview_census.asks_with_delivers  <= g_preview_census.asks &&
            g_preview_census.asks_after_commit   <= g_preview_census.asks,
            "a park-preview row was counted more often than the preview was asked — asks %ld against flows "
            "%ld, cands %ld, deep %ld, deepcands %ld, worlds %ld, orphans %ld, commits %ld, delivers %ld, "
            "afterCommit %ld. "
            "Each is raised at most once per ask on the lines above, so an excess is a raise that reached this "
            "census outside cold_park_preview",
            g_preview_census.asks, g_preview_census.asks_with_flows, g_preview_census.asks_with_cands,
            g_preview_census.asks_with_deep, g_preview_census.asks_with_deepcands,
            g_preview_census.asks_with_worlds, g_preview_census.asks_with_orphans,
            g_preview_census.asks_with_commits, g_preview_census.asks_with_delivers,
            g_preview_census.asks_after_commit);
    /* AND THE SUBSET CHAIN, WHICH IS A DIFFERENT FACT AND SO A DIFFERENT ASSERT. `deepcands` is raised only
       inside the CAND arm and only under `deep`, so its ask count is bounded by BOTH neighbours — which is
       the statement ColdPreview's own comment makes about why it is a row rather than `cands && deep`. A
       break here is a kind arm added without its deep arm, and the intersection row would then read as a
       conjunction the host was told it is not. */
    DCHECKF(g_preview_census.asks_with_deepcands <= g_preview_census.asks_with_cands &&
            g_preview_census.asks_with_deepcands <= g_preview_census.asks_with_deep,
            "the park preview reported a deep CANDIDATE at more asks than it reported a candidate (%ld) or a "
            "member standing on a segment (%ld) — deepcands %ld is the INTERSECTION and is raised inside the "
            "candidate arm under `deep`, so an excess means one of the two is no longer being counted and a "
            "host reading this row is reading `cands && deep`, which cold.h states it is not",
            g_preview_census.asks_with_cands, g_preview_census.asks_with_deep,
            g_preview_census.asks_with_deepcands);
    /* AND THE LEDGER'S OWN CHAIN, WHICH IS THE ONE RELATION HERE THAT CAN BE BROKEN BY A FILE THAT IS NOT
       THIS ONE. A member holding a commitment at an ask holds a row, and a row exists because some producer
       APPENDED it (solver/flow.c's push) or because a fork SHARED one that was appended — so every row on
       every live flow traces to an append, every append raises the count this reads, and an ask that saw a
       commitment is necessarily an ask taken after the ledger had been written to. The two are raised on
       adjacent lines of this one function over ONE walk, so a break is not a drift between two samples: it is
       a row that reached a flow's `deliver_world_q` WITHOUT going through flow_world_commit_push, which is
       the fourth producer that file's own abort text tells its reader to go and grep for.
       NOT ASSERTED THE OTHER WAY HERE, AND THAT IS A STATEMENT ABOUT THIS SITE RATHER THAN ABOUT THE CLAIM.
       At this line `asks_after_commit` was raised from `rows_now` two statements up, so checking one against
       the other is a comparison of a thing with itself and would hold under every state of the program — the
       shape §Offensive-programming names as a NON-check wearing a check's syntax. It IS asserted, at
       cold_preview_census, where the second operand is the ledger read at a LATER instant and the claim is
       therefore the ledger's monotonicity; the reason it could not be asserted anywhere was that both
       operands used to be one sample. */
    DCHECKF(g_preview_census.asks_with_commits <= g_preview_census.asks_after_commit,
            "the park preview counted a frontier HOLDING a commitment at more asks (%ld) than it counted asks "
            "taken after one had been WRITTEN (%ld), over %ld row(s) the ledger says exist. Every row on a "
            "live flow is one flow_world_commit_push appended or one a fork shared from such a flow, so this "
            "says a commitment row reached a flow's record by some other route — grep "
            "`flow_world_commit_push(` for the producers this count knows about, and whatever wrote the row "
            "is not among them. Never widen this to admit the pair: the count is what makes an "
            "`asksWithCommits` of 0 readable at all, and a row it cannot see is a receiver the residue is "
            "about to be written without",
            g_preview_census.asks_with_commits, g_preview_census.asks_after_commit, rows_now);
}

/* PARK ONE FLOW — the primitive, and the whole-frontier park below is the loop over it. See cold.h. */
/* The cross-session census (cold.h's ColdParkCross): its counts and its tally of gap kinds, each name owned. */
static ColdParkCross g_cross;
typedef struct { char *name; long n; } ParkCrossGap;
static ParkCrossGap *g_cross_gaps;
static int g_cross_gaps_n;

/* One member's kinds, each once: `kinds` holds owned names. */
typedef struct { char *kinds[64]; int n; int more; } ParkCrossKinds;
static void park_cross_kind(ParkCrossKinds *k, const char *name)
{
    for (int i = 0; i < k->n; i++) if (!strcmp(k->kinds[i], name)) return;
    if (k->n == (int)(sizeof k->kinds / sizeof k->kinds[0])) { k->more = 1; return; }
    k->kinds[k->n] = strdup(name);
    CHECK(k->kinds[k->n] != NULL, "cold: OOM naming a parked member's cross-session gap");
    k->n++;
}
/* The heap's property slots in the cross-session form (cold.h's ColdParkCross): a member's slot entries written so
   a fresh process of the same build rebuilds them against its own seal. Three records carry them:
     b<hex>                    objects born after the seal that members share, each written once per document and
                               named by document ordinal in written order (every object the graph builds by
                               content takes the next ordinal, so a later record names any of them), and the
                               closed cells they share, which take ordinals of their own the same way;
     h<id>,<base-id|-|x>,<n>,<hex> a frozen heap segment's entries, once per document, over the segment below it
                               (`x`: that one has a part no name reaches and is unwritten);
     p<seg-id|-|x>,<n>,<hex>   the parked member's own head's entries, a field of the flow record before it.
   <n> is the segment's or head's entry count (cow_entry_count), so a read knows which entries no walk wrote. Each
   <hex> is a JS_FlowGraphCrossWrite over PARK_SLOT_ROOTS values per slot entry, then the state entries that cross
   (cow_state_cross_each) and the Set/Map record entries (cow_map_cross_each), each led by a negative kind where a
   slot entry's index stands. The heap shows the baseline while they are written (cow_baseline_shown), so a shared
   object's body is the one every member's entries apply over. */
enum { PARK_SLOT_ROOTS = 13 };
/* A map from a pointer or a serial to a name, in blocks of a page: a park names every shared thing its members stand on
   at the session's memory limit, where a page can still be had (engine_park_move) and a table of twice the size cannot.
   Its buckets grow one at a time by linear hashing, so no growth rebuilds it. An entry and a bucket name an entry by
   its index + 1, 0 for none; a deleted entry waits in `spare`. */
typedef struct { const void *k; uint32_t v, next; } ParkMapEntry;
PAGED_DEFINE(ParkMapEntries, ParkMapEntry)
PAGED_DEFINE(ParkMapBuckets, uint32_t)
typedef struct { ParkMapEntries e; ParkMapBuckets b; uint32_t made, buckets, spare, n; } ParkPtrMap;
static uint32_t *park_map_bucket(const ParkPtrMap *m, const void *k, uint32_t buckets)
{
    const uint32_t h = (uint32_t)(((uintptr_t)k * 0x9E3779B97F4A7C15ull) >> 32);
    const uint32_t round = buckets > 1 ? 1u << (32 - __builtin_clz(buckets - 1)) : 1;

    return ParkMapBuckets_at(&m->b, (h & (round - 1)) < buckets ? h & (round - 1) : h & (round / 2 - 1));
}
static uint32_t park_map_get(const ParkPtrMap *m, const void *k)
{
    if (!m->buckets) return 0;
    for (uint32_t i = *park_map_bucket(m, k, m->buckets); i;) {
        const ParkMapEntry *e = ParkMapEntries_at(&m->e, i - 1);

        if (e->k == k) return e->v;
        i = e->next;
    }
    return 0;
}
static void park_map_put(ParkPtrMap *m, const void *k, uint32_t v)
{
    ParkMapEntry *e;
    uint32_t *head, i;

    DCHECK(k != NULL && v != 0, "the cold tier's pointer map was handed a null key or a zero name");
    DCHECK(park_map_get(m, k) == 0, "the cold tier named one pointer twice");
    if (!m->e.p.elem) {
        m->e = (ParkMapEntries){ PAGED_INIT(ParkMapEntry, reclaim_calloc) };
        m->b = (ParkMapBuckets){ PAGED_INIT(uint32_t, reclaim_calloc) };
    }
    CHECK(m->made < UINT32_MAX / 2, "the cold tier's pointer map holds more names than its index spells");
    /* Both growths before any change: a refused page is answered by moving a member's bytes, which may delete here. */
    if (!ParkMapEntries_grow(&m->e, (size_t)m->made + 1) || !ParkMapBuckets_grow(&m->b, (size_t)m->buckets + 1)) {
        RamSizes rs = { 0 };
        RamLimit lim = { 0 };

        ram_sizes_read(&rs);
        ram_limit_read(&lim, c_alloc_footprint());
        CHECK_FAILF("the cold tier could not add a page to a pointer map of %u names, with %ld of %d members written to "
                    "the park; the memory maps %llu bytes against a limit of %llu stated by %s",
                    m->n, g_parked_census.flows + g_parked_census.cands, flow_count(), (unsigned long long)rs.mapped,
                    (unsigned long long)lim.bytes, ram_limit_source_json(lim.source));
    }
    if (m->n >= m->buckets) {
        /* One bucket more: the entries of the one it splits, each to where the grown map looks for it. */
        const uint32_t round = m->buckets ? 1u << (31 - __builtin_clz(m->buckets)) : 0;
        uint32_t *split;

        split = ParkMapBuckets_at(&m->b, m->buckets - round);
        i = *split;
        *split = 0;
        m->buckets++;
        while (i) {
            const uint32_t next = (e = ParkMapEntries_at(&m->e, i - 1))->next;

            head = park_map_bucket(m, e->k, m->buckets);
            e->next = *head;
            *head = i;
            i = next;
        }
    }
    if ((i = m->spare) != 0) m->spare = ParkMapEntries_at(&m->e, i - 1)->next;
    else i = ++m->made;
    head = park_map_bucket(m, k, m->buckets);
    *ParkMapEntries_at(&m->e, i - 1) = (ParkMapEntry){ k, v, *head };
    *head = i;
    m->n++;
}
/* Removes `k`; a key the map does not hold is left alone. */
static void park_map_del(ParkPtrMap *m, const void *k)
{
    if (!m->buckets) return;
    for (uint32_t *at = park_map_bucket(m, k, m->buckets); *at;) {
        const uint32_t i = *at;
        ParkMapEntry *e = ParkMapEntries_at(&m->e, i - 1);

        if (e->k != k) { at = &e->next; continue; }
        *at = e->next;
        *e = (ParkMapEntry){ NULL, 0, m->spare };
        m->spare = i;
        m->n--;
        return;
    }
}
static void park_map_free(ParkPtrMap *m)
{
    ParkMapEntries_free(&m->e);
    ParkMapBuckets_free(&m->b);
    *m = (ParkPtrMap){ 0 };
}
#define PARK_SERIAL_KEY(serial) ((const void *)(uintptr_t)(serial))

/* The born table of one end of the round trip: the objects by ordinal (one counted reference each) and, at the
   writer, by pointer, and the closed cells the same way in their own ordinals. `limit` and `cell_limit` hide
   ordinals above them from the names, so a record's own objects and cells are not names while its bytes are
   written again. */
PAGED_DEFINE(ParkBornObjs, JSValue)
PAGED_DEFINE(ParkBornCells, void *)
typedef struct {
    ParkBornObjs objs;
    uint32_t n, limit;
    ParkPtrMap map;
    ParkBornCells cells;
    uint32_t n_cells, cell_limit;
    ParkPtrMap cell_map;
} ParkBorn;
static ParkBorn g_park_born;
/* The rebuild's born table while park_rebuild reads a document, NULL otherwise. */
static ParkBorn *g_park_born_read;
/* A cross callback's opaque is one of the two born tables: JSFlowGraphCross hands every callback the same opaque,
   so a cross built over another record would be read here as a born table. */
#define PARK_BORN_CHECK(b)                                                                                           \
    DCHECKF((b) == &g_park_born || ((b) != NULL && (b) == g_park_born_read),                                        \
            "a cold tier cross callback was handed %p, which is neither the writer's born table %p nor the "       \
            "rebuild's %p", (const void *)(b), (const void *)&g_park_born, (const void *)g_park_born_read)
static uint32_t park_born_name(JSValueConst v, void *opaque)
{
    ParkBorn *b = opaque;
    uint32_t n;

    PARK_BORN_CHECK(b);
    n = park_map_get(&b->map, JS_VALUE_GET_PTR(v));
    return n <= b->limit ? n : 0;
}
static JSValue park_born_value(uint32_t name, void *opaque)
{
    ParkBorn *b = opaque;

    PARK_BORN_CHECK(b);
    return name >= 1 && name <= b->limit ? JS_DupValue(pending_ctx(), *ParkBornObjs_at(&b->objs, name - 1)) : JS_UNDEFINED;
}
static void park_born_built(JSValueConst obj, void *opaque)
{
    ParkBorn *b = opaque;

    PARK_BORN_CHECK(b);
    if (!b->objs.p.elem) b->objs = (ParkBornObjs){ PAGED_INIT(JSValue, reclaim_calloc) };
    CHECK(ParkBornObjs_grow(&b->objs, (size_t)b->n + 1), "the cold tier could not grow its born-object table");
    *ParkBornObjs_at(&b->objs, b->n++) = JS_DupValue(pending_ctx(), obj);
    park_map_put(&b->map, JS_VALUE_GET_PTR(obj), b->n);
    b->limit = b->n;
}
static uint32_t park_born_cell_name(const void *cell, void *opaque)
{
    ParkBorn *b = opaque;
    uint32_t n;

    PARK_BORN_CHECK(b);
    n = park_map_get(&b->cell_map, cell);
    return n <= b->cell_limit ? n : 0;
}
static void *park_born_cell(uint32_t name, void *opaque)
{
    ParkBorn *b = opaque;

    PARK_BORN_CHECK(b);
    if (name < 1 || name > b->cell_limit) return NULL;
    JS_VarRefRef(*ParkBornCells_at(&b->cells, name - 1));
    return *ParkBornCells_at(&b->cells, name - 1);
}
static void park_born_cell_built(void *cell, void *opaque)
{
    ParkBorn *b = opaque;

    PARK_BORN_CHECK(b);
    if (!b->cells.p.elem) b->cells = (ParkBornCells){ PAGED_INIT(void *, reclaim_calloc) };
    CHECK(ParkBornCells_grow(&b->cells, (size_t)b->n_cells + 1), "the cold tier could not grow its born-cell table");
    JS_VarRefRef(cell);
    *ParkBornCells_at(&b->cells, b->n_cells++) = cell;
    park_map_put(&b->cell_map, cell, b->n_cells);
    b->cell_limit = b->n_cells;
}
static void park_born_free(ParkBorn *b)
{
    for (uint32_t i = 0; i < b->n; i++) JS_FreeValue(pending_ctx(), *ParkBornObjs_at(&b->objs, i));
    for (uint32_t i = 0; i < b->n_cells; i++) JS_VarRefUnref(pending_ctx(), *ParkBornCells_at(&b->cells, i));
    ParkBornObjs_free(&b->objs);
    ParkBornCells_free(&b->cells);
    park_map_free(&b->map);
    park_map_free(&b->cell_map);
    memset(b, 0, sizeof *b);
}

/* The worlds a park document names, keyed by this session's serial: each world on a started member's chain gets
   the next name (1 + ordinal in written order), so a closure's timeline stamp crosses as the name of the world it
   was built in (JSFlowGraphCross.timeline_name), and a stamp no written chain holds as JS_TIMELINE_UNPLACED, which
   no timeline continues. A member's 'W' record, before its shared records, names the worlds of its chain no
   earlier one named, `W<parent|->,<n>,<at>...,<clock>,<owed>`: n names, the first a child of the named world `parent`
   (or a root), each next a child of the one before, the last the member's own world; each name's edge coordinate
   (-1 for a root); the member's reply clock at the park; and 1 when it stands below its world's entry, re-running
   toward the ask the world was entered at (flow.h's flow_ask_owed), else 0. */
static ParkPtrMap g_park_worlds;
static uint32_t g_park_world_n;
static uint32_t park_timeline_name(uint32_t handle, void *opaque)
{
    uint32_t name = park_map_get(&g_park_worlds, PARK_SERIAL_KEY(flow_creation_at(handle).world.serial));

    (void)opaque;
    return name ? name : JS_TIMELINE_UNPLACED;
}
/* The counters a member's path had reached: its own, or for a member re-executing below its recorded coordinate,
   the recorded ones its replay re-derives (flow_rebuild_begin's `reached`), since it stands mid-replay. */
static const FlowPathCounters *park_reached(const Flow *f)
{
    return flow_in_prefix(f) ? &f->resume_pc : &f->pc;
}

static bool park_world_named(uint32_t serial) { return park_map_get(&g_park_worlds, PARK_SERIAL_KEY(serial)) != 0; }

static void park_rec_worlds(const Flow *f)
{
    const uint32_t *chain;
    /* The walk ends at the nearest world an earlier member named, so the park's walks sum to the worlds it names. */
    uint32_t n = world_chain_to(f->world, park_world_named, &chain), k = n, parent;
    char rec[40];
    const FlowPathCounters *pc = park_reached(f);
    const int64_t entry = world_branch_at(f->world);
    /* flow_ask_owed and flow_ask_clock over the reached counters; an unpicked resumed stub owes no ask. A member
       replaying another build's park holds a root world, entered before every clock, whatever its counters owe. */
    const int owed = entry != WORLD_AT_NONE && !f->resume_stub && (pc->reask_slot != 0 || pc->rereach_path != 0);
    const int64_t clock = pc == &f->pc ? engine_reply_clock(f) : pc->path_work + pc->reply_skip,
                  ask = (pc->reask_slot != 0 ? pc->reask_path : pc->rereach_path) + pc->reply_skip;

    if (park_world_named(chain[n - 1])) k = n - 1;
    /* A live member's world is a leaf (a fork retires the point it branched at), so no earlier chain holds it. */
    DCHECK(k > 0, "a member's own world was named by an earlier member's chain, so a live flow's world is retired");
    parent = k < n ? park_map_get(&g_park_worlds, PARK_SERIAL_KEY(chain[k])) : 0;
    CHECK(k < JS_TIMELINE_UNPLACED - 1 - g_park_world_n, "cold: a park document names more worlds than a stamp holds");
    for (uint32_t i = k; i-- > 0;) park_map_put(&g_park_worlds, PARK_SERIAL_KEY(chain[i]), ++g_park_world_n);
    if (parent) snprintf(rec, sizeof rec, "W%u,%u", parent, k);
    else snprintf(rec, sizeof rec, "W-,%u", k);
    park_open_rec();
    park_str(rec);
    for (uint32_t i = k; i-- > 0;) {
        snprintf(rec, sizeof rec, ",%lld", (long long)world_branch_at((WorldId){ world_local_doc(), chain[i],
                                                                                 world_session() }));
        park_str(rec);
    }
    /* A member stands at or past its world's entry, or below it re-running toward the ask the world was entered
       at; both sides read the member's own arm state. */
    DCHECKF(owed ? clock <= entry && entry == ask : clock >= entry,
            "a member parked at reply clock %lld holds a world entered at %lld, %s (its ask's clock %lld) — a member "
            "below its world's entry is an arm re-running toward the ask that world was entered at",
            (long long)clock, (long long)entry, owed ? "re-running toward an ask" : "owing no ask",
            (long long)(owed ? ask : -1));
    snprintf(rec, sizeof rec, ",%lld,%d", (long long)clock, owed);
    park_str(rec);
    g_parked_census.chains++;
    g_parked_census.worlds_named += k;
}

/* The compiled programs (quickjs.h's JS_CompiledScriptGet) as 'j' records, which name every body born after the
   seal: j<realm>,<flags>,<name-hex>,<source-hex>, the realm by its baseline name. The park writes each program
   once per document, in compile order, before a member's heap slots, so program i is the document's i + 1st 'j'.
   A resume of the same build parses each again in its realm, HTML §8.1.4.3 Creating scripts' parse, which runs
   nothing, and holds it while the records after it are read.
   Named residual. Not covered: a 'j' record carries its source, so a document repeats bytes a body store would
   hold once by content digest. Next diff builds: the record names the source by digest and the bytes go to that
   store. Absence shows as: a park document whose size grows with the bundles its page compiled. */
static uint32_t g_park_scripts_n;
typedef struct { JSValue *prog; uint32_t n, cap; long bodies; } ParkPrograms;
static ParkPrograms *g_park_programs;   /* the resume's programs while park_rebuild reads the records after them */

static uint32_t park_script_name(uint32_t script, void *opaque)
{
    (void)opaque;
    if (g_park_programs) {
        for (uint32_t i = 0; i < g_park_programs->n; i++)
            if (!JS_IsUndefined(g_park_programs->prog[i]) &&
                JS_ProgramScript(g_park_programs->prog[i]) == script + 1)
                return i + 1;
        return 0;
    }
    DCHECKF(script < g_park_scripts_n, "a cross-session write named compiled program %u of %u written — "
            "park_heap_slots writes every program before a member's records", script, g_park_scripts_n);
    return script < g_park_scripts_n ? script + 1 : 0;
}
static JSValue park_body_value(uint32_t name, uint64_t locator, void *opaque)
{
    ParkPrograms *pp = g_park_programs;
    JSValue b;

    (void)opaque;
    if (!pp || name == 0 || name > pp->n || JS_IsUndefined(pp->prog[name - 1])) return JS_UNDEFINED;
    b = JS_ProgramBody(pending_ctx(), pp->prog[name - 1], locator);
    if (!JS_IsUndefined(b)) pp->bodies++;
    return b;
}

/* A DOM wrapper is the node's object, so it is named by its node: the seal's name for it, or the born name of a
   node a DOM block of this document describes (dom_seal.h, park_dom_member), and JS_FLOW_GRAPH_HOST_UNNAMED for a
   node neither names (one no written block describes, another document's). */
static uint32_t park_host_name(JSValueConst v, void *opaque)
{
    const lxb_dom_node_t *n = node_of(v);
    uint32_t name;

    (void)opaque;
    if (!n) return 0;
    name = dom_seal_name(n);
    return name ? name : JS_FLOW_GRAPH_HOST_UNNAMED;
}
/* The read's half: the wrapper this session has, or makes, for the node the seal named `name`. */
static JSValue park_host_object(JSContext *ctx, JSClassID class_id, uint32_t name, void *opaque)
{
    lxb_dom_node_t *n = dom_seal_node(name);

    (void)class_id; (void)opaque;
    return n ? node_wrap(ctx, n) : JS_UNDEFINED;
}

static void park_hex_bytes(const uint8_t *b, size_t n);
/* Every compiled program this document does not hold yet, as 'j' records. */
static void park_scripts_flush(void)
{
    JSRuntime *rt = JS_GetRuntime(pending_ctx());
    char head[48];

    for (uint32_t n = JS_CompiledScriptCount(rt); g_park_scripts_n < n; g_park_scripts_n++) {
        JSCompiledScriptView s;

        JS_CompiledScriptGet(rt, g_park_scripts_n, &s);
        DCHECK(s.realm != 0, "a compiled program's realm left the seal — JSRuntime.compiled holds sealed realms");
        snprintf(head, sizeof head, "j%u,%d,", s.realm, s.flags);
        park_open_rec();
        park_str(head);
        park_hex(s.name);
        park_str(",");
        park_hex_bytes((const uint8_t *)s.src, s.len);
        g_parked_census.scripts++;
    }
}

/* Each heap segment's park ordinal + 1 once written, PARK_SEG_UNWRITABLE when a part of it had no name. */
#define PARK_SEG_UNWRITABLE UINT32_MAX
static ParkPtrMap g_park_heap_segs;
static long g_park_heap_seg_n;

/* A record's roots: its values, and the closed cells written after them (one counted reference each). */
typedef struct { JSValue *v; int n, cap; void **cell; int n_cell, cap_cell; } ParkVals;
static void park_vals_put(ParkVals *pv, JSValue v)
{
    if (pv->n == pv->cap) {
        pv->cap = pv->cap ? pv->cap * 2 : 64;
        pv->v = realloc(pv->v, sizeof *pv->v * (size_t)pv->cap);
        CHECK(pv->v != NULL, "the cold tier could not grow a slot record's roots");
    }
    pv->v[pv->n++] = v;
}
static void park_cell_take(void *cell, void *arg)
{
    ParkVals *pv = arg;

    if (pv->n_cell == pv->cap_cell) {
        pv->cap_cell = pv->cap_cell ? pv->cap_cell * 2 : 16;
        pv->cell = realloc(pv->cell, sizeof *pv->cell * (size_t)pv->cap_cell);
        CHECK(pv->cell != NULL, "the cold tier could not grow a slot record's cell roots");
    }
    pv->cell[pv->n_cell++] = cell;
}
static void park_vals_free(ParkVals *pv)
{
    for (int i = 0; i < pv->n; i++) JS_FreeValue(pending_ctx(), pv->v[i]);
    for (int i = 0; i < pv->n_cell; i++) JS_VarRefUnref(pending_ctx(), pv->cell[i]);
    free(pv->v);
    free(pv->cell);
    memset(pv, 0, sizeof *pv);
}
static void park_val_take(JSValue v, void *arg) { park_vals_put(arg, v); }
/* One slot entry's roots, in the order park_slot_check reads them back. */
static void park_slot_roots(const CowSlotView *s, void *arg)
{
    JSContext *ctx = pending_ctx();
    ParkVals *pv = arg;

    park_vals_put(pv, JS_NewInt32(ctx, s->index));
    park_vals_put(pv, JS_NewInt32(ctx, s->existed));
    park_vals_put(pv, JS_NewInt32(ctx, s->base->flags));
    park_vals_put(pv, JS_NewInt32(ctx, s->cur->flags));
    park_vals_put(pv, JS_NewInt32(ctx, s->cur_state));
    park_vals_put(pv, JS_DupValue(ctx, s->obj));
    park_vals_put(pv, JS_AtomToValue(ctx, s->atom));
    park_vals_put(pv, JS_DupValue(ctx, s->base->value));
    park_vals_put(pv, JS_DupValue(ctx, s->base->getter));
    park_vals_put(pv, JS_DupValue(ctx, s->base->setter));
    park_vals_put(pv, JS_DupValue(ctx, s->cur->value));
    park_vals_put(pv, JS_DupValue(ctx, s->cur->getter));
    park_vals_put(pv, JS_DupValue(ctx, s->cur->setter));
}

static void park_hex_bytes(const uint8_t *b, size_t n)
{
    static const char H[] = "0123456789abcdef";
    for (size_t i = 0; i < n; i++) {
        char pair[2] = { H[b[i] >> 4], H[b[i] & 15] };
        park_raw(pair, 2);
    }
}

/* A gap of a cross-session survey, by name, into `k` under `prefix`; answers how many there were. */
static uint32_t park_cross_survey_gaps(JSFlowGraph *g, const char *prefix, ParkCrossKinds *k)
{
    JSContext *ctx = pending_ctx();
    char name[160], kind[200];
    uint32_t refs, n = JS_FlowGraphGap(ctx, g, UINT32_MAX, name, sizeof name, &refs);

    for (uint32_t i = 0; i < n; i++) {
        JS_FlowGraphGap(ctx, g, i, name, sizeof name, &refs);
        snprintf(kind, sizeof kind, "%s %s", prefix, name);
        park_cross_kind(k, kind);
    }
    return n;
}

/* The document's byte blobs: a recorded input's bytes (a program's text, a decoding program's reply, a reply's body
   buffer), each named once per document by content as `B<SHA-256 hex>,<length>` and by blob ordinal, in written
   order, by every record that holds those bytes ('y', 'Y', and a born object that is the reply store's buffer,
   `b=<blob>`). Found by their SHA-256 and confirmed by length and the whole digest, so no two byte sequences are
   ever taken for one. The bytes cross apart from the document (cold_park_blob), so a host stores each once by its
   digest however many documents name it, and hands them back before the resume (cold_park_blob_put). A written
   blob's bytes are kept until cold_free: on the disk tier (`key`), or resident where the tier refused them; a blob
   the dry walk named holds neither. */
typedef struct { uint64_t len; uint8_t sha[32]; uint64_t key; uint8_t *resident; } ParkBlob;
static ParkPtrMap g_park_blobs;   /* the digest's first eight bytes -> blob ordinal */
static uint64_t g_park_blob_bytes;   /* the lengths of the blobs the document names */
static ParkBlob *g_park_blob;
static uint32_t g_park_blob_n, g_park_blob_cap;
static uint8_t *g_park_blob_page;   /* the bytes cold_park_blob last read from the disk tier */
static size_t g_park_blob_page_cap;

/* The digest's first eight bytes as a pointer map's key, never the map's empty key 0. */
static uint64_t park_blob_key(const uint8_t sha[32])
{
    uint64_t key = 0;

    for (int i = 0; i < 8; i++) key = key << 8 | sha[i];
    return key | 1;
}
/* `e`'s bytes, kept for the host until cold_free: on the disk tier, or resident where it refused them. */
static void park_blob_keep(ParkBlob *e, const uint8_t *bytes, size_t len)
{
    EngineSpillPart part = { bytes, len };

    DCHECK(e->key == 0 && e->resident == NULL, "a park document's blob was kept twice");
    if (len > 0 && engine_spill_write(&part, 1, &e->key) == 0) return;
    e->key = 0;
    e->resident = malloc(len ? len : 1);
    CHECK(e->resident != NULL, "cold: OOM keeping a park document's blob for its host");
    memcpy(e->resident, bytes, len);
}

/* The ordinal of the blob holding the `len` bytes at `bytes`, its 'B' record written first where the document holds
   none. Called before the caller opens its own record. */
static uint32_t park_blob(const uint8_t *bytes, size_t len)
{
    ParkBlob t = { len, { 0 }, 0, NULL };
    SecureHash h;
    uint64_t key;
    uint32_t at;
    char head[2 + 64 + 24];

    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, bytes, len);
    secure_hash_finish(&h, t.sha, sizeof t.sha);
    key = park_blob_key(t.sha);
    for (at = park_map_get(&g_park_blobs, PARK_SERIAL_KEY(key)); at; at = 0) {
        const ParkBlob *e = &g_park_blob[at - 1];

        if (e->len == t.len && !memcmp(e->sha, t.sha, sizeof t.sha)) return at;
        key = 0;   /* two byte sequences under one key: the later is a blob of its own, found by no lookup */
    }
    if (g_park_blob_n == g_park_blob_cap) {
        g_park_blob_cap = g_park_blob_cap ? 2 * g_park_blob_cap : 16;
        g_park_blob = realloc(g_park_blob, sizeof *g_park_blob * g_park_blob_cap);
        CHECK(g_park_blob != NULL, "cold: OOM naming a park document's blobs");
    }
    g_park_blob[g_park_blob_n++] = t;
    if (key) park_map_put(&g_park_blobs, PARK_SERIAL_KEY(key), g_park_blob_n);
    if (!g_park_dry) {
        park_blob_keep(&g_park_blob[g_park_blob_n - 1], bytes, len);
        g_park_blob_bytes += len;
    }
    head[0] = 'B';
    for (int i = 0; i < 32; i++) snprintf(head + 1 + 2 * i, 3, "%02x", t.sha[i]);
    snprintf(head + 65, sizeof head - 65, ",%llu", (unsigned long long)len);
    park_open_rec();
    park_str(head);
    g_parked_census.blobs++;
    return g_park_blob_n;
}

/* The reply store's buffer `buf` (reply_bytes_holds), named in the born table by its 'b=<blob>' record: its bytes are a
   blob, written once per document, and every graph that reaches it names it. */
static void park_blob_buffer_name(JSValueConst buf)
{
    uint32_t have = 0;
    const uint8_t *p;
    char head[24];

    if (park_born_name(buf, &g_park_born)) return;
    p = JS_GetBufferBytes(buf, &have);
    snprintf(head, sizeof head, "b=%u", park_blob(p, have));
    park_open_rec();
    park_str(head);
    park_born_built(buf, &g_park_born);
    g_parked_census.born++;
}
/* The reply store buffers a gathering survey (park_blob_buffer_find) has met unnamed, while one runs. */
static ParkVals *g_park_blob_gather;
/* A survey's born_name that names what the born table `opaque` names and gathers, into g_park_blob_gather, each reply
   store buffer it meets unnamed, which park_blob_buffer_name then names. */
static uint32_t park_blob_buffer_find(JSValueConst v, void *opaque)
{
    uint32_t n = park_born_name(v, opaque);

    DCHECK(g_park_blob_gather != NULL, "a gathering survey's born_name ran with no gathering list installed");
    if (!n && reply_bytes_holds(v)) {
        ParkVals *bufs = g_park_blob_gather;

        for (int i = 0; i < bufs->n; i++)
            if (JS_VALUE_GET_PTR(bufs->v[i]) == JS_VALUE_GET_PTR(v)) return 0;
        park_vals_put(bufs, JS_DupValue(pending_ctx(), v));
    }
    return n;
}

/* Name every object the seal does not hold that `pv` reaches as an anchor at `floor` and the born table does not
   name, whatever its generation (a host-made object born after the seal is at generation 0): each one's 'b' record
   writes it, and everything it reaches by content that an earlier one did not, once. Each is written on its own,
   so one with a part no name reaches leaves the others' records written. False, with the gaps in `k`, when one of
   them has such a part. */
static bool park_born_name_all(const ParkVals *pv, uint32_t floor, ParkCrossKinds *k)
{
    JSContext *ctx = pending_ctx();
    JSFlowGraphRoots gr = { .vals = pv->v, .n_vals = pv->n, .cells = pv->cell, .n_cells = pv->n_cell };
    JSFlowGraph *g = JS_FlowGraphSurvey(ctx, &gr, floor);
    const JSValue *anchors;
    void *const *cells;
    uint32_t n = JS_FlowGraphAnchors(g, &anchors), nc = JS_FlowGraphCells(g, &cells);
    ParkVals fresh = { 0 };
    const JSFlowGraphCross x = { park_born_name, NULL, park_born_built, &g_park_born, true, park_script_name,
                                 NULL, park_host_name, NULL, park_timeline_name, NULL, park_born_cell_name, NULL,
                                 park_born_cell_built };
    bool ok = true;

    for (uint32_t i = 0; i < n; i++)
        if (JS_IsObject(anchors[i]) && !JS_BaselineName(JS_GetRuntime(ctx), anchors[i]) &&
            !park_born_name(anchors[i], &g_park_born))
            park_vals_put(&fresh, JS_DupValue(ctx, anchors[i]));
    for (uint32_t i = 0; i < nc; i++)
        if (!JS_BaselineCellName(JS_GetRuntime(ctx), cells[i]) && !park_born_cell_name(cells[i], &g_park_born)) {
            JS_VarRefRef(cells[i]);
            park_cell_take(cells[i], &fresh);
        }
    JS_FlowGraphFree(ctx, g);
    for (int i = 0; i < fresh.n; i++) {
        JSFlowGraph *s;
        size_t len;
        uint8_t *b;

        if (park_born_name(fresh.v[i], &g_park_born)) continue;   /* an earlier one's record wrote it */
        /* The reply store's buffers it reaches, the object itself among them, are named first by their blobs, so
           its record names each and never holds its bytes. */
        {
            ParkVals bufs = { 0 };
            const JSFlowGraphCross find = { park_blob_buffer_find, NULL, NULL, &g_park_born, true, park_script_name,
                                            NULL, park_host_name, NULL, park_timeline_name, NULL,
                                            park_born_cell_name, NULL, NULL };

            if (reply_bytes_holds(fresh.v[i])) park_vals_put(&bufs, JS_DupValue(ctx, fresh.v[i]));
            else {
                DCHECK(g_park_blob_gather == NULL, "a gathering survey began inside another");
                g_park_blob_gather = &bufs;
                JS_FlowGraphFree(ctx, JS_FlowGraphCrossSurvey(ctx, &fresh.v[i], 1, 0, &find));
                g_park_blob_gather = NULL;
            }
            for (int j = 0; j < bufs.n; j++) park_blob_buffer_name(bufs.v[j]);
            park_vals_free(&bufs);
            if (park_born_name(fresh.v[i], &g_park_born)) continue;
        }
        s = JS_FlowGraphCrossSurvey(ctx, &fresh.v[i], 1, 0, &x);
        if (park_cross_survey_gaps(s, "heap slot born", k)) {
            JS_FlowGraphFree(ctx, s);
            ok = false;
            continue;
        }
        JS_FlowGraphFree(ctx, s);
        b = JS_FlowGraphCrossWrite(ctx, &fresh.v[i], 1, 0, &x, &len);
        park_open_rec();
        park_str("b");
        park_hex_bytes(b, len);
        free(b);
        g_parked_census.born++;
    }
    /* …and each closed cell that is neither sealed nor named, a cell root built by content and named as it is. */
    for (int i = 0; i < fresh.n_cell; i++) {
        JSFlowGraph *s;
        size_t len;
        uint8_t *b;

        if (park_born_cell_name(fresh.cell[i], &g_park_born)) continue;
        s = JS_FlowGraphCrossSurveyCells(ctx, NULL, 0, &fresh.cell[i], 1, 0, &x);
        if (park_cross_survey_gaps(s, "heap slot born", k)) {
            JS_FlowGraphFree(ctx, s);
            ok = false;
            continue;
        }
        JS_FlowGraphFree(ctx, s);
        b = JS_FlowGraphCrossWriteCells(ctx, NULL, 0, &fresh.cell[i], 1, 0, &x, &len);
        park_open_rec();
        park_str("b");
        park_hex_bytes(b, len);
        free(b);
        g_parked_census.born++;
    }
    park_vals_free(&fresh);
    return ok;
}

/* Survey and write `pv` at `floor` after naming what it shares; the bytes are the caller's, NULL on a gap, whose
   kinds go to `k` under `prefix`. */
static uint8_t *park_slot_bytes(const ParkVals *pv, uint32_t floor, const char *prefix, ParkCrossKinds *k,
                                size_t *len)
{
    JSContext *ctx = pending_ctx();
    const JSFlowGraphCross x = { park_born_name, NULL, NULL, &g_park_born, false, park_script_name, NULL,
                                 park_host_name, NULL, park_timeline_name, NULL, park_born_cell_name };
    JSFlowGraph *s;
    bool ok;

    if (!park_born_name_all(pv, floor, k)) return NULL;
    s = JS_FlowGraphCrossSurveyCells(ctx, pv->v, pv->n, pv->cell, pv->n_cell, floor, &x);
    ok = park_cross_survey_gaps(s, prefix, k) == 0;
    JS_FlowGraphFree(ctx, s);
    return ok ? JS_FlowGraphCrossWriteCells(ctx, pv->v, pv->n, pv->cell, pv->n_cell, floor, &x, len) : NULL;
}

/* What a segment and its chain below it could not write: the gap kinds, owned, of every unwritten segment from
   it down (index + 1 in g_park_chain_gaps; 0 for a chain written whole). */
static ParkPtrMap g_park_chain_fail;
PAGED_DEFINE(ParkChainGaps, ParkCrossKinds)
#define PARK_CHAIN_GAPS_EMPTY { PAGED_INIT(ParkCrossKinds, reclaim_calloc) }
static ParkChainGaps g_park_chain_gaps = PARK_CHAIN_GAPS_EMPTY;
static uint32_t g_park_chain_gaps_n;
/* See cold.h. A freed segment can be named by no later record, and its address can be a new segment's. */
void cold_heap_seg_freed(const void *seg)
{
    DCHECK(!g_park_dry, "a heap segment was freed inside a dry walk of the park's writers, which runs no flow");
    park_map_del(&g_park_heap_segs, seg);
    park_map_del(&g_park_chain_fail, seg);
}
static void park_kinds_merge(ParkCrossKinds *into, const ParkCrossKinds *from)
{
    for (int i = 0; i < from->n; i++) park_cross_kind(into, from->kinds[i]);
    if (from->more) into->more = 1;
}
/* The unwritten segment `s` named in `fail` with what it (`own`) and the chain below it (`below`, its index + 1 here, 0
   for one written whole) could not write. */
static void park_chain_gap(ParkPtrMap *fail, const void *s, const ParkCrossKinds *own, uint32_t below)
{
    ParkCrossKinds *k;

    CHECK(ParkChainGaps_grow(&g_park_chain_gaps, (size_t)g_park_chain_gaps_n + 1),
          "the cold tier could not note an unwritten segment's gaps");
    k = ParkChainGaps_at(&g_park_chain_gaps, g_park_chain_gaps_n);
    park_kinds_merge(k, own);
    if (below) park_kinds_merge(k, ParkChainGaps_at(&g_park_chain_gaps, below - 1));
    park_map_put(fail, s, ++g_park_chain_gaps_n);
}
static void park_kinds_free(ParkCrossKinds *k)
{
    for (int i = 0; i < k->n; i++) free(k->kinds[i]);
    k->n = 0;
}

/* Write `seg` and every unwritten heap segment below it, base first, each on its own: a segment with a part no name
   reaches is not written and the ones above it still are, so a record's codec is exercised wherever its own parts
   are named. Answers `seg`'s name (0 when it is unwritten) and merges the gaps of its chain into `k`. A segment's
   entries reach only what was born before it froze, so every object in it is an anchor (the floor is the top
   generation). */
static uint32_t park_heap_chain(const void *seg, ParkCrossKinds *k)
{
    const void **walk = NULL;
    long n = 0, cap = 0;
    uint32_t id, fail;

    if (!seg) return 0;
    for (const void *s = seg; s && !park_map_get(&g_park_heap_segs, s); s = cow_seg_below(s)) {
        if (n == cap) {
            cap = cap ? cap * 2 : 32;
            walk = realloc(walk, sizeof *walk * (size_t)cap);
            CHECK(walk != NULL, "the cold tier could not grow its heap chain walk");
        }
        walk[n++] = s;
    }
    while (n) {
        const void *s = walk[--n], *below = cow_seg_below(s);
        uint32_t bid = below ? park_map_get(&g_park_heap_segs, below) : 0;
        uint32_t bfail = below ? park_map_get(&g_park_chain_fail, below) : 0;
        ParkCrossKinds own = { .n = 0 };
        ParkVals pv = { 0 };
        uint8_t *b;
        size_t len = 0;

        cow_slot_each(NULL, s, park_slot_roots, &pv);
        cow_state_cross_each(pending_ctx(), NULL, s, park_val_take, &pv);
        cow_map_cross_each(pending_ctx(), NULL, s, park_val_take, &pv);
        cow_cell_cross_each(pending_ctx(), NULL, s, park_val_take, park_cell_take, &pv);
        b = park_slot_bytes(&pv, UINT32_MAX, "heap slot", &own, &len);
        park_vals_free(&pv);
        if (b) {
            char head[64];

            int count = cow_entry_count(NULL, s);

            park_map_put(&g_park_heap_segs, s, (uint32_t)++g_park_heap_seg_n);
            if (bid && bid != PARK_SEG_UNWRITABLE)
                snprintf(head, sizeof head, "h%ld,%u,%d,", g_park_heap_seg_n - 1, bid - 1, count);
            else if (bid) snprintf(head, sizeof head, "h%ld,x,%d,", g_park_heap_seg_n - 1, count);
            else snprintf(head, sizeof head, "h%ld,-,%d,", g_park_heap_seg_n - 1, count);
            park_open_rec();
            park_str(head);
            park_hex_bytes(b, len);
            free(b);
            g_parked_census.heapsegs++;
        } else {
            park_map_put(&g_park_heap_segs, s, PARK_SEG_UNWRITABLE);
        }
        if (own.n || own.more || bfail) {
            if (!b) park_cross_kind(&own, "heap slot segment");
            park_chain_gap(&g_park_chain_fail, s, &own, bfail);
        }
        park_kinds_free(&own);
    }
    free(walk);
    id = park_map_get(&g_park_heap_segs, seg);
    fail = park_map_get(&g_park_chain_fail, seg);
    if (fail) park_kinds_merge(k, ParkChainGaps_at(&g_park_chain_gaps, fail - 1));
    return id == PARK_SEG_UNWRITABLE ? 0 : id;
}

/* The member's heap slots: its chain's segments before its flow record, and its head after it ('p', naming its
   nearest segment, `x` when that one is unwritten, and its entry count). The head's first PARK_HEAD_FIXED roots are
   the function the member drives, the body its claim was handed (flow.h's `fn`, `orphan_claim_fn`), its agent's
   queued jobs (flow_jobs_parked), its held closures (`orphan_held`) and its pending register (`pending`), in the
   head's write so an object its delta also reaches (a promise a reply settles, the navigable a response loads into) is
   built once. A register holding a host request is the gap `register host request`: its rendezvous is named by this
   session's mint and owed by this session's zone, so, as at a sale (engine.c's sale_unwritable), the member replays
   and asks again, and no restore installs a register the owed set must hold. Answers
   whether every slot entry it stands on is written; `head` is the head record's bytes, the caller's to emit. */
#define PARK_HEAD_FIXED 5
/* Whether the member's register is written: it holds a record, and none is a host request. */
static bool park_register_kept(const Flow *f)
{
    return !JS_IsUndefined(f->pending) && pending_count(f->pending) > 0 &&
           pending_count_kind(f->pending, FLOW_PENDING_HOSTREQ) == 0;
}
/* The jobs a park writes: a routed delivery's task is not one, since every park hands it back to the delivery queue
   first (flow_job_retract_external), which the 'm' records write. */
static int park_jobs_kept(const Flow *f) { return flow_jobs_held(f) - flow_job_external(f); }
static bool park_heap_slots(Flow *f, ParkCrossKinds *k, uint8_t **head, size_t *head_len, uint32_t *chain_id,
                            int *head_count)
{
    const CowDelta *d = f->delta;
    ParkVals pv = { 0 };
    const void *top;
    bool chain_ok;

    DCHECK(cow_baseline_shown(), "a member's heap slots were written while the heap shows a flow's writes — a "
                                 "shared object's body would carry them into every member that names it");
    *head = NULL;
    *chain_id = 0;
    *head_count = 0;
    DCHECK(f->orphan || (JS_IsUndefined(f->fn) && JS_IsUndefined(f->orphan_claim_fn)),
           "a member that is no drive holds a function to drive — `fn` is written where a drive's call is built");
    if (!JS_IsUndefined(f->pending) && pending_count_kind(f->pending, FLOW_PENDING_HOSTREQ) > 0)
        park_cross_kind(k, "register host request");
    if (!d) {
        if (park_register_kept(f)) park_cross_kind(k, "record register headless");
        if (!JS_IsUndefined(f->fn) || !JS_IsUndefined(f->orphan_claim_fn))
            park_cross_kind(k, "record function headless");
        if (park_jobs_kept(f)) park_cross_kind(k, "record jobs headless");
        if (!JS_IsUndefined(f->orphan_held)) park_cross_kind(k, "record held headless");
        return true;
    }
    *head_count = cow_entry_count(d, NULL);
    top = cow_delta_chain(d);
    *chain_id = park_heap_chain(top, k);
    chain_ok = !top || !park_map_get(&g_park_chain_fail, top);
    if (top && !*chain_id) *chain_id = PARK_SEG_UNWRITABLE;
    park_vals_put(&pv, JS_DupValue(pending_ctx(), f->fn));
    park_vals_put(&pv, JS_DupValue(pending_ctx(), f->orphan_claim_fn));
    park_vals_put(&pv, flow_jobs_parked(pending_ctx(), f));
    park_vals_put(&pv, JS_DupValue(pending_ctx(), f->orphan_held));
    park_vals_put(&pv, park_register_kept(f) ? JS_DupValue(pending_ctx(), f->pending) : JS_UNDEFINED);
    cow_slot_each(d, NULL, park_slot_roots, &pv);
    cow_state_cross_each(pending_ctx(), d, NULL, park_val_take, &pv);
    cow_map_cross_each(pending_ctx(), d, NULL, park_val_take, &pv);
    cow_cell_cross_each(pending_ctx(), d, NULL, park_val_take, park_cell_take, &pv);
    *head = park_slot_bytes(&pv, cow_delta_fork_gen(d), "heap slot", k, head_len);
    park_vals_free(&pv);
    return chain_ok && *head != NULL;
}

/* A flow's DOM delta in the cross-session form (dom_cow.h's DomCowCross): a node it created is named by the record
   that describes it (dom_seal.h's born names), so these come before every record that names one:
     N<id>,<0|1>,<base-id|->,<hex>  one block of a delta, by document ordinal in written order: a frozen segment
                                   (1), once per document, or a member's parked head (0), before its flow record;
                                   over the frozen block `base-id`, or the baseline.
   A block whose structure has a gap is not written, nor any block above it. An entry holds no JS value: an
   attribute's concolic value is its Attr's internal slot, which the heap records carry. */
static ParkPtrMap g_park_dom_segs;   /* a frozen block's ordinal + 1 once written, PARK_SEG_UNWRITABLE when not */
static ParkPtrMap g_park_dom_fail;   /* …and its chain's gaps, as g_park_chain_fail holds a heap segment's */
static long g_park_dom_block_n;
/* See cold.h. */
void cold_dom_seg_freed(const void *seg)
{
    DCHECK(!g_park_dry, "a DOM segment was freed inside a dry walk of the park's writers, which runs no flow");
    park_map_del(&g_park_dom_segs, seg);
    park_map_del(&g_park_dom_fail, seg);
}
static uint64_t park_dom_name(const lxb_dom_node_t *n, void *opaque)
{
    (void)opaque;
    return dom_seal_name(n);
}
static void park_dom_born(const lxb_dom_node_t *n, void *opaque)
{
    (void)opaque;
    (void)dom_seal_born(n);
}
static void park_dom_gap(const char *kind, void *opaque) { park_cross_kind(opaque, kind); }

/* One block's 'N' record; answers its ordinal, -1 when its structure has a gap. Its gaps go to `k`. */
static long park_dom_block(const void *seg, const void *head, int n, long base, ParkCrossKinds *k)
{
    const DomCowCross x = { .name = park_dom_name, .born = park_dom_born, .gap = park_dom_gap,
                            .timeline_name = park_timeline_name, .opaque = k };
    size_t len;
    uint8_t *b = dom_cow_cross_write(seg, head, n, &x, &len);
    char rec[64];
    long id;

    if (!b) return -1;
    id = g_park_dom_block_n++;
    if (base >= 0) snprintf(rec, sizeof rec, "N%ld,%d,%ld,", id, seg != NULL, base);
    else snprintf(rec, sizeof rec, "N%ld,%d,-,", id, seg != NULL);
    park_open_rec();
    park_str(rec);
    park_hex_bytes(b, len);
    free(b);
    g_parked_census.dom_blocks++;
    g_parked_census.dom_bytes += (long)len;
    return id;
}

/* Write `seg` and every unwritten frozen DOM block below it, base first, as park_heap_chain writes heap segments;
   answers `seg`'s value in g_park_dom_segs and merges the chain's gaps into `k`. A block over an unwritten one is
   not written: its entries name what that one's nodes would have been named. */
static uint32_t park_dom_chain(const void *seg, ParkCrossKinds *k)
{
    const void **walk = NULL;
    long n = 0, cap = 0;
    uint32_t fail;

    for (const void *s = seg; s && !park_map_get(&g_park_dom_segs, s); s = dom_cow_seg_below(s)) {
        if (n == cap) {
            cap = cap ? cap * 2 : 32;
            walk = realloc(walk, sizeof *walk * (size_t)cap);
            CHECK(walk != NULL, "the cold tier could not grow its DOM chain walk");
        }
        walk[n++] = s;
    }
    while (n) {
        const void *s = walk[--n], *below = dom_cow_seg_below(s);
        uint32_t bid = below ? park_map_get(&g_park_dom_segs, below) : 0;
        uint32_t bfail = below ? park_map_get(&g_park_dom_fail, below) : 0;
        ParkCrossKinds own = { .n = 0 };
        long id = bid == PARK_SEG_UNWRITABLE ? -1 : park_dom_block(s, NULL, 0, (long)bid - 1, &own);

        park_map_put(&g_park_dom_segs, s, id >= 0 ? (uint32_t)id + 1 : PARK_SEG_UNWRITABLE);
        if (own.n || own.more || bfail || id < 0) {
            if (id < 0 && bid != PARK_SEG_UNWRITABLE) park_cross_kind(&own, "dom segment");
            park_chain_gap(&g_park_dom_fail, s, &own, bfail);
        }
        park_kinds_free(&own);
    }
    free(walk);
    fail = seg ? park_map_get(&g_park_dom_fail, seg) : 0;
    if (fail) park_kinds_merge(k, ParkChainGaps_at(&g_park_chain_gaps, fail - 1));
    return seg ? park_map_get(&g_park_dom_segs, seg) : 0;
}

/* A stub other than a restoring one: its state is its sale's bytes (a written one) or gone (an unwritten one), never
   in this park's form, so its recipe replays it whatever its state's writers would find, and none of them runs on it
   (park_member_parts_end). */
static bool park_stub_replays(const Flow *f) { return flow_cold(f) && f->restore == NULL; }

/* The member's DOM delta: its chain, then its head as a block over the chain's top, before its flow record. A stub
   park_stub_replays names writes none. */
static void park_dom_member(Flow *f, ParkCrossKinds *k)
{
    const void *top = f->dom_base;
    uint32_t chain;

    DCHECK(f != flow_running() && dom_cow_baseline_shown(),
           "a member's DOM delta was written while the document shows a flow's writes");
    DCHECK(!park_stub_replays(f), "a stub's DOM delta was surveyed — its recipe replays it");
    if (f->dom_n == 0 && top == NULL) return;
    chain = park_dom_chain(top, k);
    if (chain == PARK_SEG_UNWRITABLE) return;
    if (park_dom_block(NULL, f->dom, f->dom_n, top ? (long)chain - 1 : -1, k) < 0)
        park_cross_kind(k, "dom head");
}

/* The standing of the register the member's head writes (park_heap_slots), the 'e<standing>' record after it: each
   record's in the outstanding set as one digit (pending_track_states, as a sale records it, and 3 for a keyed record in
   flight at the zone: pending_index_in_flight). `*standing` is malloc'd, one byte per record. */
static void park_register_standing(const Flow *f, uint8_t **standing, int *standing_n)
{
    *standing_n = pending_track_states(f->pending, standing);
    DCHECK(*standing_n == pending_count(f->pending), "a register's standing names another number of records");
    for (int i = 0; i < *standing_n; i++) {
        JSValue e = pending_entry(f->pending, i);

        if ((*standing)[i] == 2 && pending_index_in_flight(e)) (*standing)[i] = 3;
        JS_FreeValue(pending_ctx(), e);
    }
}

/* The path constraint in the cross-session form (concolic.h's concolic_pins_seg_write): each frozen segment once
   per document as `q<id>,<base-id|->,<hex>`, base first, and the member's blob as `n<seg-id|->,<hex>`, a field
   of the flow record before it. The table is keyed by the segment's serial, never its address, which a freed
   segment hands to a later one within the document's life. */
static ParkPtrMap g_park_pin_segs;
static long g_park_pin_seg_n;
#define PARK_PIN_KEY(s) ((const void *)(uintptr_t)concolic_pins_seg_serial(s))

static uint32_t park_pin_chain(const void *seg)
{
    const void **walk = NULL;
    long n = 0, cap = 0;

    for (const void *s = seg; s && !park_map_get(&g_park_pin_segs, PARK_PIN_KEY(s));
         s = concolic_pins_seg_below(s)) {
        if (n == cap) {
            cap = cap ? cap * 2 : 32;
            walk = realloc(walk, sizeof *walk * (size_t)cap);
            CHECK(walk != NULL, "the cold tier could not grow its path constraint chain walk");
        }
        walk[n++] = s;
    }
    while (n) {
        const void *s = walk[--n], *below = concolic_pins_seg_below(s);
        uint32_t bid = below ? park_map_get(&g_park_pin_segs, PARK_PIN_KEY(below)) : 0;
        char head[64];
        size_t len;
        uint8_t *b = concolic_pins_seg_write(s, &len);

        DCHECK(!below || bid, "a path constraint segment was written before the segment below it");
        park_map_put(&g_park_pin_segs, PARK_PIN_KEY(s), (uint32_t)++g_park_pin_seg_n);
        if (bid) snprintf(head, sizeof head, "q%ld,%u,", g_park_pin_seg_n - 1, bid - 1);
        else snprintf(head, sizeof head, "q%ld,-,", g_park_pin_seg_n - 1);
        park_open_rec();
        park_str(head);
        park_hex_bytes(b, len);
        free(b);
        g_parked_census.pinsegs++;
    }
    free(walk);
    return seg ? park_map_get(&g_park_pin_segs, PARK_PIN_KEY(seg)) : 0;
}

/* The member's path constraint: its chain's segments, then its blob over the top one. */
static void park_pins(Flow *f)
{
    uint32_t id = park_pin_chain(concolic_pins_blob_chain(f->pin_blob));
    char head[32];
    size_t len;
    uint8_t *b = concolic_pins_blob_write(f->pin_blob, &len);

    if (id) snprintf(head, sizeof head, "n%u,", id - 1);
    else snprintf(head, sizeof head, "n-,");
    park_open_rec();
    park_str(head);
    park_hex_bytes(b, len);
    free(b);
    g_parked_census.pinblobs++;
}

/* A member's program sequence (flow.h's `dyn` table and cursor) and its read sources (solver/source_cut.h), in the
   cross-session form. Each body and each cut is written once per document, before the first member's record that names
   it, keyed by its serial (a freed one's address is a later one's): `y<digest>,<decode record>,<text blob>` (the record
   of the reply decode that wrote the text, 0 for none), or for a body whose reply is still decoding (HTML §8.1.4.2
   Fetching scripts' decode, dyn_body_read_reply) `Y<hook>,<fallback label hex|->,<record>,<reply blob>`, either one's
   bytes by blob ordinal (park_blob), and a parser-executed script's body as its 'K' record (park_nested_shared), the
   three in one ordinal sequence, and `z<served>,<n>,<source hex>...`. A member's 'l', 'H' and 't' records follow its
   'a' and name them by document ordinal. Every name resolves in the resuming instance: a document by its name, a realm
   and an element by the seal's names, a body by its digest. A row the form cannot name is a gap of the member and
   writes no 'l'. */
static ParkPtrMap g_park_bodies, g_park_cuts;
static uint32_t g_park_body_n, g_park_cut_n;

/* One program row, by the names the record states: the body's ordinal, the document's name (NULL for none), the
   realm's and the element's seal names (0 for none), the row's id and arrival stamp, its address (NULL inline). */
typedef struct {
    uint32_t body, realm, el;
    int cand, type;
    const char *doc, *url;
    uint64_t id, run;
} ParkRow;
typedef struct { int script_i, last_compiled, n; uint64_t spin_row; ParkRow *row; } ParkRows;

static void park_put_hexn(ParkPut put, void *arg, const char *s, size_t n)
{
    static const char H[] = "0123456789abcdef";

    put(",", 1, arg);
    for (size_t i = 0; i < n; i++) {
        char pair[2] = { H[(unsigned char)s[i] >> 4], H[(unsigned char)s[i] & 15] };
        put(pair, 2, arg);
    }
}
static void park_rows_render(ParkPut put, void *arg, const ParkRows *r)
{
    char b[160];
    int n = snprintf(b, sizeof b, "l%d,%d,%llu,%d", r->script_i, r->last_compiled, (unsigned long long)r->spin_row,
                     r->n);

    put(b, (size_t)n, arg);
    for (int i = 0; i < r->n; i++) {
        const ParkRow *w = &r->row[i];

        n = snprintf(b, sizeof b, ",%u,%d,%d,%u,%u,%llu,%llu", w->body, w->cand, w->type, w->realm, w->el,
                     (unsigned long long)w->id, (unsigned long long)w->run);
        put(b, (size_t)n, arg);
        park_put_name(put, arg, w->doc);
        park_put_name(put, arg, w->url);
    }
}

/* A cut: whether a search has held it, then its sources. */
static void park_cut_render(ParkPut put, void *arg, int served, int n, char *const *srcs)
{
    char b[32];
    int k = snprintf(b, sizeof b, "z%d,%d", served, n);

    put(b, (size_t)k, arg);
    for (int i = 0; i < n; i++) park_put_hex(put, arg, srcs[i]);
}

/* A member's sources: `t<read>,<cuts>,<due>,<log>,<hold_on>,<hold_end>,<held>`, then each read source, each cut's
   ordinal, each source a read is parked to cut before, each delivery as
   `<occurrence>,<due>,<sender point>,<came>,<came slot>,<record hex>,<origin hex>` (PathDelivery), each held one. */
typedef struct {
    int nr, nc, nd, nl, hold_on, hold_end, nh;
    char *const *read, *const *due;
    const uint32_t *cut;
    const PathDelivery *log;   /* `nl` delivered, then `nh` held */
} ParkSources;
static void park_sources_render(ParkPut put, void *arg, const ParkSources *s)
{
    char b[96];
    int n = snprintf(b, sizeof b, "t%d,%d,%d,%d,%d,%d,%d", s->nr, s->nc, s->nd, s->nl, s->hold_on, s->hold_end, s->nh);

    put(b, (size_t)n, arg);
    for (int i = 0; i < s->nr; i++) park_put_hex(put, arg, s->read[i]);
    for (int i = 0; i < s->nc; i++) park_put_num(put, arg, s->cut[i]);
    for (int i = 0; i < s->nd; i++) park_put_hex(put, arg, s->due[i]);
    for (int i = 0; i < s->nl + s->nh; i++) {
        park_put_num(put, arg, s->log[i].occ);
        park_put_num(put, arg, s->log[i].at.due);
        park_put_num(put, arg, s->log[i].at.sent);
        park_put_num(put, arg, s->log[i].at.came);
        park_put_num(put, arg, s->log[i].at.came_slot);
        park_put_hex(put, arg, s->log[i].rec);
        park_put_hex(put, arg, s->log[i].org);
    }
}

/* The realm whose serial is `serial`, NULL for none live. */
static JSContext *park_realm_of_serial(uint64_t serial)
{
    JSContext *r = NULL;

    while ((r = JS_NextRealm(JS_GetRuntime(pending_ctx()), r)) != NULL)
        if (JS_GetContextSerial(r) == serial) return r;
    return NULL;
}

/* A body whose reply is still decoding, as its 'Y' record: the reply's bytes, the hook and fallback its decode
   began with (the fallback by its Encoding §4.2 Names and labels label, read only by the legacy hook) and the
   decode's record, which a reader drives a body over the same bytes to (park_body_reply_read). */
static void park_body_reply_rec(const DynBody *b)
{
    size_t n;
    EncHook hook;
    int fallback;
    const char *raw = dyn_body_reply(b, &n, &hook, &fallback);
    const uint32_t blob = park_blob((const uint8_t *)raw, n);
    char head[48];

    park_open_rec();
    snprintf(head, sizeof head, "Y%d", (int)hook);
    park_str(head);
    if (hook == ENC_HOOK_DECODE) park_put_hex(park_put_doc, NULL, encoding_name_ascii_lowercased(fallback));
    else park_str(",-");
    snprintf(head, sizeof head, ",%llu,%u", (unsigned long long)dyn_body_decode_done(b), blob);
    park_str(head);
}

/* The bodies of `f`'s parser-executed scripts (Flow's `nested`) this document does not hold yet, each as a 'K'
   record before the member's: `K<digest>,<realm>,<flags>,<name hex|->,<done>,<failed>,<n>[,<mark>]...,<text hex>`,
   the body by its content digest and the key it is stored under (dyn_body_intern_keyed: the realm by its seal
   name, step 34's base URL, the eval flags), then its compile's ended record (dyn_body_compile_record), which the
   member's paid compile names. A body whose realm has no seal name is a gap of the member and gets no ordinal. */
static void park_nested_shared(const Flow *f, ParkCrossKinds *k)
{
    for (int i = 0; i < f->nested_n; i++) {
        const DynBody *b = f->nested[i];
        const char *name;
        int flags, failed, keyed;
        uint32_t realm_name = 0, marks_n;
        const uint64_t *marks;
        JSContext *realm;
        char head[96];

        if (park_map_get(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(b)))) continue;
        keyed = dyn_body_store_key(b, &name, &flags);
        DCHECK(keyed && dyn_body_scope(b) != 0, "a member holds a parser-executed script's body that was not stored "
                                                 "with its compile key (engine_classic_script_body)");
        (void)keyed;
        realm = park_realm_of_serial(dyn_body_scope(b));
        if (realm) realm_name = JS_BaselineRealmName(realm);
        if (!realm) { park_cross_kind(k, "record nested body realm gone"); continue; }
        if (!realm_name) { park_cross_kind(k, "record nested body realm unnamed"); continue; }
        marks = dyn_body_compile_record(b, &marks_n, &failed);
        park_map_put(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(b)), ++g_park_body_n);
        park_open_rec();
        snprintf(head, sizeof head, "K%016llx,%u,%d", (unsigned long long)dyn_body_digest(b), realm_name, flags);
        park_str(head);
        park_put_name(park_put_doc, NULL, name);
        snprintf(head, sizeof head, ",%llu,%d,%u", (unsigned long long)dyn_body_compile_done(b), failed, marks_n);
        park_str(head);
        for (uint32_t m = 0; m < marks_n; m++) {
            snprintf(head, sizeof head, ",%llu", (unsigned long long)marks[m]);
            park_str(head);
        }
        park_str(",");
        park_hex_bytes((const uint8_t *)dyn_body_text(b), dyn_body_len(b));
        g_parked_census.program_bodies++;
    }
}

/* The member's 'H' record rendered into `out` (left empty when a body has no 'K' ordinal, a gap
   park_nested_shared counted): `H<n>`, then each body of its `nested` by ordinal. */
static void park_nested_render(ParkPut put, void *arg, int n, const uint32_t *ord)
{
    char b[24];
    int w = snprintf(b, sizeof b, "H%d", n);

    put(b, (size_t)w, arg);
    for (int i = 0; i < n; i++) park_put_num(put, arg, ord[i]);
}
static void park_rec_nested(const Flow *f, ParkBuf *out)
{
    uint32_t *ord = calloc((size_t)f->nested_n, sizeof *ord);

    CHECK(ord != NULL, "cold: OOM writing a member's parser-executed scripts' bodies");
    for (int i = 0; i < f->nested_n; i++) {
        ord[i] = park_map_get(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(f->nested[i])));
        if (!ord[i]) { free(ord); return; }
    }
    park_nested_render(park_put_buf, out, f->nested_n, ord);
    free(ord);
}

/* The bodies and cuts `f` names that this document does not hold yet, written before its record. */
static void park_rows_shared(const Flow *f)
{
    for (int i = 0; i < f->dyn_n; i++) {
        const DynBody *b = f->dyn[i];

        if (park_map_get(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(b)))) continue;
        park_map_put(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(b)), ++g_park_body_n);
        if (dyn_body_decoded(b)) {
            char head[64];
            const uint32_t blob = park_blob((const uint8_t *)dyn_body_text(b), dyn_body_len(b));

            park_open_rec();
            snprintf(head, sizeof head, "y%016llx,%llu,%u", (unsigned long long)dyn_body_digest(b),
                     (unsigned long long)dyn_body_decode_done(b), blob);
            park_str(head);
        } else {
            park_body_reply_rec(b);
        }
        g_parked_census.program_bodies++;
    }
    for (int i = 0; i < f->cuts_n; i++) {
        const struct SourceCut *c = f->cuts[i];
        char *const *srcs;
        int n = source_cut_srcs(c, &srcs);

        if (park_map_get(&g_park_cuts, PARK_SERIAL_KEY(source_cut_serial(c)))) continue;
        park_map_put(&g_park_cuts, PARK_SERIAL_KEY(source_cut_serial(c)), ++g_park_cut_n);
        park_open_rec();
        park_cut_render(park_put_doc, NULL, source_cut_served(c), n, srcs);
        g_parked_census.cuts++;
    }
}

/* The member's 'l' record rendered into `out` (left empty), or its gaps: a row whose realm or element has no
   cross-session name. */
static void park_rec_rows(const Flow *f, ParkCrossKinds *k, ParkBuf *out)
{
    ParkRows r = { f->script_i, f->last_compiled, f->dyn_n, f->spin_row, NULL };
    int gaps = 0;

    r.row = calloc((size_t)f->dyn_n, sizeof *r.row);
    CHECK(r.row != NULL, "cold: OOM writing a member's program rows");
    for (int i = 0; i < f->dyn_n; i++) {
        ParkRow *w = &r.row[i];
        JSContext *realm = f->dyn_realm[i] ? park_realm_of_serial(f->dyn_realm[i]) : NULL;

        w->body = park_map_get(&g_park_bodies, PARK_SERIAL_KEY(dyn_body_id(f->dyn[i])));
        DCHECK(w->body != 0, "a member's body was not written before its rows");
        w->cand = f->dyn_cand[i];
        w->type = f->dyn_type[i];
        w->doc = f->dyn_doc[i] ? world_doc_name(f->dyn_doc[i]) : NULL;
        w->url = f->dyn_url[i];
        DCHECK(!w->url || *w->url, "a program row's address is empty");
        w->id = f->dyn_id[i];
        w->run = f->dyn_run[i];
        w->realm = realm ? JS_BaselineRealmName(realm) : 0;
        w->el = f->dyn_el[i] ? dom_seal_name(lxb_dom_interface_node(f->dyn_el[i])) : 0;
        if (f->dyn_realm[i] && !realm) { park_cross_kind(k, "record program rows realm gone"); gaps++; }
        else if (realm && !w->realm) { park_cross_kind(k, "record program rows realm unnamed"); gaps++; }
        if (f->dyn_el[i] && !w->el) { park_cross_kind(k, "record program rows element unnamed"); gaps++; }
    }
    if (!gaps) park_rows_render(park_put_buf, out, &r);
    free(r.row);
}

static void park_rec_sources(const Flow *f)
{
    int nl = source_cut_log_n(f->deliv_log), nh = f->hold_on ? source_cut_log_n(f->hold) : 0;
    uint32_t *cut = calloc((size_t)f->cuts_n + 1, sizeof *cut);
    PathDelivery *log = calloc((size_t)(nl + nh) + 1, sizeof *log);
    ParkSources s;

    CHECK(cut && log, "cold: OOM writing a member's sources");
    DCHECK(f->hold_on || (f->hold == NULL && f->hold_end == 0), "a member holds no delivery hold and a hold's log");
    for (int i = 0; i < f->cuts_n; i++) {
        cut[i] = park_map_get(&g_park_cuts, PARK_SERIAL_KEY(source_cut_serial(f->cuts[i])));
        DCHECK(cut[i] != 0, "a member's cut was not written before its sources");
    }
    for (int i = 0; i < nl + nh; i++) log[i] = *source_cut_log_at(i < nl ? f->deliv_log : f->hold, i < nl ? i : i - nl);
    s = (ParkSources){ f->src_read_n, f->cuts_n, f->cut_due_n, nl, f->hold_on, f->hold_end, nh, f->src_read,
                       f->cut_due, cut, log };
    park_open_rec();
    park_sources_render(park_put_doc, NULL, &s);
    g_parked_census.sources++;
    free(cut);
    free(log);
}

/* The parts of a started member's flow record a restore rebuilds and no record writes, into `k`: its acts, a
   compile standing on a row's body, a candidate's, a kept layout and its peer arrivals' examples. Its scalars, assumptions, program rows, paid parses, reply
   trail and sources are the 'u', 'a', 'l', 'P', 'T' and 't' records', and its drive's values and queued jobs its
   head's. */
static void park_cross_record(const Flow *f, ParkCrossKinds *k)
{
    if (f->user_acts_n || f->acts_asked_n || f->readers_owed_n) park_cross_kind(k, "record user acts");
    if (f->in_compile) park_cross_kind(k, "record compile");
    if (f->cand_src) park_cross_kind(k, "record candidate");
    if (f->layout) park_cross_kind(k, "record kept layout");
    if (f->arrival_n) park_cross_kind(k, "record peer arrivals");
}

/* The reply records a member's register names (solver/reply_record.h), each written once per document before the
   member's record: `R<id>,<method>,<mode>,<referrer policy>,<referrer>,<url>,<credentials>,<has body>,<body
   digest>,<askers>,<reach>,<prov>,<driven>,<how>,<grants>,<reply>`, its strings in hex (`-` for none), the digest
   as 64 hex digits and the reply as one cross-session graph at the baseline's floor, in ascending id; or
   `R<id>,=<first>` for a record that says what the older record `first` does (reply_record_first). A reply no name
   reaches is the member's gap `register reply record` and its kind. */
static ParkPtrMap g_park_replies;
static void park_reply_render(ParkPut put, void *arg, uint64_t id, const ReplyRecordKey *k, const char *askers,
                              int reach, int prov, int driven, int how, const char *grants)
{
    static const char H[] = "0123456789abcdef";
    char b[48], dig[2 * REPLY_BODY_DIGEST_LEN + 1];
    int w = snprintf(b, sizeof b, "R%llu", (unsigned long long)id);

    put(b, (size_t)w, arg);
    park_put_name(put, arg, k->method);
    park_put_name(put, arg, k->mode);
    /* The empty referrer policy (Referrer Policy §3 "Referrer Policies") is `-`: a hex field is never empty. */
    park_put_name(put, arg, *k->referrer_policy ? k->referrer_policy : NULL);
    park_put_name(put, arg, k->referrer);
    park_put_name(put, arg, k->url);
    park_put_name(put, arg, k->credentials);
    for (int i = 0; i < REPLY_BODY_DIGEST_LEN; i++) {
        dig[2 * i] = H[k->body_digest[i] >> 4];
        dig[2 * i + 1] = H[k->body_digest[i] & 15];
    }
    dig[2 * REPLY_BODY_DIGEST_LEN] = 0;
    w = snprintf(b, sizeof b, ",%d,", k->has_body);
    put(b, (size_t)w, arg);
    put(dig, 2 * REPLY_BODY_DIGEST_LEN, arg);
    park_put_name(put, arg, askers);
    w = snprintf(b, sizeof b, ",%d,%d,%d,%d", reach, prov, driven, how);
    put(b, (size_t)w, arg);
    /* No grant is `-`: a hex field is never empty. */
    park_put_name(put, arg, *grants ? grants : NULL);
}
static void park_reply_same_render(ParkPut put, void *arg, uint64_t id, uint64_t first)
{
    char b[64];
    int w = snprintf(b, sizeof b, "R%llu,=%llu", (unsigned long long)id, (unsigned long long)first);

    put(b, (size_t)w, arg);
}
static void park_rec_reply(uint64_t id, ParkCrossKinds *k)
{
    const ReplyRecord *r;
    ReplyRecordKey key;
    ParkVals pv = { 0 };
    uint8_t *b;
    size_t len;

    DCHECK(!park_map_get(&g_park_replies, PARK_SERIAL_KEY(id)), "a reply record was asked to be written twice");
    r = reply_record_by_id(id);
    if (reply_record_first(r) != id) {
        const uint64_t first = reply_record_first(r), written = park_map_get(&g_park_replies, PARK_SERIAL_KEY(first));

        DCHECK(written != 0, "a reply record says what an older one does that the document has not reached — the "
                             "records are written in ascending id");
        park_map_put(&g_park_replies, PARK_SERIAL_KEY(id), written);
        if (written == 2) { park_cross_kind(k, "register reply record unwritten"); return; }
        park_open_rec();
        park_reply_same_render(park_put_doc, NULL, id, first);
        g_parked_census.replies++;
        return;
    }
    park_vals_put(&pv, reply_record_reply(pending_ctx(), r));
    b = park_slot_bytes(&pv, 0, "register reply record", k, &len);
    park_vals_free(&pv);
    park_map_put(&g_park_replies, PARK_SERIAL_KEY(id), b ? 1 : 2);
    if (!b) return;
    reply_record_key(r, &key);
    park_open_rec();
    park_reply_render(park_put_doc, NULL, id, &key, reply_record_askers(r), reply_record_reach(r),
                      reply_record_prov(r), reply_record_driven(r), (int)reply_record_how(r), reply_record_grants(r));
    park_str(",");
    park_hex_bytes(b, len);
    free(b);
    g_parked_census.replies++;
}
/* The reply records `f`'s register names, before the register's own record, with every record below the highest
   of them not yet asked: the store's records are written in ascending id, so the ids the resuming store issues
   keep the order they arrived in, which a trail's rows and engine_trail_arrivals compare by. A named record whose
   reply was not written is the member's gap. */
static uint64_t g_park_reply_hi;
static bool park_register_names(const Flow *f, uint64_t id)
{
    for (int i = 0, n = pending_count(f->pending); i < n; i++) {
        JSValue e = pending_entry(f->pending, i);
        bool is = (uint64_t)pending_get_int(e, PEND_REPLY_ID) == id;

        JS_FreeValue(pending_ctx(), e);
        if (is) return true;
    }
    return false;
}
/* …written until `bytes` were appended or none is left, answering true once none is. `lo` is the highest record written
   before the member. */
static bool park_register_replies(const Flow *f, ParkCrossKinds *k, uint64_t lo, size_t bytes)
{
    const size_t from = cold_park_bytes();
    uint64_t hi = 0;

    if (f->trail) hi = reply_trail_id(f->trail);   /* ids do not fall along a trail */
    for (int i = 0, n = JS_IsUndefined(f->pending) ? 0 : pending_count(f->pending); i < n; i++) {
        JSValue e = pending_entry(f->pending, i);
        uint64_t id = (uint64_t)pending_get_int(e, PEND_REPLY_ID);

        JS_FreeValue(pending_ctx(), e);
        if (id > hi) hi = id;
    }
    while (g_park_reply_hi < hi) {
        const uint64_t id = g_park_reply_hi + 1;
        ParkCrossKinds other = { .n = 0 };

        if (cold_park_bytes() - from >= bytes) return false;
        park_rec_reply(id, park_register_names(f, id) ? k : &other);
        park_kinds_free(&other);
        g_park_reply_hi = id;
    }
    /* A named record an earlier member's write could not carry: its kinds went to that member. */
    for (int i = 0, n = JS_IsUndefined(f->pending) ? 0 : pending_count(f->pending); i < n; i++) {
        JSValue e = pending_entry(f->pending, i);
        uint64_t id = (uint64_t)pending_get_int(e, PEND_REPLY_ID);

        JS_FreeValue(pending_ctx(), e);
        if (id && id <= lo && park_map_get(&g_park_replies, PARK_SERIAL_KEY(id)) == 2)
            park_cross_kind(k, "register reply record unwritten");
    }
    return true;
}

/* The member's paid parses (flow.h's flow_paid_at), one 'P' record after its 'l', rendered into `out`: `P<n>`, then
   each as `,<kind>,<key>,<len>,<amount>`, a program body's key as its 'y', 'Y' or 'K' ordinal and a sheet's as its
   content digest. A body no such record names is a gap and renders nothing. */
typedef struct { int n; const int *kind; const uint64_t *key, *len, *amount; } ParkPaid;
static void park_paid_render(ParkPut put, void *arg, const ParkPaid *pp)
{
    char b[96];
    int w = snprintf(b, sizeof b, "P%d", pp->n);

    put(b, (size_t)w, arg);
    for (int i = 0; i < pp->n; i++) {
        w = snprintf(b, sizeof b, ",%d,%llu,%llu,%llu", pp->kind[i], (unsigned long long)pp->key[i],
                     (unsigned long long)pp->len[i], (unsigned long long)pp->amount[i]);
        put(b, (size_t)w, arg);
    }
}
static void park_rec_paid(const Flow *f, ParkCrossKinds *k, ParkBuf *out)
{
    int n = flow_paid_n(f), *kind = calloc((size_t)n + 1, sizeof *kind);
    uint64_t *key = calloc((size_t)n + 1, sizeof *key), *len = calloc((size_t)n + 1, sizeof *len);
    uint64_t *amount = calloc((size_t)n + 1, sizeof *amount);
    bool named = true;

    CHECK(kind && key && len && amount, "cold: OOM writing a member's paid parses");
    for (int i = 0; i < n; i++) {
        FlowPaidKind pk;

        flow_paid_at(f, i, &pk, &key[i], &len[i], &amount[i]);
        kind[i] = (int)pk;
        if (pk == FLOW_PAID_SHEET_UNITS) continue;
        key[i] = park_map_get(&g_park_bodies, PARK_SERIAL_KEY(key[i]));
        if (!key[i]) named = false;
    }
    if (named) park_paid_render(park_put_buf, out, &(ParkPaid){ n, kind, key, len, amount });
    else park_cross_kind(k, "record paid parses body unnamed");
    free(kind); free(key); free(len); free(amount);
}

/* The members' reply trails (flow.h's `trail` and `trail_seen`). Members share their trails' rows, so a row is
   written once per document: a 'V' record, `V<base>,<n>`, then its rows oldest first as
   `,<slot>,<id>,<reply clock>,<due>`, which take the next document ordinals from 1 and stand over the row `base` (0 for
   none). Then the member's 'T' record, after its 'P': `T<mark>,<row>`, the ordinal of its newest row, 0 for none. An
   id is this session's, carried by the 'R' record before it; the mark is the newest record an 'R' record wrote at or
   below the trail's, and every record a member's register names is at or below the highest one asked
   (park_register_replies), so the resumed trail has passed exactly the parks it holds rows for. A trail over a row
   whose record no 'R' record wrote is a gap. */
static ParkPtrMap g_park_trail_rows;   /* each row met, by its serial: its ordinal, or PARK_TRAIL_GAP */
static uint32_t g_park_trail_row_n;
#define PARK_TRAIL_GAP UINT32_MAX
typedef struct { uint32_t base; int n; const int64_t *slot; const uint64_t *id; const int64_t *work, *due; } ParkTrailRows;
static void park_trail_rows_render(ParkPut put, void *arg, const ParkTrailRows *t)
{
    char b[96];
    int w = snprintf(b, sizeof b, "V%u,%d", t->base, t->n);

    put(b, (size_t)w, arg);
    for (int i = 0; i < t->n; i++) {
        w = snprintf(b, sizeof b, ",%lld,%llu,%lld,%lld", (long long)t->slot[i], (unsigned long long)t->id[i],
                     (long long)t->work[i], (long long)t->due[i]);
        put(b, (size_t)w, arg);
    }
}
/* The ordinal of the trail `head`, its rows no earlier member's trail held written first; PARK_TRAIL_GAP where one
   of its rows is a gap. */
static uint32_t park_trail_rows(const ReplyTrailRow *head)
{
    const ReplyTrailRow *r;
    const ReplyTrailRow **row;
    int64_t *slot, *work, *due;
    uint64_t *id;
    uint32_t base = 0;
    int n = 0, i, named;

    for (r = head; r && !(base = park_map_get(&g_park_trail_rows, PARK_SERIAL_KEY(reply_trail_serial(r))));
         r = reply_trail_up(r))
        n++;
    if (!n) return base;
    row = calloc((size_t)n, sizeof *row);
    slot = calloc((size_t)n, sizeof *slot);
    work = calloc((size_t)n, sizeof *work);
    due = calloc((size_t)n, sizeof *due);
    id = calloc((size_t)n, sizeof *id);
    CHECK(row && slot && work && due && id, "cold: OOM writing the rows of a reply trail");
    for (i = n, r = head; i > 0; r = reply_trail_up(r)) row[--i] = r;
    for (named = 0; base != PARK_TRAIL_GAP && named < n; named++) {
        id[named] = reply_trail_id(row[named]);
        if (park_map_get(&g_park_replies, PARK_SERIAL_KEY(id[named])) != 1) break;
        slot[named] = reply_trail_slot(row[named]);
        work[named] = reply_trail_clock(row[named]);
        due[named] = reply_trail_due(row[named]);
    }
    if (named) {
        park_open_rec();
        park_trail_rows_render(park_put_doc, NULL, &(ParkTrailRows){ base, named, slot, id, work, due });
        g_parked_census.trail_rows++;
    }
    for (i = 0; i < n; i++) {
        base = i < named ? ++g_park_trail_row_n : PARK_TRAIL_GAP;
        park_map_put(&g_park_trail_rows, PARK_SERIAL_KEY(reply_trail_serial(row[i])), base);
    }
    free(row); free(slot); free(work); free(due); free(id);
    return base;
}
static void park_trail_render(ParkPut put, void *arg, uint64_t mark, uint32_t row)
{
    char b[48];

    put(b, (size_t)snprintf(b, sizeof b, "T%llu,%u", (unsigned long long)mark, row), arg);
}
static void park_rec_trail(const Flow *f, ParkCrossKinds *k, ParkBuf *out)
{
    uint64_t mark = f->trail_seen < g_park_reply_hi ? f->trail_seen : g_park_reply_hi;
    const uint32_t row = park_trail_rows(f->trail);

    while (mark && park_map_get(&g_park_replies, PARK_SERIAL_KEY(mark)) != 1) mark--;
    if (row != PARK_TRAIL_GAP) park_trail_render(park_put_buf, out, mark, row);
    else park_cross_kind(k, "record reply trail record unwritten");
}

/* The member's gap set as its census found it, the record before its flow record: `i-` for a member that never
   ran, else `i<n>` and each gap's name in hex, so the resume decides restore or replay in one place
   (park_member_restores) before it rebuilds the member's flow. */
static void park_gaps_render(ParkPut put, void *arg, int n, char *const *kinds)
{
    char b[24];
    int w = n < 0 ? snprintf(b, sizeof b, "i-") : snprintf(b, sizeof b, "i%d", n);

    put(b, (size_t)w, arg);
    for (int i = 0; i < n; i++) park_put_hex(put, arg, kinds[i]);
}
static void park_rec_gaps(const ParkCrossKinds *k)
{
    park_open_rec();
    park_gaps_render(park_put_doc, NULL, k ? k->n : -1, k ? k->kinds : NULL);
    g_parked_census.gapsets++;
}

/* The part of a started member's gap set no writer's outcome decides, into `k`: the parts of its delta, frames,
   agents and flow record with no cross-session writer. A stub park_stub_replays names is the gap `stub written` or
   `stub unwritten` in place of its delta's kinds. A member with any of these replays whatever its state's writers
   would find, so park_member_parts runs none of them on it. */
static void park_member_shape_gaps(Flow *f, ParkCrossKinds *k)
{
    DCHECK(f->started, "an unstarted member's gap set was surveyed — its record is `i-` and names no part");
    if (park_stub_replays(f)) park_cross_kind(k, f->sold ? "stub written" : "stub unwritten");
    /* A member re-executing below its recorded coordinate stands mid-replay: what its delta holds is a prefix its
       recipe rebuilds, not the state its counters are written as (park_reached), so it replays again. */
    else if (flow_in_prefix(f)) park_cross_kind(k, "replay below its coordinate");
    else if (f->delta) {
        CowDeltaKinds c;

        cow_delta_kinds((const CowDelta *)f->delta, &c);
        if (c.coro) park_cross_kind(k, "heap coro");
        for (int i = 0; c.states && i < cow_state_kind_count(); i++)
            if ((c.states >> i & 1) && !cow_state_kind_crosses(i) && !cow_state_kind_is_host_rec(i)) {
                char sk[48];
                snprintf(sk, sizeof sk, "heap state %s", cow_state_kind_name(i));
                park_cross_kind(k, sk);
            } else if ((c.states >> i & 1) && !cow_state_kind_crosses(i)) {
                /* A component record is named by the site that captures its layout, so the next writer is
                   chosen by which component members hold; `unnamed` is a layout that states a cross-session form
                   whose record names a target with no name in another process. */
                for (int r = 0; r < c.host_rec_n; r++) {
                    const char *file;
                    int line;
                    char sk[160];

                    cow_host_rec_site_of(c.host_recs[r], &file, &line);
                    snprintf(sk, sizeof sk, "heap state hostRec %s:%d%s", file, line,
                             cow_host_rec_crosses(c.host_recs[r]) ? " unnamed" : "");
                    park_cross_kind(k, sk);
                }
                if (c.host_recs_more) park_cross_kind(k, "heap state hostRec more");
            }
    }
    if (f->parked) park_cross_kind(k, "frame");
    for (int a = 0; a < f->n_agents; a++)
        if (f->agents[a].frame || f->agents[a].parked) park_cross_kind(k, "frame");
    if (f->n_agents != 1) park_cross_kind(k, "agents");
    /* The acts its recipe states have no record, so a restored path would state a fire without them. */
    if (f->recipe_acts_n) park_cross_kind(k, "recipe acts");
    park_cross_record(f, k);
}

/* The rest of a started member's gap set, after its writers ran: its heap slots unwritten (`slots` false) where its
   delta holds some. */
static void park_member_slot_gap(const Flow *f, ParkCrossKinds *k, bool slots)
{
    CowDeltaKinds c;

    if (slots || !f->delta || park_stub_replays(f)) return;
    cow_delta_kinds((const CowDelta *)f->delta, &c);
    if (c.slots || c.cells) park_cross_kind(k, "heap slot");
}

/* One member into the census, consuming `kinds`, its gap set (park_member_parts_end). */
static void park_cross_census(const Flow *f, ParkCrossKinds *kinds)
{
    if (!f->started) { g_cross.unstarted++; park_rec_gaps(NULL); park_kinds_free(kinds); return; }
    park_rec_gaps(kinds);
    if (kinds->n) g_cross.replays++; else g_cross.restorable++;
    for (int i = 0; i < kinds->n; i++) {
        int j;
        for (j = 0; j < g_cross_gaps_n; j++) if (!strcmp(g_cross_gaps[j].name, kinds->kinds[i])) break;
        if (j == g_cross_gaps_n) {
            ParkCrossGap *grown = realloc(g_cross_gaps, sizeof *grown * (size_t)(j + 1));
            CHECK(grown != NULL, "cold: OOM growing the cross-session gap tally");
            g_cross_gaps = grown;
            g_cross_gaps[j].name = kinds->kinds[i];
            g_cross_gaps[j].n = 0;
            g_cross_gaps_n++;
        } else {
            free(kinds->kinds[i]);
        }
        g_cross_gaps[j].n++;
    }
    kinds->n = 0;
}

void cold_park_cross(ColdParkCross *out) { *out = g_cross; }

long cold_park_born_count(bool (*is)(JSValueConst v))
{
    long n = 0;

    for (uint32_t i = 0; i < g_park_born.n; i++) n += is(*ParkBornObjs_at(&g_park_born.objs, i));
    return n;
}

void cold_park_cross_gaps_json(JsonBuf *b)
{
    json_buf_raw(b, "{");
    for (int i = 0; i < g_cross_gaps_n; i++)
        json_buf_printf(b, "%s\"%s\":%ld", i ? "," : "", g_cross_gaps[i].name, g_cross_gaps[i].n);
    json_buf_raw(b, "}");
}

/* A member's records beside its flow record, rendered by the writers that find its gaps, and the gap set those
   writers and its own parts leave: what cold_park_flow writes and park_restorable_count counts, in one walk. Shared
   records go to the document as each writer meets them; the head, register, row and paid records are the caller's
   to write, and park_parts_free frees what is left. */
typedef struct {
    ParkCrossKinds kinds;
    bool state;   /* whether its state's writers ran: its shape lets it restore */
    bool slots;
    uint8_t *slot_head, *standing;
    size_t slot_head_len;
    int standing_n, slot_count;
    uint32_t slot_chain;
    uint64_t reply_lo;   /* the highest reply record written before this member */
    ParkBuf rows_rec, nested_rec, paid_rec, trail_rec;
} ParkParts;
/* The records a member's own record follows, in three parts: what is written before its reply records, those
   (park_member_replies, which rests), and the rest. */
static void park_member_parts_begin(Flow *f, ParkParts *p)
{
    *p = (ParkParts){ .slots = true, .reply_lo = g_park_reply_hi };
    if (f->started) park_member_shape_gaps(f, &p->kinds);
    /* A member its shape already makes replay has no state record written: the resume releases what a replaying
       member's records rebuilt unread (park_member_end). */
    const bool state = p->state = f->started && p->kinds.n == 0;

    /* The programs compiled so far, which a closure any record after this writes may name. */
    if (f->started) park_scripts_flush();
    /* Its DOM delta first, which names the nodes it created for every record after it. */
    if (state) park_dom_member(f, &p->kinds);
    /* The heap slots it stands on, in the cross-session form: shared parts before its record, its head after. */
    if (state)
        p->slots = park_heap_slots(f, &p->kinds, &p->slot_head, &p->slot_head_len, &p->slot_chain, &p->slot_count);
    if (p->slot_head && park_register_kept(f)) park_register_standing(f, &p->standing, &p->standing_n);
}
static bool park_member_replies(const Flow *f, ParkParts *p, size_t bytes)
{
    return !(p->standing || f->trail) || park_register_replies(f, &p->kinds, p->reply_lo, bytes);
}
static void park_member_parts_end(Flow *f, ParkParts *p)
{
    park_rows_shared(f);
    park_nested_shared(f, &p->kinds);
    if (f->dyn_n) park_rec_rows(f, &p->kinds, &p->rows_rec);
    if (f->nested_n) park_rec_nested(f, &p->nested_rec);
    if (flow_paid_n(f)) park_rec_paid(f, &p->kinds, &p->paid_rec);
    if (f->trail || f->trail_seen) park_rec_trail(f, &p->kinds, &p->trail_rec);
    if (f->started) park_member_slot_gap(f, &p->kinds, p->slots);
    if (p->kinds.more) park_cross_kind(&p->kinds, "+more");
}
static void park_parts_free(ParkParts *p)
{
    free(p->slot_head);
    free(p->standing);
    free(p->rows_rec.b);
    free(p->nested_rec.b);
    free(p->paid_rec.b);
    free(p->trail_rec.b);
    park_kinds_free(&p->kinds);
}

/* The names a park document has given (its born objects, heap segments, reply records, bodies, cuts and programs)
   and its census: the state a writer's gaps and counts read. park_names_aside moves them into `s` and installs
   copies; park_names_back frees the copies and puts `s` back, so what a dry walk names is forgotten with it. */
typedef struct {
    ParkBorn born;
    ParkPtrMap heap_segs, chain_fail, replies, bodies, cuts;
    ParkChainGaps chain_gaps;
    uint32_t chain_gaps_n, body_n, cut_n, scripts_n;
    long heap_seg_n;
    uint64_t reply_hi;
    ColdParked census;
    ParkPtrMap dom_segs, dom_fail;
    long dom_block_n;
    uint32_t dom_born;
    ParkPtrMap blobs;
    uint32_t blob_n;
    ParkPtrMap trail_rows;
    uint32_t trail_row_n;
} ParkNames;
static ParkPtrMap park_map_copy(const ParkPtrMap *m)
{
    ParkPtrMap c = { 0 };

    for (uint32_t i = 0; i < m->made; i++) {
        const ParkMapEntry *e = ParkMapEntries_at(&m->e, i);

        if (e->k) park_map_put(&c, e->k, e->v);
    }
    return c;
}
static void park_names_aside(ParkNames *s)
{
    JSContext *ctx = pending_ctx();

    *s = (ParkNames){ g_park_born, g_park_heap_segs, g_park_chain_fail, g_park_replies, g_park_bodies, g_park_cuts,
                      g_park_chain_gaps, g_park_chain_gaps_n, g_park_body_n, g_park_cut_n, g_park_scripts_n,
                      g_park_heap_seg_n, g_park_reply_hi, g_parked_census, g_park_dom_segs, g_park_dom_fail,
                      g_park_dom_block_n, dom_seal_born_count(), g_park_blobs, g_park_blob_n, g_park_trail_rows,
                      g_park_trail_row_n };
    g_park_born.objs = (ParkBornObjs){ PAGED_INIT(JSValue, reclaim_calloc) };
    CHECK(ParkBornObjs_grow(&g_park_born.objs, s->born.n), "cold: OOM copying a park document's born objects");
    for (uint32_t i = 0; i < s->born.n; i++)
        *ParkBornObjs_at(&g_park_born.objs, i) = JS_DupValue(ctx, *ParkBornObjs_at(&s->born.objs, i));
    g_park_born.map = park_map_copy(&s->born.map);
    g_park_born.cells = (ParkBornCells){ PAGED_INIT(void *, reclaim_calloc) };
    CHECK(ParkBornCells_grow(&g_park_born.cells, s->born.n_cells), "cold: OOM copying a park document's born cells");
    for (uint32_t i = 0; i < s->born.n_cells; i++) {
        void *cell = *ParkBornCells_at(&s->born.cells, i);

        JS_VarRefRef(cell);
        *ParkBornCells_at(&g_park_born.cells, i) = cell;
    }
    g_park_born.cell_map = park_map_copy(&s->born.cell_map);
    g_park_heap_segs = park_map_copy(&s->heap_segs);
    g_park_dom_segs = park_map_copy(&s->dom_segs);
    g_park_dom_fail = park_map_copy(&s->dom_fail);
    g_park_chain_fail = park_map_copy(&s->chain_fail);
    g_park_replies = park_map_copy(&s->replies);
    g_park_bodies = park_map_copy(&s->bodies);
    g_park_cuts = park_map_copy(&s->cuts);
    g_park_blobs = park_map_copy(&s->blobs);
    g_park_trail_rows = park_map_copy(&s->trail_rows);
    g_park_chain_gaps = (ParkChainGaps)PARK_CHAIN_GAPS_EMPTY;
    CHECK(ParkChainGaps_grow(&g_park_chain_gaps, s->chain_gaps_n), "cold: OOM copying a park document's chain gaps");
    for (uint32_t i = 0; i < s->chain_gaps_n; i++)
        park_kinds_merge(ParkChainGaps_at(&g_park_chain_gaps, i), ParkChainGaps_at(&s->chain_gaps, i));
}
static void park_chain_gaps_free(void)
{
    for (uint32_t i = 0; i < g_park_chain_gaps_n; i++) park_kinds_free(ParkChainGaps_at(&g_park_chain_gaps, i));
    ParkChainGaps_free(&g_park_chain_gaps);
    g_park_chain_gaps_n = 0;
}
static void park_names_back(ParkNames *s)
{
    park_born_free(&g_park_born);
    park_map_free(&g_park_heap_segs);
    park_map_free(&g_park_dom_segs);
    park_map_free(&g_park_dom_fail);
    park_map_free(&g_park_chain_fail);
    park_map_free(&g_park_replies);
    park_map_free(&g_park_bodies);
    park_map_free(&g_park_cuts);
    park_map_free(&g_park_blobs);
    park_map_free(&g_park_trail_rows);
    park_chain_gaps_free();
    g_park_born = s->born;
    g_park_heap_segs = s->heap_segs;
    g_park_dom_segs = s->dom_segs;
    g_park_dom_fail = s->dom_fail;
    g_park_dom_block_n = s->dom_block_n;
    dom_seal_born_truncate(s->dom_born);
    g_park_chain_fail = s->chain_fail;
    g_park_replies = s->replies;
    g_park_bodies = s->bodies;
    g_park_cuts = s->cuts;
    g_park_blobs = s->blobs;
    g_park_trail_rows = s->trail_rows;
    g_park_trail_row_n = s->trail_row_n;
    for (uint32_t i = s->blob_n; i < g_park_blob_n; i++)
        DCHECK(g_park_blob[i].key == 0 && g_park_blob[i].resident == NULL,
               "a blob the dry walk named kept its bytes, which only a written blob does");
    g_park_blob_n = s->blob_n;   /* the table's entries past it were named by the dry walk alone */
    g_park_chain_gaps = s->chain_gaps;
    g_park_chain_gaps_n = s->chain_gaps_n;
    g_park_body_n = s->body_n;
    g_park_cut_n = s->cut_n;
    g_park_scripts_n = s->scripts_n;
    g_park_heap_seg_n = s->heap_seg_n;
    g_park_reply_hi = s->reply_hi;
    g_parked_census = s->census;
}

static Flow *park_member_at(int k);
/* How many members a park taken now writes restorable (ColdParkCross's `restorable`): the park's own writers over a
   copy of the document's names, in the order the park writes the members, with no record reaching the document. A
   held snapshot is skipped, since every park sheds it unwritten. Requires the heap at the baseline. */
static long park_restorable_count(void)
{
    ParkNames saved;
    Flow *f;
    long n = 0;

    DCHECK(!g_park_dry, "a dry walk of the park's writers began inside another");
    park_names_aside(&saved);
    g_park_dry = true;
    cow_kinds_walk_begin();
    for (int i = 0; (f = park_member_at(i)) != NULL; i++) {
        ParkParts p;

        int funded;

        if (f->standby_of) continue;
        funded = engine_park_fund_begin();
        park_member_parts_begin(f, &p);
        (void)park_member_replies(f, &p, SIZE_MAX);
        park_member_parts_end(f, &p);
        if (f->started && p.kinds.n == 0) n++;
        park_parts_free(&p);
        engine_park_fund_end(funded);
    }
    cow_kinds_walk_end();
    g_park_dry = false;
    park_names_back(&saved);
    return n;
}

long cold_park_restorable(void)
{
    long n;

    DCHECK(flow_running() == NULL && cow_baseline_shown() && dom_cow_baseline_shown(),
           "the park's restorable members were counted with a flow's writes on the heap or the document — a shared "
           "object's body would read as that flow's, so engine_host_baseline comes first");
    n = park_restorable_count();
    g_preview_census.asks_restorable++;
    if (n > 0) g_preview_census.asks_with_restorable++;
    DCHECKF(g_preview_census.asks_with_restorable <= g_preview_census.asks_restorable,
            "the restorable count answered positive at %ld ask(s) of %ld — each ask raises both on the lines above",
            g_preview_census.asks_with_restorable, g_preview_census.asks_restorable);
    return n;
}

/* How many acts of each list the park document states, by list. */
static int *g_park_acts;
static int g_park_acts_n;

/* The person's acts `f`'s path re-executes: each of its list no earlier member's record named, as
   `L<list>,<act hex>` in order (act_replay_list_add), then `A<list>`, the hold for its next and each it performed with
   the point it took it at (park_act_taken). A member its own instance's list holds no act for writes nothing. */
static void park_rec_acts(const Flow *f)
{
    const int list = f->person.list;
    char rec[16 + PARK_ACT_MAX];
    int wrote;

    if (!act_replay_parked(f)) return;
    if (list >= g_park_acts_n) {
        g_park_acts = realloc(g_park_acts, (size_t)(list + 1) * sizeof *g_park_acts);
        CHECK(g_park_acts != NULL, "cold: OOM naming the person's acts a park states");
        while (g_park_acts_n <= list) g_park_acts[g_park_acts_n++] = 0;
    }
    for (; g_park_acts[list] < act_replay_list_n(list); g_park_acts[list]++) {
        park_open_rec();
        snprintf(rec, sizeof rec, "L%d,", list);
        park_str(rec);
        park_hex(act_replay_list_text(list, g_park_acts[list]));
        g_parked_census.acts++;
    }
    park_open_rec();
    wrote = snprintf(rec, sizeof rec, "A%d", list);
    park_act_taken(rec + wrote, NULL, &f->person.hold);
    park_str(rec);
    for (int k = 0; k < f->person.n; k++) {
        ActHold hold;
        const PathPoint at = act_replay_point(&f->person, k, &hold);

        park_act_taken(rec, &at, &hold);
        park_str(rec);
    }
    g_parked_census.acts++;
}

/* Where the document stood before a member's records. */
typedef struct {
    size_t len;
    long recs;
    uint32_t blobs;
    uint64_t blob_bytes;
    ColdParked census;
    ColdParkCross cross;
#if APICLIENT_DEV
    uint64_t digest;
#endif
} ParkMark;
static ParkMark park_mark(void)
{
    return (ParkMark){ g_park_len, g_park_recs, g_park_blob_n, g_park_blob_bytes, g_parked_census, g_cross,
#if APICLIENT_DEV
                       g_park_stream_digest,
#endif
    };
}

/* A whole-frontier park between two of its rests: the member it writes next, and what its end checks the residue
   against: the preview a host may have evicted on, and the census and cross-session counts before the first member
   (each accumulates across the several parks a session may take). `restorable_asked`: a host chose its moment by
   cold_park_restorable, so the dry walk of the writers is run once more and compared. `member` is a member whose
   write rests among its reply records, `begun`: its chain's ordinal, its parts, and where the document stood
   before it. */
static struct {
    bool open;
    int next;
    ColdPreview would;
    ColdParked before;
    ColdParkCross cross_before;
    long deep_written, restorable_would, left, members;
    bool restorable_asked;
    struct { bool begun; long id; ParkParts parts; ParkMark mark; } member;
} g_park_run;

static void park_member_begin(Flow *f)
{
    const void *seg;

    DCHECK(!g_park_run.member.begun, "a member's write began inside another's");
    DCHECK(f != NULL, "the cold tier was asked to write the recipe of no flow at all");
    DCHECK(!g_park_dry, "a member was written inside a dry walk of the park's writers");
    /* THE NAMESPACE THE RESIDUE RESUMES INTO IS THE FIRST THING IN IT. Before any segment ordinal and before
       any flow, because both are read back in one forward pass and a flow rebuilt before the generation is
       installed mints under the ended session's names. */
    park_gen_rec();
    /* THE RUNNING FLOW'S PATH IS NOT IN ITS BLOB. decide.c keeps the live flow's evolving vector in its own
       globals and only a suspend freezes it into the chain, so a park taken with this flow still switched in
       would write its recipe from the chain it stood on at its LAST suspend — every arm it has taken since, and
       every sibling those arms imply, silently absent from the path it resumes on. Asked PER FLOW rather than
       of the scheduler, because a partial park writes a tail while a different flow legitimately holds the
       thread; what may not be written is the one flow whose state is not in its own blob. */
    DCHECK(f != flow_running(),
           "the flow the scheduler is switched INTO was written to the park document — its decision state is "
           "live in decide.c and not in its blob, so its recipe would be short every arm it has taken since its "
           "last suspend");
    /* WRITTEN ONCE. The host stores ONE value per bundle, so a flow named twice in it comes back as TWO flows
       standing on the same path — a duplicate of itself that re-forks every branch it already took, growing the
       frontier on every visit. This is the once-per-session assert the whole-frontier park used to make about
       the DOCUMENT (`g_park == NULL`), said about the FLOW instead: the document is appended to now, and it is
       the flow that may not be in it twice. */
    DCHECK(!f->paged,
           "a flow was written to the park document twice — the host stores one value per bundle, so the second "
           "record resumes it as a SECOND flow standing on the same path, which re-forks every branch it has "
           "already taken and grows a duplicate of the frontier on every visit");
    /* WHAT A RECIPE CANNOT CARRY IS ASSERTED HERE, at the one point where it would otherwise be written
       out wrong — never softened into a flow that resumes as something else. An @S CANDIDATE SESSION used to
       be on this list; it is a record kind now (park_rec_cand below), which is what the crash asked for. */
    /* A ROUTED DELIVERY USED TO BE ON THIS LIST TOO, and it is off it for the reason the candidate is: it is a
       record kind now ('m', park_rec_deliver below), which is what that crash asked for in as many words —
       "park it as one (the record and the sender origin the trusted zone stamped are both text)". A document
       with an outstanding cross-document delivery had NO LEGAL MOVE under RAM pressure while this stood. */
    /* AND THE OTHER HALF OF THAT SHAPE, WHICH OWES AN ANSWER. flow.h says a cross-agent operation "is the same
       shape as the delivery above and for the same reason, with one thing added" — the asking instance's flow
       is SUSPENDED on the answer this one's program will produce. Dropping the record therefore does not merely
       lose this flow's work: it parks a flow in ANOTHER instance forever, on a completion nothing will ever
       send.
       A TOKEN MAY NEVER ENTER A RECIPE, which is why this is not a record kind and must not become one: a
       token is the trusted zone's name for an entry in its in-memory routing table, it carries no generation,
       and it does not outlive that zone's session — strictly shorter than this residue's life. A recipe
       carrying one would emit, on resume, an answer under a name that zone never minted, which is the
       identical defect the 'g' record closes for a WorldId and remote_object.c REFUSES for an export id. So
       the question is HANDED BACK before any park, per flow (engine.c's engine_retract_flow), and the two
       asserts below state that it was rather than tolerating what it was supposed to have removed.
       TWO ASSERTS AND NOT ONE, because `flow_owes_answer` is a disjunction — an operation still QUEUED on the
       arrival slot, or one already STARTED with its token on a program's row — and a single assert over both
       would report whichever fired under the message written for the other. Two facts with two failure modes;
       one mechanism closes them. */
    DCHECK(flow_perform_pending(f) == 0,
           "a flow was parked still holding an UNSTARTED cross-agent operation — the park hands every question "
           "back to the trusted zone before it writes anything (engine_retract_flow), so an entry here is a "
           "question the zone has been told it owns and this instance is about to page out anyway");
    /* AND STARTED IS NOT A DIFFERENT KIND OF DEBT, which is what the refusal that stood here asked to be told.
       A half-run peer program is not different from every other suspended frame this tier regenerates, and the
       reason is OWNERSHIP: its partial work is this flow's own COW delta, and the delta LEAVES WITH THE FLOW,
       so a program abandoned at the park has produced nothing that outlives the park. What the peer is owed is
       not a value either — HTML §7.2.1.3.5 "CrossOriginGet ( O, P, Receiver )" ends "Return ? Call(getter,
       Receiver)", so what this instance owes is a CALL, and a call abandoned before it completes has been made
       zero times. The zone re-asks and it is made once. */
    DCHECK(!flow_owes_answer(f),
           "a flow was parked still holding a STARTED cross-agent operation — its program's row still carries "
           "the zone's rendezvous token, which may not be written into a recipe (it is the zone's name, it has "
           "no generation, and it does not outlive that zone's session), so the hand-back that runs before "
           "every park (engine_retract_flow) did not reach this row and the flow that ASKED for it, in another "
           "instance, stays suspended on an answer nothing will ever send");
    /* And the queued jobs: the head writes the ones the member's code caused (park_heap_slots), and a replay
       re-causes them. A routed delivery's §9.3.3 task is the one job this flow's code did not cause, and its
       arguments are a live MessageEvent init with no identity outside this session; both parks hand it back to
       `deliver_q` as the [record, senderOrigin, due, sent] entry it was made from before they reach here
       (flow_job_retract_external), so it is written as an 'm' record and delivered again on resume. */
    DCHECK(flow_job_external(f) == 0,
           "a flow was parked holding a routed delivery's §9.3.3 task — engine_park_step and the pager hand "
           "every such task back to `deliver_q` (flow_job_retract_external) before the park, so this park was "
           "reached by a door that did not");
    DCHECK(f->standby_of == NULL, "a held snapshot was parked — every park sheds the standbys first");
    for (int i = 0; i < f->cuts_n; i++)
        DCHECK(source_cut_standby(f->cuts[i]) == NULL,
               "a parked member's cut still holds its standby — every park sheds it");
    DCHECK(!f->started || f->dec_blob != NULL,
           "a flow that has RUN was parked with no suspended decision state — its path is unrecorded, so "
           "its record would name no segment and it would resume as a from-baseline flow, re-exploring the "
           "un-forked path and never reaching the branch it was suspended past");

    seg = f->dec_blob ? decide_blob_seg(f->dec_blob) : NULL;
    g_park_run.member.id = seg ? park_emit_chain(seg) : -1;
    /* The worlds its chain names, before any record holding a closure one of them built. */
    if (f->started) park_rec_worlds(f);
    /* The records a census finds gaps in are rendered before the flow record, so its gap set can follow it. */
    park_member_parts_begin(f, &g_park_run.member.parts);
    g_park_run.member.begun = true;
}

/* Writes the member `f` until `bytes` were appended among its reply records, which the first member to stand on a
   trail writes for all, or to its end, answering true once it is written. */
static bool cold_park_flow(Flow *f, size_t bytes)
{
    char rec[64];
    ParkParts *const p = &g_park_run.member.parts;
    long id;

    if (!g_park_run.member.begun) park_member_begin(f);
    if (!park_member_replies(f, p, bytes)) return false;
    park_member_parts_end(f, p);
    id = g_park_run.member.id;
    /* THE REWARD TRAVELS WITH THE FLOW because the ONE global frontier is ordered by it across sessions —
       §scheduler's "a high-value flow suspended last week resumes ahead of a low-value fresh one today".
       It is what the flow's fork FAMILY emitted (solver/flow.h's flow_reward), which is history and not a live
       value, so it is the one number here that is neither re-derived nor re-fetched, and it is what breaks the
       tie at the instant a resumed frontier starts: every member is then unrun (cpu 0, full optimism bonus), so
       without it the WFQ would pick by registry position and call that value-of-information.
       A PARK SPLITS A FAMILY INTO ONE ACCOUNT PER RECORD, which is a property of the tier and not a defect in
       it. A live family's arms share one account; each arm parked separately rebuilds as its own from-baseline
       flow founding its own family, so N parked arms of one family come back as N accounts each carrying the
       family's whole reward. That is the same inflation the paragraph below describes and it is answered the
       same way — every resumed member is inflated in proportion to what its account emitted, so the ORDER,
       which is the only thing a weight decides, is preserved. What would NOT be preserved is the alternative:
       parking a share would make a resumed frontier's order depend on how many of one family's arms the tier
       happened to have room for, which is a fact about the disk share and not about the flows.
       A REPLAY RE-EMITS, so a resumed flow is credited again for findings it is carrying credit for. That
       is a real inflation and it is deliberately not corrected here: it applies to every resumed flow in
       proportion to what it emitted, so the ORDER — which is the only thing a weight decides — is the one
       this number exists to preserve. Correcting it would mean deciding which of this session's emissions
       were "the same finding" as last session's, which is a question about the SERVER's surface today, not
       about the flow. */
    DCHECK(flow_reward(f) == flow_reward(f) && flow_reward(f) >= 0.0 && flow_reward(f) < 1e300,
           "a flow was parked with a reward that is not a number the WFQ can order by — a NaN compares "
           "false in both directions, so the resumed frontier's order would depend on array position, and "
           "an infinity does not survive the round trip as a number at all");
    /* The re-fire its 'c' record names, before the first such record. */
    if (f->cand_refire) park_rec_refire(f->cand_refire);
    /* Its gap set before its record, so the resume knows whether it restores when it rebuilds the flow. */
    park_cross_census(f, &p->kinds);
    /* THE SAME TWO-WAY CHOICE THE PREVIEW MAKES, made by the same function — it was an if/else chain here and
       the preview would have been a second copy of it, which is how the two ends of one round trip come to
       disagree about what a flow is. */
    switch (park_kind_of(f)) {
    case PARK_KIND_CAND:
        /* AN @S CANDIDATE PARKS AS ITS SUBSTITUTION AND ITS PATH — see park_rec_cand. */
        park_rec_cand(f, id);
        g_parked_census.cands++;
        break;
    case PARK_KIND_VFY:
        park_rec_vfy(f, id);
        g_parked_census.cands++;   /* a candidate session, as the preview counts it */
        break;
    case PARK_KIND_FLOW:
        if (id < 0) snprintf(rec, sizeof rec, "f-,%.17g", flow_reward(f));
        else        snprintf(rec, sizeof rec, "f%ld,%.17g", id, flow_reward(f));
        park_rec(rec);
        g_parked_census.flows++;
        break;
    }
    park_rec_counters(f);
    park_rec_scalars(f);
    if (f->dec_blob) park_rec_decision(f);
    if (f->assumed_slots_n || f->env_slots_n) park_rec_assumed(f);
    if (p->rows_rec.n) {
        park_open_rec();
        park_raw(p->rows_rec.b, p->rows_rec.n);
        g_parked_census.program_rows++;
    }
    if (p->nested_rec.n) {
        park_open_rec();
        park_raw(p->nested_rec.b, p->nested_rec.n);
        g_parked_census.program_rows++;
    }
    if (p->paid_rec.n) {
        park_open_rec();
        park_raw(p->paid_rec.b, p->paid_rec.n);
        g_parked_census.paid++;
    }
    if (p->trail_rec.n) {
        park_open_rec();
        park_raw(p->trail_rec.b, p->trail_rec.n);
        g_parked_census.trails++;
    }
    if (f->src_read_n || f->cuts_n || f->cut_due_n || f->deliv_log || f->hold_on) park_rec_sources(f);
    /* …AND WHICH FUNCTION THIS FLOW IS DRIVING, if it is driving one. See park_rec_orphan for why this is a
       field bound by position and not a third arm of the choice above.
       THE LOCATOR NAMES THE FUNCTION THE FLOW ACTUALLY HOLDS, checked here rather than assumed from the stamp:
       this is the one place both halves of the pair are in one hand, and the failure it catches is the whole
       failure mode of the record — a name that does not match its function resumes a drive of the WRONG body
       under this flow's recorded arms, which runs, emits, and is wrong in a way nothing downstream can see.
       Asked only of a drive that HAS its function: a resumed one that has not yet been handed one carries the
       locator alone, which is exactly the state this record exists to create. */
    if (f->orphan) {
        DCHECK(!JS_IsUndefined(f->fn) || f->orphan_want || f->sold != NULL,
               "a driven orphan holds no function, is not waiting for one and is no written stub (whose bytes hold "
               "it) — so this flow lost its function while still claiming to be driving it and its record would "
               "name a body nothing in this session is calling");
        DCHECK(JS_IsUndefined(f->fn) || engine_drive_named(pending_ctx(), f->fn, f->orphan_hash),
               "a driven orphan's recorded locator does not name the function it is driving — the record about "
               "to be written would send a later session to a different body and run this flow's recorded path "
               "through code that never took it");
        DCHECK(f->orphan_claim_at >= 1 || JS_IsUndefined(f->fn),
               "a drive that has built no call holds a function");
        DCHECK(f->orphan_claim_at <= f->orphan_chain_n &&
                   f->orphan_hash == (f->orphan_claim_at ? f->orphan_chain[f->orphan_claim_at - 1] : 0),
               "a drive's running body is not the last member of its chain whose call it built, which is how a "
               "restore names it");
        park_rec_orphan(f);
    }
    /* …AND WHICH SENDING TIMELINES THIS ONE IS IN, BEFORE THE MESSAGES IT STILL OWES, because the commitments
       are what decide whether it may make them. A resumed flow that lost them would re-admit a message its own
       timeline had foreclosed and deliver both arms of one sender branch — the fabrication the delivery-time
       fork exists to prevent, re-created by the park. It is a fact ABOUT the flow and so a positional field
       like the orphan locator above, never a kind: being in a sender's arm is not an alternative to being a
       flow or a candidate. */
    {
        JSContext *qctx = pending_ctx();
        int n = flow_world_commits(f), k;

        for (k = 0; k < n; k++) {
            JSValue e = flow_world_commit_at(f, k);
            JSValue vv = JS_GetPropertyUint32(qctx, e, 0);
            JSValue tv = JS_GetPropertyUint32(qctx, e, 1);
            JSValue av = JS_GetPropertyUint32(qctx, e, 2);
            const char *vec = JS_ToCString(qctx, vv);

            CHECK(vec != NULL,
                  "the cold tier could not read which sending timeline a flow is in — a commitment that "
                  "cannot be written is a resumed timeline that will accept the sender arm it did not take");
            DCHECK(JS_VALUE_GET_TAG(av) == JS_TAG_INT,
                   "a flow being parked holds a commitment with no small-integer minting mechanism — the row "
                   "states which mechanism minted the flow on the other side of its branch (flow.h's "
                   "FlowCommitArm) and this tier may not invent one, so a row without it would be written "
                   "out as FLOW_COMMIT_ARM_NONE and come back as a refusal that defers to nobody");
            park_rec_commit(vec, JS_VALUE_GET_INT(tv), (FlowCommitArm)JS_VALUE_GET_INT(av), flow_world_commit_point(e));
            g_parked_census.commits++;
            JS_FreeCString(qctx, vec);
            JS_FreeValue(qctx, vv);
            JS_FreeValue(qctx, tv);
            JS_FreeValue(qctx, av);
            JS_FreeValue(qctx, e);
        }
    }
    /* …AND THE MESSAGES THIS TIMELINE WAS HANDED AND HAS NOT DELIVERED, immediately after its own record and
       in queue order, because the reader binds each to the flow it last rebuilt. Written for BOTH kinds: a
       candidate session is an ordinary member of the frontier and a peer posts to it like any other. */
    {
        JSContext *qctx = pending_ctx();
        int q = flow_deliver_pending(f), k;

        for (k = 0; k < q; k++) {
            JSValue e = flow_deliver_entry(f, k);
            JSValue rv = JS_GetPropertyUint32(qctx, e, 0);
            JSValue ov = JS_GetPropertyUint32(qctx, e, 1);
            const char *record = JS_ToCString(qctx, rv);
            const char *origin = JS_ToCString(qctx, ov);

            CHECK(record != NULL && origin != NULL,
                  "the cold tier could not read a routed delivery off the flow it is parking — a message that "
                  "cannot be written is one the resumed session never receives");
            park_rec_deliver(record, origin, flow_deliver_entry_at(e));
            g_parked_census.delivers++;
            JS_FreeCString(qctx, record);
            JS_FreeCString(qctx, origin);
            JS_FreeValue(qctx, rv);
            JS_FreeValue(qctx, ov);
            JS_FreeValue(qctx, e);
        }
    }
    /* And the operations its path took, in take order, as `M<0|1|2><take clock>,<asker point>,<record hex>`: owed
       (0; a member parked mid-replay still owes the rest), performed (1), or performed with its question handed back
       (2, its program not yet answered: a replay re-performs it, a restore runs the program on), the reply clock its
       take stood at, where its replay re-performs it once the arrival slot stands there too, and the asker's point
       the edge accepted it at (flow.h's `op_log`, `op_at`, `op_sent`). */
    for (int k = 0; k < f->op_log_n; k++) {
        char at[48];

        DCHECK(f->op_state[k] != FLOW_OP_OPEN && f->op_token[k] == NULL,
               "a parked path's log holds an operation still owing its peer an answer — the hand-back before every "
               "park turns each into a handed-back take and strips a re-ask's token (engine_retract_span)");
        park_open_rec();
        park_str(k >= f->op_done ? "M0" : f->op_state[k] == FLOW_OP_HANDED_BACK ? "M2" : "M1");
        snprintf(at, sizeof at, "%lld,%lld,", (long long)f->op_at[k], (long long)f->op_sent[k]);
        park_str(at);
        park_hex(f->op_log[k]);
        g_parked_census.performed++;
    }
    /* …then the questions it held queued when the park handed them back, in queue order, as `M30,<record hex>`
       (flow.h's `op_back`): untaken, so no clock. */
    for (int k = 0; k < f->op_back_n; k++) {
        park_open_rec();
        park_str("M30,");
        park_hex(f->op_back[k]);
        g_parked_census.performed++;
    }
    /* And its journal: each document joined to its agent as `J<0|1><due>,<name hex>` (whether this run had taken it), named
       by its world-registry name, which its join and a replay of its creating history mint alike, and each refusal
       as `D<park slot>,<due>,<request hex>,<reason hex>`. */
    for (int k = 0; k < journal_n(&f->journal, JOURNAL_JOIN); k++) {
        const JournalEntry *e = journal_at(&f->journal, JOURNAL_JOIN, k);
        char due[24];

        park_open_rec();
        park_str(k < f->joins_taken ? "J1" : "J0");
        snprintf(due, sizeof due, "%lld,", (long long)e->due);
        park_str(due);
        park_hex(world_doc_name((uint32_t)e->name));
        g_parked_census.joins++;
    }
    for (int k = 0; k < journal_n(&f->journal, JOURNAL_REFUSAL); k++) {
        const JournalEntry *e = journal_at(&f->journal, JOURNAL_REFUSAL, k);
        char at[48];

        park_open_rec();
        snprintf(at, sizeof at, "D%lld,%lld,", (long long)e->name, (long long)e->due);
        park_str(at);
        park_hex(e->text[0]);
        park_str(",");
        park_hex(e->text[1]);
        g_parked_census.declines++;
    }
    park_rec_acts(f);
    /* AND THE DOCUMENT STILL ADDS UP AFTER THE LAST RECORD THIS FLOW WROTE. park_open_rec asks BEFORE a
       record and so can never see one, and a host that calls only this primitive — a PARTIAL self-park under
       RAM pressure — never reaches cold_park's ask at all, so without this a per-flow park is checked to its
       penultimate record and no further. */
    if (p->slot_head) {
        char head[32];

        if (p->slot_chain == PARK_SEG_UNWRITABLE) snprintf(head, sizeof head, "px,%d,", p->slot_count);
        else if (p->slot_chain) snprintf(head, sizeof head, "p%u,%d,", p->slot_chain - 1, p->slot_count);
        else snprintf(head, sizeof head, "p-,%d,", p->slot_count);
        park_open_rec();
        park_str(head);
        park_hex_bytes(p->slot_head, p->slot_head_len);
        g_parked_census.heads++;
    }
    if (p->standing) {
        park_open_rec();
        park_str("e");
        for (int i = 0; i < p->standing_n; i++) park_raw(&"0123"[p->standing[i]], 1);
        g_parked_census.registers++;
    }
    park_parts_free(p);
    if (f->pin_blob && p->state) park_pins(f);
    park_doc_agrees();
    f->paged = 1;   /* its recipe exists: flow_release may now let its parked continuation go (flow.h) */
    g_park_run.member.begun = false;
    return true;
}

/* A member's records were taken back out of the document, which names what they alone defined no more (park_cut). */
static bool g_park_was_cut;
static uint64_t g_park_room = UINT64_MAX;
void cold_park_set_room(uint64_t bytes) { g_park_room = bytes; }
long cold_park_left(void) { return g_park_run.left; }
long cold_park_members(void) { return g_park_run.members; }

/* The members a park with a stated room writes, by registry index, most valuable first; empty without one, which writes
   them in the registry's order. */
PAGED_DEFINE(ParkOrder, uint32_t)
static ParkOrder g_park_order = { PAGED_INIT(uint32_t, reclaim_calloc) };
static bool park_order_before(uint32_t a, uint32_t b)
{
    const double x = flow_weight(flow_at((int)a)), y = flow_weight(flow_at((int)b));

    return x != y ? x > y : a < b;
}
/* The entry at `i` of the heap [0, n), whose root is the member of least value, moved to its place. */
static void park_order_sift(uint32_t i, uint32_t n)
{
    for (uint32_t c; (c = 2 * i + 1) < n; i = c) {
        uint32_t *at = ParkOrder_at(&g_park_order, i), *down, least;

        if (c + 1 < n && park_order_before(*ParkOrder_at(&g_park_order, c), *ParkOrder_at(&g_park_order, c + 1))) c++;
        down = ParkOrder_at(&g_park_order, c);
        if (!park_order_before(*at, *down)) return;
        least = *down;
        *down = *at;
        *at = least;
    }
}
static void park_order_make(void)
{
    const uint32_t n = (uint32_t)flow_count();

    ParkOrder_free(&g_park_order);
    if (g_park_room == UINT64_MAX || !n) return;
    CHECK(ParkOrder_grow(&g_park_order, n), "the cold tier could not order the members of a park");
    for (uint32_t i = 0; i < n; i++) *ParkOrder_at(&g_park_order, i) = i;
    for (uint32_t i = n / 2; i-- > 0;) park_order_sift(i, n);
    for (uint32_t end = n; end-- > 1;) {
        uint32_t *root = ParkOrder_at(&g_park_order, 0), *last = ParkOrder_at(&g_park_order, end), least = *root;

        *root = *last;
        *last = least;
        park_order_sift(0, end);
    }
}
/* The `k`-th member the park writes, NULL past the last. */
static Flow *park_member_at(int k)
{
    return g_park_order.p.n && k < flow_count() ? flow_at((int)*ParkOrder_at(&g_park_order, (size_t)k)) : flow_at(k);
}
/* What the document takes of the store: its records and the blobs they name. */
static uint64_t park_stored_bytes(void) { return cold_park_bytes() + g_park_blob_bytes; }

/* Takes the records of `f`, the member written since `m`, back out of the document, and leaves `f` out of it. The names
   those records gave stay given, so nothing may be written after: a record would name what the document lost. */
static void park_cut(const ParkMark *m, Flow *f)
{
    DCHECK(f->paged && m->len < g_park_len && m->blobs <= g_park_blob_n, "a park was cut back to no earlier point");
    while (g_park_len > m->len) {
        const size_t over = g_park_len - m->len, take = over < g_park_open_len ? over : g_park_open_len;
        ParkSealed *e;

        g_park_open_len -= take;
        g_park_len -= take;
        if (g_park_len == m->len) break;
        e = &g_park_sealed[--g_park_sealed_n];
        if (e->resident) {
            free(g_park_open);
            g_park_open = e->resident;
        } else {
            engine_spill_read(e->key, 0, (uint8_t *)g_park_open, e->len);
            engine_spill_drop(e->key, e->len);
            g_park_spilled--;
        }
        g_park_open_len = e->len;
    }
    while (g_park_blob_n > m->blobs) {
        ParkBlob *b = &g_park_blob[--g_park_blob_n];

        if (b->key) engine_spill_drop(b->key, b->len);
        free(b->resident);
    }
    g_park_blob_bytes = m->blob_bytes;
    g_park_recs = m->recs;
    g_parked_census = m->census;
    g_cross = m->cross;
#if APICLIENT_DEV
    g_park_stream_digest = m->digest;
#endif
    f->paged = 0;
    f->park_left = true;
    g_park_was_cut = true;
#if APICLIENT_DEV
    {
        size_t held = g_park_open_len;

        for (long i = 0; i < g_park_sealed_n; i++) held += g_park_sealed[i].len;
        DCHECKF(held == m->len && g_park_len == m->len,
                "a park cut back to %zu byte(s) holds %zu in its blocks and counts %zu — the records taken out are not "
                "exactly the last member's", m->len, held, g_park_len);
    }
#endif
    park_doc_agrees();
}

void cold_park_begin(void)
{
    DCHECK(!g_park_was_cut, "a park began in a document a member was taken back out of, whose names it would reuse");
    DCHECK(!g_park_run.open, "a whole-frontier park began inside another");
    memset(&g_park_run, 0, sizeof g_park_run);
    g_park_run.open = true;
    g_park_run.cross_before = g_cross;
    g_park_run.restorable_asked = APICLIENT_DEV && g_preview_census.asks_restorable > 0;
    cold_stood_drop();
    g_park_stood_read = cold_census(&g_park_stood);
    cold_park_preview(&g_park_run.would);
    cold_parked(&g_park_run.before);
    /* The heap and the document show the baseline while members are written, so a shared object's body is written
       as every member's entries apply over it (park_heap_slots), and a DOM entry and a node it created read as
       parked (park_dom_member). */
    cow_install_baseline(pending_ctx());
    dom_cow_install_baseline();
    cow_kinds_walk_begin();
    park_order_make();
    if (g_park_run.restorable_asked) g_park_run.restorable_would = park_restorable_count();
    /* A foreign world's segment is a peer document's timeline materialized here, which no member's record names and
       no replay of ours re-derives. It crosses as the vector it was materialized from (solver/world.h), first after
       the generation and in materialization order, so a resume's forward pass holds every ancestor before what
       forks from it; and only into a document that names a flow, since a preamble alone would read as a residue. */
    if (park_writes_document()) {
        const char *const *carried;
        int n_carried = world_segments_park(&carried), k;

        park_gen_rec();
        for (k = 0; k < n_carried; k++) {
            park_rec_world(carried[k]);
            g_parked_census.worlds++;
        }
    }
}

bool cold_park_write_members(size_t bytes)
{
    const size_t from = cold_park_bytes();
    ColdParked after;
    Flow *f;

    DCHECK(g_park_run.open, "a park's members were written before the park began or after it ended");
    for (; (f = park_member_at(g_park_run.next)) != NULL; g_park_run.next++) {
        bool written;
        int funded;

        if (cold_park_bytes() - from >= bytes) return false;
        if (g_park_was_cut) {
            f->park_left = true;
            g_park_run.left++;
            continue;
        }
        DCHECK(!flow_cold(f) || f->sold == NULL,
               "a written stub reached the park's write — engine_park_step sheds every written stub's snapshot "
               "before it, since its record is its recipe, so the write's funding moves no stub's bytes");
        if (!g_park_run.member.begun) g_park_run.member.mark = park_mark();
        funded = engine_park_fund_begin();
        written = cold_park_flow(f, bytes - (cold_park_bytes() - from));
        engine_park_fund_end(funded);
        if (!written) return false;
        if (park_flow_deep(f)) g_park_run.deep_written++;
        /* What a member takes is known once it is written, since the first to stand on a segment, a reply or a trail
           writes it for all. The one that passes the room is taken back out, and the park ends there. The first stays:
           a document naming no member reads as a drained frontier, and the host refuses one past its room. */
        if (park_stored_bytes() > g_park_room && g_park_run.next > 0) {
            park_cut(&g_park_run.member.mark, f);
            g_park_run.left++;
            continue;
        }
        engine_park_give_back(f);
    }
    if (cold_park_bytes() != from) return false;   /* the end's walks take a rest of their own */
    cow_kinds_walk_end();
    park_twins_check();
    cold_parked(&after);
    g_park_run.members = after.flows - g_park_run.before.flows + after.cands - g_park_run.before.cands;
    DCHECKF(g_park_run.left == 0 || g_park_run.members > 0,
            "a park left %ld member(s) out for want of room and names none — the first is written whatever its size, "
            "since the host reads a document without one as a drained frontier", g_park_run.left);
    ParkOrder_free(&g_park_order);
    DCHECKF(!g_park_run.restorable_asked || g_park_run.left ||
                g_cross.restorable - g_park_run.cross_before.restorable == g_park_run.restorable_would,
            "the park wrote %ld restorable member(s) and the dry walk of its own writers over the same frontier "
            "counted %ld — the two run one function over one copy of the names, so a difference is a gap one of "
            "them reads from state the other does not see",
            g_cross.restorable - g_park_run.cross_before.restorable, g_park_run.restorable_would);
    /* The residue is the one the preview described, per record kind: a member that left between the two walks, a kind
       added to one selection alone, or a member the frontier gained while the park rested fires here. */
    DCHECK(g_park_run.left ||
           (after.flows - g_park_run.before.flows == g_park_run.would.flows &&
           after.cands - g_park_run.before.cands == g_park_run.would.cands &&
           after.worlds - g_park_run.before.worlds == g_park_run.would.worlds &&
           after.orphans - g_park_run.before.orphans == g_park_run.would.orphans &&
           after.commits - g_park_run.before.commits == g_park_run.would.commits &&
           after.delivers - g_park_run.before.delivers == g_park_run.would.delivers &&
           g_park_run.deep_written == g_park_run.would.deep),
           "the park wrote a different residue from the one its own preview described — the host evicts an engine on "
           "the strength of that description");
    DCHECK(g_park_recs == 0 || g_parked_census.flows + g_parked_census.cands > 0,
           "the park wrote a document that names no flow — every other record in it serves the flows named beside "
           "it, so the next session would choose this residue over a boot flow and open on an empty frontier");
    park_doc_agrees();
    /* The park's last block leaves RAM with the rest, so the document is read between parks (cold_park_page). */
    park_seal();
    g_park_run.open = false;
    return true;
}

/* See cold.h. A block on the disk tier is read into the open block, which is empty between parks. */
const char *cold_park_page(long i, size_t *len)
{
    const ParkSealed *e;
    char *page;

    DCHECK(i >= 0, "a park document page was asked at a negative index");
    DCHECK(g_park_open_len == 0, "the park document was read during a park — every park seals its last block");
    if (i >= g_park_sealed_n) return NULL;
    e = &g_park_sealed[i];
    DCHECK(e->len > 0 && e->len <= PARK_BLOCK_BYTES && (e->key != 0) == (e->resident == NULL),
           "a park document block is empty, overfull, or both stored and resident, or neither");
    if (e->resident) {
        page = e->resident;
    } else {
        DCHECK(g_park_open != NULL, "a park document block is on the disk tier and the document has no open block");
        engine_spill_read(e->key, 0, (uint8_t *)g_park_open, e->len);
        page = g_park_open;
    }
    page[e->len] = 0;
    /* No record needs escaping on its way to a host: each writer's charset (park_rec's digits, park_rec_cand's sink
       letters, park_hex's hex) guarantees it, and a NUL would end the page early. */
    for (size_t k = 0; k < e->len; k++)
        DCHECK(page[k] != '"' && page[k] != '\\' && (unsigned char)page[k] >= 0x20 && (unsigned char)page[k] < 0x7f,
               "a park record holds a byte that would need escaping on its way to a host — one of the record "
               "writers accepted a field its charset should have refused");
    *len = e->len;
    return page;
}

void cold_park_write(ColdParkSink *sink, void *opaque)
{
    /* THE DOCUMENT ITSELF, in the one language this file both writes and reads, handed over block by block in
       order. Nothing for a frontier that drained, which engine_sched_begin reads as "no residue". */
    size_t total = 0, len;
    const char *page;
#if APICLIENT_DEV
    uint64_t h = 0xcbf29ce484222325ull;
#endif
    for (long i = 0; (page = cold_park_page(i, &len)) != NULL; i++) {
#if APICLIENT_DEV
        h = park_fnv(h, page, len);
#endif
        total += len;
        sink(page, len, opaque);
    }
    DCHECK(total == g_park_len, "the park document's blocks hold a different length than park_raw appended");
#if APICLIENT_DEV
    DCHECK(h == g_park_stream_digest,
           "the park document's blocks, read in order, digest differently from the bytes park_raw appended — a "
           "host would store and resume a document the contiguous form never wrote");
#endif
}

size_t cold_park_bytes(void) { return g_park_len; }

/* See cold.h. A blob on the disk tier is read into the page, which is the blob's until the next ask. */
uint32_t cold_park_blob_count(void)
{
    DCHECK(g_park_open_len == 0, "the park document's blobs were counted during a park");
    return g_park_blob_n;
}
const uint8_t *cold_park_blob(uint32_t i, size_t *len)
{
    const ParkBlob *e;

    DCHECKF(i < g_park_blob_n, "the host asked for blob %u of a park document that names %u", i, g_park_blob_n);
    DCHECK(g_park_open_len == 0, "a park document's blob was read during a park");
    e = &g_park_blob[i];
    DCHECK((e->key != 0) != (e->resident != NULL), "a written blob's bytes are both on the disk tier and resident, "
                                                   "or neither");
    *len = e->len;
    if (e->resident) return e->resident;
    if (e->len > g_park_blob_page_cap) {
        free(g_park_blob_page);
        g_park_blob_page = malloc(e->len);
        CHECK(g_park_blob_page != NULL, "cold: OOM reading a park document's blob for its host");
        g_park_blob_page_cap = e->len;
    }
    engine_spill_read(e->key, 0, g_park_blob_page, e->len);
    return g_park_blob_page;
}

/* The blobs the host put for the residue the resume reads, by SHA-256: a copy of each one's bytes, owned, kept out
   of the heap until the rebuild reads its 'B' record, since every object alive at the baseline seal is part of the
   baseline's digest. `named` marks the ones a 'B' record has named. */
typedef struct { uint8_t sha[32]; uint8_t *bytes; size_t len; bool named; } ParkGivenBlob;
static ParkGivenBlob *g_park_given;
static uint32_t g_park_given_n, g_park_given_cap;
static ParkPtrMap g_park_given_map;   /* the digest's first eight bytes -> ordinal + 1, where no other blob has them */
void cold_park_blob_put(const uint8_t *bytes, size_t len)
{
    ParkGivenBlob g = { { 0 }, NULL, len, false };
    SecureHash h;
    uint64_t key;

    CHECK(bytes != NULL || len == 0, "the host put a blob from a null pointer with a length");
    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, bytes, len);
    secure_hash_finish(&h, g.sha, sizeof g.sha);
    key = park_blob_key(g.sha);
    for (uint32_t i = 0; i < g_park_given_n; i++)
        DCHECK(memcmp(g_park_given[i].sha, g.sha, sizeof g.sha) != 0, "the host put one blob twice");
    g.bytes = malloc(len ? len : 1);
    CHECK(g.bytes != NULL, "cold: OOM holding a blob the host put");
    memcpy(g.bytes, bytes, len);
    if (g_park_given_n == g_park_given_cap) {
        g_park_given_cap = g_park_given_cap ? 2 * g_park_given_cap : 16;
        g_park_given = realloc(g_park_given, sizeof *g_park_given * g_park_given_cap);
        CHECK(g_park_given != NULL, "cold: OOM holding the blobs the host put");
    }
    g_park_given[g_park_given_n++] = g;
    if (!park_map_get(&g_park_given_map, PARK_SERIAL_KEY(key)))
        park_map_put(&g_park_given_map, PARK_SERIAL_KEY(key), g_park_given_n);
}
/* The blob the host put whose SHA-256 is `sha`, NULL for none. */
static ParkGivenBlob *park_given_find(const uint8_t sha[32])
{
    uint32_t at = park_map_get(&g_park_given_map, PARK_SERIAL_KEY(park_blob_key(sha)));

    if (at && !memcmp(g_park_given[at - 1].sha, sha, 32)) return &g_park_given[at - 1];
    for (uint32_t i = 0; i < g_park_given_n; i++)   /* two blobs share the key: the later is in no map entry */
        if (!memcmp(g_park_given[i].sha, sha, 32)) return &g_park_given[i];
    return NULL;
}
/* Drops the blobs the host put; the records the rebuild read hold the reply store's buffers over them. */
static void park_given_free(void)
{
    for (uint32_t i = 0; i < g_park_given_n; i++) free(g_park_given[i].bytes);
    free(g_park_given);
    g_park_given = NULL;
    g_park_given_n = g_park_given_cap = 0;
    park_map_free(&g_park_given_map);
}

long cold_park_records(void) { return g_park_recs; }

long cold_park_blocks_spilled(void) { return g_park_spilled; }

/* ONE FIELD SEPARATOR, asked for where it is required. A record that does not have it is a record this file
   did not write, and reading past it would silently take the NEXT field's digits as this one's. */
static const char *park_comma(const char *p)
{
    CHECK(*p == ',', "a park record is missing a field separator — the record was not written by this engine, "
                      "or it was split by a character the grammar forbids");
    return p + 1;
}

/* The request the candidate `f`'s server answers, off its record at `q`, its source declared; answers the field after
   it. */
static const char *park_serve_take(Flow *f, const char *q, const char *end)
{
    const char *b = q, *c1 = NULL, *c2 = NULL;
    char *method, *url, *src;
    int ok;

    for (; q < end && *q != ','; q++)
        if (*q == ':') { if (!c1) c1 = q; else c2 = q; }
    CHECK(q < end && (c2 != NULL || (q - b == 1 && *b == '-')),
          "cold: a parked @S candidate states no request its server answers after its root");
    if (!c2) return park_comma(q);
    method = park_unhex(b, c1);
    url = park_unhex(c1 + 1, c2);
    src = park_unhex(c2 + 1, q);
    ok = reply_source_attacker_declare(src);
    CHECK(ok, "cold: a parked @S candidate's server answers with a source that is not the attacker's answer to a request");
    flow_serve_set(f, method, url, src);
    free(method);
    free(url);
    free(src);
    return park_comma(q);
}

/* Declares the rows park_chain wrote at `q`, so the delivery they belong to is composed at its base component;
   answers the field after them. */
static const char *park_chain_declare(const char *q, const char *end)
{
    const char *b = q;

    while (q < end && *q != ',') q++;
    CHECK(q < end, "cold: a parked delivery ends at its rows, before its payload");
    if (!(q - b == 1 && *b == '-')) {
        char *chain = park_unhex(b, q);

        concolic_declare_source_chain(chain);
        free(chain);
    }
    return park_comma(q);
}

/* THE CROSS-TIER NAME OF A FROZEN DECISION CHAIN, READ THROUGH ONE SPELLER — park_reward's discipline applied
   to the field beside it, and the argument for it is the same one with a sharper consequence: the reward
   decides where a rebuilt flow stands in the ORDER, and this decides WHICH PATH it stands on.
   THE ADVANCE IS CHECKED BESIDE THE VALUE, for park_reward's reason exactly. `strtol`'s answer for a field it
   could not read at all is 0 — which is not a nonsense ordinal, it is the FIRST one, and every park document
   that froze a chain has written it. So an ABSENT field and a real `0` were one number, and the two range
   asserts that stand over these fields each cover only the half the other misses: `id == seg_n` accepts an
   unreadable 's' ordinal exactly when `seg_n` is 0, which is the first segment record of every document, and
   `sid < seg_n` accepts an unreadable 'f'/'c' ordinal exactly when `seg_n` is above 0, which is every flow
   record after the first segment. Between them `s,-,<slots>` and `f,<reward>` are both read today without a
   word, and both stand a flow on segment 0 — a real chain, whose arms are internally consistent and whose
   questions are another flow's, so decide.c's divergence check cannot see it either: it compares the branch's
   question against the key beside the arm, and both belong to the wrong path together. That is §scheduler's
   razor arriving as a silently different flow rather than as a crash.
   THE '-' IS A FIELD VALUE AND NOT A NUMBER, so it is spelled here rather than at three call sites: it says
   the flow stands on NO segment, which is what a park taken before the first pick writes. A '-' followed by
   digits is not a negative ordinal — this consumes the one character and the digits become the next field,
   which park_comma then refuses, exactly as it did when the three sites spelled the arm themselves.
   THE NEGATIVE END IS A `CHECK` AND THE REASON IS THE SUBSCRIPT IT FEEDS, not the rarity of the state. The
   value indexes `seg[]` at the two 'f'/'c' sites and at the base link, and a subscript is compiled into EVERY
   build — so a dev-only guard vanishes in exactly the build where the load happens, and check.h's own header
   states what that costs on the target this engine ships on: a WebAssembly load has one trap condition, so an
   index outside the table does not fault, it returns a value, and `decide_blob_new` then takes a reference
   through it. cold_census made this identical promotion for its own histogram store, in this file, for this
   reason. The upper end cannot be checked here — it is the table's length, which only the caller holds — so it
   is a `CHECK` at each of the three sites and is the same one bound read from both ends.
   AND ASSERTING ON THIS DOCUMENT IS NOT ASSERTING ON A STRANGER'S BYTES (§THE-DISCRIMINATOR-IS-WHOSE-BYTES-
   STATE-THE-VALUE). The park document is written by this file, stored by the trusted zone under the extension's
   own origin, and handed back unchanged; no server states any of it. It is a value this codebase computed,
   round-tripped through its own store, so a malformed one is this engine's own invariant broken and not input
   to be refused into a declared absence. */
static long park_ordinal(const char *p, char **ep)
{
    long v;

    if (*p == '-') { *ep = (char *)p + 1; return -1; }
    v = strtol(p, ep, 10);
    DCHECK(*ep != p,
           "a park record carries no segment ordinal where the grammar puts one — a segment names itself and "
           "every flow names the chain it stands on, and a field strtol could not read at all answers 0, which "
           "is the FIRST ordinal every park document that froze a chain has written. Absent and zero are then "
           "one number, and the flow resumes replaying arms that answer another path's questions");
    CHECK(v >= 0,
          "engine: a park record carries a NEGATIVE segment ordinal — '-' is how this grammar says a flow "
          "stands on no segment at all and is read one line above, so a signed number here names nothing this "
          "writer assigns. It is a subscript into the rebuild's segment table in every build, and on wasm an "
          "out-of-range load returns a value instead of trapping, so the flow would take a reference through "
          "whatever lies before that allocation");
    return v;
}

/* THE ONE NUMBER THE RESUMED FRONTIER IS ORDERED BY, READ THROUGH ONE SPELLER SO BOTH KINDS ARE CHECKED BY ONE
   SENTENCE — the same reason park_comma is one speller for the separator and park_flow_add is one landing for
   every record that names a flow.
   IT WAS STATED AT THE WRITE AND NOWHERE AT THE READ, WHICH IS THE HALF THAT DECIDES ANYTHING. cold_park_flow
   refuses to write a reward that is not a number the WFQ can order by, and every OTHER field of this grammar is
   refused AGAIN on the way back in: the arms are 0 or 1, the question keys and both text encodings are
   lower-case hex, the segment ordinals are dense and ascending over a base already read, the sink class is a
   name this build's table holds, the locator is sixteen digits wide, the commitment carries RECEIVED or
   FORECLOSED. The reward was the one field with a writer-side invariant and no reader-side counterpart, and it
   is the field that can least afford one: it is the whole of what §Time-travel-resume's "a high-value flow
   suspended last week resumes ahead of a low-value fresh one today" is made of, and park_flow_add assigns it
   over the arrival rank rather than beside it.
   THE FAILURE HAS NO SYMPTOM OF ITS OWN, which is why the check belongs here rather than only at the write. A
   NaN compares false in both directions, so a rebuilt flow carrying one is neither above nor below any member
   of the frontier and `flow_weight` orders the whole resumed residue by registry position — the ONE global
   value order silently gone, for every flow the document carried, in a run that otherwise looks exactly like a
   resume that worked. A residue can carry one honestly: a release build compiles the write-side check out, and
   this engine is expected to read a residue a release session wrote.
   THE ADVANCE IS CHECKED BESIDE THE VALUE, because strtod's answer for a field it could not read at all is
   0.0 — which is precisely the reward a flow that has emitted nothing legitimately carries, so an ABSENT field
   and a real zero are otherwise one number. */
static double park_reward(const char *p, char **ep)
{
    double v = strtod(p, ep);

    DCHECK(*ep != p,
           "a park record carries no reward where the grammar puts one — an 'f' or 'c' record writes the "
           "flow's accumulated WFQ reward straight after its segment ordinal, and a field strtod could not "
           "read at all answers 0.0, which is the reward a flow that emitted nothing legitimately carries. "
           "Absent and zero would be the same number, and the flow would resume ranked as one that found "
           "nothing rather than as one whose record this reader could not parse");
    DCHECK(v == v && v >= 0.0 && v < 1e300,
           "a parked flow's reward is not a number the WFQ can order by — cold_park_flow refuses to WRITE one "
           "(a NaN compares false in both directions; an infinity does not survive the round trip as a number "
           "at all), so a residue carrying one came from another writer or from a session whose write-side "
           "check was compiled out. Standing it on the frontier makes the ONE global value order registry "
           "position for every flow this document carried, and nothing else in the run would say so");
    return v;
}

/* ONE REBUILT FLOW, LANDED AND CHECKED. Every record kind that names a flow goes through this, because the
   thing that has to be true of all of them is the same thing and it is §scheduler's razor: a resume APPENDS.
   It was three copies of these four lines when there were three kinds, which is exactly where a fourth kind
   drops the assert and nothing says so. */
static Flow *park_flow_add(JSContext *ctx, double val, int before, long flows, WorldId parked)
{
    /* A replaying member's world is a root and a restored one's a child of its parked world (world_mint_parked);
       neither name is the ended session's, since the 'g' record installed a generation above it, and no pair of
       members is ever parent and child, since a live flow's world is a leaf in every session.
       Named residual. Not covered: a world minted for a resume has never been sent, so a resumed member that
       posts carries a bare vector and no ancestry a peer can fork at. Next diff builds: what `sent` means across
       a generation, so a parked world that crossed is named in a resumed member's vector. Absence shows as: a peer
       receiving from two members of one resumed document, already holding a received commitment to the first,
       aborts at deliver_admits' arm-existence DCHECK when the second arrives. */
    /* Unseeded: the record seeds it once it is named, unless it restores. */
    Flow *fl = world_is_none(parked) ? flow_add_unseeded(ctx, JS_UNDEFINED, WORLD_NONE)
                                     : flow_add_restored(ctx, parked);
    /* IT WENT ON THE END, WHICH IS THE HALF OF THE MERGE A LIVE FRONTIER CARES ABOUT. A rebuilt flow must be
       an addition and never a substitution: the registry appends, so this one belongs at `before` plus however
       many this document has rebuilt so far. If a member were ever displaced — a reorder, a swap-remove, a
       registry that reused a slot — the flow that lived there would be gone from the frontier with nothing
       else in the engine able to say so. Asked at the add rather than counted at the end, so the assert names
       the record that did it. */
    DCHECK(flow_at((int)(before + flows)) == fl,
           "a rebuilt flow did not land at the end of the frontier — a resume APPENDS, so anything else means "
           "a live member was displaced by a parked one and is now unreachable");
    /* AND IT REPLACES WHAT THE ARRIVAL RULE PUT THERE, which is the one place in the engine where that is the
       right thing to do. flow_add places a from-baseline flow at the frontier's virtual time and that includes
       the REWARD tag (flow.c's flow_arrive_at_virtual_time), because a newcomer with no account of its own must
       enter beside the flow in service rather than below the whole frontier. A rebuilt flow is not a newcomer:
       it is a member coming BACK, and it carries the account the session that parked it wrote down. So the
       parked reward is assigned over the inherited one rather than added to it — adding would credit this
       session's findings to last session's flow, and leaving the inherited one would silently discard the
       ordering the park exists to preserve. */
    /* A RESUME IS A REBUILD AND NOT AN EMISSION, which is why this goes to the flow's own fork FAMILY and never
       to `Flow.val`. The account is what the order reads and what the recipe carried across the session; the
       member's own ledger is what THIS flow has emitted in THIS session, and a resumed flow has emitted
       nothing yet — so the census row counting members that have produced something themselves must not read a
       whole resumed frontier as productive on the strength of last session's findings. flow_restore_reward
       asserts that this flow founds its own account, which a from-baseline flow does by construction. */
    flow_restore_reward(fl, val);
    return fl;
}

/* WHAT THE LAST REBUILD PRODUCED, PER RECORD KIND. `@RESUMED <n>` is printed for the extension, which reads it
   off stdout because a line of text is the only channel that zone has into a wasm instance — and one total
   cannot say WHICH arms of the grammar ran. That distinction is the whole of what a resume has to prove here:
   a residue of nothing but 'f' records exercises neither park_unhex nor solve_resume_candidate nor the probe
   rebuild, and a run reporting `@RESUMED 4` looks identical either way. An in-process host asks this instead of
   parsing the engine's own stdout. */
static ColdResumed g_resumed;

void cold_resumed(ColdResumed *out)
{
    DCHECK(out != NULL, "the cold tier was asked to report a rebuild into nothing");
    *out = g_resumed;
}

/* Whether `recipes` opens with a generation record stating this build's name spelling, its session's start and
   this build's decision slot width, `g<digits>,<spelling>,<start ms>,<slot chars>`, then the build that wrote it,
   `,<binary digest|->,<baseline digest>`, its runtime's last task handle, `,<handle>`, and its root document's name
   in hex, `,<hex>`. An older writer stated less, so it is refused whole. */
static int park_doc_spelling_current(const char *recipes)
{
    const char *q = recipes;
    char *ep;
    long sp;

    if (*q++ != 'g' || *q < '0' || *q > '9') return 0;
    while (*q >= '0' && *q <= '9') q++;
    if (*q++ != ',') return 0;
    sp = strtol(q, &ep, 10);
    if (ep == q || *ep != ',' || sp != JS_ORPHAN_LOCATOR_SPELLING) return 0;
    q = ep + 1;
    if (*q == '-') q++;
    if (*q < '0' || *q > '9') return 0;
    while (*q >= '0' && *q <= '9') q++;
    if (*q++ != ',') return 0;
    sp = strtol(q, &ep, 10);
    if (ep == q || sp != PARK_DEC_SLOT_CHARS || *ep != ',') return 0;
    q = ep + 1;
    if (*q == '-') q++;
    else if (*q < '0' || *q > '9') return 0;
    while (*q >= '0' && *q <= '9') q++;
    for (int field = 0; field < 2; field++) {
        if (*q++ != ',' || *q < '0' || *q > '9') return 0;
        while (*q >= '0' && *q <= '9') q++;
    }
    if (*q++ != ',') return 0;
    ep = (char *)q;
    while (park_hexval(*q) >= 0) q++;
    return q > ep && ((q - ep) & 1) == 0 && (*q == ';' || *q == '\0');
}

/* The last task handle an admitted generation record states (park_doc_spelling_current). */
static JSTaskHandle park_doc_task_handle(const char *recipes)
{
    const char *q = recipes;
    int commas = 0;

    DCHECK(park_doc_spelling_current(recipes), "a task handle was read off a generation record the reader refuses");
    while (commas < 6) if (*q++ == ',') commas++;
    return (JSTaskHandle)strtoull(q, NULL, 10);
}

/* The root document name an admitted generation record states (park_doc_spelling_current), malloc'd; the
   caller frees it. */
static char *park_doc_root(const char *recipes)
{
    const char *q = recipes, *end = strchr(recipes, ';');
    int commas = 0;

    DCHECK(park_doc_spelling_current(recipes), "a root name was read off a generation record the reader refuses");
    if (!end) end = recipes + strlen(recipes);
    while (commas < 7) if (*q++ == ',') commas++;
    return park_unhex(q, end);
}

void cold_resume_build(const char *recipes, const uint64_t *writer, ColdResumed *c)
{
    const char *q = recipes;
    unsigned long long claim, base;
    int claim_stated;
    char *ep;

    DCHECK(park_doc_spelling_current(recipes),
           "a build verdict was asked of a residue whose generation record cold_resume would refuse whole");
    DCHECK(g_build_baseline_stated, "a residue was resumed before this session sealed the pre-boot baseline");
    for (int commas = 0; commas < 4; q++) {
        DCHECK(*q != ';' && *q != '\0', "an admitted generation record ended before its build fields");
        if (*q == ',') commas++;
    }
    claim_stated = *q != '-';
    claim = claim_stated ? strtoull(q, &ep, 10) : 0;
    if (!claim_stated) ep = (char *)q + 1;
    DCHECK(*ep == ',', "a generation record's build fields did not parse as park_doc_spelling_current admitted");
    base = strtoull(ep + 1, NULL, 10);
    /* Both binary digests are the host's: this session's and its record of the writer. The residue's own claim
       is only checked against the writer, so a residue that names another binary than the one that wrote it is
       refused whole, and one that names none while the host recorded its writer is the same disagreement. */
    if (!writer || !g_build_binary_stated) c->build_unstated = 1;
    else if (!claim_stated || claim != *writer) c->writer_disagrees = 1;
    else if (*writer != g_build_binary) c->binary_differs = 1;
    else if (base != g_build_baseline) c->baseline_differs = 1;
    else c->same_build = 1;
}

/* The heap segments the 'h' records rebuilt (cow.h's cow_seg_cross_read), by document ordinal; NULL for one the
   read did not rebuild, so a record over it is unread too. Each holds one reference, released with the table. */
typedef struct { const void **seg; long n, cap; } ParkHeapSegs;
static void park_heap_segs_free(JSContext *ctx, ParkHeapSegs *hs)
{
    for (long i = hs->n; i-- > 0;)
        if (hs->seg[i]) cow_seg_cross_release(ctx, hs->seg[i]);
    free(hs->seg);
    memset(hs, 0, sizeof *hs);
}

/* A record's `<id|-|x>,` field at *q: the ordinal, -1 for `-`, -2 for `x`, refused with CHECK when the ordinal is
   not one an earlier 'h' record took. */
static long park_seg_field(const char **q, const char *end, long seg_n)
{
    char *ep;
    long id;

    if (*q < end && (**q == '-' || **q == 'x')) {
        id = **q == '-' ? -1 : -2;
        ep = (char *)*q + 1;
    } else {
        id = strtol(*q, &ep, 10);
        CHECK(ep != *q && id >= 0 && id < seg_n, "cold: a heap record names a segment no earlier 'h' record wrote");
    }
    CHECK(ep < end && *ep == ',', "cold: a heap record's segment field is not followed by its count");
    *q = ep + 1;
    return id;
}
static int park_count_field(const char **q, const char *end)
{
    char *ep;
    long n = strtol(*q, &ep, 10);

    CHECK(ep != *q && ep < end && *ep == ',' && n >= 0 && n <= INT32_MAX,
          "cold: a heap record's entry count is not a count followed by its bytes");
    *q = ep + 1;
    return (int)n;
}

/* Why the last resume's delta reads left a record unread, each kind with its count (cold.h's
   cold_resumed_unread_json): `refused` (its read was), `below unwritten`, `below unread`, or the reader's gap. */
typedef struct { const char *kind; long n; } ParkUnread;
static ParkUnread *g_unread;
static int g_unread_n;
static void park_unread(ColdResumed *c, const char *kind)
{
    int i;

    c->deltas_unread++;
    for (i = 0; i < g_unread_n && strcmp(g_unread[i].kind, kind); i++)
        ;
    if (i == g_unread_n) {
        g_unread = realloc(g_unread, sizeof *g_unread * (size_t)(g_unread_n + 1));
        CHECK(g_unread != NULL, "cold: OOM tallying why a delta was unread");
        g_unread[g_unread_n++] = (ParkUnread){ kind, 0 };
    }
    g_unread[i].n++;
}
char *cold_resumed_unread_json(void)
{
    size_t cap = 3, w;
    char *b;

    for (int i = 0; i < g_unread_n; i++) cap += strlen(g_unread[i].kind) + 32;
    b = malloc(cap);
    CHECK(b != NULL, "cold: OOM rendering why deltas were unread");
    w = (size_t)snprintf(b, cap, "{");
    for (int i = 0; i < g_unread_n; i++)
        w += (size_t)snprintf(b + w, cap - w, "%s\"%s\":%ld", i ? "," : "", g_unread[i].kind, g_unread[i].n);
    snprintf(b + w, cap - w, "}");
    return b;
}

/* Whether the walks of a rebuilt delta handed exactly the values its record's read built: each the same value (a
   body by identity), or for a component record's image (an ArrayBuffer the walk makes afresh) the same bytes. */
static bool park_vals_same(JSContext *ctx, const ParkVals *pv, const JSValue *roots, uint32_t n_roots,
                           void *const *cells, uint32_t n_cells)
{
    if ((uint32_t)pv->n != n_roots || (uint32_t)pv->n_cell != n_cells) return false;
    for (uint32_t i = 0; i < n_cells; i++)
        if (pv->cell[i] != cells[i]) return false;
    for (uint32_t i = 0; i < n_roots; i++) {
        size_t na, nb;
        uint8_t *a, *b;

        if (JS_IsSameValue(ctx, pv->v[i], roots[i])) continue;
        if (JS_VALUE_GET_TAG(pv->v[i]) == JS_TAG_FUNCTION_BYTECODE &&
            JS_VALUE_GET_TAG(roots[i]) == JS_TAG_FUNCTION_BYTECODE &&
            JS_VALUE_GET_PTR(pv->v[i]) == JS_VALUE_GET_PTR(roots[i]))
            continue;   /* a body mark's body, which SameValue does not compare */
        if (JS_IsUninitialized(pv->v[i]) && JS_IsUninitialized(roots[i])) continue;   /* a cell not initialized yet */
        if (!JS_IsArrayBuffer(pv->v[i]) || !JS_IsArrayBuffer(roots[i])) return false;
        a = JS_GetArrayBuffer(ctx, &na, pv->v[i]);
        b = JS_GetArrayBuffer(ctx, &nb, roots[i]);
        if (!a || !b || na != nb || memcmp(a, b, na)) return false;
    }
    return true;
}

/* What one member's records rebuilt, held from its flow record to the next member's (or the document's end):
   installed on a member park_member_restores restores at its gap set, released for one that replays. Owned; empty
   for a part the member's records do not hold. `unread` counts the parts its records hold that this resume did not rebuild as
   written (a refused read, a delta or register that read back otherwise). */
typedef struct ColdRestore {
    Flow *f;
    bool restores;   /* park_member_restores' answer at the member's gap set */
    /* Whether this member is kept on its stub (Flow::restore), so it holds its own references on the bodies, the
       cuts and the delta head's pin its records borrowed from the rebuild's tables (park_member_keep). */
    bool kept;
    FlowPathCounters pc;
    int64_t scalars[PARK_SCALAR_N];
    void *dec_blob, *pin_blob;
    CowDelta *head;
    JSValue reg;
    JSValue fn, claim_fn, jobs, held;   /* the head's fixed roots (park_heap_slots), installed with it */
    uint8_t *standing;
    int standing_n, unread;
    int ns, ne, *sl, *el;
    const char **sn, **en;   /* interned (flow_priced_name) */
    ParkRows rows;
    DynBody **row_body;
    uint32_t *row_doc;
    uint64_t *row_realm;
    lxb_dom_element_t **row_el;
    char **row_url;
    DynBody **nested;   /* its 'H' record's bodies, borrowed from the document's, one reference each once kept */
    int nested_n;
    int paid_n, *paid_kind;
    uint64_t *paid_key, *paid_len, *paid_amount;
    ReplyTrailRow *trail;   /* its 'T' record's trail, a reference of its own */
    uint64_t trail_seen;
    bool sources;
    int src_nr, src_nc, src_nd, src_nl, src_nh, hold_on, hold_end;
    char **src_read, **src_due;
    PathDelivery *src_log;   /* `src_nl` delivered, then `src_nh` held, their strings owned */
    struct SourceCut **src_cut;
    /* Its DOM head and the chain under it (the 'N' record before its flow record), one reference on the chain. */
    void *dom_head, *dom_base;
    int dom_n;
} ParkMember;

static void park_strs_free(char **v, int n)
{
    for (int i = 0; i < n; i++) free(v[i]);
    free(v);
}
/* Gives back what `m` holds and empties it for the next member. */
static void park_member_free(JSContext *ctx, ParkMember *m)
{
    if (m->kept) {
        for (int i = 0; m->row_body && i < m->rows.n; i++) dyn_body_unref(m->row_body[i]);
        for (int i = 0; i < m->nested_n; i++) dyn_body_unref(m->nested[i]);
        for (int i = 0; i < m->src_nc; i++) source_cut_drop(m->src_cut[i]);
        if (m->head) cow_delta_pin(m->head, -1);
    }
    if (m->dec_blob) decide_blob_free(m->dec_blob);
    if (m->pin_blob) concolic_pins_blob_free(m->pin_blob);
    if (m->head) cow_delta_release(ctx, m->head);
    if (m->dom_head) dom_buf_free(m->dom_head, m->dom_n);   /* before its chain, as flow_release orders them */
    if (m->dom_base) dom_base_release(m->dom_base);
    JS_FreeValue(ctx, m->reg);
    JS_FreeValue(ctx, m->fn);
    JS_FreeValue(ctx, m->claim_fn);
    JS_FreeValue(ctx, m->jobs);
    JS_FreeValue(ctx, m->held);
    free(m->standing);
    free(m->sn); free(m->en);
    free(m->sl); free(m->el);
    free(m->rows.row); free(m->row_body); free(m->row_doc); free(m->row_realm); free(m->row_el);
    park_strs_free(m->row_url, m->rows.n);
    free(m->nested);
    free(m->paid_kind); free(m->paid_key); free(m->paid_len); free(m->paid_amount);
    reply_trail_release(m->trail);
    park_strs_free(m->src_read, m->src_nr); park_strs_free(m->src_due, m->src_nd);
    for (int i = 0; i < m->src_nl + m->src_nh; i++) { free(m->src_log[i].rec); free(m->src_log[i].org); }
    free(m->src_log);
    free(m->src_cut);
    memset(m, 0, sizeof *m);
    m->reg = m->fn = m->claim_fn = m->jobs = m->held = JS_UNDEFINED;
}

/* The delta an 'h' or 'p' record names, rebuilt from its roots (cow.h's cow_seg_cross_read) over the segment
   `below` (-1 the baseline, -2 one that was not written, -3 none: the record's read was refused), then walked
   again as the park walked it and compared with the roots (park_vals_same). An 'h' record's segment is kept in
   `hs` for the records above it; a head is released after the comparison. */
static void park_delta_check(JSContext *ctx, char kind, long below, int count, const JSValue *roots,
                             uint32_t n_roots, void *const *cells, uint32_t n_cells, ParkHeapSegs *hs, ParkMember *m,
                             ColdResumed *c)
{
    const void *base = below >= 0 ? hs->seg[below] : NULL, *seg = NULL;
    CowDelta *head = NULL;
    const char *gap = NULL;
    ParkVals pv = { 0 };

    if (below <= -2 || (below >= 0 && !base)) {
        park_unread(c, below == -3 ? "refused" : below == -2 ? "below unwritten" : "below unread");
    } else if (kind == 'h') {
        seg = cow_seg_cross_read(ctx, base, roots, (int)n_roots, cells, (int)n_cells, count, &gap);
    } else {
        head = cow_delta_cross_read(ctx, base, roots, (int)n_roots, cells, (int)n_cells, count,
                                    COW_GEN_RESTORED, &gap);
    }
    if (seg || head) {
        cow_slot_each(head, seg, park_slot_roots, &pv);
        cow_state_cross_each(ctx, head, seg, park_val_take, &pv);
        cow_map_cross_each(ctx, head, seg, park_val_take, &pv);
        cow_cell_cross_each(ctx, head, seg, park_val_take, park_cell_take, &pv);
        if (park_vals_same(ctx, &pv, roots, n_roots, cells, n_cells)) {
            c->deltas_identical++;
            if (head) { m->head = head; head = NULL; }
        } else {
            c->deltas_differs++;
        }
        park_vals_free(&pv);
    } else if (gap) {
        park_unread(c, gap);
    }
    if (kind == 'p' && !m->head) m->unread++;
    if (head) cow_delta_release(ctx, head);
    if (kind != 'h') return;
    if (hs->n == hs->cap) {
        hs->cap = hs->cap ? hs->cap * 2 : 64;
        hs->seg = realloc(hs->seg, sizeof *hs->seg * (size_t)hs->cap);
        CHECK(hs->seg != NULL, "the cold tier could not hold its rebuilt heap segments");
    }
    hs->seg[hs->n++] = seg;
}

/* Whether the register a member's head built is the one its standing describes: one digit per record, and a record
   keyed at the park (2, or 3 in flight) is one pending_stand_ins could key, holding a slot and no reply. */
static bool park_standing_same(JSValueConst reg, const char *standing, int n)
{
    if (!JS_IsArray(reg) || pending_count(reg) != n) return false;
    for (int i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        bool ok = standing[i] < '2' ||
                  (pending_get_int(e, PEND_SLOT) > 0 && !pending_get_int(e, PEND_HAVE_VALUE));

        JS_FreeValue(pending_ctx(), e);
        if (!ok) return false;
    }
    return true;
}

/* The reply records the 'R' records rebuilt: each one's id in the session that wrote it against the id this
   session's store issued it. */
typedef struct { uint64_t *from, *to; long n, cap; } ParkReplies;
static uint64_t park_reply_id(const ParkReplies *pr, uint64_t from)
{
    long lo = 0, hi = pr->n;

    while (lo < hi) {   /* `from` ascends (park_reply_named) */
        const long mid = lo + (hi - lo) / 2;

        if (pr->from[mid] < from) lo = mid + 1; else hi = mid;
    }
    return lo < pr->n && pr->from[lo] == from ? pr->to[lo] : 0;
}
/* Names the document's reply record `from` as this session's `to`. */
static void park_reply_named(ParkReplies *pr, uint64_t from, uint64_t to)
{
    CHECK(pr->n == 0 || from > pr->from[pr->n - 1],
          "cold: an 'R' record names an older reply than the one before it — the park writes them in ascending id, so "
          "the ids this store issues keep their arrival order");
    if (pr->n == pr->cap) {
        pr->cap = pr->cap ? pr->cap * 2 : 16;
        pr->from = realloc(pr->from, sizeof *pr->from * (size_t)pr->cap);
        pr->to = realloc(pr->to, sizeof *pr->to * (size_t)pr->cap);
        CHECK(pr->from && pr->to, "cold: OOM holding a resume's reply records");
    }
    pr->from[pr->n] = from;
    pr->to[pr->n++] = to;
}

/* An 'e' record read at a resume, the standing of the register its member's head built: one digit 0-3 per record. Kept
   on the member where the two agree. */
static void park_standing_check(JSContext *ctx, const char *q, const char *end, const ParkReplies *pr, ParkMember *m,
                                ColdResumed *c)
{
    int n = (int)(end - q);

    c->registers++;
    if (!c->same_build) return;
    CHECK(n > 0 && strspn(q, "0123") >= (size_t)n, "cold: an 'e' record's standing is not a digit 0-3 per record");
    CHECK(m->standing == NULL, "cold: a member's records state its register's standing twice");
    if (JS_IsUndefined(m->reg)) { c->standings_unread++; m->unread++; return; }
    if (!park_standing_same(m->reg, q, n)) { c->standings_differ++; m->unread++; return; }
    c->standings_same++;
    m->standing = malloc((size_t)n);
    CHECK(m->standing != NULL, "cold: OOM holding a register's standing");
    for (int i = 0; i < n; i++) m->standing[i] = (uint8_t)(q[i] - '0');
    m->standing_n = n;
    for (int i = 0; i < n; i++) {
        JSValue e = pending_entry(m->reg, i);
        uint64_t id = (uint64_t)pending_get_int(e, PEND_REPLY_ID);

        JS_FreeValue(ctx, e);
        if (!id) continue;
        CHECK(park_reply_id(pr, id) != 0, "cold: a register names a reply record no 'R' record before it wrote");
        c->register_replies++;
    }
}

/* A 'b', 'h' or 'p' record read at a resume (cold.h's ColdResumed): under the same build, rebuilt against this
   session's seal with born objects named in `born`, then written again and compared with the record's bytes; an
   'h' or 'p' record's delta is rebuilt from what the read built and compared again (park_delta_check). What the read
   builds is stamped above the baseline generation. */
/* The worlds a document's 'W' records name, minted again in this session (world_mint_parked), by name - 1, with
   whether each is a member's own; and by this session's serial, so a rebuilt closure's stamp writes again as the
   name it was read from. Held while park_rebuild reads the records after them. */
typedef struct { WorldId *w; bool *own; uint32_t n, cap; ParkPtrMap by_serial; } ParkWorldsIn;
static ParkWorldsIn *g_park_worlds_in;
static uint32_t park_timeline_handle(uint32_t name, void *opaque)
{
    (void)opaque;
    CHECK(g_park_worlds_in != NULL && name >= 1 && name <= g_park_worlds_in->n,
          "cold: a cross-session closure names a world no 'W' record before it named");
    return flow_creation_handle(flow_creation_in(g_park_worlds_in->w[name - 1]));
}
static uint32_t park_resumed_timeline_name(uint32_t handle, void *opaque)
{
    uint32_t name = g_park_worlds_in ? park_map_get(&g_park_worlds_in->by_serial,
                                                    PARK_SERIAL_KEY(flow_creation_at(handle).world.serial))
                                     : 0;

    (void)opaque;
    return name ? name : JS_TIMELINE_UNPLACED;
}
static void park_slot_check(JSContext *ctx, char kind, const char *q, const char *end, ParkBorn *born,
                            ParkHeapSegs *hs, ParkMember *m, ColdResumed *c)
{
    const char *hex = q;
    uint8_t *bytes, *again;
    size_t len, again_len;
    uint32_t n_roots, n_cells = 0, before = born->n, cells_before = born->n_cells, gen = JS_FlowGen();
    JSValue *roots;
    void **cells;
    long below = -1;
    int count = 0;
    bool read;

    if (kind == 'b') c->born++; else if (kind == 'h') c->heapsegs++; else c->heads++;
    if (!c->same_build) { c->cross_skipped++; return; }
    if (kind == 'h') {
        char *ep;
        long id = strtol(hex, &ep, 10);

        CHECK(ep != hex && ep < end && *ep == ',' && id == hs->n,
              "cold: an 'h' record's ordinal is not the next segment's — the park numbers them in written order");
        hex = ep + 1;
    }
    if (kind == 'h' || kind == 'p') {
        below = park_seg_field(&hex, end, hs->n);
        count = park_count_field(&hex, end);
    }
    bytes = (uint8_t *)park_unhex(hex, end);
    len = (size_t)(end - hex) / 2;
    read = len >= 8;
    if (read) memcpy(&n_roots, bytes, 4);
    if (read) memcpy(&n_cells, bytes + 4, 4);
    read = read && n_roots <= len && n_cells <= len;   /* a count is input: each root takes a byte at least */
    roots = read ? calloc(n_roots + 1, sizeof *roots) : NULL;
    cells = read ? calloc(n_cells + 1, sizeof *cells) : NULL;
    CHECK(!read || (roots != NULL && cells != NULL), "the cold tier could not hold a cross-session record's roots");
    if (read) {
        /* A closure is stamped with the parked world it was built in, minted again here (park_worlds_read): a
           restored member's world is minted below its own parked one, so it reaches what its chain built and no
           other member's, and a world no restored member stands below is reached by no timeline. */
        DCHECK(kind != 'p' || (m->f != NULL && m->f->world.serial != 0),
               "a member's head was read before its flow record named the member");
        const JSFlowGraphCross rx = { park_born_name, park_born_value, kind == 'b' ? park_born_built : NULL, born,
                                      false, park_script_name, park_body_value, park_host_name, park_host_object,
                                      NULL, park_timeline_handle, NULL, park_born_cell,
                                      kind == 'b' ? park_born_cell_built : NULL };

        JS_SetFlowGen(COW_GEN_RESTORED);
        read = JS_FlowGraphCrossReadCells(ctx, bytes, len, &rx, roots, (int)n_roots, cells, (int)n_cells) >= 0;
        JS_SetFlowGen(gen);
        DCHECK(read || (born->n == before && born->n_cells == cells_before),
               "a refused cross-session read named objects or cells it did not finish building");
    }
    if (!read) {
        c->cross_refused++;
        if (kind == 'h' || kind == 'p') park_delta_check(ctx, kind, -3, count, NULL, 0, NULL, 0, hs, m, c);
        free(roots); free(cells); free(bytes);
        return;
    }
    {
        /* A 'b' record's own objects are not names while it is written again, as they were not at the park. */
        const JSFlowGraphCross wx = { park_born_name, NULL, NULL, born, kind == 'b', park_script_name, NULL,
                                      park_host_name, NULL, park_resumed_timeline_name, NULL, park_born_cell_name,
                                      NULL, NULL };
        uint32_t floor = kind == 'h' ? UINT32_MAX : 0;
        JSFlowGraph *s;
        bool gaps;

        born->limit = before;
        born->cell_limit = cells_before;
        if (kind != 'b') { born->limit = born->n; born->cell_limit = born->n_cells; }
        s = JS_FlowGraphCrossSurveyCells(ctx, roots, (int)n_roots, cells, (int)n_cells, floor, &wx);
        gaps = JS_FlowGraphGap(ctx, s, UINT32_MAX, NULL, 0, &(uint32_t){ 0 }) > 0;
        JS_FlowGraphFree(ctx, s);
        again = gaps ? NULL
                     : JS_FlowGraphCrossWriteCells(ctx, roots, (int)n_roots, cells, (int)n_cells, floor, &wx,
                                                   &again_len);
        born->limit = born->n;
        born->cell_limit = born->n_cells;
        if (again && again_len == len && !memcmp(again, bytes, len)) c->cross_identical++;
        else c->cross_differs++;
        free(again);
        if (kind == 'h') park_delta_check(ctx, kind, below, count, roots, n_roots, cells, n_cells, hs, m, c);
        if (kind == 'p') {
            CHECK(n_roots >= PARK_HEAD_FIXED, "cold: a 'p' record holds fewer roots than its drive values");
            park_delta_check(ctx, kind, below, count, roots + PARK_HEAD_FIXED, n_roots - PARK_HEAD_FIXED, cells,
                             n_cells, hs, m, c);
            if (m->head) {
                m->fn = JS_DupValue(ctx, roots[0]);
                m->claim_fn = JS_DupValue(ctx, roots[1]);
                m->jobs = JS_DupValue(ctx, roots[2]);
                m->held = JS_DupValue(ctx, roots[3]);
                m->reg = JS_DupValue(ctx, roots[4]);
            }
        }
    }
    for (uint32_t i = 0; i < n_roots; i++) JS_FreeValue(ctx, roots[i]);
    for (uint32_t i = 0; i < n_cells; i++) JS_VarRefUnref(ctx, cells[i]);
    free(roots);
    free(cells);
    free(bytes);
}

/* The path constraint segments the 'q' records rebuilt, by document ordinal, for the records after them. */
typedef struct { void **seg; long n, cap; } ParkPinSegs;

/* A 'q' or 'n' record read at a resume (cold.h's ColdResumed): under the same build, rebuilt over the segment
   it names, written again and compared with the record's bytes. A segment is kept for the records after it and
   a blob read back identical is held on its member `m`. A malformed field or a segment no earlier record built is
   a refusal. */
static void park_pins_check(char kind, const char *q, const char *end, ParkPinSegs *ps, ParkMember *m,
                            ColdResumed *c)
{
    void *below = NULL, *built;
    uint8_t *bytes, *again;
    size_t len, again_len = 0;
    const char *hex;
    long id = -1;
    char *ep;

    if (kind == 'q') {
        c->pin_segs++;
        id = strtol(q, &ep, 10);
        q = ep < end && *ep == ',' ? ep + 1 : end;
    } else {
        c->pin_blobs++;
    }
    if (!c->same_build) { c->cross_skipped++; return; }
    for (hex = q; hex < end && *hex != ','; hex++)
        ;
    if (kind == 'q' && id != ps->n) { c->cross_refused++; return; }
    if (hex == end || ((end - hex - 1) & 1)) { c->cross_refused++; return; }
    if (*q != '-') {
        long b = strtol(q, &ep, 10);
        if (ep != hex || b < 0 || b >= ps->n) { c->cross_refused++; return; }
        below = ps->seg[b];
    } else if (q + 1 != hex) {
        c->cross_refused++;
        return;
    }
    hex++;
    bytes = (uint8_t *)park_unhex(hex, end);
    len = (size_t)(end - hex) / 2;
    built = kind == 'q' ? concolic_pins_seg_read(bytes, len, below) : concolic_pins_blob_read(bytes, len, below);
    if (!built) { free(bytes); c->cross_refused++; return; }
    again = kind == 'q' ? concolic_pins_seg_write(built, &again_len) : concolic_pins_blob_write(built, &again_len);
    bool same = again_len == len && !memcmp(again, bytes, len);

    if (same) c->cross_identical++;
    else c->cross_differs++;
    free(again);
    free(bytes);
    if (kind == 'n' && same) { m->pin_blob = built; return; }
    if (kind == 'n') { concolic_pins_blob_free(built); return; }
    if (ps->n == ps->cap) {
        ps->cap = ps->cap ? ps->cap * 2 : 32;
        ps->seg = realloc(ps->seg, sizeof *ps->seg * (size_t)ps->cap);
        CHECK(ps->seg != NULL, "the cold tier could not hold its rebuilt path constraint segments");
    }
    ps->seg[ps->n++] = built;
}

/* A 'j' record (park_scripts_flush): under the same build, the program parsed again in its realm and held at its
   ordinal for the records after it; refused when this seal names no such realm or the parse fails, skipped under
   another build. The bytes are input, so a malformed field is a refusal. */
static void park_program(JSContext *ctx, const char *q, const char *end, ParkPrograms *pp, ColdResumed *c)
{
    JSValue prog = JS_UNDEFINED;
    const char *name_hex = NULL, *src_hex = NULL;
    unsigned long realm;
    long flags = 0;
    char *ep;

    c->scripts++;
    realm = strtoul(q, &ep, 10);
    if (ep != q && ep < end && *ep == ',') {
        q = ep + 1;
        flags = strtol(q, &ep, 10);
        if (ep != q && ep < end && *ep == ',') {
            name_hex = ep + 1;
            for (src_hex = name_hex; src_hex < end && *src_hex != ','; src_hex++)
                ;
            src_hex = src_hex < end ? src_hex + 1 : NULL;
        }
    }
    if (!c->same_build) {
        c->scripts_skipped++;
    } else {
        JSContext *rc = JS_BaselineRealm(JS_GetRuntime(ctx), (uint32_t)realm);

        if (rc && src_hex && src_hex - 1 > name_hex && ((src_hex - 1 - name_hex) & 1) == 0 &&
            ((end - src_hex) & 1) == 0) {
            char *name = park_unhex(name_hex, src_hex - 1);
            char *src = src_hex < end ? park_unhex(src_hex, end) : NULL;
            int r;

            /* Host work no flow's path pays: the parse retires into the residency count. */
            JS_FlowResidencyBegin();
            r = JS_FlowCompileStep(rc, src ? src : "", (size_t)(end - src_hex) / 2, name, (int)flags, &prog, NULL);
            JS_FlowResidencyEnd();
            if (r < 0) {
                JS_FreeValue(rc, JS_GetException(rc));
                prog = JS_UNDEFINED;
            }
            free(name);
            free(src);
        }
        if (JS_IsUndefined(prog)) c->scripts_refused++;
        else c->scripts_compiled++;
    }
    if (pp->n == pp->cap) {
        pp->cap = pp->cap ? pp->cap * 2 : 16;
        pp->prog = realloc(pp->prog, sizeof *pp->prog * pp->cap);
        CHECK(pp->prog != NULL, "the cold tier could not hold a resumed document's programs");
    }
    pp->prog[pp->n++] = prog;
}

/* An 'a' record (park_rec_assumed): each count, name and slot read with CHECK, the names interned as the writer's
   were (flow_priced_name), the slots ascending, then rendered again and compared with the record's bytes. A replay
   re-derives them by re-execution, so they are compared, never assigned. */
static long park_field_num(const char **q, const char *end, long least)
{
    char *ep;
    long v;

    CHECK(*q < end && **q >= '0' && **q <= '9', "cold: an 'a' record's number is missing");
    errno = 0;
    v = strtol(*q, &ep, 10);
    CHECK(errno == 0 && ep <= end && v >= least && v <= INT32_MAX, "cold: an 'a' record's number is out of range");
    *q = ep;
    return v;
}
static const char *park_field_name(const char **q, const char *end)
{
    const char *f = park_comma(*q), *e = memchr(f, ',', (size_t)(end - f));
    char *name;
    const char *interned;

    if (!e) e = end;
    name = park_unhex(f, e);
    CHECK(*name && strlen(name) * 2 == (size_t)(e - f), "cold: an 'a' record's name is empty or holds a NUL");
    interned = flow_priced_name(name);
    free(name);
    *q = e;
    return interned;
}
static void park_assumed_read(const char *p, const char *end, ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1;
    int ns, ne;
    const char **sn, **en;
    int *sl, *el;
    ParkBuf w = { 0 };

    ns = (int)park_field_num(&q, end, 0);
    q = park_comma(q);
    ne = (int)park_field_num(&q, end, 0);
    CHECK(ns + ne > 0 && ns <= end - p && ne <= end - p,
          "cold: an 'a' record states no assumption, or more than its bytes can hold");
    sn = calloc((size_t)ns + 1, sizeof *sn);
    en = calloc((size_t)ne + 1, sizeof *en);
    sl = calloc((size_t)ns + 1, sizeof *sl); el = calloc((size_t)ne + 1, sizeof *el);
    CHECK(sn && en && sl && el, "cold: OOM reading an 'a' record");
    for (int i = 0; i < ns; i++) {
        q = park_comma(q);
        sl[i] = (int)park_field_num(&q, end, i ? sl[i - 1] + 1 : 0);
        sn[i] = park_field_name(&q, end);
    }
    for (int i = 0; i < ne; i++) {
        q = park_comma(q);
        el[i] = (int)park_field_num(&q, end, i ? el[i - 1] + 1 : 0);
        en[i] = park_field_name(&q, end);
    }
    CHECK(q == end, "cold: an 'a' record holds more than its counts state");
    park_assumed_render(park_put_buf, &w, ns, sl, sn, ne, el, en);
    c->assumed++;
    bool same = w.n == (size_t)(end - p) && !memcmp(w.b, p, w.n);

    free(w.b);
    if (same) {
        c->assumed_identical++;
        m->ns = ns; m->ne = ne;
        m->sn = sn; m->en = en; m->sl = sl; m->el = el;
        return;
    }
    c->assumed_differ++;
    m->unread++;
    free(sn); free(en); free(sl); free(el);
}

/* The 'y', 'z', 'l' and 't' records (park_rows_shared, park_rec_rows, park_rec_sources), read with CHECK: every
   number within the range its field takes, every name present and free of NUL, every ordinal naming a record the
   document already held. Each name is resolved in this instance and named again (a document by world_doc_intern,
   a realm and an element through the seal, a body through its digest), so a record read back identical is one
   whose names all resolve here. Compared, not installed: installing them is the same-build restore's work. */
typedef struct {
    DynBody **b;
    uint32_t n, cap;
    uint32_t cuts;
    struct SourceCut **cut;
    JSValue *blob;   /* by blob ordinal - 1, the reply store's buffer over each 'B' record's bytes; owned */
    uint32_t blob_n, blob_cap;
} ParkRowsIn;
/* `b` taken as the body of the next ordinal. */
static void park_rows_in_push(ParkRowsIn *in, DynBody *b)
{
    if (in->n == in->cap) {
        in->cap = in->cap ? in->cap * 2 : 16;
        in->b = realloc(in->b, sizeof *in->b * in->cap);
        CHECK(in->b != NULL, "cold: OOM holding a resumed document's program bodies");
    }
    in->b[in->n++] = b;
}
static int64_t park_field_i64(const char **q, const char *end, int64_t lo, int64_t hi)
{
    const char *s = *q;
    char *ep;
    long long v;

    CHECK(s < end && (*s == '-' || (*s >= '0' && *s <= '9')), "cold: a park record's number is missing");
    errno = 0;
    v = strtoll(s, &ep, 10);
    CHECK(errno == 0 && ep > s && ep <= end && v >= lo && v <= hi, "cold: a park record's number is out of range");
    *q = ep;
    return v;
}
static int64_t park_next_i64(const char **q, const char *end, int64_t lo, int64_t hi);
/* A 'W' record (park_rec_worlds), read with CHECK: its worlds minted again at their coordinates, each below the one
   before it, the first below the named `parent` (a root for `-`), which an earlier record named as an ancestor.
   Answers the last, the member's own parked world, which its flow record's member is minted below when it
   restores. */
static WorldId park_worlds_read(const char *p, const char *end, ParkWorldsIn *wi, ColdResumed *c)
{
    const char *q = p + 1;
    WorldId at = WORLD_NONE;
    long parent = 0, n;
    const char *nums;

    if (q < end && *q == '-') q++;
    else parent = (long)park_field_i64(&q, end, 1, INT32_MAX);
    CHECK(parent <= (long)wi->n && (parent == 0 || !wi->own[parent - 1]),
          "cold: a 'W' record's chain continues a world no earlier one named, or a member's own");
    CHECK(q < end && *q == ',', "cold: a 'W' record has no count after its parent");
    q++;
    n = (long)park_field_i64(&q, end, 1, INT32_MAX);
    CHECK(n <= (long)(JS_TIMELINE_UNPLACED - 1 - wi->n), "cold: a 'W' record holds more than its fields");
    nums = q;
    if (parent) at = wi->w[parent - 1];
    if (wi->n + (uint32_t)n > wi->cap) {
        while (wi->n + (uint32_t)n > wi->cap) wi->cap = wi->cap ? wi->cap * 2 : 64;
        wi->w = realloc(wi->w, sizeof *wi->w * wi->cap);
        wi->own = realloc(wi->own, sizeof *wi->own * wi->cap);
        CHECK(wi->w != NULL && wi->own != NULL, "cold: OOM growing the parked worlds table");
    }
    for (long i = 0; i < n; i++) {
        at = world_mint_parked(at, park_next_i64(&nums, end, -1, INT64_MAX));
        wi->w[wi->n] = at;
        wi->own[wi->n] = i == n - 1;
        park_map_put(&wi->by_serial, PARK_SERIAL_KEY(at.serial), ++wi->n);
    }
    {
        const int64_t clock = park_next_i64(&nums, end, 0, INT64_MAX), owed = park_next_i64(&nums, end, 0, 1);

        CHECK(nums == end, "cold: a 'W' record holds more than its coordinates");
        /* The park's own split, read back: the member stands at or past its world's entry unless it was re-running
           toward it. */
        DCHECKF(owed ? clock <= world_branch_at(at) : clock >= world_branch_at(at),
                "a park document's member at reply clock %lld holds a world entered at %lld with its ask %s",
                (long long)clock, (long long)world_branch_at(at), owed ? "owed" : "not owed");
    }
    c->chains++;
    c->worlds_parked += n;
    return at;
}

static int64_t park_next_i64(const char **q, const char *end, int64_t lo, int64_t hi)
{
    *q = park_comma(*q);
    return park_field_i64(q, end, lo, hi);
}
/* `,<unsigned decimal>` at *q, every 64-bit value admitted. */
static uint64_t park_next_u64(const char **q, const char *end)
{
    const char *s = park_comma(*q);
    char *ep;
    unsigned long long v;

    CHECK(s < end && *s >= '0' && *s <= '9', "cold: a park record's number is missing");
    errno = 0;
    v = strtoull(s, &ep, 10);
    CHECK(errno == 0 && ep > s && ep <= end, "cold: a park record's number is out of range");
    *q = ep;
    return v;
}
/* `,<hex>` as an owned string, or NULL for `,-` when `dash` admits one. */
static char *park_next_text(const char **q, const char *end, bool dash)
{
    const char *f = park_comma(*q), *e = memchr(f, ',', (size_t)(end - f));
    char *s;

    if (!e) e = end;
    *q = e;
    if (dash && e - f == 1 && *f == '-') return NULL;
    s = park_unhex(f, e);
    CHECK(strlen(s) * 2 == (size_t)(e - f), "cold: a park record's name holds a NUL");
    return s;
}
/* The lists of the person's acts a park document's 'L' records opened, by the park's own list number. */
typedef struct { int *list; int n; } ParkActsIn;
/* An 'L' record (park_rec_acts): the next act of a list, opened at its first. */
static void park_act_read(const char *p, const char *end, ParkActsIn *in, ColdResumed *c)
{
    const char *q = p + 1, *why;
    const int at = (int)park_field_i64(&q, end, 0, INT32_MAX - 1);
    char *text;

    CHECK(q < end && *q == ',', "cold: an 'L' record states no act after its list");
    if (at >= in->n) {
        in->list = realloc(in->list, (size_t)(at + 1) * sizeof *in->list);
        CHECK(in->list != NULL, "cold: OOM naming a resumed park's acts");
        while (in->n <= at) in->list[in->n++] = 0;
    }
    if (!in->list[at]) in->list[at] = act_replay_list_resumed();
    text = park_unhex(q + 1, end);
    why = act_replay_list_add(in->list[at], text);
    CHECKF(why == NULL, "cold: an 'L' record's act was refused: %s", why ? why : "");
    free(text);
    c->acts++;
}
/* A point and a hold as park_act_taken writes them. */
static PathPoint park_point_read(const char **q, const char *end)
{
    PathPoint at;

    at.work = park_next_i64(q, end, -1, INT64_MAX);
    at.clock = park_next_i64(q, end, 0, INT64_MAX);
    at.cursor = (int)park_next_i64(q, end, 0, INT32_MAX);
    return at;
}
static ActHold park_act_hold_read(const char **q, const char *end)
{
    ActHold h;

    h.landed = park_next_i64(q, end, 0, (int64_t)UINT32_MAX + 1);
    h.from = park_point_read(q, end);
    h.until = park_point_read(q, end);
    return h;
}
/* An 'A' record: the list `f`'s path performs, and where it took each act it performed. */
static void park_acts_path_read(const char *p, const char *end, const ParkActsIn *in, Flow *f, ColdResumed *c)
{
    const char *q = p + 1;
    const int at = (int)park_field_i64(&q, end, 0, INT32_MAX - 1);
    int n = 0;

    CHECK(at < in->n && in->list[at], "cold: an 'A' record names a list no 'L' record before it opened");
    act_replay_path_resumed(f, in->list[at], park_act_hold_read(&q, end));
    for (; q < end; n++) {
        const PathPoint at = park_point_read(&q, end);

        act_replay_point_resumed(f, at, park_act_hold_read(&q, end));
    }
    CHECK(n <= act_replay_list_n(in->list[at]), "cold: an 'A' record took more acts than its list holds");
    c->acts++;
}
/* A 'B' record (park_blob), `B<SHA-256 hex>,<length>`: the blob the host put with that digest, interned in the reply
   store (reply_bytes_intern), the next blob ordinal. The host puts every blob its residue names, so a missing one is a broken
   contract between the two. */
static void park_blob_read(JSContext *ctx, const char *p, const char *end, ParkRowsIn *in, ColdResumed *c)
{
    const char *t = p + 1;
    uint8_t sha[32];
    uint64_t want;
    ParkGivenBlob *g;
    JSValue buf;

    CHECK(end - t > 65 && t[64] == ',', "cold: a 'B' record is not a SHA-256 digest and a length");
    for (int i = 0; i < 32; i++) {
        const int hi = park_hexval(t[2 * i]), lo = park_hexval(t[2 * i + 1]);

        CHECK(hi >= 0 && lo >= 0, "cold: a 'B' record's digest is not lower-case hex");
        sha[i] = (uint8_t)(hi << 4 | lo);
    }
    t += 64;
    want = park_next_u64(&t, end);
    CHECK(t == end, "cold: a 'B' record holds more than a digest and a length");
    g = park_given_find(sha);
    CHECKF(g != NULL, "cold: the host put no blob for the 'B' record %.64s that its residue names", p + 1);
    CHECKF(g->len == want, "cold: the blob the host put for %.64s is %zu bytes and its record states %llu", p + 1,
           g->len, (unsigned long long)want);
    DCHECK(!g->named, "two 'B' records of one document name one blob, which park_blob writes once");
    g->named = true;
    buf = reply_bytes_intern(ctx, g->bytes, g->len);
    CHECK(!JS_IsException(buf), "cold: OOM storing a park document's blob");
    if (in->blob_n == in->blob_cap) {
        in->blob_cap = in->blob_cap ? in->blob_cap * 2 : 16;
        in->blob = realloc(in->blob, sizeof *in->blob * in->blob_cap);
        CHECK(in->blob != NULL, "cold: OOM holding a resumed document's blobs");
    }
    in->blob[in->blob_n++] = buf;
    c->blobs++;
}
/* The blob a record names by the ordinal at `p`, up to `end` (the record's end): borrowed, with its bytes. */
static JSValueConst park_blob_named(JSContext *ctx, const char *p, const char *end, const ParkRowsIn *in,
                                    const uint8_t **bytes, size_t *len)
{
    char *o;
    unsigned long long ord;

    CHECK(p < end && *p >= '1' && *p <= '9', "cold: a record's blob ordinal is missing");
    errno = 0;
    ord = strtoull(p, &o, 10);
    CHECK(errno == 0 && o == end && ord <= in->blob_n, "cold: a record names no earlier blob of this document");
    *bytes = JS_GetArrayBuffer(ctx, len, in->blob[ord - 1]);
    CHECK(*bytes != NULL || *len == 0, "cold: a park document's blob is no buffer");
    return in->blob[ord - 1];
}

static void park_body_read(JSContext *ctx, const char *p, const char *end, ParkRowsIn *in, ColdResumed *c)
{
    const char *q = p + 1, *t = q;
    uint64_t digest = 0, record;
    size_t len;
    const uint8_t *text;
    DynBody *b;

    for (; t < end && t - q < 16; t++) {
        int h = park_hexval(*t);

        CHECK(h >= 0, "cold: a 'y' record's digest is not lower-case hex");
        digest = digest << 4 | (uint64_t)h;
    }
    CHECK(t - q == 16, "cold: a 'y' record's digest is not sixteen digits");
    record = park_next_u64(&t, end);
    (void)park_blob_named(ctx, park_comma(t), end, in, &text, &len);
    b = dyn_body_new_decoded((const char *)text, len, record);
    CHECK(b != NULL, "cold: OOM rebuilding a program body");
    CHECK(dyn_body_digest(b) == digest, "cold: a 'y' record's text is not the bytes its digest names");
    park_rows_in_push(in, b);
    c->program_bodies++;
}
/* Drives `b`'s decode to `record` bytes read, in the stints row_decode runs, when it stands below it: host work no
   flow's path pays, so it runs in a residency span. The decode is a function of the bytes and the stint unit, so
   the run reads as the writer's did at that record. */
static void park_body_decode_to(DynBody *b, uint64_t record)
{
    if (dyn_body_decode_done(b) >= record) return;
    CHECK(!dyn_body_decoded(b), "cold: a park record states more of a decode than its body's ended record");
    thread_work_residency_begin();
    while (!dyn_body_decoded(b) && dyn_body_decode_done(b) < record)
        (void)dyn_body_decode_stint(b, rest_unit_items(REST_UNIT_DECODE_BYTES));
    thread_work_residency_end();
    CHECK(dyn_body_decode_done(b) == record, "cold: a park record states a decode record its reply's stints do not end at");
}
/* A 'Y' record (park_body_reply_rec), read with CHECK: a body over the reply's bytes, as the store holds them
   (solver/reply_bytes.h), whose decode is driven to the record. */
static void park_body_reply_read(JSContext *ctx, const char *p, const char *end, ParkRowsIn *in, ColdResumed *c)
{
    const char *q = p + 1;
    EncHook hook = (EncHook)park_field_i64(&q, end, ENC_HOOK_DECODE, ENC_HOOK_UTF8_DECODE_WITHOUT_BOM);
    char *label = park_next_text(&q, end, true);
    int fallback = 0;
    uint64_t record;
    size_t len;
    const uint8_t *raw;
    JSValueConst held;
    DynBody *b;

    CHECK((hook == ENC_HOOK_DECODE) == (label != NULL), "cold: a 'Y' record's fallback is not its hook's");
    if (label) {
        fallback = encoding_lookup(label, strlen(label));
        CHECK(fallback >= 0, "cold: a 'Y' record's fallback is no encoding's label");
    }
    free(label);
    record = park_next_u64(&q, end);
    held = park_blob_named(ctx, park_comma(q), end, in, &raw, &len);
    CHECK(record <= len, "cold: a 'Y' record's decode read past its reply");
    b = dyn_body_read_reply(JS_GetRuntime(ctx), JS_DupValue(ctx, held), hook, fallback);
    CHECK(b != NULL, "cold: OOM rebuilding a decoding program body");
    park_body_decode_to(b, record);
    park_rows_in_push(in, b);
    c->program_bodies++;
}
static void park_render_compare(const ParkBuf *w, const char *p, const char *end, long *same, long *differ);
/* A 'K' record (park_nested_shared), read with CHECK: the body stored again under its key, the realm's serial
   in this instance standing for the writer's, its bytes the ones its digest names, and its compile's ended record
   put back on it (dyn_body_compile_record_put). */
static void park_nested_body_read(JSContext *ctx, const char *p, const char *end, ParkRowsIn *in, ColdResumed *c)
{
    const char *q = p + 1, *t = q;
    uint64_t digest = 0, done, *marks;
    uint32_t realm_name, n;
    int flags, failed;
    char *name, *text;
    size_t len;
    JSContext *rc;
    DynBody *b;

    for (; t < end && t - q < 16; t++) {
        int h = park_hexval(*t);

        CHECK(h >= 0, "cold: a 'K' record's digest is not lower-case hex");
        digest = digest << 4 | (uint64_t)h;
    }
    CHECK(t - q == 16, "cold: a 'K' record's digest is not sixteen digits");
    realm_name = (uint32_t)park_next_i64(&t, end, 1, UINT32_MAX);
    flags = (int)park_next_i64(&t, end, 0, INT32_MAX);
    name = park_next_text(&t, end, true);
    done = park_next_u64(&t, end);
    failed = (int)park_next_i64(&t, end, 0, 1);
    n = (uint32_t)park_next_i64(&t, end, 0, end - p);
    marks = calloc((size_t)n + 1, sizeof *marks);
    CHECK(marks != NULL, "cold: OOM reading a compile record");
    for (uint32_t i = 0; i < n; i++) marks[i] = park_next_u64(&t, end);
    t = park_comma(t);
    CHECK(((end - t) & 1) == 0, "cold: a 'K' record's text is not whole bytes of hex");
    len = (size_t)(end - t) / 2;
    text = malloc(len + 1);
    CHECK(text != NULL, "cold: OOM reading a parser-executed script's body");
    for (size_t i = 0; i < len; i++) {
        int hi = park_hexval(t[2 * i]), lo = park_hexval(t[2 * i + 1]);

        CHECK(hi >= 0 && lo >= 0, "cold: a 'K' record's text is not lower-case hex");
        text[i] = (char)(hi << 4 | lo);
    }
    rc = JS_BaselineRealm(JS_GetRuntime(ctx), realm_name);
    CHECK(rc != NULL, "cold: a 'K' record names a realm this instance's seal does not");
    b = dyn_body_intern_keyed(JS_GetContextSerial(rc), name, flags, text, len);
    CHECK(b != NULL, "cold: OOM storing a parser-executed script's body");
    CHECK(dyn_body_digest(b) == digest, "cold: a 'K' record's text is not the bytes its digest names");
    dyn_body_compile_record_put(b, done, failed, marks, n);
    free(marks);
    free(text);
    free(name);
    park_rows_in_push(in, b);
    c->program_bodies++;
}
/* An 'H' record (park_rec_nested), read with CHECK: each ordinal a 'K' record's, none twice, rendered again and
   compared. The member holds those bodies as its `nested` once it is installed. */
static void park_nested_read(const char *p, const char *end, const ParkRowsIn *in, ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1;
    int n = (int)park_field_i64(&q, end, 1, end - p);
    uint32_t *ord = calloc((size_t)n, sizeof *ord);
    ParkBuf w = { 0 };
    long same = 0, differ = 0;

    CHECK(ord != NULL && m->nested == NULL, "cold: OOM reading a member's parser-executed scripts' bodies, or a "
                                            "second 'H' record for one member");
    m->nested = calloc((size_t)n, sizeof *m->nested);
    CHECK(m->nested != NULL, "cold: OOM reading a member's parser-executed scripts' bodies");
    for (int i = 0; i < n; i++) {
        const char *name;
        int flags;

        ord[i] = (uint32_t)park_next_i64(&q, end, 1, in->n);
        for (int j = 0; j < i; j++) CHECK(ord[j] != ord[i], "cold: an 'H' record names a body twice");
        m->nested[i] = in->b[ord[i] - 1];
        CHECK(dyn_body_store_key(m->nested[i], &name, &flags), "cold: an 'H' record names a body no 'K' record made");
    }
    CHECK(q == end, "cold: an 'H' record holds more than its count states");
    m->nested_n = n;
    park_nested_render(park_put_buf, &w, n, ord);
    park_render_compare(&w, p, end, &same, &differ);
    c->rows_identical += same;
    c->rows_differ += differ;
    c->program_rows++;
    if (differ) m->unread++;
    free(ord);
    free(w.b);
}
static void park_render_compare(const ParkBuf *w, const char *p, const char *end, long *same, long *differ)
{
    if (w->n == (size_t)(end - p) && !memcmp(w->b, p, w->n)) (*same)++;
    else (*differ)++;
}
static void park_cut_read(const char *p, const char *end, ParkRowsIn *in, ColdResumed *c)
{
    const char *q = p + 1;
    int served = (int)park_field_i64(&q, end, 0, 1), n = (int)park_next_i64(&q, end, 1, end - p);
    char **srcs = calloc((size_t)n, sizeof *srcs);
    ParkBuf w = { 0 };

    CHECK(srcs != NULL, "cold: OOM reading a source cut");
    for (int i = 0; i < n; i++) srcs[i] = park_next_text(&q, end, false);
    CHECK(q == end, "cold: a 'z' record holds more than its count states");
    park_cut_render(park_put_buf, &w, served, n, srcs);
    park_render_compare(&w, p, end, &c->cuts_identical, &c->cuts_differ);
    c->cuts++;
    in->cut = realloc(in->cut, sizeof *in->cut * (in->cuts + 1));
    CHECK(in->cut != NULL, "cold: OOM holding a resumed document's source cuts");
    in->cut[in->cuts++] = source_cut_rebuilt(srcs, n, served);
    for (int i = 0; i < n; i++) free(srcs[i]);
    free(srcs);
    free(w.b);
}
static void park_rows_read(JSContext *ctx, const char *p, const char *end, const ParkRowsIn *in, ParkMember *m,
                           ColdResumed *c)
{
    const char *q = p + 1;
    ParkRows r;
    char **names;
    ParkBuf w = { 0 };
    long same = 0, differ = 0;

    r.script_i = (int)park_field_i64(&q, end, 0, INT32_MAX);
    r.last_compiled = (int)park_next_i64(&q, end, -1, INT32_MAX);
    r.spin_row = (uint64_t)park_next_i64(&q, end, 0, INT64_MAX);
    r.n = (int)park_next_i64(&q, end, 1, end - p);
    CHECK(r.script_i <= r.n && r.last_compiled < r.n,
          "cold: an 'l' record's cursor stands outside its rows");
    r.row = calloc((size_t)r.n, sizeof *r.row);
    names = calloc((size_t)r.n * 2, sizeof *names);
    m->row_body = calloc((size_t)r.n, sizeof *m->row_body);
    m->row_doc = calloc((size_t)r.n, sizeof *m->row_doc);
    m->row_realm = calloc((size_t)r.n, sizeof *m->row_realm);
    m->row_el = calloc((size_t)r.n, sizeof *m->row_el);
    m->row_url = calloc((size_t)r.n, sizeof *m->row_url);
    CHECK(r.row && names && m->row_body && m->row_doc && m->row_realm && m->row_el && m->row_url,
          "cold: OOM reading a member's program rows");
    for (int i = 0; i < r.n; i++) {
        ParkRow *row = &r.row[i];
        uint32_t realm, el;

        row->body = (uint32_t)park_next_i64(&q, end, 1, in->n);
        row->cand = (int)park_next_i64(&q, end, 0, DYN_KIND_N - 1);
        row->type = (int)park_next_i64(&q, end, 0, SCRIPT_TYPE_SPECULATIONRULES);
        realm = (uint32_t)park_next_i64(&q, end, 0, UINT32_MAX);
        el = (uint32_t)park_next_i64(&q, end, 0, UINT32_MAX);
        row->id = (uint64_t)park_next_i64(&q, end, 1, INT64_MAX);
        row->run = (uint64_t)park_next_i64(&q, end, 1, INT64_MAX);
        names[2 * i] = park_next_text(&q, end, true);
        names[2 * i + 1] = park_next_text(&q, end, true);
        for (int j = 0; j < i; j++) CHECK(r.row[j].id != row->id, "cold: an 'l' record names one row twice");
        m->row_doc[i] = names[2 * i] ? world_doc_intern(names[2 * i]) : 0;
        row->doc = names[2 * i] ? world_doc_name(m->row_doc[i]) : NULL;
        row->url = names[2 * i + 1];
        CHECK(!row->url || *row->url, "cold: an 'l' record's address is empty");
        m->row_body[i] = in->b[row->body - 1];
        if (!c->same_build) continue;
        if (realm) {
            JSContext *rc = JS_BaselineRealm(JS_GetRuntime(ctx), realm);

            CHECK(rc != NULL, "cold: an 'l' record names a realm this instance's seal does not");
            row->realm = JS_BaselineRealmName(rc);
            m->row_realm[i] = JS_GetContextSerial(rc);
        }
        if (el) {
            lxb_dom_node_t *nd = dom_seal_node(el);

            CHECK(nd != NULL && nd->type == LXB_DOM_NODE_TYPE_ELEMENT,
                  "cold: an 'l' record names an element this instance's seal does not");
            row->el = dom_seal_name(nd);
            m->row_el[i] = lxb_dom_interface_element(nd);
        }
    }
    CHECK(q == end, "cold: an 'l' record holds more than its count states");
    if (!c->same_build) {
        /* Another build's realm and element names are its seal's, which this instance's seal does not share
           (dom_seal.h), and its members replay, which re-derives their rows: the record is read for its shape. */
        for (int i = 0; i < r.n; i++) { free(names[2 * i]); free(names[2 * i + 1]); }
        free(names);
        free(r.row);
        free(m->row_body); free(m->row_doc); free(m->row_realm); free(m->row_el); free(m->row_url);
        m->row_body = NULL; m->row_doc = NULL; m->row_realm = NULL; m->row_el = NULL; m->row_url = NULL;
        c->program_rows++;
        c->rows_skipped++;
        return;
    }
    park_rows_render(park_put_buf, &w, &r);
    park_render_compare(&w, p, end, &same, &differ);
    c->rows_identical += same;
    c->rows_differ += differ;
    c->program_rows++;
    for (int i = 0; i < r.n; i++) {
        free(names[2 * i]);
        m->row_url[i] = names[2 * i + 1];
    }
    free(names);
    free(w.b);
    m->rows = r;
    if (differ) m->unread++;
}
static void park_sources_read(const char *p, const char *end, const ParkRowsIn *in, ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1;
    ParkSources s;
    char **read, **due;
    uint32_t *cut;
    PathDelivery *log;
    ParkBuf w = { 0 };

    s.nr = (int)park_field_i64(&q, end, 0, end - p);
    s.nc = (int)park_next_i64(&q, end, 0, end - p);
    s.nd = (int)park_next_i64(&q, end, 0, end - p);
    s.nl = (int)park_next_i64(&q, end, 0, end - p);
    s.hold_on = (int)park_next_i64(&q, end, 0, 1);
    s.hold_end = (int)park_next_i64(&q, end, 0, INT32_MAX);
    s.nh = (int)park_next_i64(&q, end, 0, end - p);
    CHECK(s.hold_on || (s.hold_end == 0 && s.nh == 0), "cold: a 't' record holds deliveries with no hold");
    read = calloc((size_t)s.nr + 1, sizeof *read);
    due = calloc((size_t)s.nd + 1, sizeof *due);
    log = calloc((size_t)(s.nl + s.nh) + 1, sizeof *log);
    cut = calloc((size_t)s.nc + 1, sizeof *cut);
    CHECK(read && due && log && cut, "cold: OOM reading a member's sources");
    for (int i = 0; i < s.nr; i++) read[i] = park_next_text(&q, end, false);
    for (int i = 0; i < s.nc; i++) cut[i] = (uint32_t)park_next_i64(&q, end, 1, in->cuts);
    for (int i = 0; i < s.nd; i++) due[i] = park_next_text(&q, end, false);
    for (int i = 0; i < s.nl + s.nh; i++) {
        log[i].occ = (int)park_next_i64(&q, end, 0, INT32_MAX);
        log[i].at.due = park_next_i64(&q, end, 0, INT64_MAX);
        log[i].at.sent = park_next_i64(&q, end, 0, INT64_MAX);
        log[i].at.came = park_next_i64(&q, end, 0, INT64_MAX);
        log[i].at.came_slot = (int)park_next_i64(&q, end, 0, INT32_MAX);
        log[i].rec = park_next_text(&q, end, false);
        log[i].org = park_next_text(&q, end, false);
        CHECK(*log[i].rec && *log[i].org, "cold: a 't' record's delivery has no record or no sender origin");
    }
    CHECK(q == end, "cold: a 't' record holds more than its counts state");
    s.read = read; s.due = due; s.cut = cut; s.log = log;
    park_sources_render(park_put_buf, &w, &s);
    {
        long same = 0, differ = 0;

        park_render_compare(&w, p, end, &same, &differ);
        c->sources_identical += same;
        c->sources_differ += differ;
        if (differ) m->unread++;
    }
    c->sources++;
    m->sources = true;
    m->src_nr = s.nr; m->src_nc = s.nc; m->src_nd = s.nd; m->src_nl = s.nl; m->src_nh = s.nh;
    m->hold_on = s.hold_on; m->hold_end = s.hold_end;
    m->src_read = read; m->src_due = due; m->src_log = log;
    m->src_cut = calloc((size_t)s.nc + 1, sizeof *m->src_cut);
    CHECK(m->src_cut != NULL, "cold: OOM holding a member's cuts");
    for (int i = 0; i < s.nc; i++) m->src_cut[i] = in->cut[cut[i] - 1];
    free(cut);
    free(w.b);
}

/* A 'P' record (park_rec_paid): read with CHECK, a program body's key an ordinal of the body records before it,
   rendered again and compared. */
static void park_paid_read(const char *p, const char *end, const ParkRowsIn *in, ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1;
    int n = (int)park_field_i64(&q, end, 1, end - p);
    int *kind = calloc((size_t)n, sizeof *kind);
    uint64_t *key = calloc((size_t)n, sizeof *key), *len = calloc((size_t)n, sizeof *len);
    uint64_t *amount = calloc((size_t)n, sizeof *amount);
    ParkBuf w = { 0 };

    CHECK(kind && key && len && amount, "cold: OOM reading a member's paid parses");
    for (int i = 0; i < n; i++) {
        kind[i] = (int)park_next_i64(&q, end, FLOW_PAID_SHEET_UNITS, FLOW_PAID_DECODE_BYTES);
        key[i] = kind[i] == FLOW_PAID_SHEET_UNITS ? park_next_u64(&q, end)
                                                  : (uint64_t)park_next_i64(&q, end, 1, (int64_t)in->n);
        len[i] = (uint64_t)park_next_i64(&q, end, 0, INT64_MAX);
        amount[i] = (uint64_t)park_next_i64(&q, end, 0, INT64_MAX);
        for (int j = 0; j < i; j++)
            CHECK(kind[j] != kind[i] || key[j] != key[i] || len[j] != len[i], "cold: a 'P' record names a parse twice");
    }
    CHECK(q == end, "cold: a 'P' record holds more than its count states");
    park_paid_render(park_put_buf, &w, &(ParkPaid){ n, kind, key, len, amount });
    {
        long same = 0, differ = 0;

        park_render_compare(&w, p, end, &same, &differ);
        c->paid_identical += same;
        c->paid_differ += differ;
        if (differ) m->unread++;
    }
    c->paid++;
    free(w.b);
    /* A body's key is this session's name for the body its ordinal names. A decode this member paid is one the
       shared body had read, however far it stood when its record was written. */
    for (int i = 0; i < n; i++) {
        if (kind[i] == FLOW_PAID_DECODE_BYTES) park_body_decode_to(in->b[key[i] - 1], amount[i]);
        if (kind[i] != FLOW_PAID_SHEET_UNITS) key[i] = dyn_body_id(in->b[key[i] - 1]);
    }
    m->paid_n = n; m->paid_kind = kind; m->paid_key = key; m->paid_len = len; m->paid_amount = amount;
}

/* The trail rows the document's 'V' records state, by ordinal, a reference each; NULL under another build, whose
   records' ids no 'R' record rebuilt. */
typedef struct { ReplyTrailRow **row; uint32_t n, cap; } ParkTrailsIn;
static void park_trails_in_free(ParkTrailsIn *in)
{
    while (in->n) reply_trail_release(in->row[--in->n]);
    free(in->row);
}

/* A 'V' record (park_trail_rows): read with CHECK and rendered again; under the same build each id is resolved to the
   record an 'R' record before it rebuilt (park_reply_id) and each row stands again over the one it stood over. */
static void park_trail_rows_read(const char *p, const char *end, const ParkReplies *pr, ParkTrailsIn *in, ColdResumed *c)
{
    const char *q = p + 1;
    const uint32_t base = (uint32_t)park_field_i64(&q, end, 0, in->n);
    const int n = (int)park_next_i64(&q, end, 1, end - p);
    int64_t *slot = calloc((size_t)n, sizeof *slot), *work = calloc((size_t)n, sizeof *work);
    int64_t *due = calloc((size_t)n, sizeof *due);
    uint64_t *id = calloc((size_t)n, sizeof *id);
    ReplyTrailRow *under = base ? in->row[base - 1] : NULL;
    ParkBuf w = { 0 };

    CHECK(slot && work && due && id, "cold: OOM reading the rows of a reply trail");
    for (int i = 0; i < n; i++) {
        slot[i] = park_next_i64(&q, end, 1, INT64_MAX);
        id[i] = (uint64_t)park_next_i64(&q, end, 1, INT64_MAX);
        work[i] = park_next_i64(&q, end, 0, INT64_MAX);
        due[i] = park_next_i64(&q, end, 0, INT64_MAX);
    }
    CHECK(q == end, "cold: a 'V' record holds more than its count states");
    park_trail_rows_render(park_put_buf, &w, &(ParkTrailRows){ base, n, slot, id, work, due });
    park_render_compare(&w, p, end, &c->trails_identical, &c->trails_differ);
    c->trail_rows++;
    free(w.b);
    if (in->cap - in->n < (uint32_t)n) {
        in->cap = in->cap * 2 > in->n + (uint32_t)n ? in->cap * 2 : in->n + (uint32_t)n;
        in->row = realloc(in->row, in->cap * sizeof *in->row);
        CHECK(in->row != NULL, "cold: OOM keeping a document's trail rows");
    }
    for (int i = 0; i < n; i++) {
        if (c->same_build) {
            const uint64_t here = park_reply_id(pr, id[i]);

            CHECK(here != 0, "cold: a 'V' record names a reply record no 'R' record before it wrote");
            under = reply_trail_push(reply_trail_share(under), slot[i], here, work[i], due[i]);
        }
        in->row[in->n++] = under;
    }
    free(slot); free(work); free(due); free(id);
}

/* A 'T' record (park_rec_trail): read with CHECK and rendered again; under the same build its mark is resolved as a
   row's id is, and the member holds the trail of the row it names. */
static void park_trail_read(const char *p, const char *end, const ParkReplies *pr, const ParkTrailsIn *in,
                            ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1;
    uint64_t mark = (uint64_t)park_field_i64(&q, end, 0, INT64_MAX);
    uint32_t row = (uint32_t)park_next_i64(&q, end, 0, in->n);
    long same = 0, differ = 0;
    ParkBuf w = { 0 };

    CHECK(q == end, "cold: a 'T' record holds more than its mark and its row");
    DCHECK(m->trail == NULL && m->trail_seen == 0, "a member's second 'T' record was read");
    park_trail_render(park_put_buf, &w, mark, row);
    park_render_compare(&w, p, end, &same, &differ);
    c->trails_identical += same;
    c->trails_differ += differ;
    if (differ) m->unread++;
    c->trails++;
    free(w.b);
    if (!c->same_build) return;
    m->trail_seen = mark ? park_reply_id(pr, mark) : 0;
    CHECK(!mark || m->trail_seen, "cold: a 'T' record's mark names a reply record no 'R' record before it wrote");
    if (row) m->trail = reply_trail_share(in->row[row - 1]);
}

/* An 'R' record (park_rec_reply): read with CHECK; under the same build its reply is read against this session's
   seal, added to this session's store (solver/reply_record.h) under the id the store issues, and written again
   and compared with the record's bytes. */
static void park_reply_read(JSContext *ctx, const char *p, const char *end, ParkBorn *born, ParkReplies *pr,
                            ColdResumed *c)
{
    const char *q = p + 1, *hex;
    uint64_t id = (uint64_t)park_field_i64(&q, end, 1, INT64_MAX);
    char *str[6], *askers, *grants;
    ReplyRecordKey k = { 0 };
    int reach, prov, driven, how;
    uint64_t here_id;

    CHECK(park_reply_id(pr, id) == 0, "cold: two 'R' records name one reply record");
    if (end - q > 1 && q[0] == ',' && q[1] == '=') {
        const char *t = q + 2;
        const uint64_t first = (uint64_t)park_field_i64(&t, end, 1, INT64_MAX);
        const uint64_t here = park_reply_id(pr, first);
        const ReplyRecord *r;
        ParkBuf w = { 0 };
        JSValue reply;

        CHECK(t == end && first < id, "cold: an 'R' record says what a record does that is no older one");
        c->replies++;
        if (!c->same_build) { c->replies_skipped++; return; }
        CHECK(here != 0, "cold: an 'R' record says what a record does that no 'R' record before it wrote");
        r = reply_record_by_id(here);
        reply_record_key(r, &k);
        reply = reply_record_reply(ctx, r);
        here_id = reply_record_add(ctx, &k, reply_record_askers(r), reply_record_reach(r), reply_record_prov(r),
                                   reply_record_driven(r), reply_record_how(r), reply_record_grants(r), reply);
        JS_FreeValue(ctx, reply);
        DCHECK(reply_record_first(reply_record_by_id(here_id)) == here,
               "a reply record read back holds another answer than the record it repeats");
        park_reply_named(pr, id, here_id);
        park_reply_same_render(park_put_buf, &w, id, first);
        park_render_compare(&w, p, end, &c->replies_identical, &c->replies_differ);
        free(w.b);
        return;
    }
    for (int i = 0; i < 6; i++) str[i] = park_next_text(&q, end, true);
    if (!str[2]) str[2] = reclaim_strdup("");
    k = (ReplyRecordKey){ str[0], str[1], str[2], str[3], str[4], str[5], (int)park_next_i64(&q, end, 0, 1), { 0 } };
    q = park_comma(q);
    CHECK(end - q > 2 * REPLY_BODY_DIGEST_LEN && q[2 * REPLY_BODY_DIGEST_LEN] == ',',
          "cold: an 'R' record's body digest is not 64 hex digits");
    for (int i = 0; i < REPLY_BODY_DIGEST_LEN; i++) {
        int hi = park_hexval(q[2 * i]), lo = park_hexval(q[2 * i + 1]);

        CHECK(hi >= 0 && lo >= 0, "cold: an 'R' record's body digest is not lower-case hex");
        k.body_digest[i] = (uint8_t)(hi << 4 | lo);
    }
    q += 2 * REPLY_BODY_DIGEST_LEN;
    askers = park_next_text(&q, end, true);
    reach = (int)park_next_i64(&q, end, PROV_OBSERVED, PROV_FORCED);
    prov = (int)park_next_i64(&q, end, PROV_OBSERVED, PROV_FORCED);
    driven = (int)park_next_i64(&q, end, 0, 1);
    how = (int)park_next_i64(&q, end, REPLY_HOW_SENT, REPLY_HOW_UNKNOWN);
    grants = park_next_text(&q, end, true);
    if (!grants) grants = reclaim_strdup("");
    CHECK(grants != NULL, "cold: OOM reading an 'R' record's grants");
    hex = park_comma(q);
    CHECK(str[0] && str[1] && str[2] && str[3] && str[4] && str[5] && askers && *askers &&
              reply_grants_well_formed(grants) && ((end - hex) & 1) == 0 && end - hex >= 8,
          "cold: an 'R' record's key, askers, grants or reply is missing");
    c->replies++;
    if (!c->same_build) {
        c->replies_skipped++;
    } else {
        uint8_t *bytes = (uint8_t *)park_unhex(hex, end), *again;
        size_t len = (size_t)(end - hex) / 2, again_len = 0;
        uint32_t n_roots, gen = JS_FlowGen();
        JSValue reply = JS_UNDEFINED;
        const JSFlowGraphCross rx = { park_born_name, park_born_value, NULL, born, false, park_script_name,
                                      park_body_value, park_host_name, park_host_object, NULL, park_timeline_handle,
                                      NULL, park_born_cell };
        const JSFlowGraphCross wx = { park_born_name, NULL, NULL, born, false, park_script_name, NULL,
                                      park_host_name, NULL, park_resumed_timeline_name, NULL, park_born_cell_name };
        ParkBuf w = { 0 };

        memcpy(&n_roots, bytes, 4);
        CHECK(n_roots == 1, "cold: an 'R' record's reply is not one value");
        JS_SetFlowGen(COW_GEN_RESTORED);
        CHECK(JS_FlowGraphCrossRead(ctx, bytes, len, &rx, &reply, 1) >= 0 && (JS_IsObject(reply) || JS_IsNull(reply)),
              "cold: an 'R' record's reply does not read in this instance as a reply record or the network error");
        JS_SetFlowGen(gen);
        park_reply_named(pr, id, reply_record_add(ctx, &k, askers, reach, prov, driven, (ReplyHow)how, grants, reply));
        born->limit = born->n;
        born->cell_limit = born->n_cells;
        again = JS_FlowGraphCrossWrite(ctx, &reply, 1, 0, &wx, &again_len);
        park_reply_render(park_put_buf, &w, id, &k, askers, reach, prov, driven, how, grants);
        park_put_hexn(park_put_buf, &w, (const char *)again, again_len);
        park_render_compare(&w, p, end, &c->replies_identical, &c->replies_differ);
        JS_FreeValue(ctx, reply);
        free(again);
        free(bytes);
        free(w.b);
    }
    for (int i = 0; i < 6; i++) free(str[i]);
    free(askers);
    free(grants);
}

/* An 'x' record (park_rec_decision): read with CHECK against the chain the flow's own record stood it on, rebuilt
   through decide_blob_at, read back and written again, then compared and released. */
static void park_decision_read(const char *p, const char *end, const Flow *fl, ParkMember *m, ColdResumed *c)
{
    const char *q = p + 1, *t;
    int cur, mints, n, got_cur, got_mints, got_n;
    uint64_t h = 0, got_h;
    long entries, bytes;
    int *owed;
    const int *got_owed;
    void *blob;
    char *again;

    decide_blob_stats(fl->dec_blob, &entries, &bytes);
    cur = (int)park_field_i64(&q, end, 0, entries);
    q = park_comma(q);
    for (t = q; t < end && t - q < 16; t++) {
        int v = park_hexval(*t);

        CHECK(v >= 0, "cold: an 'x' record's mint history is not lower-case hex");
        h = h << 4 | (uint64_t)v;
    }
    CHECK(t - q == 16, "cold: an 'x' record's mint history is not sixteen hex digits");
    q = t;
    mints = (int)park_next_i64(&q, end, 0, INT32_MAX);
    n = (int)park_next_i64(&q, end, 0, cur);
    owed = calloc((size_t)n + 1, sizeof *owed);
    CHECK(owed != NULL, "cold: OOM reading a member's decision state");
    for (int i = 0; i < n; i++) owed[i] = (int)park_next_i64(&q, end, i ? owed[i - 1] + 1 : 0, cur - 1);
    CHECK(q == end, "cold: an 'x' record holds more than its count states");
    blob = decide_blob_at((void *)decide_blob_seg(fl->dec_blob), cur, h, mints, owed, n);
    decide_blob_state(blob, &got_cur, &got_h, &got_mints, &got_owed, &got_n);
    again = malloc(park_decision_cap(got_n));
    CHECK(again != NULL, "cold: OOM writing a member's decision state again");
    park_decision_text(got_cur, got_h, got_mints, got_owed, got_n, again, park_decision_cap(got_n));
    if (strlen(again) == (size_t)(end - p) && !memcmp(again, p, strlen(again))) {
        c->decisions_identical++;
        m->dec_blob = blob;
    } else {
        c->decisions_differ++;
        m->unread++;
        decide_blob_free(blob);
    }
    c->decisions++;
    free(again);
    free(owed);
}

/* The DOM blocks the 'N' records rebuilt (dom_cow_cross_read), by document ordinal: a frozen one in `seg`, holding
   one reference released with the table, and a member's head held for the next flow record. `structure` says a
   block read back as written. */
typedef struct {
    void **seg;
    bool *structure;
    long n, cap;
    ParkPtrMap ids;   /* a frozen block's ordinal + 1 */
    void *head, *head_base;
    int head_n;
    long head_id;
    bool has_head;
} ParkDomIn;
static lxb_dom_node_t *park_dom_node(uint64_t name, void *opaque)
{
    (void)opaque;
    CHECK(name <= UINT32_MAX, "cold: a DOM block names a node past every name the seal gives");
    return dom_seal_node((uint32_t)name);
}
static void park_dom_built(lxb_dom_node_t *n, void *opaque)
{
    (void)opaque;
    (void)dom_seal_born(n);
}
/* The write again of a read block: each node it describes is one the read built, in the read's order. */
typedef struct { uint32_t next; bool same; } ParkDomAgain;
static void park_dom_born_again(const lxb_dom_node_t *n, void *opaque)
{
    ParkDomAgain *a = opaque;

    if (dom_seal_name(n) != DOM_SEAL_BORN + ++a->next) a->same = false;
}
static void park_dom_gap_again(const char *kind, void *opaque)
{
    (void)kind;
    ((ParkDomAgain *)opaque)->same = false;
}
static void park_dom_read(const char *p, const char *end, ParkDomIn *di, ColdResumed *c)
{
    const char *q = p + 1;
    long id = (long)park_field_i64(&q, end, 0, INT32_MAX), frozen, base = -1;
    const DomCowCross rx = { .name = park_dom_name, .node = park_dom_node, .built = park_dom_built,
                             .timeline_handle = park_timeline_handle };
    ParkDomAgain a;
    uint8_t *bytes, *again;
    size_t len, again_len = 0;
    void *blk;
    int n = 0;

    CHECK(id == di->n, "cold: an 'N' record's ordinal is not the next block's — the park numbers them in written order");
    q = park_comma(q);
    frozen = (long)park_field_i64(&q, end, 0, 1);
    q = park_comma(q);
    if (q < end && *q == '-') q++;
    else base = (long)park_field_i64(&q, end, 0, id - 1);
    q = park_comma(q);
    if (di->n == di->cap) {
        di->cap = di->cap ? di->cap * 2 : 64;
        di->seg = realloc(di->seg, sizeof *di->seg * (size_t)di->cap);
        di->structure = realloc(di->structure, sizeof *di->structure * (size_t)di->cap);
        CHECK(di->seg && di->structure, "cold: OOM holding the rebuilt DOM blocks");
    }
    di->seg[di->n] = NULL;
    di->structure[di->n] = false;
    di->n++;
    c->dom_blocks++;
    if (!c->same_build) { c->dom_blocks_skipped++; return; }
    CHECK(base < 0 || di->seg[base] != NULL, "cold: an 'N' record stands on a block that is no frozen segment");
    bytes = (uint8_t *)park_unhex(q, end);
    len = (size_t)(end - q) / 2;
    a = (ParkDomAgain){ dom_seal_born_count(), true };
    blk = dom_cow_cross_read(bytes, len, frozen, base >= 0 ? di->seg[base] : NULL, &rx, &n);
    {
        const DomCowCross wx = { .name = park_dom_name, .born = park_dom_born_again, .gap = park_dom_gap_again,
                                 .timeline_name = park_resumed_timeline_name, .opaque = &a };

        again = dom_cow_cross_write(frozen ? blk : NULL, frozen ? NULL : blk, n, &wx, &again_len);
    }
    di->structure[id] = a.same && a.next == dom_seal_born_count() && again && again_len == len &&
                        !memcmp(again, bytes, len);
    if (di->structure[id]) c->dom_blocks_identical++;
    else c->dom_blocks_differ++;
    free(again);
    free(bytes);
    if (frozen) {
        di->seg[id] = blk;
        park_map_put(&di->ids, blk, (uint32_t)id + 1);
        return;
    }
    CHECK(!di->has_head, "cold: a member's DOM head is followed by another before its flow record");
    di->head = blk;
    di->head_n = n;
    di->head_base = base >= 0 ? di->seg[base] : NULL;
    di->head_id = id;
    di->has_head = true;
}
/* The head an 'N' record held, handed to the member its flow record made; a member whose head or chain did not read
   back whole holds a record this resume did not rebuild as written. */
static void park_dom_take(ParkDomIn *di, ParkMember *m)
{
    if (!di->has_head) return;
    m->dom_head = di->head;
    m->dom_n = di->head_n;
    m->dom_base = di->head_base;
    di->has_head = false;
    di->head = di->head_base = NULL;
    di->head_n = 0;
    if (!di->structure[di->head_id]) { m->unread++; return; }
    for (const void *s = m->dom_base; s; s = dom_cow_seg_below(s)) {
        uint32_t id = park_map_get(&di->ids, s);

        CHECK(id != 0, "cold: a member's DOM chain holds a segment no 'N' record built");
        if (!di->structure[id - 1]) { m->unread++; return; }
    }
}
static void park_dom_in_free(ParkDomIn *di)
{
    CHECK(!di->has_head, "cold: a park document ends with a member's DOM head and no flow record");
    for (long i = di->n; i-- > 0;)
        if (di->seg[i]) dom_base_release(di->seg[i]);
    free(di->seg);
    free(di->structure);
    park_map_free(&di->ids);
    memset(di, 0, sizeof *di);
}

/* The one place a resumed member's restore or replay is decided, from its gap set (`gaps` -1 for a member that
   never ran): a member this build wrote with no gap is restored from its records; one with a gap, one that never
   ran and one another build wrote replay their recipes. */
static bool park_member_restores(const ColdResumed *c, int gaps) { return c->same_build && gaps == 0; }
/* An 'i' record (park_rec_gaps), read with CHECK, rendered again and compared; answers the gap count, -1 for a
   member that never ran. */
static int park_gaps_read(const char *p, const char *end, ColdResumed *c)
{
    const char *q = p + 1;
    int n = -1;
    char **kinds;
    ParkBuf w = { 0 };

    if (q < end && *q == '-') q++;
    else n = (int)park_field_i64(&q, end, 0, end - p);
    kinds = calloc((size_t)(n > 0 ? n : 1), sizeof *kinds);
    CHECK(kinds != NULL, "cold: OOM reading a member's gap set");
    for (int i = 0; i < n; i++) kinds[i] = park_next_text(&q, end, false);
    CHECK(q == end, "cold: an 'i' record holds more than its count states");
    park_gaps_render(park_put_buf, &w, n, kinds);
    park_render_compare(&w, p, end, &c->gapsets_identical, &c->gapsets_differ);
    c->gapsets++;
    if (n < 0) c->members_unstarted++;
    else if (n > 0) c->members_gapped++;
    if (park_member_restores(c, n)) c->restores_owed++;
    for (int i = 0; i < n; i++) free(kinds[i]);
    free(kinds);
    free(w.b);
    return n;
}

/* The gap set read before a member's flow record, consumed by that record: whether the member restores. */
#define PARK_GAPS_NONE INT_MIN
static bool park_gaps_take(int *gaps, const ColdResumed *c)
{
    bool restores;

    CHECK(*gaps != PARK_GAPS_NONE, "cold: a member's flow record follows no gap set");
    restores = park_member_restores(c, *gaps);
    *gaps = PARK_GAPS_NONE;
    return restores;
}

/* A 'u' record's scalars, as park_rec_scalars wrote them, assigned to `f`. */
static void park_scalars_put(Flow *f, const int64_t *v)
{
    int i = 0;

#define PARK_SCALAR_PUT(type, name, lo, hi) f->name = (type)v[i++];
    flow_dispatch_due_set(f, 0);
    FLOW_RECORD_SCALARS(PARK_SCALAR_PUT)
    if (f->dispatch_due) { f->dispatch_due = 0; flow_dispatch_due_set(f, 1); }   /* counted where it is set */
#undef PARK_SCALAR_PUT
}

/* A member park_member_restores restores, at its record's end: its register installed now, renamed into this
   session's reply records once (`renamed`: a park a register shares with another member's), and every other part
   kept on its stub (Flow::restore), installed when a pick reaches it (cold_restore_install). A record outstanding
   at the park is tracked again here, not at the pick, so the zone's answer to it lands whenever it comes: asked of
   the zone when the zone was never shown it (standing 1 or 2), and awaited from the zone's send when it was in
   flight (3), so a request sent before the park is never sent again. The work sequence moves past every stamp
   the records hold before any flow of this session mints one. Its decision state and what the order ranks it by
   are installed now too, so the stub stands where its path did; a member host-owed at its park rests so here. */
static void park_member_keep(JSContext *ctx, ParkMember *m, const ParkReplies *pr, ParkPtrMap *renamed,
                             ColdResumed *c)
{
    Flow *f = m->f;
    ParkMember *keep;
    uint64_t stamp = 0;
    bool owed;
    int paint;

    CHECK(m->unread == 0, "cold: a member with no gap holds a record this resume did not rebuild as it was written");
    CHECK(m->dec_blob != NULL, "cold: a started member's records hold no decision state");
    DCHECK(f->started && f->dyn_n == 0 && JS_IsUndefined(f->pending) && f->delta == NULL && flow_paid_n(f) == 0 &&
               f->pin_blob == NULL && JS_IsUndefined(f->fn) && f->orphan == (f->orphan_chain_n > 0) &&
               f->cand_src == NULL && f->n_agents == 1 && !f->resume_armed && f->restore == NULL && f->dom == NULL &&
               f->dom_base == NULL,
           "a member was restored that its seed, a candidate or another arm already wrote, or a drive mark its 'o' "
           "records did not lay");
    CHECK(JS_IsUndefined(m->reg) == (m->standing == NULL),
          "cold: a member's head and its register's standing disagree on whether it holds a register");
    if (!JS_IsUndefined(m->reg)) {
        for (int k = 0, n = pending_count(m->reg); k < n; k++) {
            JSValue e = pending_entry(m->reg, k);
            uint64_t id = (uint64_t)pending_get_int(e, PEND_REPLY_ID), seq = (uint64_t)pending_get_int(e, PEND_WORK_SEQ);

            if (id && !park_map_get(renamed, JS_VALUE_GET_PTR(e))) {
                pending_set_int(e, PEND_REPLY_ID, (int64_t)park_reply_id(pr, id));
                park_map_put(renamed, JS_VALUE_GET_PTR(e), 1);
            }
            if (seq > stamp) stamp = seq;
            JS_FreeValue(ctx, e);
        }
        f->pending = m->reg;
        m->reg = JS_UNDEFINED;
        pending_restore_crossed(f->pending, m->standing, m->standing_n);
        for (int k = 0; k < m->standing_n; k++) {
            JSValue e = pending_entry(f->pending, k);

            const bool tracked = m->standing[k] && !pending_get_int(e, PEND_HAVE_VALUE) && !pending_entry_declined(e);

            c->restored_tracked += tracked && m->standing[k] < 3;
            c->restored_awaited += tracked && m->standing[k] == 3;
            JS_FreeValue(ctx, e);
        }
    }
    /* What the order ranks it by is installed now, so the pick reads the member's own rank: its scalars (the
       forced-path marks the observed class reads among them) and its priced decisions. */
    paint = f->paint_owed;
    park_scalars_put(f, m->scalars);
    CHECK(f->cur_agent < f->n_agents, "cold: a 'u' record selects an agent its member does not run");
    /* A drive's claim and call are its scalars, and its locator names the last member whose call it built. */
    CHECK(f->orphan ? f->orphan_claim_at <= f->orphan_chain_n &&
                          f->orphan_want == (f->orphan_claim_at < f->orphan_chain_n) &&
                          (!f->dispatch_due || (f->orphan_claim_at == f->orphan_chain_n && !f->orphan_seated))
                    : !f->orphan_claim_at && !f->orphan_want && !f->orphan_seated && !f->dispatch_due,
          "cold: a 'u' record's drive claim disagrees with its member's chain of 'o' records");
    f->orphan_hash = f->orphan_claim_at ? f->orphan_chain[f->orphan_claim_at - 1] : 0;
    owed = f->owed != 0;
    f->owed = 0;
    if (paint) f->paint_owed = 1;   /* the newborn's mark flow_new laid when the host asks every world */
    if (f->unit_seq > stamp) stamp = f->unit_seq;
    {
        const uint64_t job_seq = flow_jobs_parked_check(ctx, m->jobs);   /* its queued jobs' arrival stamps */

        if (job_seq > stamp) stamp = job_seq;
    }
    if (m->ns + m->ne) flow_priced_restore(f, m->ns, m->sl, m->sn, m->ne, m->el, m->en);
    if (f->orphan || f->row) flow_orphan_seen_restored(f);   /* its class is keyed by its drive count, once it is not owed */
    flow_observed_class_moved(f);
    for (int k = 0; m->row_body && k < m->rows.n; k++) {
        if (m->rows.row[k].id > stamp) stamp = m->rows.row[k].id;
        if (m->rows.row[k].run > stamp) stamp = m->rows.row[k].run;
        dyn_body_ref(m->row_body[k]);
    }
    for (int k = 0; k < m->nested_n; k++) dyn_body_ref(m->nested[k]);
    flow_work_seq_past(stamp);
    /* Its stub stands on its parked decision state, as a written stub does, rather than on its chain's start. */
    decide_blob_free(f->dec_blob);
    f->dec_blob = m->dec_blob;
    m->dec_blob = NULL;
    for (int k = 0; k < m->src_nc; k++) source_cut_hold(m->src_cut[k]);
    if (m->head) cow_delta_pin(m->head, 1);   /* held in memory, so no chain spill moves what it stands on */
    m->kept = true;
    keep = malloc(sizeof *keep);
    CHECK(keep != NULL, "cold: OOM keeping a restoring member's records on its stub");
    *keep = *m;
    memset(m, 0, sizeof *m);
    m->reg = m->fn = m->claim_fn = m->jobs = m->held = JS_UNDEFINED;
    f->restore = keep;
    flow_restore_stub(f);
    if (owed) flow_set_host_owed(f);
}

/* The reply trail `m`'s 'T' record read (park_trail_read), given to its flow `f`, which holds none: the record of
   the replies its path took, which its replay's parks are answered from (engine.c's reply_trail_recorded). */
static void park_trail_install(Flow *f, ParkMember *m)
{
    DCHECK(f == m->f && f->trail == NULL && f->trail_seen == 0,
           "a resumed member's flow already holds a reply trail, or the trail is another member's");
    f->trail = m->trail;
    m->trail = NULL;
    f->trail_seen = m->trail_seen;
}

/* A restoring member's kept records installed on its flow, which then stands where its parked path stood with its
   parked counters, armed as restored (flow_resume_arm). A part no record holds is asserted absent, so the member
   holds nothing its records did not state. Its register, scalars and priced decisions are the ones
   park_member_keep installed. */
static void park_member_install(JSContext *ctx, ParkMember *m, ColdResumed *c)
{
    Flow *f = m->f;

    DCHECK(f->started && f->dyn_n == 0 && f->nested_n == 0 && f->delta == NULL && f->pin_blob == NULL &&
               flow_paid_n(f) == 0 &&
               JS_IsUndefined(f->fn) && JS_IsUndefined(f->orphan_claim_fn) && JS_IsUndefined(f->orphan_held) &&
               f->cand_src == NULL &&
               f->n_agents == 1 && !f->resume_armed && JS_IsUndefined(m->reg) && m->dec_blob == NULL,
           "a restoring member was installed that its seed, a drive, a candidate or another arm already wrote");
    /* The drive's function is the body of the last call it built, so it is held exactly when one was built. */
    DCHECK(JS_IsUndefined(m->fn) == (f->orphan_claim_at == 0) &&
               (JS_IsUndefined(m->fn) || engine_drive_named(ctx, m->fn, f->orphan_hash)) &&
               (JS_IsUndefined(m->claim_fn) || (f->orphan_want && engine_drive_named(ctx, m->claim_fn,
                                                                          f->orphan_chain[f->orphan_claim_at]))),
           "a restored drive's head holds a function its claim did not build, or a handed body its chain does not "
           "wait for");
    f->fn = m->fn;
    f->orphan_claim_fn = m->claim_fn;
    f->orphan_held = m->held;
    if (!JS_IsUndefined(m->jobs)) flow_jobs_restore(f, m->jobs);
    m->fn = m->claim_fn = m->jobs = m->held = JS_UNDEFINED;
    f->pin_blob = m->pin_blob ? m->pin_blob : concolic_pins_blob_empty();
    m->pin_blob = NULL;
    if (m->head) {
        cow_delta_pin(m->head, -1);
        flow_delta_attach(f, m->head);   /* a live member's chain is pinned, as every attach pins it */
    }
    m->head = NULL;
    DCHECK(f->dom == NULL && f->dom_n == 0 && f->dom_base == NULL, "a restored member's flow already holds a DOM delta");
    f->dom = m->dom_head;
    f->dom_n = f->dom_cap = m->dom_n;
    f->dom_base = m->dom_base;
    m->dom_head = m->dom_base = NULL;
    m->dom_n = 0;
    if (m->row_body) {
        const int n = m->rows.n;

        DCHECK(f->dyn == NULL && f->dyn_share == NULL, "a rebuilt member already holds program rows");
        f->dyn = reclaim_malloc((size_t)n * sizeof *f->dyn);
        f->dyn_cand = reclaim_malloc((size_t)n);
        f->dyn_type = reclaim_malloc((size_t)n);
        f->dyn_url = reclaim_malloc((size_t)n * sizeof *f->dyn_url);
        f->dyn_el = reclaim_malloc((size_t)n * sizeof *f->dyn_el);
        f->dyn_doc = reclaim_malloc((size_t)n * sizeof *f->dyn_doc);
        f->dyn_realm = reclaim_malloc((size_t)n * sizeof *f->dyn_realm);
        f->dyn_id = reclaim_malloc((size_t)n * sizeof *f->dyn_id);
        f->dyn_run = reclaim_malloc((size_t)n * sizeof *f->dyn_run);
        f->dyn_token = reclaim_malloc((size_t)n * sizeof *f->dyn_token);
        CHECK(f->dyn && f->dyn_cand && f->dyn_type && f->dyn_url && f->dyn_el && f->dyn_doc &&
                  f->dyn_realm && f->dyn_id && f->dyn_run && f->dyn_token,
              "cold: OOM restoring a member's program rows");
        for (int k = 0; k < n; k++) {
            const ParkRow *r = &m->rows.row[k];

            f->dyn[k] = dyn_body_ref(m->row_body[k]);
            f->dyn_cand[k] = (unsigned char)r->cand;
            f->dyn_type[k] = (unsigned char)r->type;
            f->dyn_url[k] = m->row_url[k];
            m->row_url[k] = NULL;
            f->dyn_el[k] = m->row_el[k];
            f->dyn_doc[k] = m->row_doc[k];
            f->dyn_realm[k] = m->row_realm[k];
            f->dyn_id[k] = r->id;
            f->dyn_run[k] = r->run;
            f->dyn_token[k] = NULL;
        }
        f->dyn_n = f->dyn_cap = n;
        f->script_i = m->rows.script_i;
        f->last_compiled = m->rows.last_compiled;
        f->spin_row = m->rows.spin_row;
    }
    for (int k = 0; k < m->nested_n; k++) flow_hold_nested_body(f, m->nested[k]);
    for (int k = 0; k < m->paid_n; k++)
        flow_paid_put(f, (FlowPaidKind)m->paid_kind[k], m->paid_key[k], m->paid_len[k], m->paid_amount[k]);
    park_trail_install(f, m);
    if (m->sources)
        source_cut_restore(f, m->src_read, m->src_nr, m->src_cut, m->src_nc, m->src_due, m->src_nd,
                           m->src_log, m->src_nl, m->hold_on, m->hold_end, m->src_log + m->src_nl, m->src_nh);
    flow_resume_arm(f, &m->pc, true);
    f->pc = m->pc;
    flow_sheets_state_own(f);
    engine_rows_restored(f);
    if (f->orphan) engine_drive_restored(f);
    c->restored++;
    c->restored_parks += f->park_slots;
    park_member_free(ctx, m);
}

void cold_restore_install(JSContext *ctx, Flow *f)
{
    ParkMember *m = f->restore;

    DCHECK(m != NULL && m->f == f && m->kept && m->restores, "a member with no kept records was installed");
    flow_restore_stub_begin(f);
    f->restore = NULL;
    park_member_install(ctx, m, &g_resumed);
    flow_restore_stub_end(f);
    free(m);
}

void cold_restore_release(JSContext *ctx, Flow *f)
{
    ParkMember *m = f->restore;

    DCHECK(m != NULL && m->f == f && m->kept, "a member's kept records were released that it does not hold");
    f->restore = NULL;
    park_member_free(ctx, m);
    free(m);
}

/* A member's flow record has made its flow, `started` on its recorded chain. A restoring member becomes its stub at
   the member's end (park_member_keep); a replaying member is an unwritten stub (flow_resume_stub) until a pick
   rebuilds and seeds it, so the value order decides when its replay starts and its seed reads only what every seed
   reads. */
static void park_member_enter(Flow *fl, bool restores)
{
    DCHECK(fl != NULL && fl->started && fl->dec_blob != NULL && fl->pin_blob == NULL,
           "a member entered the frontier without its recorded chain, or already holding a path constraint");
    if (!restores) flow_resume_stub(fl);
}

/* The end of a member's records, at the next member's flow record or the document's end: a member that restores is
   kept on its stub, and what a replaying member's records rebuilt is released. */
static void park_member_end(JSContext *ctx, ParkMember *m, const ParkReplies *pr, ParkPtrMap *renamed,
                            ColdResumed *c)
{
    if (!m->f) return;
    if (m->restores) park_member_keep(ctx, m, pr, renamed, c);
    else {
        /* A replaying member re-derives its read sources and cuts by running, but not the messages a peer sent it:
           its history's delivery log and hold go onto the stub, whose rebuild queues them again
           (engine.c's engine_sale_rebuild). */
        if (m->sources)
            source_cut_restore(m->f, NULL, 0, NULL, 0, NULL, 0, m->src_log, m->src_nl, m->hold_on, m->hold_end,
                               m->src_log + m->src_nl, m->src_nh);
        /* …and the replies its path took, which its replay is answered from where its recording took them, as a
           sale's rebuild keeps its member's trail (flow_rebuild_begin). Under another build no 'R' record rebuilt
           the records its rows name, and the replay's parks are asked by the request's identity. */
        if (c->same_build) park_trail_install(m->f, m);
        park_member_free(ctx, m);
    }
}

/* The re-fires the document's 'F' records stated, by recipe digest and marker, each with the Flow.cand_refire a
   'c' record naming it takes: 0 for one solve_refire_resumed refused. */
typedef struct { char digest[65], marker[SOLVE_WITNESS_MARKER_DIGITS + 1]; int refire; } ParkRefire;
typedef struct { ParkRefire *r; int n; } ParkRefires;

/* An 'F' record (park_rec_refire): its re-fire queued again, or found queued, or refused. */
static void park_refire_read(const char *p, const char *end, ParkRefires *in, ColdResumed *c)
{
    const char *q = p + 1, *comma = q + SOLVE_WITNESS_MARKER_DIGITS, *why;
    ParkRefire *e;
    char *text;
    size_t len;

    CHECK(end - q > SOLVE_WITNESS_MARKER_DIGITS + 1 && *comma == ',' && *q >= '1' && *q <= '9',
          "cold: an 'F' record does not begin with a re-fire marker and a comma");
    for (const char *d = q; d < comma; d++) CHECK(*d >= '0' && *d <= '9', "cold: an 'F' record's marker is not decimal");
    in->r = realloc(in->r, (size_t)(in->n + 1) * sizeof *in->r);
    CHECK(in->r != NULL, "cold: OOM reading a park document's re-fires");
    e = &in->r[in->n++];
    memcpy(e->marker, q, SOLVE_WITNESS_MARKER_DIGITS);
    e->marker[SOLVE_WITNESS_MARKER_DIGITS] = 0;
    CHECK(end - comma > 3 && (comma[1] == '0' || comma[1] == '1') && comma[2] == ',',
          "cold: an 'F' record does not say whether it leaves an act out");
    text = park_unhex(comma + 3, end);
    len = (size_t)(end - comma - 3) / 2;
    recipe_digest_hex(text, len, e->digest);
    e->refire = solve_refire_resumed(text, len, e->marker, comma[1] == '1', &why);
    free(text);
    c->refires++;
    if (!e->refire) c->refires_refused++;
}

/* The re-fire a 'c' record's field names (`digest` and `marker`), as an 'F' record before it stated it. */
static int park_refire_named(const ParkRefires *in, const char *digest, const char *marker)
{
    for (int i = 0; i < in->n; i++)
        if (!strcmp(in->r[i].digest, digest) && !strcmp(in->r[i].marker, marker)) return in->r[i].refire;
    CHECK_FAIL("cold: a 'c' record names a re-fire no 'F' record before it states");
}

/* The records of one park document after its generation record, rebuilt as flows appended to the frontier and
   counted into `c`; answers how many it landed. The namespace they resume into is already installed: cold_resume
   installs a session's from the document's first record before it hands the rest over. */
static long park_rebuild(JSContext *ctx, const char *p, ColdResumed *c)
{
    void **seg = NULL;
    long seg_n = 0, seg_cap = 0, flows = 0, k;
    const int before = flow_count();
    /* HOW MANY RECORDS THIS PASS CONSUMED — the read side's half of park_doc_agrees, counted at the loop head
       so it cannot disagree with the records the way a per-arm sum can. It is the merge's own total exactly as
       `flows` is, and it is what the identity at the bottom is asserted against. */
    long recs = 0;
    /* THE FLOW AN 'm' RECORD BELONGS TO — the one this pass last rebuilt, which is the binding the writer
       states by writing a flow's deliveries immediately after it. NULL until the first 'f' or 'c', so an 'm'
       that arrives before one is refused rather than attached to whatever came next. */
    Flow *last_flow = NULL;
    /* The flows the 'o' records made drives of: each chain counts once, however many members it has. */
    long drives = 0;
    /* The born objects the 'b' records rebuilt, by document ordinal, for the records after them. */
    ParkBorn born = { 0 };
    /* The programs the 'j' records parsed again, by document ordinal, which name the bodies those records reach. */
    ParkPrograms programs = { 0 };
    /* The path constraint segments the 'q' records rebuilt. */
    ParkPinSegs pins = { 0 };
    ParkHeapSegs heap_segs = { 0 };
    /* The program bodies the 'y' records rebuilt and the cuts the 'z' records read, by document ordinal. */
    ParkRowsIn rows_in = { 0 };
    ParkReplies replies = { 0 };
    ParkTrailsIn trails = { 0 };
    /* The member whose records are being read, from its flow record to the next member's, and the parks the
       restored registers have renamed into this session's reply records. */
    ParkMember m = { .reg = JS_UNDEFINED, .fn = JS_UNDEFINED, .claim_fn = JS_UNDEFINED, .jobs = JS_UNDEFINED,
                     .held = JS_UNDEFINED };
    ParkPtrMap renamed = { 0 };
    /* The parked worlds the 'W' records named, and the next member's own parked world and gap set, read before its
       flow record. */
    ParkWorldsIn worlds = { 0 };
    WorldId world_next = WORLD_NONE;
    int gaps_next = PARK_GAPS_NONE;
    /* The DOM blocks the 'N' records rebuilt, whose nodes take the born names from the first (dom_seal.h). */
    ParkDomIn dom_in = { 0 };
    const uint32_t dom_born_at = dom_seal_born_count();
    /* The re-fires the 'F' records stated, which the 'c' records after them name. */
    ParkRefires refires = { 0 };
    ParkActsIn acts_in = { 0 };

    /* THIS IS AN APPEND, NOT A SEED, and the two used to be one act. It asserted the frontier was EMPTY and
       assigned its park-local ordinals into it as though the document were the whole of what exists — which is
       true of the session-start rebuild and false by construction of the thing this tier is for: a PARTIAL
       self-park writes the lowest-value TAIL, which belongs beside every flow NOT paged out; its one caller is
       engine_sched_begin, so the tail returns at the next session (engine_sale_release states that residual).
       THE SEEDING CLAIM DID NOT DISAPPEAR, IT MOVED TO THE PLACE THAT MAKES IT. "The boot flow and the residue
       are alternatives" is a statement about STARTING a session, so engine_sched_begin asserts the frontier is
       empty and then chooses one of the two; a rebuild has no business asserting anything about flows it did
       not create.
       NOTHING LIVE IS RENUMBERED, and the reason is structural rather than checked: the ordinals in the
       document name segments in a table THIS CALL builds (`seg` below), every entry of which decide_seg_new
       has just allocated. There is no lookup by pointer anywhere in the rebuild, so no live flow's segment can
       be reached by an ordinal, and no live flow is read or written at all. What IS checked is the frontier's
       shape either side of the merge: every rebuilt flow lands at the end, and the count grows by exactly the
       number rebuilt. */

    DCHECK(g_park_programs == NULL && g_park_worlds_in == NULL, "a park document was rebuilt inside another one's rebuild");
    DCHECK(dom_born_at == 0, "a park document was rebuilt while this session's own document names nodes — the "
                             "records name theirs from the first born name");
    g_park_programs = &programs;
    g_park_born_read = &born;
    g_park_worlds_in = &worlds;
    while (*p) {
        const char *end = strchr(p, ';');
        const char *q;
        char *ep;
        char kind = *p;

        if (!end) end = p + strlen(p);
        q = p + 1;
        recs++;
        if (kind == 'g') {
            DFAIL("a park document names a second generation record, or the records an in-session rebuild reads "
                  "carry one — cold_resume installs a session's namespace from its document's first record before it "
                  "hands the rest over, so another would rebuild flows into a namespace no live peer agrees on");
        } else if (kind == 'w') {
            /* A PEER'S TIMELINE, RE-MATERIALIZED FROM THE ONE THING ABOUT IT THAT HAS AN IDENTITY OUTSIDE THE
               SESSION THAT HELD IT. The vector is handed straight back to world_segment, which is the same
               call the first arrival made: it forks the nearest ancestor this instance already holds and
               starts from the baseline when it holds none — so a document's records rebuild in one forward
               pass, in the order they were materialized, with nothing to patch up.
               IT IS NOT A FLOW and is deliberately outside `flows`: no member of the frontier is added, no
               ordinal is assigned, and the merge's shape asserts below are about members. A residue of nothing
               but 'w' records is refused by those asserts exactly as it should be — an instance that held
               peers' segments and no flows of its own has nothing to resume. */
            WorldId w;
            const WorldId *anc;
            const int64_t *at;
            int n_anc;
            char *vec = park_unhex(q, end);

            n_anc = world_parse(vec, &w, &anc, &at);
            world_segment(ctx, w, anc, at, n_anc);
            free(vec);
            c->worlds++;
        } else if (kind == 's') {
            long id, bid;
            signed char *arms;
            uint32_t *keys, *roots;
            int n, span;

            id = park_ordinal(q, &ep); q = ep;
            q = park_comma(q);
            bid = park_ordinal(q, &ep); q = ep;
            q = park_comma(q);
            span = (int)(end - q);
            n = span / PARK_DEC_SLOT_CHARS;     /* an arm char + two eight-hex-digit columns per slot — see the writer */
            DCHECK(id == seg_n,
                   "a park document names its segments out of order — the ordinals are dense and ascending in "
                   "emission order, and a gap means a segment nothing wrote is about to be stood on");
            /* THE BASE IS BOUNDED AGAINST THE TABLE AND NOT AGAINST `id`, which is the same statement made
               where it can be checked in every build. `bid < id` said the ordering — a base is written before
               every user of it — and it said it against a number the assert above is what makes equal to
               `seg_n`, so in a release build, where that assert is gone, it bounded a subscript by another
               unchecked field. `bid < seg_n` is the ordering AND the subscript's upper end, and the pair with
               `id == seg_n` gives back exactly what was there. See park_ordinal for why this end is a `CHECK`
               and for the lower end it is one half of. */
            CHECK(bid < seg_n,
                  "engine: a decision segment stands on one that has not been read yet — a base is written "
                  "before every user of it, so this document was not written by this engine's park. The "
                  "ordinal is a subscript into the rebuild's segment table on the line below, in every build, "
                  "and on wasm an out-of-range load returns a value rather than trapping: the segment would be "
                  "built over whatever that address held and every flow standing above it would replay arms "
                  "read out of it");
            /* The width is asked before the count: the generation record's slot width admitted this document
               (park_doc_spelling_current), so a field that does not divide is one this build's writer did not
               write. */
            DCHECK(span % PARK_DEC_SLOT_CHARS == 0,
                   "a park document's decision segment is not a whole number of slots — its generation record "
                   "states this build's slot width, and each slot is an arm character and two eight-hex-digit "
                   "columns, so the record and its segments came from different writers");
            DCHECK(n > 0,
                   "a park document holds a decision segment with no arms — the chain never freezes an empty "
                   "head, so every flow standing on this one would replay its path one decision short");
            arms = reclaim_malloc((size_t)n);
            CHECK(arms, "the cold tier could not rebuild a parked decision segment's arms");
            keys = reclaim_malloc((size_t)n * sizeof *keys);
            CHECK(keys, "the cold tier could not rebuild the questions a parked decision segment's arms answer");
            roots = reclaim_malloc((size_t)n * sizeof *roots);
            CHECK(roots, "the cold tier could not rebuild whose values a parked decision segment's questions were over");
            for (k = 0; k < n; k++) {
                const char *slot = q + (size_t)k * PARK_DEC_SLOT_CHARS;
                uint32_t kh = 0, rh = 0;
                int d;
                DCHECK(slot[0] == '0' || slot[0] == '1',
                       "a park document holds something that is not an arm — a decision is 0 or 1, and "
                       "anything else resumes a flow onto a path it never took");
                arms[k] = (signed char)(slot[0] - '0');
                for (d = 1; d <= 8; d++) {
                    int hv = park_hexval(slot[d]);
                    DCHECK(hv >= 0,
                           "a park document holds a decision slot whose question is not lower-case hex — this "
                           "file wrote it and nothing else may, so the document did not come from this "
                           "engine's park and the arm beside it names a path this engine cannot verify");
                    kh = (kh << 4) | (uint32_t)hv;
                }
                for (d = 9; d < PARK_DEC_SLOT_CHARS; d++) {
                    int hv = park_hexval(slot[d]);
                    DCHECK(hv >= 0, "a park document holds a decision slot whose root signature is not lower-case "
                                    "hex — this file wrote it and nothing else may");
                    rh = (rh << 4) | (uint32_t)hv;
                }
                keys[k] = kh;
                roots[k] = rh;
            }
            if (seg_n >= seg_cap) {
                seg_cap = seg_cap ? seg_cap * 2 : 64;
                seg = realloc(seg, (size_t)seg_cap * sizeof *seg);
                CHECK(seg, "the cold tier could not grow its rebuilt-segment table");
            }
            seg[seg_n++] = decide_seg_new(bid >= 0 ? seg[bid] : NULL, arms, keys, roots, n);
            free(arms);
            free(keys);
            free(roots);
        } else if (kind == 'f') {
            long sid;
            double val;
            Flow *fl;
            bool restores;

            sid = park_ordinal(q, &ep); q = ep;
            q = park_comma(q);
            val = park_reward(q, &ep); q = ep;
            /* `CHECK` FOR THE SUBSCRIPT BELOW, which is compiled into every build — see park_ordinal, whose
               lower end this is the other half of. The message keeps what the DCHECK said, because that is
               still what a break MEANS; what changed is the build it is stated in. */
            CHECK(sid < seg_n,
                  "engine: a parked flow stands on a decision segment this document never wrote — it would "
                  "resume from the baseline instead of from its own path, and the ordinal is a subscript into "
                  "the rebuild's segment table on the line below in every build. On wasm an out-of-range load "
                  "returns a value rather than trapping, so decide_blob_new would take a chain reference "
                  "through an address no segment of this document occupies");
            /* A RESUMED FLOW IS NOT A THIRD KIND OF FLOW. It is `started` — it stands on a recorded chain, so
               the scheduler RESUMES it — with no frame and cursor 0, which is what makes the resume a REPLAY:
               it re-runs the document from its first script, consumes one recorded arm at each branch it
               re-reaches, and forks like any other flow the moment the recipe runs out. Its constraint is
               empty because it re-derives every pin and every decided predicate from the gates it replays.
               A replaying member's world is a root, and what makes that sound is the generation rather than an
               absence of peers: the 'g' record above installed a namespace strictly beyond the ended session's,
               so the root is a world no peer can be holding, and its segment is materialized from that peer's
               baseline, which is the truth about a flow re-running the document from its first script. A
               restored member's world is a child of its parked world, minted again in this namespace from its
               'W' record, since it continues the timeline its records rebuilt; that world was never sent, so
               no peer holds a segment for it either. */
            restores = park_gaps_take(&gaps_next, c);
            CHECK(!restores || !world_is_none(world_next), "cold: a member that restores names no world chain");
            park_member_end(ctx, &m, &replies, &renamed, c);
            fl = park_flow_add(ctx, val, before, flows, restores ? world_next : WORLD_NONE);
            world_next = WORLD_NONE;
            fl->started = 1;
            fl->dec_blob = decide_blob_new(sid >= 0 ? seg[sid] : NULL);
            flows++; c->flows++;
            last_flow = fl;
            m.f = fl;
            m.restores = restores;
            park_dom_take(&dom_in, &m);
            park_member_enter(fl, restores);
        } else if (kind == 'W') {
            CHECK(world_is_none(world_next), "cold: a member's world chain is followed by another before its flow record");
            world_next = park_worlds_read(p, end, &worlds, c);
        } else if (kind == 'r') {
            /* WHICH SENDING TIMELINE THE FLOW WRITTEN BEFORE THIS ONE IS IN — put back before any of its
               unmade deliveries are, because it is what decides which of them this timeline may make. The
               ORDER among commitments does not matter (every test below reads the whole record), but the
               order against the 'm' records does not either for the same reason: nothing is delivered until
               the flow is stepped, and by then the whole record is rebuilt. */
            const char *comma;
            char *vec, *at_end;
            long long at;

            DCHECK(last_flow != NULL,
                   "a park document holds a receiving timeline's commitment before any flow — an 'r' record "
                   "belongs to the flow written immediately before it, so one at the head of the document "
                   "would be attached to whichever flow happened to come next and constrain a timeline that "
                   "was never in that sender's arm");
            for (comma = q; comma < end && *comma != ','; comma++)
                ;
            DCHECK(comma < end && end - comma >= 2 && (comma[1] == '0' || comma[1] == '1'),
                   "a parked commitment has no RECEIVED/FORECLOSED flag after its world vector — the two kinds "
                   "refuse different things, so a reader that inferred one would either re-admit a message "
                   "this timeline foreclosed or refuse one it is entitled to");
            /* AND A RESIDUE FROM A BUILD THAT WROTE NO MINTING MECHANISM IS NAMED HERE RATHER THAN LEFT TO
               THE FIELD CHECK BELOW, for the reason the 'c' record's missing ROOT field is: such a record ends
               at its flag, so the reader would find no third field and report a malformed record, which is
               true and tells the reader nothing about the real cause. It is a real document sitting in a real
               IndexedDB. There is no version field and none is wanted — a record short of a field a reader
               needs must FAIL rather than resume, and this is the one field whose absence cannot be read as
               an absence: FLOW_COMMIT_ARM_NONE is a real member, and it is the member that ABORTS, so a
               defaulted one would resume a timeline whose every refusal defers to a flow that never existed
               and blame the delivery seam for it. Drop the residue and let the frontier re-derive. */
            DCHECK(end - comma != 2,
                   "a parked commitment ends at its RECEIVED/FORECLOSED flag — this is a residue from a build "
                   "whose 'r' record carried no minting mechanism, the field that says whether any flow is on "
                   "the other side of the branch this row names (flow.h's FlowCommitArm). It cannot be "
                   "defaulted: absent reads as FLOW_COMMIT_ARM_NONE, which is the member deliver_admits "
                   "aborts on, so every refusal this resumed timeline made would be reported as a delivery "
                   "seam defect. Drop the residue and let the frontier re-derive these flows");
            DCHECK(end - comma > 4 && comma[2] == ',' && comma[3] >= '0' && comma[3] <= '9' && comma[4] == ',',
                   "a parked commitment's minting mechanism is not a single digit after its flag, followed by the "
                   "record's point — this grammar splits on commas and writes the mechanism as one, so anything "
                   "else was not written by this engine's park and would be read as a member FlowCommitArm does "
                   "not have. A record ending at its mechanism is a residue from a build whose 'r' carried no "
                   "point, which no relation can default: drop it and let the frontier re-derive");
            at = strtoll(comma + 5, &at_end, 10);
            CHECK(at_end == end && at_end > comma + 5 && at >= 0, "cold: a parked commitment's point is not a decimal");
            vec = park_unhex(q, comma);
            /* THE VOCABULARY IS NOT CHECKED HERE, DELIBERATELY: flow_world_commit_push owns which values are
               members, and a second reader of that list is always the one that drifts from it. What this line
               owes is that the FIELD is there and is a digit — its MEANING is the push's, and a digit naming
               no member aborts there, at the one place the vocabulary is written down. */
            flow_world_commit_push(ctx, last_flow, vec, comma[1] == '1', (FlowCommitArm)(comma[3] - '0'),
                                   (int64_t)at);
            free(vec);
            /* COUNTED AFTER THE PUSH AND NOT BEFORE IT, which is the same placement every other kind here
               uses and matters for one reason: the push owns the vocabulary check, so a record naming a
               FlowCommitArm that does not exist aborts there — and a census raised first would have already
               claimed a commitment this rebuild never installed. */
            c->commits++;
        } else if (kind == 'm') {
            /* A MESSAGE A PEER SENT AND THIS DOCUMENT HAD NOT YET RECEIVED, put back on the queue of the flow
               it belonged to, in the order it was written — which is the order the page must observe (HTML
               §9.3.3 "Posting messages" / §8.1.7.1 "Definitions"), and the reason this appends rather than
               choosing a position. Both halves come back as TEXT and the ORIGIN is one of them: it is the
               trusted zone's stamp and this file may not re-derive it, so a residue that lost it would leave
               the resumed session inventing the one field every `event.origin` check is written against. */
            const char *comma, *comma2;
            char *record, *origin, *due_end;
            const char *rest;
            FlowArrival at;

            DCHECK(last_flow != NULL,
                   "a park document holds a routed delivery before any flow — an 'm' record belongs to the "
                   "flow written immediately before it, so one at the head of the document names nothing and "
                   "would be attached to whichever flow happened to come next");
            for (comma = q; comma < end && *comma != ','; comma++)
                ;
            DCHECK(comma < end,
                   "a parked routed delivery has no field after its record — the sender ORIGIN the trusted "
                   "zone stamped is the second half of this record and no reader may invent one");
            for (comma2 = comma + 1; comma2 < end && *comma2 != ','; comma2++)
                ;
            CHECK(comma2 < end, "a parked routed delivery has no due point after its sender origin — the residue "
                                "was written by a build whose 'm' record carried none, and the arrival's point "
                                "on the receiving path is not derivable from the record");
            record = park_unhex(q, comma);
            origin = park_unhex(comma + 1, comma2);
            at.due = strtoll(comma2 + 1, &due_end, 10);
            CHECK(due_end < end && *due_end == ',' && due_end > comma2 + 1,
                  "a parked routed delivery's due point is not a decimal followed by its sender point");
            rest = due_end;
            at.sent = park_next_i64(&rest, end, 0, INT64_MAX);
            at.came = park_next_i64(&rest, end, 0, INT64_MAX);
            at.came_slot = (int)park_next_i64(&rest, end, 0, INT32_MAX);
            CHECK(rest == end, "cold: a parked routed delivery holds more than its points");
            /* THROUGH THE ENTRY THAT REGISTERS THE ARRIVAL, never `flow_deliver_push` directly. The ledger
               solver/engine.h keeps beside these queues is PROCESS-LIFETIME and a park crosses a process, so
               a rebuild that only PUSHED would hand this session a work item whose arrival it has no record
               of — and the flow that then steps it aborts at `routed_rec_admitted`, whose own message names
               "the delivery queue was rebuilt from the COLD TIER without replaying the arrival" as the first
               of its three causes. One entry does both, so the two cannot come apart here; an assert at the
               delivery detects the separation a whole session after the line that caused it. */
            engine_routed_rebuilt(ctx, last_flow, record, origin, at);
            free(record);
            free(origin);
            c->delivers++;
        } else if (kind == 'M') {
            /* An operation the flow written before it took, which its replay re-performs, and a restore too unless
               its parked run had performed it; a restore keeps a handed-back take's program to run on. */
            char *record, *ep, *sp;
            long long at, sent = 0;

            DCHECK(last_flow != NULL && m.f == last_flow,
                   "a park document holds an operation taken before any flow — an 'M' record belongs to the flow "
                   "written immediately before it");
            CHECK(q < end && (*q == '0' || *q == '1' || *q == '2' || *q == '3'),
                  "cold: an 'M' record does not say whether it was performed");
            at = strtoll(q + 1, &ep, 10);
            CHECK(ep > q + 1 && ep < end && *ep == ',' && at >= 0 && (*q != '3' || at == 0),
                  "cold: an 'M' record does not state the reply clock its take stood at");
            /* A take states the asker's point after its clock; a question held queued was never taken. */
            if (*q != '3') {
                sent = strtoll(ep + 1, &sp, 10);
                CHECK(sp > ep + 1 && sp < end && *sp == ',' && sent >= 0,
                      "cold: an 'M' record of a take does not state the asker's point it was accepted at");
                ep = sp;
            }
            record = park_unhex(ep + 1, end);
            /* A question held queued is the path's whether it restores or replays: no replay re-receives it. */
            if (*q == '3') engine_perform_back_rebuilt(last_flow, record);
            else engine_perform_rebuilt(last_flow, record, (int64_t)at, (int64_t)sent, m.restores && *q != '0',
                                        m.restores && *q == '2');
            free(record);
            c->performed++;
        } else if (kind == 'J') {
            /* A document that joined the agent on the path of the flow written before it, `1` where its parked run had
               taken it, which a restore has too and a replay takes again. */
            const char *num = q + 1;
            char *name;
            int64_t due;

            DCHECK(last_flow != NULL && m.f == last_flow,
                   "a park document holds a join before any flow — a 'J' record belongs to the flow written immediately "
                   "before it");
            CHECK(q < end && (*q == '0' || *q == '1'), "cold: a 'J' record does not say whether it was taken");
            due = park_field_i64(&num, end, 1, INT64_MAX);
            CHECK(num < end && *num == ',', "cold: a 'J' record does not state the reply clock it is due at");
            name = park_unhex(num + 1, end);
            engine_join_rebuilt(last_flow, name, due, m.restores && *q == '1');
            free(name);
            c->joins++;
        } else if (kind == 'D') {
            /* A refusal the path of the flow written before it was handed, which its replay answers at the park it
               names. Under another build the slot is checked against the request (engine.c's refusal_answer). */
            const char *at = q, *comma;
            char *req, *why;
            int64_t slot, due;

            DCHECK(last_flow != NULL && m.f == last_flow,
                   "a park document holds a refusal before any flow — a 'D' record belongs to the flow written "
                   "immediately before it");
            slot = park_field_i64(&at, end, 1, INT64_MAX);
            due = park_next_i64(&at, end, 0, INT64_MAX);
            CHECK(at < end && *at == ',', "cold: a 'D' record does not state its park slot and its due point");
            for (comma = ++at; comma < end && *comma != ','; comma++)
                ;
            CHECK(comma < end, "cold: a 'D' record does not state the refusal's reason after its request");
            req = park_unhex(at, comma);
            why = park_unhex(comma + 1, end);
            engine_refusal_rebuilt(last_flow, slot, due, req, why, !c->same_build);
            free(req);
            free(why);
            c->declines++;
        } else if (kind == 'L') {
            park_act_read(p, end, &acts_in, c);
        } else if (kind == 'A') {
            DCHECK(last_flow != NULL && m.f == last_flow,
                   "a park document holds a path's acts before any flow — an 'A' record belongs to the flow written "
                   "immediately before it");
            park_acts_path_read(p, end, &acts_in, last_flow, c);
        } else if (kind == 'k') {
            /* The counters the parked path had reached, for the flow written immediately before (park_rec_counters). */
            FlowPathCounters pc;
            int first = 1;

            DCHECK(last_flow != NULL,
                   "a park document holds path counters before any flow — a 'k' record belongs to the flow written "
                   "immediately before it");
#define PARK_COUNTER_READ(type, name)                                                        \
            if (!first) q = park_comma(q);                                                   \
            pc.name = (type)strtoull(q, &ep, 10);                                            \
            DCHECK(ep != q, "a park document's 'k' record is missing the counter `" #name "`"); \
            q = ep;                                                                          \
            first = 0;
            FLOW_PATH_COUNTERS(PARK_COUNTER_READ)
#undef PARK_COUNTER_READ
            DCHECK(q == end, "a park document's 'k' record holds more counters than FLOW_PATH_COUNTERS names");
            /* A replay re-derives them by re-execution and compares against them; a restore assigns them
               (park_member_install). */
            DCHECK(m.f == last_flow && c->gapsets == c->counters + 1,
                   "a park document's 'k' record follows no member's gap set");
            m.pc = pc;
            /* A replaying member's stub holds them, and its rebuild arms the replay with them. */
            DCHECK(m.restores || last_flow->resume_stub,
                   "a replaying member's parked counters reached a flow that is not its unwritten stub");
            if (!m.restores) last_flow->pc = pc;
            last_flow->journal.foreign = !c->same_build;
            c->counters++;
        } else if (kind == 'u') {
            /* The scalars of the flow written immediately before (park_rec_scalars): read, bounded, written again.
               A replay re-derives them by re-execution, so they are compared, never assigned. */
            int64_t v[PARK_SCALAR_N];
            char again[24 * PARK_SCALAR_N + 2];
            int i = 0;

            DCHECK(last_flow != NULL && c->scalars < c->counters,
                   "a park document holds a flow record's scalars before its path counters");
#define PARK_SCALAR_READ(type, name, lo, hi)                                                                   \
            if (i) q = park_comma(q);                                                                          \
            errno = 0;                                                                                         \
            v[i] = (int64_t)strtoll(q, &ep, 10);                                                               \
            CHECK(ep != q && errno == 0 && v[i] >= (int64_t)(lo) && v[i] <= (int64_t)(hi),                     \
                  "cold: a 'u' record's `" #name "` is missing or outside its bounds");                       \
            q = ep;                                                                                            \
            i++;
            FLOW_RECORD_SCALARS(PARK_SCALAR_READ)
#undef PARK_SCALAR_READ
            CHECK(q == end, "cold: a 'u' record holds more scalars than FLOW_RECORD_SCALARS names");
            park_scalars_text(v, again, sizeof again);
            if (strlen(again) == (size_t)(end - (p + 1)) && !memcmp(again, p + 1, strlen(again))) {
                c->scalars_identical++;
                memcpy(m.scalars, v, sizeof v);
            } else {
                c->scalars_differ++;
                m.unread++;
            }
            c->scalars++;
        } else if (kind == 'a') {
            DCHECK(last_flow != NULL && c->assumed < c->scalars,
                   "a park document holds a flow record's assumptions before its scalars");
            park_assumed_read(p, end, &m, c);
        } else if (kind == 'x') {
            DCHECK(last_flow != NULL && last_flow->dec_blob != NULL && c->decisions < c->scalars,
                   "a park document holds a decision state before its flow's scalars, or for a flow with no chain");
            park_decision_read(p, end, last_flow, &m, c);
        } else if (kind == 'i') {
            CHECK(gaps_next == PARK_GAPS_NONE && c->gapsets == c->counters,
                  "cold: a park document holds a member's gap set anywhere but right before its flow record");
            gaps_next = park_gaps_read(p, end, c);
        } else if (kind == 'y') {
            park_body_read(ctx, p, end, &rows_in, c);
        } else if (kind == 'Y') {
            park_body_reply_read(ctx, p, end, &rows_in, c);
        } else if (kind == 'K') {
            park_nested_body_read(ctx, p, end, &rows_in, c);
        } else if (kind == 'H') {
            DCHECK(last_flow != NULL, "a park document holds a member's nested bodies before any flow record");
            park_nested_read(p, end, &rows_in, &m, c);
        } else if (kind == 'z') {
            park_cut_read(p, end, &rows_in, c);
        } else if (kind == 'l') {
            DCHECK(last_flow != NULL, "a park document holds program rows before any flow record");
            park_rows_read(ctx, p, end, &rows_in, &m, c);
        } else if (kind == 'R') {
            park_reply_read(ctx, p, end, &born, &replies, c);
        } else if (kind == 'F') {
            park_refire_read(p, end, &refires, c);
        } else if (kind == 'P') {
            DCHECK(last_flow != NULL, "a park document holds a member's paid parses before any flow record");
            park_paid_read(p, end, &rows_in, &m, c);
        } else if (kind == 'T') {
            DCHECK(last_flow != NULL, "a park document holds a member's reply trail before any flow record");
            park_trail_read(p, end, &replies, &trails, &m, c);
        } else if (kind == 'V') {
            park_trail_rows_read(p, end, &replies, &trails, c);
        } else if (kind == 't') {
            DCHECK(last_flow != NULL, "a park document holds a member's sources before any flow record");
            park_sources_read(p, end, &rows_in, &m, c);
        } else if (kind == 'o') {
            /* THE FUNCTION A DRIVEN ORPHAN WAS DRIVING, put back on the flow it belonged to — which is the flow
               written immediately before it, the same binding an unmade delivery uses and for the same reason.
               A replaying member is not driving it yet, and cannot be: its document's scripts have not run, so the
               closure does not exist in this heap at all. What is installed is the WAIT. The flow replays the
               document exactly as an 'f' does — which is what re-creates the closure and what consumes its
               recorded arms — and is handed the body this locator names where its recording was: by the take its
               record holds for a member a take minted, by a route at the body's birth for one a seat opened
               (engine.c's engine_claim_recorded). engine_orphan_resume then builds its own call where its record
               took the seed. That ordering is the whole reason this is a wait and not a call: adopting earlier
               would put the call in front of programs the replay still owes and consume their arms with it.
               NOTHING HERE MAKES THE FUNCTION APPEAR, and that is the honest part. A bundle that changed under
               the residue no longer contains this body, the claim is never met, and the flow finishes having
               driven nothing — which is what a resumed flow re-deriving from CURRENT sources means when the
               source is the code itself. The pair of numbers the engine reports (`orphanClaims` against
               `orphanClaimsMet`) is what makes that visible instead of silent. */
            uint64_t hash = 0;
            int d;

            DCHECK(last_flow != NULL,
                   "a park document holds an orphan locator before any flow — an 'o' record belongs to the flow "
                   "written immediately before it, so one at the head of the document names nothing and would "
                   "attach a drive to whichever flow happened to come next");
            char *name, *act = NULL;
            const char *comma;
            uint32_t doc;
            bool seat;

            DCHECK(end - q > 19 && q[16] == ',' && (q[17] == 'r' || q[17] == 't') && (q[18] == ',' || q[18] == '+'),
                   "a parked orphan locator is not sixteen hex digits, how the member was handed and a document "
                   "name — the name is fixed width so a short one cannot be read as a valid name, so this document "
                   "was not written by this engine's park, or by a build whose 'o' record stated no hand-over; drop "
                   "the residue and let the frontier re-seed");
            seat = q[17] == 'r';
            comma = memchr(q + 19, ',', (size_t)(end - (q + 19)));
            CHECK(comma != NULL && comma + 1 < end, "cold: an 'o' record states no act field after its document");
            name = park_unhex(q + 19, comma);
            doc = world_doc_intern(name);
            free(name);
            if (!(comma + 2 == end && comma[1] == '-')) act = park_unhex(comma + 1, end);
            for (d = 0; d < 16; d++) {
                int hv = park_hexval(q[d]);
                DCHECK(hv >= 0,
                       "a parked orphan locator is not lower-case hex — this file wrote it and nothing else "
                       "may, so the name would send this drive to a body no session ever recorded");
                hash = (hash << 4) | (uint64_t)hv;
            }
            /* THE CHAIN'S SHAPE: each locator names a body, and they arrive in seeding order, every one before
               the flow's 'r' and 'm' rows, because the writer emits the chain whole, right after the flow. */
            DCHECK(hash != 0,
                   "a parked orphan locator is all zeroes — no body hashes to the value this file uses to mean "
                   "'not a drive', so this record names nothing and the flow would wait for ever");
            DCHECK(flow_world_commits(last_flow) == 0 && flow_deliver_pending(last_flow) == 0,
                   "a parked orphan locator follows its flow's commitment or delivery rows — park_rec_orphan "
                   "writes a flow's whole chain before them, so this member is out of seeding order");
            if (!last_flow->orphan) drives++;
            last_flow->orphan = 1;
            flow_observed_class_moved(last_flow);
            /* A restoring member's claim and call are its 'u' scalars, installed at its end (park_member_keep), and
               it keeps each member's act. A replaying one waits for its first member's body and reads the act when
               that call is built; a repeated body is a listener driven again. */
            if (!m.restores) {
                last_flow->orphan_hash = 0;
                last_flow->orphan_want = 1;
                last_flow->orphan_claim_at = 0;
                free(act);
                act = NULL;
            }
            /* A seat opens the chain's leading members (engine_orphan_wait_seat), so they come first. */
            DCHECK(!seat || last_flow->orphan_seat_n == last_flow->orphan_chain_n,
                   "a parked chain member a seat opened follows one a take minted — a seat opens a chain before "
                   "any take extends it, and park_rec_orphan writes the chain oldest first");
            flow_orphan_chain_push(last_flow, hash, act, doc, q[18] == '+');
            last_flow->orphan_seat_n += seat;
            c->orphans++;
        } else if (kind == 'j') {
            park_program(ctx, q, end, &programs, c);
        } else if (kind == 'N') {
            park_dom_read(p, end, &dom_in, c);
        } else if (kind == 'B') {
            park_blob_read(ctx, p, end, &rows_in, c);
        } else if (kind == 'b' && p + 1 < end && p[1] == '=') {
            /* A born object that is the reply store's buffer over a blob's bytes, named in written order. */
            const uint8_t *bytes;
            size_t len;
            JSValueConst buf = park_blob_named(ctx, p + 2, end, &rows_in, &bytes, &len);

            c->born++;
            if (!c->same_build) c->cross_skipped++;
            else {
                park_born_built(buf, &born);
                c->cross_identical++;
            }
        } else if (kind == 'b' || kind == 'h' || kind == 'p') {
            DCHECK(kind != 'p' || last_flow != NULL, "a member's heap head record precedes every flow record");
            park_slot_check(ctx, kind, q, end, &born, &heap_segs, &m, c);
        } else if (kind == 'e') {
            DCHECK(last_flow != NULL, "a member's register standing precedes every flow record");
            park_standing_check(ctx, q, end, &replies, &m, c);
        } else if (kind == 'q' || kind == 'n') {
            DCHECK(kind != 'n' || last_flow != NULL, "a member's path constraint record precedes every flow record");
            park_pins_check(kind, q, end, &pins, &m, c);
            if (kind == 'n' && c->same_build && !m.pin_blob) m.unread++;
        } else if (kind == 'v') {
            /* A WITNESS VERIFICATION COMES BACK AS ITS SUBSTITUTION, ITS KEY AND ITS PATH — park_rec_vfy's
               fields, rebuilt as a 'c' record's flow is. It needs no re-binding: it is no search's, and its key
               is registered so this session mints no second run for the same witness. */
            long sid;
            double val;
            Flow *fl;
            bool restores;
            const char *xb, *kb;

            sid = park_ordinal(q, &ep); q = ep;
            q = park_comma(q);
            val = park_reward(q, &ep); q = ep;
            q = park_comma(q);
            for (xb = q; q < end && *q != ','; q++)
                ;
            CHECK(sid < seg_n,
                  "engine: a parked witness verification stands on a decision segment this document never wrote "
                  "— the ordinal is a subscript into the rebuild's segment table in every build");
            restores = park_gaps_take(&gaps_next, c);
            world_next = WORLD_NONE;
            park_member_end(ctx, &m, &replies, &renamed, c);
            fl = park_flow_add(ctx, val, before, flows, WORLD_NONE);
            fl->cand_src = park_unhex(xb, q);
            q = park_comma(q);
            for (kb = q; q < end && *q != ','; q++)
                ;
            char *key = park_unhex(kb, q);

            q = park_comma(q);
            {
                const char *hb;
                char *vh = NULL;

                for (hb = q; q < end && *q != ','; q++)
                    ;
                const char *gb;
                char *gt;

                DCHECK(q < end, "a parked witness verification has no payload after its head — a residue from a "
                                "build whose 'v' record carried no head field; drop it and re-seed");
                if (!(q - hb == 1 && *hb == '-')) vh = park_unhex(hb, q);
                q = park_comma(q);
                for (gb = q; q < end && *q != ','; q++)
                    ;
                DCHECK(q < end, "a parked witness verification has no payload after its further sources — a "
                                "residue from a build whose 'v' record carried no such field; drop it and re-seed");
                gt = park_unhex(gb, q);
                q = park_comma(q);
                q = park_chain_declare(q, end);
                {
                    const char *cb = q;

                    for (; q < end && *q != ','; q++)
                        ;
                    DCHECK(q < end, "a parked witness verification has no payload after its composition — a residue "
                                    "from a build whose 'v' record carried no such field; drop it and re-seed");
                    if (!(q - cb == 1 && *cb == '-')) fl->compose = park_compose_unhex(cb, q);
                }
                q = park_comma(q);
                {
                    const char *db = q;

                    for (; q < end && *q != ','; q++)
                        ;
                    DCHECK(q < end, "a parked witness verification has no payload after its deliveries — a residue "
                                    "from a build whose 'v' record carried no such field; drop it and re-seed");
                    if (!(q - db == 1 && *db == '-')) {
                        char *dl = park_unhex(db, q);

                        flow_deliveries_parse(fl, dl);
                        free(dl);
                    }
                }
                q = park_comma(q);
                /* A composing flow's payload is empty: the composition is what it delivers once composed. */
                fl->cand_payload = q < end ? park_unhex(q, end) : NULL;
                CHECK(!fl->cand_payload != !fl->compose,
                      "a parked witness verification carries both a payload and a composition of one, or neither");
                flow_observed_class_moved(fl);
                fire_target_request(&fl->fire, witness_verify_resumed(key, vh, gt, fl->compose != NULL));
                free(key);
                free(vh);
                free(gt);
            }
            c->cands++;
            fl->started = 1;
            fl->dec_blob = decide_blob_new(sid >= 0 ? seg[sid] : NULL);
            flows++;
            last_flow = fl;
            m.f = fl;
            m.restores = restores;
            park_dom_take(&dom_in, &m);
            park_member_enter(fl, restores);   /* named first: its seed's parks are this tool's act */
        } else if (kind == 'c') {
            /* AN @S CANDIDATE SESSION COMES BACK AS ITS SUBSTITUTION AND ITS PATH — see park_rec_cand for what
               crosses and, just as load-bearing, which two candidate fields deliberately do not. Everything the
               'f' arm does is done here too, because a candidate IS a flow with a path; the four extra fields
               are what make the replay inject rather than explore, and say how the injected bytes arrive. */
            long sid;
            double val;
            Flow *fl;
            bool restores;
            const char *sb, *xb, *rb;
            char *root, *inputs;
            char sname[32];
            size_t sl;
            bool refire_refused = false;

            sid = park_ordinal(q, &ep); q = ep;
            q = park_comma(q);
            val = park_reward(q, &ep); q = ep;
            q = park_comma(q);
            for (sb = q; q < end && *q != ','; q++)
                ;
            sl = (size_t)(q - sb);
            DCHECK(sl > 0 && sl < sizeof sname,
                   "a parked @S candidate names no sink class, or one longer than any this engine has — the "
                   "name is solve.c's own table text and is re-bound through it, so anything else is a record "
                   "this writer did not produce");
            memcpy(sname, sb, sl);
            sname[sl] = 0;
            q = park_comma(q);
            for (xb = q; q < end && *q != ','; q++)
                ;
            /* `CHECK` FOR THE SUBSCRIPT, the same one bound the 'f' arm reads from the same end — see
               park_ordinal. A candidate is the record that also carries attacker text, so a wrong ordinal here
               replays a payload against another search's gates. */
            CHECK(sid < seg_n,
                  "engine: a parked @S candidate stands on a decision segment this document never wrote — it "
                  "would resume from the baseline instead of from the path its search had reached, and the "
                  "ordinal is a subscript into the rebuild's segment table in every build. On wasm an "
                  "out-of-range load returns a value rather than trapping, so this candidate's payload would "
                  "be replayed over arms read out of an address no segment of this document occupies");
            restores = park_gaps_take(&gaps_next, c);
            world_next = WORLD_NONE;
            park_member_end(ctx, &m, &replies, &renamed, c);
            fl = park_flow_add(ctx, val, before, flows, WORLD_NONE);
            fl->cand_src = park_unhex(xb, q);
            q = park_comma(q);
            /* THE ROOT IS READ BEFORE THE PAYLOAD because the payload is read to `end` — see park_rec_cand. */
            for (rb = q; q < end && *q != ','; q++)
                ;
            /* AND A RESIDUE FROM A BUILD THAT WROTE NO ROOT FIELD IS NAMED HERE RATHER THAN LEFT TO THE
               SEPARATOR CHECK. Such a record ends at its payload, so this scan runs to `end` and the payload's
               own hex would be taken for the root — park_comma would then refuse it as "not written by this
               engine", which is true and tells the reader nothing about the real cause. It is a real document
               sitting in a real IndexedDB, exactly like the 'd' record below, so it is refused by NAME. There
               is no version field and none is wanted: a record short of a field a reader needs must fail
               rather than resume a candidate that injects a string no session ever built. */
            DCHECK(q < end,
                   "a parked @S candidate has no field after its source — this is a residue from a build whose "
                   "'c' record carried no delivery ROOT, and every field after the source is one place to the "
                   "left of where this reader looks for it. Drop the residue and let the frontier re-seed");
            root = park_unhex(rb, q);
            q = park_serve_take(fl, park_comma(q), end);
            q = park_chain_declare(q, end);
            {
                const char *ib;

                for (ib = q; q < end && *q != ','; q++)
                    ;
                CHECK(q < end, "cold: a parked @S candidate has no payload after its route's input classes");
                inputs = q - ib == 1 && *ib == '-' ? NULL : park_unhex(ib, q);
                q = park_comma(q);
            }
            {
                const char *db;

                for (db = q; q < end && *q != ','; q++)
                    ;
                DCHECK(q < end, "a parked @S candidate has no payload after its deliveries — a residue from a "
                                "build whose 'c' record carried no deliveries field; drop it and re-seed");
                if (!(q - db == 1 && *db == '-')) {
                    char *dl = park_unhex(db, q);

                    flow_deliveries_parse(fl, dl);
                    free(dl);
                }
                q = park_comma(q);
            }
            {
                const char *gb;

                for (gb = q; q < end && *q != ','; q++)
                    ;
                CHECK(q < end, "cold: a parked @S candidate has no payload after its gates");
                if (!(q - gb == 1 && *gb == '-')) {
                    char *gt = park_unhex(gb, q);

                    flow_gates_parse(fl, gt);
                    free(gt);
                }
                q = park_comma(q);
            }
            {
                const char *cb;
                char *ep;
                long lead = strtol(q, &ep, 10);

                CHECK(ep > q && ep < end && *ep == ',' && lead >= 0 && lead <= INT32_MAX,
                      "cold: a parked @S candidate states no lead after its gates");
                fl->cand_lead = (int)lead;
                q = ep + 1;
                for (cb = q; q < end && *q != ','; q++)
                    ;
                CHECK(q < end, "cold: a parked @S candidate has no payload after its co-sources");
                if (!(q - cb == 1 && *cb == '-')) {
                    char *ct = park_unhex(cb, q);

                    flow_cosources_parse(fl, ct);
                    free(ct);
                }
                q = park_comma(q);
            }
            {
                const char *hb, *mb;

                for (hb = q; q < end && *q != ','; q++)
                    ;
                CHECK(q < end, "cold: a parked @S candidate has no payload after its head");
                if (!(q - hb == 1 && *hb == '-')) fl->cand_head = park_unhex(hb, q);
                q = park_comma(q);
                for (mb = q; q < end && *q != ','; q++)
                    ;
                CHECK(q < end, "cold: a parked @S candidate has no payload after its composition");
                if (!(q - mb == 1 && *mb == '-')) fl->compose = park_compose_unhex(mb, q);
                q = park_comma(q);
            }
            {
                int frames, route, got = 0;
                unsigned long long path;
                unsigned at_end;

                CHECK(sscanf(q, "%d:%16llx:%d:%u%n", &frames, &path, &route, &at_end, &got) == 4 && q + got < end &&
                          q[got] == ',' && frames >= 0 && route >= 0,
                      "cold: a parked @S candidate states no write its route ends at after its composition");
                fl->cand_write = (FlowCandWrite){ frames, (uint64_t)path, route, at_end, 0 };
                q = park_comma(q + got);
            }
            {
                const char *fb;
                char digest[65], marker[SOLVE_WITNESS_MARKER_DIGITS + 1];

                for (fb = q; q < end && *q != ','; q++)
                    ;
                DCHECK(q < end, "a parked @S candidate has no payload after its re-fire field — a residue from a "
                                "build whose 'c' record carried none; drop it and re-seed");
                if (!(q - fb == 1 && *fb == '-')) {
                    CHECK(q - fb == 64 + SOLVE_WITNESS_MARKER_DIGITS,
                          "cold: a parked candidate's re-fire field is not a recipe digest and a marker");
                    memcpy(digest, fb, 64); digest[64] = 0;
                    memcpy(marker, fb + 64, SOLVE_WITNESS_MARKER_DIGITS); marker[SOLVE_WITNESS_MARKER_DIGITS] = 0;
                    /* A re-fire this resume refused leaves its member no recipe to answer from: withdrawn below. */
                    fl->cand_refire = park_refire_named(&refires, digest, marker);
                    refire_refused = fl->cand_refire == 0;
                }
                q = park_comma(q);
            }
            fl->cand_payload = park_unhex(q, end);
            flow_observed_class_moved(fl);
            /* THE SINK BINDS BACK TO THE TABLE'S OWN POINTER, and the same call tells the search how these
               bytes arrive, re-registers it as pending-and-tried, and REFUSES the record where the root's
               carrier contradicts the payload — solve.h says why those are one call and not four, and the
               third is why `tried` moves for a record this call accepts rather than for every record it reads.
               `cand_verifying` is not set here: solve_flow_begin sets it from `cand_src` on the
               switch-in, before this flow runs an opcode. Nor is `cand_eval_owned`: the replay re-runs the write
               that states it.
               THE ROOT DOES NOT LAND ON THE FLOW, it lands on the SEARCH, which is the same asymmetry
               park_rec_cand reads it back out of: one sink's N resumed candidates hand the same root to the
               same entry and cand_learn_root asserts they agree. So this string is ours to free, and freeing
               it here is what says the flow never owned it. */
            /* THE PAYLOAD GOES WITH THEM, AND THIS LINE USED TO HAND OVER EVERYTHING BUT. The three identity
               fields crossed and the BYTES did not, so the one door the cold tier goes through could re-open
               the search and could not refuse the record — a residue written before this build's carrier
               declaration narrowed the delivery table came back as a live candidate, and the session then
               rested on concolic_deliver's abort to notice, a whole document re-run later, at a site that
               names the delivery rather than the record. Passing them is what lets solve.c refuse the
               record at this door, with the delivery table it asks of a freshly derived escape. */
            {
                const char *sink = refire_refused ? NULL
                                                  : solve_resume_candidate(fl->cand_src, root, sname, fl->cand_payload,
                                                                           &fl->cand_write, inputs);

                if (sink) fire_target_sink_set(&fl->fire, sink);
            }
            free(root);
            free(inputs);
            if (fl->fire.kind == FIRE_NONE) {
                /* WITHDRAWN — this build's carrier rules have moved past the session that wrote this record,
                   and the bytes are refused rather than replayed. THE FLOW SURVIVES AND ONLY THE SUBSTITUTION
                   GOES, which is the whole difference between a narrowing and a cap: what the declaration
                   contradicts is that THESE bytes reach that sink, and it contradicts nothing about the PATH
                   the record also carries. So the four candidate fields go and everything an 'f' record would
                   have rebuilt stays — the segment, the reward, the pin blob, the started latch — and the
                   member comes back as an ordinary exploration flow that replays the arms which reached this
                   sink, DETECTS there like any other, and re-opens the search through add_pending. The search
                   then derives its escapes against the delivery table solve_resume_candidate has ALREADY
                   narrowed on the way past, so what is re-derived is a spelling this carrier can actually
                   carry. The recipe outlives the bytes; §Time-travel's re-derivable category is exactly this
                   and it is why nothing here is a lost world.
                   BOTH STRINGS ARE FREED AND BOTH POINTERS CLEARED, and the clearing is the load-bearing half:
                   solve_flow_begin reads `cand_src` as the whole of whether a member is a candidate, so a
                   freed pointer left in place would make a verifying flow out of a record nothing registered
                   — and every assert down that path (`tried > 0`, the search entry, the arrival rung) would
                   then be right to fire, on a flow this arm meant to hand back as an explorer.
                   `cand_resumed` IS DELIBERATELY NOT SET. It states that a payload rode the FLOW rather than a
                   row in this session's search list, and there is no payload here to state it about; setting
                   it would tell solve.c's arrival check to read a substitution that no longer exists. */
                free(fl->cand_src);     fl->cand_src = NULL;
                free(fl->cand_payload); fl->cand_payload = NULL;
                free(fl->cand_head);    fl->cand_head = NULL;
                free(fl->cand_serve_method); fl->cand_serve_method = NULL;
                free(fl->cand_serve_url);    fl->cand_serve_url = NULL;
                free(fl->cand_serve_src);    fl->cand_serve_src = NULL;
                delivery_compose_free(fl->compose); fl->compose = NULL;
                fl->cand_refire = 0;
                fl->cand_write = (FlowCandWrite){ 0 };
                flow_observed_class_moved(fl);
                c->cands_withdrawn++;
            } else {
                /* AND THE PAYLOAD'S PROVENANCE IS STATED, because this is the only site that knows it. These
                   bytes came out of the record above, so this session's search list has no row for them unless
                   its own derivation independently constructs the same string. solve.c's arrival check reads
                   exactly this to tell a resumed candidate — legitimate — from a candidate assembled outside
                   both of the search's doors, which is a defect; without it the two are one absent row. Set
                   here rather than re-derived on switch-in the way `cand_verifying` is, because there is
                   nothing on the flow to re-derive it FROM: a resumed candidate and a seeded one are
                   byte-for-byte the same assembly apart from where the payload was read. */
                fl->cand_resumed = 1;
                fl->cand_unserved = 1;   /* solve_resume_candidate raised `tried` for this birth */
                c->cands++;
            }
            /* AND IT IS REBUILT EXACTLY AS AN 'f' IS, including a `-` segment. The temptation here is to say
               that `-` means "never scheduled" and leave such a candidate un-started, the way
               solve_seed_candidates leaves a fresh one — but the record CANNOT distinguish that from a flow
               that ran, took no branch, and froze an empty chain, and both write `-`. Inventing the
               distinction in this arm alone would make one record kind answer a question the grammar does not
               ask, and would do it differently from the kind it is otherwise identical to. The two are the
               same state anyway: decide_resume over an empty chain and decide_enter both start a replay at
               cursor 0 with no arms and no pins (the empty pin blob is what makes the second half of that
               true), so there is nothing between them to get wrong. */
            fl->started = 1;
            fl->dec_blob = decide_blob_new(sid >= 0 ? seg[sid] : NULL);
            /* A re-fire's member answers its recipe's forced arms on the chain it replays from the start. */
            if (fl->cand_refire) solve_refire_rebuilt(fl);
            /* THE FLOW IS COUNTED HERE AND ITS KIND WAS COUNTED ABOVE, because a 'c' record now lands in one
               of two kinds and only the branch that chose knows which. `flows` is the merge's own total and a
               withdrawn record still produced a member, so it rises either way. It is seeded here, after the
               substitution is read or withdrawn, since the seed's parks are graded by it. */
            flows++;
            last_flow = fl;
            m.f = fl;
            m.restores = restores;
            park_dom_take(&dom_in, &m);
            park_member_enter(fl, restores);
        } else {
            /* 'd' IS NOT AN ARM ANY MORE AND IS NOT SILENTLY IGNORED EITHER. It named an engine-seeded
               DISCOVERY PROBE — one flow per candidate document address — and active discovery is the trusted
               zone's again, so no writer can produce one. A residue written
               by a session that still could is a real document sitting in a real IndexedDB, and it lands here:
               the letter is named in the abort so a reader is told which capability wrote it rather than being
               told the document is corrupt. */
            DFAIL("a park record names a kind this grammar does not have — the recipe holds a GENERATION ('g'), "
                  "FOREIGN WORLD SEGMENTS ('w'), SEGMENTS ('s'), FLOWS ('f'), @S CANDIDATE SESSIONS ('c'), "
                  "WITNESS VERIFICATIONS ('v'), "
                  "ORPHAN FUNCTION LOCATORS ('o'), SENDING-TIMELINE COMMITMENTS ('r'), "
                  "UNMADE ROUTED DELIVERIES ('m'), HEAP SLOTS ('b', 'h', 'p'), DOM BLOCKS ('N'), "
                  "PROGRAM BODIES AND ROWS ('y', 'Y', 'K', 'l', 'H') "
                  "SOURCE CUTS AND SOURCES ('z', 't'), DECISION STATES ('x'), PAID PARSES ('P'), REPLY RECORDS ('R'), "
                  "REPLY TRAILS ('V', 'T'), "
                  "RE-FIRES ('F') and "
                  "GAP SETS ('i'), WORLD CHAINS ('W') and "
                  "nothing else. A 'd' record "
                  "is a DISCOVERY PROBE written by a session in which the engine seeded its own document "
                  "fetches; that flow kind no longer exists, so this residue predates the change or came from "
                  "another writer");
        }
        p = (*end == ';') ? end + 1 : end;
    }
    park_member_end(ctx, &m, &replies, &renamed, c);   /* the last member, before the tables it names go */
    park_dom_in_free(&dom_in);
    park_trails_in_free(&trails);
    free(refires.r);
    free(acts_in.list);
    dom_seal_born_truncate(dom_born_at);   /* a kept member's nodes need no name past its own records */
    CHECK(gaps_next == PARK_GAPS_NONE && world_is_none(world_next),
          "cold: a park document ends with a member's gap set or world chain and no flow record");
    g_park_worlds_in = NULL;
    free(worlds.w);
    free(worlds.own);
    park_map_free(&worlds.by_serial);
    /* THE REBUILDER'S REFERENCES GO BACK, leaving every segment held by the flows that stand on it and by the
       segments above it. One that nothing references is freed here — which is the honest outcome for a
       document holding a prefix whose only user did not survive to be written. */
    for (k = 0; k < seg_n; k++) decide_seg_release(seg[k]);
    free(seg);
    for (uint32_t i = 0; i < rows_in.n; i++) dyn_body_unref(rows_in.b[i]);
    free(rows_in.b);
    for (uint32_t i = 0; i < rows_in.blob_n; i++) JS_FreeValue(ctx, rows_in.blob[i]);
    for (uint32_t i = 0; i < g_park_given_n; i++)
        DCHECKF(g_park_given[i].named, "the host put a blob (%u of %u) that no 'B' record of its residue names", i,
                g_park_given_n);
    park_given_free();
    free(rows_in.blob);
    for (uint32_t i = 0; i < rows_in.cuts; i++) source_cut_drop(rows_in.cut[i]);
    free(rows_in.cut);
    free(replies.from);
    free(replies.to);
    park_map_free(&renamed);
    DCHECK(flows > 0,
           "a parked frontier rebuilt no flows at all — the document held segments with nobody standing on "
           "them, so the whole residue it was written to save is unreachable");
    /* THE OTHER SIDE OF THE MERGE, AND IT IS THE RAZOR ITSELF: "a resume that drops, starves, skips, reorders
       or forgets ANY flow is a CAP". Every record that named a flow produced one, and every member that was
       already here is still here — one equality says both, because the registry only ever appends and the
       per-record assert above proved each addition landed past the live members. */
    DCHECK(flow_count() == before + (int)flows,
           "the frontier did not grow by exactly the flows this document rebuilt — a parked flow was dropped on "
           "the way in, or a live one left while the residue was landing, and either way the union of every "
           "flow from every session is no longer what the frontier holds");
    /* …AND THE SAME FACT DECOMPOSED, for a host that can ask rather than read. The sum is asserted against the
       count the merge itself kept, so an arm added to the grammar without a counter is caught here instead of
       silently reporting a kind that ran as one that did not.
       `cands_withdrawn` IS A THIRD SUMMAND AND NOT A FOURTH RECORD KIND. The grammar still has one 'c' arm;
       what it now has is two OUTCOMES, because solve_resume_candidate can refuse a record whose payload this
       build's carrier declaration contradicts and the arm then lands an exploration flow instead of a
       candidate. Both produced a member, so both are in the sum — folding the withdrawals into `cands` would
       report candidates that never registered, and folding them into `flows` would hide that the residue
       carried @S records at all, which is the one thing this census exists to make visible. */
    c->segs = seg_n;
    DCHECK(c->flows + c->cands + c->cands_withdrawn == flows,
           "the rebuild's per-kind census does not add up to the flows it landed — a record kind produced a "
           "flow without counting itself, so a host asking which arms of the grammar ran is told one did not");
    /* THE ORPHAN LOCATORS ARE DELIBERATELY OUTSIDE THAT SUM, because an 'o' record does not produce a flow —
       it is a FIELD of the flow written before it, so it can only ever be a subset of them. Stated rather than
       folded in: a reader who saw the two counters side by side and added all three would be asserting that a
       document with a drive in it rebuilt one flow too many. */
    DCHECK(drives <= flows && drives <= c->orphans,
           "the rebuild made more drives than it rebuilt flows, or than it read locators — an 'o' record names "
           "the flow before it and every drive has at least one");
    /* AND THE TOTAL AND ITS PARTS ARE ONE NUMBER READ TWO WAYS, WHICH IS park_doc_agrees ASKED AT THE OTHER
       END. cold.h says the two ends "are asked the same question in the same shape … because they are one
       round trip", and until now only the WRITER asserted it: the read side had the flow-producing sum above,
       which accounts for 'f' and 'c' and is structurally silent about every POSITIONAL and every non-member
       kind — so 'w', 'o', 'r' and 'm' could each be parsed without counting themselves and no arithmetic
       anywhere would notice. That is §a-count-that-cannot-be-true with the parts counted and the sum asserted
       nowhere, and it is the whole reason a census of a rebuild could be STATED rather than read.
       NINE SUMMANDS HERE AGAINST THE WRITER'S EIGHT, and the extra one is `cands_withdrawn` — not a ninth
       record kind but the second OUTCOME of the 'c' arm, which exists only on this side because only this
       side can refuse a payload. The generation record is not read here (cold_resume reads it), and cold.h
       keeps it out of both censuses.
       IT IS THE ARMED HALF OF THE TWO COUNTERS ADDED BESIDE IT. A residue carrying no 'r' and no 'm' cannot
       exercise their increments, so on such a document this identity is what stands between a 0 that is an
       absent RECORD and a 0 that is an absent COUNTER — and it is not vacuous there, because the other seven
       summands are what it is holding up.
       A DCHECK AND NOT A CHECK, for park_doc_agrees' reason exactly: this is the engine's arithmetic about its
       own READING, the flows are rebuilt correctly whatever these counters say, so a disagreement MISREPORTS
       the rebuild and does not corrupt it — and aborting a resume over a reporting discrepancy would lose a
       whole suspended frontier to it. FORMATTED, because the nine numbers are what localize it: the kind
       whose counter is short is the one whose row does not account for the gap. */
    park_heap_segs_free(ctx, &heap_segs);
    park_born_free(&born);
    g_park_born_read = NULL;
    for (long i = 0; i < pins.n; i++) concolic_pins_seg_release(pins.seg[i]);
    free(pins.seg);
    c->bodies += programs.bodies;
    for (uint32_t i = 0; i < programs.n; i++) JS_FreeValue(ctx, programs.prog[i]);
    free(programs.prog);
    g_park_programs = NULL;
    DCHECKF(c->scripts == c->scripts_compiled + c->scripts_refused + c->scripts_skipped,
            "the rebuild read %ld program record(s) and accounts for %ld outcomes", c->scripts,
            c->scripts_compiled + c->scripts_refused + c->scripts_skipped);
    DCHECKF(c->born + c->heapsegs + c->heads + c->pin_segs + c->pin_blobs ==
                c->cross_identical + c->cross_differs + c->cross_refused + c->cross_skipped,
            "the rebuild read %ld cross-session record(s) and accounts for %ld outcomes",
            c->born + c->heapsegs + c->heads + c->pin_segs + c->pin_blobs,
            c->cross_identical + c->cross_differs + c->cross_refused + c->cross_skipped);
    DCHECKF(!c->same_build || c->registers == c->standings_same + c->standings_differ + c->standings_unread,
            "the rebuild read %ld register record(s) and accounts for %ld standings", c->registers,
            c->standings_same + c->standings_differ + c->standings_unread);
    DCHECKF(!c->same_build || c->heapsegs + c->heads == c->deltas_identical + c->deltas_differs + c->deltas_unread,
            "the rebuild read %ld heap segment and head record(s) and accounts for %ld rebuilt deltas",
            c->heapsegs + c->heads, c->deltas_identical + c->deltas_differs + c->deltas_unread);
    DCHECKF(recs == c->segs + c->flows + c->cands + c->cands_withdrawn +
                    c->worlds + c->orphans + c->commits + c->delivers + c->counters + c->born + c->heapsegs +
                    c->heads + c->scripts + c->pin_segs + c->pin_blobs + c->registers + c->scalars + c->assumed +
                    c->program_bodies + c->cuts + c->program_rows + c->sources + c->gapsets + c->decisions +
                    c->paid + c->replies + c->chains + c->trails + c->trail_rows + c->performed + c->joins + c->declines +
                    c->dom_blocks + c->blobs + c->refires + c->acts,
            "the rebuild read %ld record(s) and its census accounts for %ld — s %ld, f %ld, c %ld "
            "(+%ld withdrawn), w %ld, o %ld, r %ld, m %ld, k %ld, b %ld, h %ld, p %ld, j %ld, q %ld, n %ld, e %ld, "
            "u %ld, a %ld, y %ld, z %ld, l %ld, t %ld, i %ld, x %ld, P %ld, R %ld, W %ld, T %ld, V %ld, M %ld, J+Q %ld, "
            "D %ld, N %ld, B %ld, F %ld, L+A %ld. A "
            "record kind was parsed without counting itself, so every host asking which arms of this grammar ran "
            "is told a kind that ran did not, and a census nobody can check is a census anybody can state",
            recs,
            c->segs + c->flows + c->cands + c->cands_withdrawn + c->worlds + c->orphans + c->commits +
                c->delivers + c->counters + c->born + c->heapsegs + c->heads + c->scripts + c->pin_segs +
                c->pin_blobs + c->registers + c->scalars + c->assumed + c->program_bodies + c->cuts +
                c->program_rows + c->sources + c->gapsets + c->decisions + c->paid + c->replies + c->chains +
                c->trails + c->trail_rows + c->performed + c->joins + c->declines + c->dom_blocks + c->blobs + c->refires + c->acts,
            c->segs, c->flows, c->cands, c->cands_withdrawn,
            c->worlds, c->orphans, c->commits, c->delivers, c->counters, c->born, c->heapsegs, c->heads,
            c->scripts, c->pin_segs, c->pin_blobs, c->registers, c->scalars, c->assumed, c->program_bodies, c->cuts,
            c->program_rows, c->sources, c->gapsets, c->decisions, c->paid, c->replies, c->chains, c->trails, c->trail_rows,
            c->performed, c->joins, c->declines, c->dom_blocks, c->blobs, c->refires, c->acts);
    DCHECK(c->dom_blocks == c->dom_blocks_identical + c->dom_blocks_differ + c->dom_blocks_skipped,
           "an 'N' record was counted with no outcome");
    DCHECK(c->replies == c->replies_identical + c->replies_differ + c->replies_skipped,
           "an 'R' record was counted with no outcome");
    DCHECK(c->decisions == c->decisions_identical + c->decisions_differ, "an 'x' record was counted with no outcome");
    DCHECK(c->paid == c->paid_identical + c->paid_differ, "a 'P' record was counted with no outcome");
    DCHECK(c->trails + c->trail_rows == c->trails_identical + c->trails_differ,
           "a 'T' or 'V' record was counted with no outcome");
    DCHECK(c->gapsets == flows && c->gapsets == c->gapsets_identical + c->gapsets_differ,
           "the rebuild landed a member without its gap set, or counted an 'i' record with no outcome — the park "
           "writes one right before every member's flow record");
    DCHECK(c->assumed == c->assumed_identical + c->assumed_differ, "an 'a' record was counted with no outcome");
    DCHECK(c->cuts == c->cuts_identical + c->cuts_differ &&
               c->program_rows == c->rows_identical + c->rows_differ + c->rows_skipped &&
               c->sources == c->sources_identical + c->sources_differ,
           "a 'z', 'l' or 't' record was counted with no outcome");
    DCHECK(c->counters == flows,
           "the rebuild landed a flow without its path counters, or read counters for no flow — the park writes "
           "one 'k' record after every flow's own record");
    DCHECK(c->scalars == flows && c->scalars == c->scalars_identical + c->scalars_differ,
           "the rebuild landed a flow without its record's scalars, or counted a 'u' record with no outcome — the "
           "park writes one after every flow's 'k' record");
    return flows;
}

int cold_resume(JSContext *ctx, const char *recipes)
{
    const char *end, *q;
    char *ep;
    uint32_t gen;
    long spell, flows;
    uint64_t writer;
    int writer_stated;

    DCHECK(recipes != NULL && *recipes != '\0',
           "the cold tier was asked to resume an empty park document — a document with no residue DELETES its "
           "cold entry, so a caller reaching here has confused 'fully explored' with 'paged out'");
    memset(&g_resumed, 0, sizeof g_resumed);
    free(g_unread); g_unread = NULL; g_unread_n = 0;
    /* The session's context, which the born table's reads go through (park_born_built), is named before the first
       record is read: a document's born objects precede every flow record, and the first flow is what names it
       otherwise. */
    pending_set_ctx(ctx);
    /* The host's record of the residue's writer is this resume's, so it is taken off the setter here. */
    writer_stated = g_residue_writer_stated;
    writer = g_residue_writer;
    g_residue_writer_stated = 0;
    /* A residue an older build wrote names bodies and sites by another fold; it is refused whole, as an old
       novelty spelling is, and the session starts from its boot flow. Stored state from the past is input. */
    if (!park_doc_spelling_current(recipes)) {
        g_resumed.refused = 1;
        printf("@RESUMED 0\n");
        fflush(stdout);
        return 0;
    }
    /* The namespace the residue resumes into, installed before anything is named under it: the document's first
       record carries the writer's generation (park_doc_spelling_current admitted its shape), and
       world_session_resume mints one strictly above it, so a document cannot state a namespace below the one its
       flows ran in. A bare number that converts nothing reads as `g0`, which every first park legitimately
       writes, so the conversion is asserted apart from the spelling. */
    end = strchr(recipes, ';');
    if (!end) end = recipes + strlen(recipes);
    q = recipes + 1;
    gen = (uint32_t)strtoul(q, &ep, 10);
    DCHECK(ep != q,
           "a park document's generation record carries no number — it would install as 0, the generation a "
           "document's first session parks under, so the resumed session would mint in names the first resumed "
           "session of this document already used, which a peer that never left memory keys its segments on");
    spell = (ep < end && *ep == ',') ? strtol(ep + 1, &ep, 10) : -1;
    DCHECK(spell == JS_ORPHAN_LOCATOR_SPELLING && ep < end && *ep == ',',
           "a generation record carries no name spelling and session start after its number — "
           "park_doc_spelling_current admitted this document, so the two readers of one record disagree");
    /* The build verdict, before anything is installed: a residue whose claimed writer is not the one the host
       recorded is refused whole, as an older spelling is. */
    cold_resume_build(recipes, writer_stated ? &writer : NULL, &g_resumed);
    if (g_resumed.writer_disagrees) {
        g_resumed.refused = 1;
        printf("@RESUMED 0\n");
        fflush(stdout);
        return 0;
    }
    /* The host names the resuming instance by the root its residue was parked under, from its own record of
       that instance (solver/world.h): the records below name documents under it, so any other name is the
       host's store and the residue having parted. */
    {
        char *root = park_doc_root(recipes);
        const char *self = world_doc_name(world_local_doc());

        CHECK(strcmp(root, self) == 0,
              "a residue parked under one root document name is being resumed by an instance the host named "
              "otherwise — the host names a resumed instance by its parked root's name, which this document states");
        free(root);
    }
    world_session_resume(gen);
    hr_time_session_start_adopt(strtod(ep + 1, NULL));   /* the slot width after it was admitted above */
    JS_TaskHandlesPast(JS_GetRuntime(ctx), park_doc_task_handle(recipes));
    flows = park_rebuild(ctx, (*end == ';') ? end + 1 : end, &g_resumed);
    /* The one observable that the resume ran, and it had a READER and no WRITER. A host parses
       `@RESUMED <n>` and reports it beside the park count, so that the full park, persist, rehydrate and resume
       sequence across all engines is observable. Nothing has
       ever printed it, so that field was a zero for every session there has ever been, and a rehydration that
       silently rebuilt nothing would have looked exactly like one that rebuilt four thousand flows. It is the
       same defect the file's own comment records one field over (`_orphans`, `_work`, `_parked`: "which
       nothing on the engine side has ever written, so the whole diagnostic reported three zeroes forever").
       Printed here rather than counted into the result document because the result is built when the session
       ENDS and this is a fact about how it BEGAN — a session that goes on to crash still has to have said that
       it resumed, or the residue looks like it was never read back. */
    /* Named residual. Not covered: the per-kind rebuild counts on a run that aborts before its first census
       sample, since they reach the stream only through @COLD's `resumed*` rows. Next diff builds: those counts
       emitted at this instant through @COLD's existing reader, never as a new marker or a wider line below,
       which a host parses as a bare decimal tail. Absence shows as: a run whose marker set holds
       @RESUMED and no @COLD. */
    printf("@RESUMED %ld\n", flows);
    fflush(stdout);
    /* The rebuilt frontier is parked, so the visible tree is the baseline its documents' name indexes follow. */
    document_name_index_verify_all();
    return 1;
}

void cold_free(void)
{
    for (long i = 0; i < g_park_sealed_n; i++) {
        if (g_park_sealed[i].key) engine_spill_drop(g_park_sealed[i].key, g_park_sealed[i].len);
        free(g_park_sealed[i].resident);
    }
    free(g_park_sealed); g_park_sealed = NULL; g_park_sealed_n = g_park_sealed_cap = 0; g_park_spilled = 0;
    free(g_park_open); g_park_open = NULL; g_park_open_len = 0;
    g_park_len = 0; g_park_recs = 0;
#if APICLIENT_DEV
    g_park_stream_digest = 0xcbf29ce484222325ull;
#endif
    free(g_unread); g_unread = NULL; g_unread_n = 0;
    /* THE ORDINAL COUNTER GOES BACK TO ZERO WITH THE DOCUMENT IT NUMBERED, and the names it handed out died
       with the segments (decide.c's `park_id`), which flow_registry_free has just asserted are all gone. */
    g_park_segs = 0;
    ParkPathHashes_free(&g_park_paths);
    g_park_gen_written = 0;   /* …and so does the statement of which namespace it was written under */
    g_build_baseline_stated = 0;   /* …and the seal it was written over */
    for (int i = 0; i < g_cross_gaps_n; i++) free(g_cross_gaps[i].name);   /* …and its cross-session census */
    free(g_cross_gaps); g_cross_gaps = NULL; g_cross_gaps_n = 0;
    memset(&g_cross, 0, sizeof g_cross);
    park_born_free(&g_park_born);   /* …and the cross-session form's names */
    g_park_scripts_n = 0;
    free(g_park_acts); g_park_acts = NULL; g_park_acts_n = 0;
    park_map_free(&g_park_bodies);
    park_map_free(&g_park_cuts);
    park_map_free(&g_park_replies);
    free(g_park_refires); g_park_refires = NULL; g_park_refires_n = 0;
    park_map_free(&g_park_blobs);
    for (uint32_t i = 0; i < g_park_blob_n; i++) {
        if (g_park_blob[i].key) engine_spill_drop(g_park_blob[i].key, g_park_blob[i].len);
        free(g_park_blob[i].resident);
    }
    free(g_park_blob); g_park_blob = NULL; g_park_blob_n = g_park_blob_cap = 0;
    g_park_blob_bytes = 0;
    g_park_room = UINT64_MAX;
    cold_stood_drop();
    g_park_was_cut = false;
    memset(&g_park_run, 0, sizeof g_park_run);
    free(g_park_blob_page); g_park_blob_page = NULL; g_park_blob_page_cap = 0;
    park_given_free();
    g_park_reply_hi = 0;
    park_map_free(&g_park_trail_rows);
    g_park_trail_row_n = 0;
    g_park_body_n = g_park_cut_n = 0;
    park_map_free(&g_park_heap_segs);
    g_park_heap_seg_n = 0;
    park_map_free(&g_park_dom_segs);
    park_map_free(&g_park_dom_fail);
    g_park_dom_block_n = 0;
    dom_seal_born_truncate(0);   /* the born names were the document's */
    park_map_free(&g_park_worlds);
    g_park_world_n = 0;
    park_map_free(&g_park_pin_segs);
    g_park_pin_seg_n = 0;
    park_map_free(&g_park_chain_fail);
    park_chain_gaps_free();
    memset(&g_parked_census, 0, sizeof g_parked_census);   /* the census is OF the document; it dies with it */
    /* …AND SO IS THE ASK CENSUS BESIDE IT: the preview walks THIS document's frontier, so how often a host
       asked about it is a fact about the document and not about the process. The result document is
       composed before any teardown runs, so the rows are read out before this line. */
    memset(&g_preview_census, 0, sizeof g_preview_census);
    free(g_walk); g_walk = NULL; g_walk_n = g_walk_cap = 0;
}
