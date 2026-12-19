#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `orphan` document. */
static void probes_orphan(const char *js, Probe *tab, int *n) {
    /* ORPHAN-INVOKE, IN TWO ROWS BECAUSE IT IS TWO CLAIMS. The first is that a function nothing in the document
       calls was RUN — with no driving there is no request at all, which is what a page holding only such a
       function measured. The second is that its parameter arrived as unknown external input: `role === 'admin'`
       is an equality over it, so a value the engine had invented (`undefined`, or any concrete pick) decides
       the branch and the arm behind it is never explored, while an unknown FORKS and both arms run. A single
       row could not tell "the orphan ran" from "the orphan ran with a fabricated argument". */
    int orphan_driven = strstr(js, "\"/api/orphan/report\"") != NULL;
    int orphan_gate   = strstr(js, "\"/api/orphan/admin-only\"") != NULL;
    /* AND THE THIRD CLAIM: the loop INSIDE a driven orphan suspended and resumed. The number is computed by the
       body across 3000 back-edge preempts, so the exact path is the whole assertion — a resume that dropped,
       reordered or restarted an iteration lands on a different number and this row goes red with the wrong
       value visible, rather than on a timeout with nothing in it. */
    int orphan_loop   = strstr(js, "\"/api/orphan/loop3000\"") != NULL;
    /* AND THE FOURTH: the driven body compared its unknown against an OBJECT and survived it. Nothing about
       the request is interesting — reaching it at all is the claim, because spelling that operand aborted the
       instance and an abort emits NO endpoints, so this row and every row above it went dark together. */
    int orphan_ident  = strstr(js, "\"/api/orphan/identity\"") != NULL;
    /* AND THE FIFTH: the driven body put its unknown through a coerce-then-compute builtin and survived it.
       Same shape as the row above — the request is uninteresting and reaching it is the claim — but a
       different mechanism: this one is §7.1.4 ToNumber over unknown input inside a C body, which aborted the
       instance and took every row here down with it. */
    int orphan_ccode  = strstr(js, "\"/api/orphan/charcode\"") != NULL;
    /* AND THE SIXTH AND SEVENTH, both "the driven body survived an operation over its unknown". They are
       separate rows because they are separate mechanisms and each passed while the other crashed: §13.4.3.1's
       postfix ToNumeric is an OPERATOR that answers on the interpreter's own path, while §21.3.2.26's is a
       coerce-then-compute BUILTIN whose generic body converts for itself. The request is uninteresting in both;
       reaching it is the claim. */
    int orphan_update = strstr(js, "\"/api/orphan/update\"") != NULL;
    int orphan_clamp  = strstr(js, "\"/api/orphan/clamp\"") != NULL;
    /* AND THE EIGHTH AND NINTH, which are the SAME builtin and NOT the same mechanism — see the statement they
       are about. One is §21.4.2.1 step 4.c.iii's ToNumber of the primitive step 4.c.i made; the other is steps
       5.b-5.h's ToNumber of the argument itself. Both reached §7.1.4 ToNumber ( arg )'s conversion boundary
       over unknown external input and aborted the instance, which took every row here down with them. */
    int orphan_sib_ran     = strstr(js, "\"/api/orphan/sib-a-ran\"") != NULL;
    int orphan_sib_other   = strstr(js, "\"/api/orphan/sib-b-driven\"") != NULL;
    int orphan_sib_refused = strstr(js, "\"/api/orphan/sib-a-driven\"") == NULL;
    int orphan_date1  = strstr(js, "\"/api/orphan/date1\"") != NULL;
    int orphan_datef  = strstr(js, "\"/api/orphan/datef\"") != NULL;
    /* AND WHICH OF THREE THINGS A 0 ON ANY OF THE SEVEN ROWS ABOVE IS — the one clause none of them could make.
       Every one of them is `is there a record for this endpoint`, so its 0 folds three findings that take
       OPPOSITE actions: no flow of this run ever RAN OUT OF WORK, so the frontier never reached the question at
       all; a flow did reach it and every walk of the heap found no untaken body; or bodies WERE driven and this
       statement's endpoint is still not on the surface. The first is the SCHEDULE and says nothing whatever
       about orphan-invoke, the second is the take, and the third is this row.
       THE SPLIT IS THE ENGINE'S OWN AND IS ASKED OF IT, never re-derived out of `js`. solver/engine.h's orphan
       census is exactly this split — its own comment says `driven == 0` alone is "this bundle ships no uncalled
       code", "no flow ever reached the end of its own work" and "the walk happened and the heap had none" at
       once — and the pair reached NOTHING that could act on it: its only reader is the result document, which
       this host prints after run_scheduler returns, and a run whose frontier does not drain never gets there.
       That is the same computed-writer-with-no-reader the @SCENSUS line below exists to end, in the surface
       §What-the-tool-produces calls the headline, and it is why seven rows could read 0 together with the
       fixture unable to say whether orphan-invoke had been tried once.
       ONE SENTENCE FOR THE SEVEN, because when the cause is one of the first two it IS one cause and printing
       seven paraphrases of it would be seven lines for one finding; probes_report prefixes each line with the
       row's own name, so nothing is anonymous. */
    long orphans_driven = 0, orphans_asked = 0;
    long orph_never = 0, orph_members = 0;
    long long orph_vis_max = 0;
    /* AND THE DESCENT COUNT THE ASK IS A SUBSET OF, because `asked == 0` is TWO STATES and this clause named
       only one of them. solver/engine.c raises `g_orphan_asks` inside engine_orphan_seed, which flow_step
       reaches only from within its `if (!flow_frame(f))` block, and raises `unframed_steps` at the one line that
       ENTERS that block — so a zero ask under a zero descent is "nobody got there" and a zero ask under a
       nonzero descent is "they got there and an arm ABOVE the rung took every descent". Those take opposite
       work: the first is upstream of every arm of the ladder and is a question about the pick and the mint,
       the second is a question about the ladder's own order. The containment is asserted in the engine where
       both are in one hand, so this reader is not re-deriving a relation, it is reading the two halves of one
       the engine already checks. */
    EngineStepUnitRuns orph_lad;
    static char orphan_why_[1400];
    const char *orphan_why;
    int orphan_k;
    engine_orphan_census(&orphans_driven, &orphans_asked);
    /* SAFE AT THIS POSITION BY THE PRECEDENT OF ITS OWN SIBLINGS AND NOT BY ARGUMENT: this function already
       asks the same accessor twice (see the remote-op and cross-world blocks below), so the asserts it carries
       — the clock-boundary chain, the ask partition, the open-slice refusal — already run here on every
       composition of this table. A third ask at the same point adds no reachable state. */
    engine_step_unit_runs(&orph_lad);
    (void)probe_frontier_state(&orph_never, &orph_members, &orph_vis_max);
    if (orphans_asked == 0 && orph_lad.unframed_steps == 0)
        /* …AND WHERE THE FRONTIER STOOD WHEN IT DID NOT ASK, WHICH THIS SENTENCE PREDICTED AND DID NOT
           MEASURE. It ended "stay so until some flow finishes its own work" — a condition with no reading
           beside it, in a table whose whole subject is that a stated cause must be checkable. The frontier's
           own census carries the numbers that bound it, and they are the SAME numbers every multi-world row
           above now prints, so a reader meets one vocabulary rather than two for one fact.
           `visits` IS THE WEAKER CONDITION AND THE MESSAGE SAYS SO: engine_orphan_seed wants a flow with
           NOTHING left, while a completed unit of work is any program, job, delivery or lifecycle stage that
           ended (flow.h). So `vis_max` is an UPPER BOUND on how close this run came to the ask — at 0 no
           member has finished anything at all and the ask is unreachable by arithmetic, and above 0 it was
           reachable and not reached, which are different findings taking different work. */
        orphan_k = snprintf(orphan_why_, sizeof orphan_why_,
                 "NOT ASKED AND THE LADDER WAS NEVER DESCENDED: no flow of this run has run out of work yet, so "
                 "the frontier has never reached the question orphan-invoke answers (engine_orphan_census: "
                 "asked=0, driven=0; unframed_steps=0). That is the SCHEDULE, and it is upstream of EVERY arm "
                 "of flow_step's work ladder rather than of any one of them — no dispatch has entered the block "
                 "those arms live in, so no arm can have held a member back and the question is about the pick "
                 "and the mint. It says nothing about the take, the drive or this endpoint. THIS ARM IS THE "
                 "DECISIVE ONE OF THE PAIR: `unframed_steps` is per-INSTANCE and the ask is per-SESSION, so a "
                 "zero descent bounds every session there has been and a nonzero one is only a floor. WHERE THE "
                 "FRONTIER STANDS: %ld members, %ld of them never once handed the thread, and the furthest "
                 "member has completed %lld units of work — a WEAKER condition than running out of work, so "
                 "that last number is an UPPER BOUND on how close this run came to the ask. The seven orphan "
                 "rows are 0 together for this one reason",
                 orph_members, orph_never, orph_vis_max);
    /* AND THE OTHER STATE THAT ZERO IS, WHICH THIS TABLE USED TO REPORT AS THE ONE ABOVE IT AND WHICH THE ONE
       ABOVE IT USED TO DENY WAS POSSIBLE. The retired sentence read "a timer, a rendering opportunity, an owed
       reply and a close request sit BELOW it and cannot hold one back from the ask", and it is recorded in its
       own words because it was TRUE of one seed placement and is the reading a reader re-derives from the
       rung's old seat. The owner's ordering moved the seed BELOW the three clock-driven sources, so two of the
       four things that sentence cleared now stand ABOVE the rung and a third joined them — and the sentence
       went on being EMITTED into every log, telling its reader that the one cause it could not be was the one
       the reorder had just made live. A diagnostic that forecloses the true reading is worse than a silent
       row: it sends the next reader to the pick and the mint when the answer is the ladder's own order.
       NO RUNG IS ENUMERATED HERE, WHICH IS THE OTHER HALF OF THE REPAIR AND NOT A HEDGE. solver/result.c
       records that a site outside solver/engine.c has now been wrong about that list TWICE, in opposite
       directions, from two seed placements, and asks for exactly this: a site that names the DISCRIMINATOR and
       leaves the list to the file the ladder is in. `stepUnitRuns` names the arm that took the descents and
       engine.c's clock-arrival counters say whether the boundary was reached, so the list is READ rather than
       remembered and this sentence cannot go stale against a reorder again. */
    else if (orphans_asked == 0)
        orphan_k = snprintf(orphan_why_, sizeof orphan_why_,
                 "NOT ASKED THOUGH THE LADDER WAS DESCENDED %ld TIME(S): flows DID reach the block "
                 "engine_orphan_seed's rung is in, and the rung was never reached — so an arm ABOVE it took "
                 "every descent (engine_orphan_census: asked=0, driven=0). That is the LADDER'S ORDER and NOT "
                 "the pick: the seed sits below the three clock-driven sources, so the arm that took them is "
                 "named by `stepUnitRuns` in the result document and whether the clock boundary was reached at "
                 "all is solver/engine.c's clock-arrival count. Read those before reading this as a fact about "
                 "the take, the drive or this endpoint, and read the descent count as a FLOOR: it is "
                 "per-INSTANCE where the ask is per-SESSION, so on a host that opens more than one session the "
                 "descents it counts need not belong to the session whose ask is 0. WHERE THE FRONTIER STANDS: "
                 "%ld members, %ld of them never once handed the thread, furthest member %lld completed units "
                 "of work. The seven orphan rows are 0 together for this one reason",
                 orph_lad.unframed_steps, orph_members, orph_never, orph_vis_max);
    else if (orphans_driven == 0)
        orphan_k = snprintf(orphan_why_, sizeof orphan_why_,
                 "ASKED %ld TIMES AND DROVE NOTHING: a flow did run out of work and no walk found an untaken "
                 "body, while this document declares seven functions nothing calls. That is the TAKE — "
                 "JS_OrphanTakeOne's `entered`/`is_program`/bytecode filter, or the orphan-generation memo "
                 "answering for a heap that has moved — and not the schedule and not this endpoint. THE "
                 "MEASURED FIRST CAUSE IS THE FILTER'S DOMAIN: the walk enumerates live function OBJECTS, so "
                 "a body whose only closure was already released is invisible to it — see the residual at "
                 "solver/engine.c's take for the controlled pair that established it",
                 orphans_asked);
    else
        /* THE FOURTH STATE engine.h NAMES AND NEITHER OF US CAN REACH, quoted here at the strength it is owed
           rather than restated as a fact: "a drive NEVER GIVEN THE THREAD is a pick-order problem (a weight),
           and one PICKED AND CUT SHORT before it reached its call is a dwell or preemption-granularity
           problem", and the field that would separate them must be one a FORK DOES NOT COPY. The frontier
           numbers below do not separate them either — they are about the whole frontier and not this drive —
           so they are printed as CONTEXT and the sentence keeps saying it does not know which. */
        orphan_k = snprintf(orphan_why_, sizeof orphan_why_,
                 "%ld bodies WERE driven (asked %ld times) and this statement's endpoint is not on the surface: "
                 "either this drive is seeded and has not been picked, or it ran and emitted nothing. This "
                 "clause is about THIS row — orphan-invoke itself is answered by whichever of the seven are 1. "
                 "CONTEXT, about the frontier and not about this drive: %ld members, %ld never once handed the "
                 "thread, furthest member %lld completed units of work",
                 orphans_driven, orphans_asked, orph_members, orph_never, orph_vis_max);
    /* THE CUT THIS DIAGNOSTIC HAD NO ASSERT AGAINST, and its tail is the same load-bearing half that
       fork_row_impl's two asserts protect: whichever branch composes it, the LAST clause is what says which
       of the states the seven zeros are in. A silent cut leaves seven rows naming an endpoint and no longer
       naming the state, which is the folded answer this whole clause exists to refuse. */
    DCHECK(orphan_k > 0 && (size_t)orphan_k < sizeof orphan_why_,
           "the shared orphan diagnostic did not fit its buffer and was CUT — the tail of every one of its "
           "FOUR branches is what separates the schedule from the ladder's order from the take from this "
           "endpoint, so what survived is seven rows at 0 with the distinction between them deleted; raise "
           "orphan_why_[] here. THE COUNT IS FOUR AND NOT THREE because the not-asked state was split on the "
           "ladder's own descent count, and a count written into a message is a thing the next split makes "
           "wrong — so the branch it names is checked against the chain above rather than against this number");
    orphan_why = orphan_why_;
    const Probe rows[] = {
        /* THE SEVEN ORPHAN ROWS SHARE ONE `why`, AND IT IS THE ONLY THING THAT MAKES THEIR 0 ACTIONABLE — see
           where it is composed above. Each row still names its own endpoint; what the shared clause adds is
           which of the schedule, the take and this drive the 0 belongs to, which no per-endpoint test can
           reach because the answer is not in the document at all. */
        { "orphan", orphan_driven, "orphanNeverCalled", SESS_EXPLORE, orphan_why },
        /* `orphan-gate` IS GATED ON `orphan` FOR THE SAME REASON `injected-script-el` IS GATED ON ITS OWN PAIR,
           and the entailment is stronger here than the one the two date rows already declare: those two are a
           DIFFERENT BODY from this one, so `orphan == 0` reaches them only through the premise that no body was
           driven at all — which `orphan == 0` does not establish, since the take could hand over `orphanDate`
           and not this function. These two are ONE BODY. `/api/orphan/report` is its FIRST statement and
           UNCONDITIONAL; `/api/orphan/admin-only` is behind `role === 'admin'` INSIDE it. So `orphan-gate == 1`
           means the body ran, and a body that ran emitted the report first — the document's own comment says so
           in as many words ("a driven orphan that received `undefined` would emit the first and never the
           second"), and an abort between the two emits NEITHER, which is what every row here already relies on.
           `orphan == 0` therefore entails this row's 0 under every reading.
           IT WAS UNDECLARED, WHICH IS EVIDENCE INFLATION AND NOT UNTIDINESS: a reader meeting the orphan rows
           at 0 counted these two as two findings where the mechanism is one, and this file's own table declares
           the WEAKER entailment two rows down while leaving the stronger one implicit. A count of signals is
           the denominator of everything a reader concludes about how much is wrong, so the declaration is worth
           more than the row — and it costs nothing, because the gate only ever suppresses a zero: where the
           body DID run, `orphan` is 1, the gate is open, and this row reports the fork independently, which is
           the one thing it exists to say. */
        { "orphan-gate", orphan_gate, "orphanNeverCalled", SESS_EXPLORE, orphan_why, .gate = "orphan" },
        { "orphan-loop", orphan_loop, "orphanLoops", SESS_EXPLORE, orphan_why },
        { "orphan-ident", orphan_ident, "orphanIdentity", SESS_EXPLORE, orphan_why },
        { "orphan-ccode", orphan_ccode, "orphanCharCode", SESS_EXPLORE, orphan_why },
        { "orphan-update", orphan_update, "orphanUpdate", SESS_EXPLORE, orphan_why },
        { "orphan-clamp", orphan_clamp, "orphanClamp", SESS_EXPLORE, orphan_why },
        /* THE ENTAILMENT IS BETWEEN THE TWO DATE ROWS AND IS ONE-DIRECTIONAL, BECAUSE IT IS A FACT ABOUT
           THIS BODY'S ORDER. `orphanDate` constructs BOTH `Date`s first and then emits `date1` and `datef`
           as two unconditional statements in that order, so `datef` cannot be answered by a run that did
           not answer `date1`, and the converse is REACHABLE: a body that aborts between the two fetches, or
           whose `'' + u` reaches a `toString` over an unknown year, emits the first and not the second. So
           `datef` is gated on `date1` and `date1` is gated on NOTHING — its 0 is a finding of its own.
           THIS READ `.gate = "orphan"` ON BOTH ROWS AND IS REWRITTEN RATHER THAN DELETED, because the
           argument for it is the one a reader re-derives: it said that if no body was driven at all these
           two are 0 for that reason and for no reason of their own, so summing them would be one fact
           counted twice. That is sound about the PREMISE and false about the row that establishes it —
           `orphan` is `orphanNeverCalled`, a DIFFERENT BODY, so `orphan == 0` never established "no body was
           driven at all" and the take could hand over one body and not the other. It was not a latent
           mis-declaration either: the entailment assert in probes_report ABORTED the native smoke on it,
           naming both rows, on the first build that drove enough orphans to tell them apart.
           `orphan_why` still carries the split between the schedule, the take and the row. */
        { "orphan-date1", orphan_date1, "orphanDate", SESS_EXPLORE, orphan_why },
        { "orphan-datef", orphan_datef, "orphanDate", SESS_EXPLORE, orphan_why, .gate = "orphan-date1" },
        /* The per-timeline `entered` mark (fixture/orphan.h's `orphanSibFork`). `sib-ran` is the witness that arm
           `a` ran the body; `sib-other` is the positive control, `b`'s own closure driven although `a` ran the
           body, gated on the witness because without it nothing was run to hide `b`'s closure; `sib-refused` is
           the negative control, `a`'s closure never driven, reached through the positive because a run that drove
           nothing refuses everything. */
        { "orphan-sib-ran", orphan_sib_ran, "orphanSibFork", SESS_EXPLORE, orphan_why },
        { "orphan-sib-other", orphan_sib_other, "orphanSibBody", SESS_EXPLORE, orphan_why,
          .gate = "orphan-sib-ran" },
        { "orphan-sib-refused", orphan_sib_refused, "orphanSibBody", SESS_EXPLORE,
          "a driven arm emitted /api/orphan/sib-a-driven: arm `a`'s closure of orphanSibBody, which `a` had run, "
          "was taken — in `a` (its `entered` mark was not set where `a` ran it) or in another timeline (the "
          "take's timeline filter let it through)", .reach = "orphan-sib-other" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_orphan);
