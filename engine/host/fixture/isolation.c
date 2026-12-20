#include "test_forced_rows.h"

/* The rows of the `isolation` document (fixture/isolation.h). */
static void probes_isolation(const char *js, Probe *tab, int *n) {
    /* ─── THE `if (cfg.admin)` FAMILY, AND THE RUNG IT NEVER HAD ────────────────────────────────────────────
       SEVEN rows hang off ONE statement — the fork and the three read-backs immediately after it — and every
       one of them was a CONJUNCTION OVER BOTH ARMS with nothing underneath it. So all seven read 0 for a
       public arm that was never SCHEDULED exactly as they read 0 for a public arm whose DOM delta was lost,
       and 0 for a read-back statement that never ran at all. §@S names that as the defect in its own words —
       "a candidate killed by a gate must be distinguishable from one a filter ate and from one that was never
       scheduled … three states behind one answer" — and this file already answers it EVERYWHERE ELSE:
       `td_reach` separates "the arm answered wrongly" from "the statement never began", `base_fork` is the
       control that makes the accessor ladder mean the accessor, `con_threw` keeps a green consequence from
       being what a statement that never ran produces. This family is the oldest in the document and is the
       one that never got the rung, and the cost was paid rather than imagined: a reading of the census took
       `dom-attr`/`dom-node`/`accessor` at 0 beside a `role-public` it read as 1 to mean the public arm had
       "reached its fetch and not survived the three writes beside it" — a per-flow DOM-isolation finding,
       inferred from rows that cannot state one. AND THE READING'S OWN PREMISE DID NOT REPRODUCE, which is the
       sharper half: across the two smoke logs on disk when this was checked, `role-public` was 0 in ALL 515
       census samples they contain — so the 1 the inference rested on is not a number those runs produce, and
       nothing in the census said which state any given sample was in.

       AND THE ROW THAT MADE THAT READING POSSIBLE WAS NOT MEASURING THIS STATEMENT AT ALL. `role_admin` and
       `role_public` were `strstr(js, "admin")` and `strstr(js, "public")` — unanchored bare words over the
       whole result document, which is precisely the term the record readers' own banner was written against.
       `admin` is a substring of `/api/orphan/admin-only`, of `/api/admin/audit-log` and of
       `/routes/us-west-2/admin`, so `role-admin` was 1 WHENEVER `orphan-gate` WAS — ENTAILED by a row about a
       different capability, and the entailment is not a worry about what could happen: one of those two logs
       carried `role-admin=1` in all 343 of its samples beside `merged=0` AND `lazy=0`, which together say
       NEITHER ARM of this statement emitted anything in that run, and `orphan-gate=1` in the same 343.
       `public` happens to be unique in this document, so the pair was ASYMMETRIC — one half could not fail
       and the other could — and the two together read as "the admin arm ran, the public one did not" on
       evidence for neither. That is the plausible-datum defect with a probe's name on it, and the fix is the
       one the helpers above already exist for: scope the claim to the RECORD and the PARAM it is about. */
    const char *bootfork_why = NULL;
    int bootfork_tt = 1;
    const int bootfork_decided = tf_boot_fork(&bootfork_tt, &bootfork_why);
    int role_admin  = param_value_is(js, "/api/data", "role", "admin");
    int role_public = param_value_is(js, "/api/data", "role", "public");
    /* …AND THE RUNG THE OLDEST FAMILY IN THIS DOCUMENT NEVER HAD, WHICH IS THE SAME ONE EVERY `*fork` ROW GOT
       ABOVE. `role-public` is §Boot's own claim — "boot's own `if(__FLAGS.admin)` FORKS a true-arm sibling in
       the same run" — so a 0 here is the headline capability not working, and it was a BARE 0 with nothing
       under it: unreachable statement, unforked branch, unscheduled sibling and lost delta all printed as one
       digit and no sentence. It is spelled as this ladder rather than as a FORK_ROW because the two ints are
       ALSO clauses of the three DOM ladders below, which need them separately; the states and their wording
       are the same, and probe_frontier_state is the one place either of them reads the frontier.
       THE SECOND CLAUSE IS `role_admin` AND IT IS NOT REDUNDANT WITH THE FIRST, which is what makes this a
       ladder rather than a restatement: `/api/data` existing says a flow reached the statement, and the ADMIN
       value on it says WHICH arm did — so `record present, admin absent` is a run whose primary took the else
       arm, and reading its `role-public` 0 as a lost sibling would have the two arms exactly backwards. */
    const char *role_public_why = NULL;
    static char role_public_buf[512];
    if (!role_public) {
        long never = 0, members = 0;
        long long vis_max = 0;
        int state = probe_frontier_state(&never, &members, &vis_max);

        if (!strstr(js, "\"/api/data\""))
            role_public_why = "NOT REACHED: there is no /api/data record at all, so neither arm of "
                              "`if(cfg.admin)` has emitted and this run did not answer the statement — that "
                              "is the SCHEDULE, and it says nothing about whether boot forked";
        else if (!role_admin)
            role_public_why = "the /api/data record exists and carries NEITHER `admin` NOR `public` — the "
                              "statement was reached and its `role` came out as something else, so this is "
                              "the concolic having been lost between `cfg.admin` and the param, not a "
                              "sibling that did not run";
        /* …AND THE RUNG THAT NOW STANDS ABOVE THE SCHEDULE ONES, because it names a state they cannot: a
           sibling that was never CREATED is not one that is unserved, and every sentence below this line is
           about serving. `boot-fork` carries the diagnosis; this clause only routes to it, so the two cannot
           drift into two paraphrases of one finding.
           IT ASKS THE STATE AND NOT THE ROW, WHICH IS THE HALF THAT WAS WRONG. `!bootfork_tt` stood here, and
           it is 0 for a branch that forked and was EVICTED from a full census and for one filed under a
           shape — in both of which a sibling EXISTS and the schedule clauses below are exactly the right
           reading. Routing on the row therefore withheld them in two of the three states they are for, and
           told the reader there was no sibling in the two where there was one. */
        else if (bootfork_decided)
            role_public_why = "the public arm is missing and the branch it would have come from was DECIDED "
                              "rather than forked — `boot-fork` on this same line carries the diagnosis. "
                              "Nothing below here is about the schedule, because there is no sibling for the "
                              "schedule to have failed to run";
        else if (state == 1) {
            int k = snprintf(role_public_buf, sizeof role_public_buf,
                     "the admin arm emitted and the public arm has not — AND THIS RUN CANNOT SAY WHY: %ld of "
                     "this frontier's %ld members have never once been handed the thread and the furthest of "
                     "them has completed %lld units of work, so the else-arm sibling may simply be one of "
                     "them. Read as a fork that never happened or a delta that was lost, this 0 is a claim "
                     "the run has not made", never, members, vis_max);
            DCHECK(k > 0 && (size_t)k < sizeof role_public_buf,
                   "the role-public schedule diagnostic did not fit its buffer and was CUT — its tail is the "
                   "sentence that withholds the two readings the numbers do not support, so what survived "
                   "would be the two numbers and the readings back again");
            role_public_why = role_public_buf;
        } else if (state == 2) {
            int k = snprintf(role_public_buf, sizeof role_public_buf,
                     "the admin arm emitted and the public arm has not, and this frontier is STILL LIVE: each "
                     "of its %ld members has been handed the thread at least once, so nothing is starved, but "
                     "the furthest of them has completed only %lld units of work and the else arm may be short "
                     "of its own fetch. It becomes a statement about the boot fork when the frontier drains",
                     members, vis_max);
            DCHECK(k > 0 && (size_t)k < sizeof role_public_buf,
                   "the role-public live-frontier diagnostic did not fit its buffer and was CUT — its tail is "
                   "what says the row is not yet about the boot fork, which is the whole of the clause");
            role_public_why = role_public_buf;
        } else
            role_public_why = "the admin arm emitted, the public arm did not, and this frontier has DRAINED: "
                              "nothing is left that could still produce it. §Boot's own sentence — boot's "
                              "`if(__FLAGS.admin)` FORKS a true-arm sibling in the same run — is what this "
                              "row asserts, so the else arm either never forked or forked and lost its delta";
    }
    /* Records, not spellings: a record states its address twice, as `url` and as its `addressSpans` text. */
    EmittedRec data_recs[EMITTED_REC_MAX];
    int data_count = emitted_records(js, "/api/data", data_recs, EMITTED_REC_MAX);
    /* AND THE MERGE, WHICH ONE RECORD ALONE DOES NOT PROVE. `data_count == 1` is what a merge across two flows
       produces AND what a SINGLE arm produces, so the row whose whole claim is the merge was satisfied by
       exactly the state that refutes it — measured, in 170 of one log's 171 samples: `merged=1` beside
       `role-public=0`, one record carrying one arm, reported as the merge of two. The merge is ONE record
       carrying BOTH values; anything weaker is the two rows above, which say it better. */
    /* …AND THE `why` THIS ROW STILL DID NOT HAVE, which is the same rung its neighbours were all given and
       is why it is a THIRD 0 for two facts. `merged` is a strict conjunction of `role-admin` and
       `role-public` plus ONE new bit, so whenever either neighbour is 0 this row is 0 FOR THEIR REASON and
       says nothing whatever about the merge — and it printed as a bare digit beside them, which is exactly
       how a reader comes to count three independent mechanism readings where there is one. This file already
       DELETED `dom-tt` for being "the AND of the two rows either side of it"; the difference here is that the
       extra conjunct is a real claim, so the repair is the ladder rather than the deletion. The last clause
       is the only one of the three that is about the merge. */
    const char *merged_why = NULL;
 int merged = 1;
    fold_row(&merged, &merged_why, role_admin,
             "the admin arm has not emitted, so there is no second value for a merge to have joined — this "
             "row is `role-admin` restated and is not about the merge");
    fold_row(&merged, &merged_why, role_public, role_public_why);
    fold_row(&merged, &merged_why, data_count == 1,
             "BOTH arms emitted and `/api/data` has more than one record — the two flows wrote "
             "SEPARATE records where the merge is one record carrying both values. This is the only clause "
             "of this row that is a finding about the merge");
    int pinned = strstr(js, "/api/region/us-east-1") != NULL;
   /* EQ gate concretized region to the REAL value */
    int lazy = strstr(js, "/api/admin/audit-log") != NULL;
   /* endpoint reachable ONLY via the admin-arm lazy chunk */

    /* DOM TIME-TRAVEL: the two flows forked at if(cfg.admin) wrote 'data-tt' on the SHARED <body> to DIFFERENT
       values, then AFTER the fork each read it BACK into /api/whoami?tt=. Both ttADMIN and ttPUBLIC present ⇒
       each flow saw ITS OWN document (per-flow DOM delta swapped on context-switch). If DOM isolation were
       broken, one flow would read the other's write and only ONE value would survive.
       EACH OF THE THREE IS A LADDER NOW, and the order of its clauses is the whole point: the read-back
       statement's own record FIRST (it ran at all), then the ARM (this arm emitted, so its write happened),
       and only then the VALUE (the write reached its own read-back). A 0 at clause 1 is about the fixture, a 0
       at clause 2 is about the SCHEDULE — a sibling still parked on a frontier that has not drained is the
       ordinary state of a live sample, not a defect — and a 0 at clause 3 is the per-flow DOM finding, which
       is the only one of the three that is one. `fold_row` keeps the FIRST failing clause, so the row now
       prints WHICH.

       RESIDUAL, and it is the value clause of all three ladders. WHAT IS NOT COVERED: clause 2 reads the arm's
       own `fetch`, which this statement runs AFTER its three writes and BEFORE the read-back on the next line,
       so between those two emissions the arm has satisfied clause 2 and cannot yet satisfy clause 3 — and a
       sample taken in that window prints the clause-3 text, which asserts a DOM defect, for a flow that is
       merely preempted mid-statement. The rows are RIGHT at drain and ambiguous only while the frontier is
       live, which is why this is named rather than crashed: there is nothing wrong to abort on. WHAT THE NEXT
       DIFF BUILDS: a clause between 2 and 3 that reads the arm's own PROGRESS PAST the read-back rather than
       up to it — the read-back endpoint carrying an entry FROM THIS ARM, which needs the emitted record to
       distinguish which flow wrote which value and today it does not; that is an engine-side field and not a
       spelling available here. HOW ITS ABSENCE WOULD SHOW: a `dom-attr` sample printing the clause-3 text
       while a LATER sample of the same run prints nothing at all — a per-flow DOM delta that is lost does not
       repair itself, so a clause-3 message that stops appearing without the row going 1 was this window and
       never a finding. Read the LAST sample of a drained run; a clause-3 message from a mid-run sample of an
       undrained one states less than it says. */
    const char *domattr_why = NULL, *domnode_why = NULL, *accessor_why = NULL;
    int dom_attr = 1, dom_node = 1, accessor_tt = 1;
    fold_row(&dom_attr, &domattr_why, !!strstr(js, "\"/api/whoami\""),
             "the read-back statement never ran: there is no /api/whoami record at all, so the arm and value "
             "clauses below are about this fixture and not about the DOM delta");
    fold_row(&dom_attr, &domattr_why, role_admin,
             "the admin arm of if(cfg.admin) has not emitted, so there is no ttADMIN write to read back — a "
             "sibling still parked on an undrained frontier reads exactly like this, and neither is a DOM "
             "finding");
    fold_row(&dom_attr, &domattr_why, role_public,
             "the public arm of if(cfg.admin) has not emitted, so there is no ttPUBLIC write to read back — "
             "the SCHEDULE, not per-flow DOM isolation");
    fold_row(&dom_attr, &domattr_why, param_value_is(js, "/api/whoami", "tt", "ttADMIN"),
             "the admin arm ran and its setBodyAttr('data-tt','ttADMIN') did not reach its OWN read-back: the "
             "flow's DOM delta was unapplied before getBodyAttr, or the read went to the baseline document");
    fold_row(&dom_attr, &domattr_why, param_value_is(js, "/api/whoami", "tt", "ttPUBLIC"),
             "the public arm ran and its setBodyAttr('data-tt','ttPUBLIC') did not reach its OWN read-back: "
             "the flow's DOM delta was unapplied before getBodyAttr, or the read went to the baseline "
             "document");
    /* NODE-INSERT time-travel: each flow appended its OWN child; both marks present ⇒ neither flow's inserted
       node leaked into the other's tree (the kind-1 insert delta reverts per-flow). */
    fold_row(&dom_node, &domnode_why, !!strstr(js, "\"/api/kid\""),
             "the read-back statement never ran: there is no /api/kid record at all");
    fold_row(&dom_node, &domnode_why, role_admin && role_public,
             "one arm of if(cfg.admin) has not emitted, so one appendChild never happened — the schedule, not "
             "the insert delta");
    fold_row(&dom_node, &domnode_why, param_value_is(js, "/api/kid", "mark", "kidADMIN"),
             "the admin arm's appended child is not its own last child: its kind-1 insert delta did not "
             "survive to lastChildMark()");
    fold_row(&dom_node, &domnode_why, param_value_is(js, "/api/kid", "mark", "kidPUBLIC"),
             "the public arm's appended child is not its own last child: its kind-1 insert delta did not "
             "survive to lastChildMark()");
    /* ACCESSOR time-travel: each flow assigned rx.flag (an accessor) -> its setter wrote rx._f, isolated per
       flow; reading rx.flag back gives its OWN value. Both flagADMIN and flagPUBLIC present ⇒ the accessor is
       skipped by capture (only the backing _f slot reverts) — no setter re-invocation corruption. */
    fold_row(&accessor_tt, &accessor_why, !!strstr(js, "\"/api/flag\""),
             "the read-back statement never ran: there is no /api/flag record at all");
    fold_row(&accessor_tt, &accessor_why, role_admin && role_public,
             "one arm of if(cfg.admin) has not emitted, so one rx.flag assignment never happened — the "
             "schedule, not the accessor-skip in cow_unapply");
    fold_row(&accessor_tt, &accessor_why, param_value_is(js, "/api/flag", "v", "flagADMIN"),
             "the admin arm assigned rx.flag and read back something else — cow_unapply re-invoked the setter "
             "instead of reverting the backing _f slot, or the arms shared one _f");
    fold_row(&accessor_tt, &accessor_why, param_value_is(js, "/api/flag", "v", "flagPUBLIC"),
             "the public arm assigned rx.flag and read back something else — cow_unapply re-invoked the "
             "setter instead of reverting the backing _f slot, or the arms shared one _f");
    /* ASYNC-AS-FLOW: each flow's promise .then reaction fired under its OWN COW -> both thenADMIN and thenPUBLIC
       present ⇒ microtask reactions run as first-class per-flow flows (not a dropped/global-drained job). */
    const char *async_why = NULL;
 int async_tt = 1;
    FORK_ROW(js, &async_tt, &async_why, "/api/then", "v",
             "the per-flow microtask reaction, which is what makes a `.then` fire under the COW of the flow "
             "that queued it rather than out of one globally drained job list",
             "thenADMIN", "thenPUBLIC");
    /* AWAIT + FORK: the ternary (cfg.admin) is a concolic branch INSIDE the nested async function, so it forks
       via a deep SNAPSHOT fork of the async body's live tramp chain (clone_deep_flow: the async frame's state is
       cloned from async_data->func_state.frame with a FRESH promise capability — never a re-run). Both awADMIN and
       awPUBLIC present ⇒ await suspend/resume works AND the deep async-branch fork is correct per flow. */
    const char *await_why = NULL;
 int await_tt = 1;
    FORK_ROW(js, &await_tt, &await_why, "/api/await", "w",
             "clone_deep_flow's deep snapshot of the async body's live tramp chain, which is what forks a "
             "concolic branch INSIDE a suspended async frame with a fresh promise capability",
             "awADMIN", "awPUBLIC");
    /* ASYNC-AS-CALLER deep fork: the concolic branch is in a HELPER called by the async body (chain base->async->
       helper), so the async frame is a mid-chain CALLER whose func_state.frame is the deeper frame's caller buffer.
       Both acADMIN and acPUBLIC ⇒ clone_deep_flow sourced the async caller's stack correctly (tramp_buf_base). */
    const char *asynccall_why = NULL;
 int asynccall_tt = 1;
    FORK_ROW(js, &asynccall_tt, &asynccall_why, "/api/asynccall", "w",
             "clone_deep_flow's sourcing of an async frame that is a mid-chain CALLER (tramp_buf_base), which "
             "is what forks a branch taken in a helper the async body called",
             "acADMIN", "acPUBLIC");
    /* ASYNC THROW: a heap-resident async body that throws becomes a REJECTED promise; the .catch reaction fires
       and records /api/caught — proving the exception unwind of an async tramp frame (reject, not propagate). */
    const char *async_throw_why = NULL;
 int async_throw = 1;
    fold_row(&async_throw, &async_throw_why, !!strstr(js, "\"/api/caught\""),
             "NOT REACHED: there is no /api/caught record at all, so the rejected promise's .catch reaction "
             "never ran. That is the SCHEDULE");
    fold_row(&async_throw, &async_throw_why, param_value_is(js, "/api/caught", "e", "asyncThrew"),
             "the .catch reaction RAN and /api/caught's `e` does not carry `asyncThrew` — the async tramp "
             "frame's unwind rejected with something other than the value the body threw");
    /* ASYNC LOOP + PREEMPT: an async body with a loop is preempted mid-iteration; the deep-preempt stashes and
       rebuilds the whole TrampFrame chain (incl. async_data), so it resumes correctly. s=0+..+24=300. */
    const char *async_preempt_why = NULL;
 int async_preempt = 1;
    fold_row(&async_preempt, &async_preempt_why, !!strstr(js, "\"/api/asyncloop\""),
             "NOT REACHED: there is no /api/asyncloop record at all, so the preempted async body never "
             "reached its fetch. That is the SCHEDULE");
    fold_value_only(&async_preempt, &async_preempt_why, js, "/api/asyncloop", "s", "2000",
                    "the async body RAN and /api/asyncloop's `s` is not exactly `2000` — the deep-preempt rebuilt "
                    "the TrampFrame chain at some other iteration, so the loop resumed short of its end or ran an "
                    "iteration twice. Asked as `_only` because the sum is a value the code DETERMINED: a SECOND "
                    "entry means the flow forked where this statement cannot");
    /* DELETE ISOLATION: the gamma-true flow deletes a SHARED baseline object's key; the gamma-false flow must
       still see keepVAL. Both present ⇒ the delete time-travels. FAILS under the snapshot fork (it shares the
       flow_local object across siblings) — a real unsoundness this asserts LOUD rather than leaving unchecked. */
    const char *delete_iso_why = NULL;
 int delete_iso = 1;
    FORK_ROW(js, &delete_iso, &delete_iso_why, "/api/tok", "t",
             "the delta's capture of a slot REMOVAL on a shared baseline object, which is what leaves the "
             "sibling arm still reading the key this arm deleted",
             "wasDeleted", "keepVAL");
    /* THE SAME ISOLATION OVER THE EXOTIC GLOBAL, which is a different code path and not a second spelling of the
       row above. A slot removal on the global misses the shape (the name is not one of the Window class's
       supported indices) and reaches the exotic [[Delete]] dispatch, which the swap must not consult: 10.5.10
       [[Delete]] step 7's trap is the page's own code and every host class's hook is a VIEW over storage that is
       captured on the object that owns it, so consulting either removes state the delta never named. gdSOLE on
       BOTH arms says each flow read back its own creation AND that neither absent-slot delete left a slot
       standing for the sibling. */
    const char *global_delete_why = NULL;
 int global_delete = 1;
    FORK_ROW(js, &global_delete, &global_delete_why, "/api/gdel", "v",
             "the delta's capture of a slot removal on the EXOTIC global, which reaches 10.5.10 [[Delete]] and "
             "must not consult a hook that is a VIEW over storage the delta never named",
             "gdADMINgdSOLE", "gdPUBLICgdSOLE");
    /* FLOW-LOCAL post-fork isolation: an object created before a concolic fork (flow_local at creation) is SHARED
       by the snapshot; each arm's mutation must be per-flow. Both values present ⇒ cow_delta_fork's forked=1 keeps
       post-fork flow_local mutations captured — no leak (the older 'snapshot shares flow_local (unsound)' claim). */
    /* THE SUBJECT NAMES WHAT A 0 HERE WOULD MEAN AND NO LONGER NAMES A CAPTURE, because this row cannot be
       about one: its object is flow-PRIVATE in both arms (the statement says why), so no capture runs under
       it and a leak has nothing to travel through. Both arms reaching their own fetch is what it establishes. */
    /* THE COUNTED HALF: what each arm's flow-private writes added to its delta head (`priv`, the negative control,
       0 when they are skipped) and what one write to a baseline object added (`pub`, the positive control). */
    const char *floc_count_why = NULL;
    int floc_count = 1;
    fold_value_only(&floc_count, &floc_count_why, js, "/api/floc", "pub", "grew",
                    "a write to the baseline object flocB added no entry to the writing flow's delta head, or no arm "
                    "reached /api/floc: the positive control did not count a capture");
    fold_value_only(&floc_count, &floc_count_why, js, "/api/floc", "priv", "0",
             "writes to an object the flow created after its fork added entries to its delta head: cow.c captured "
                    "flow-private state, which no other world can read");
    const char *floc_iso_why = NULL;
 int floc_iso = 1;
    FORK_ROW(js, &floc_iso, &floc_iso_why, "/api/floc", "x",
             "BOTH ARMS REACHING THIS STATEMENT AT ALL — and not a capture, which this row cannot be about",
             "flocADMIN", "flocPUBLIC");
    /* CONCOLIC FORK inside a forEach CALLBACK: the branch forks deep (base->iter-callback frame); clone_deep_flow
       clones the JSArrayEvery cont_state so the sibling continues the iteration on its own. All four combinations
       (feADMIN/fePUBLIC × elements 1,2) ⇒ both arms iterated independently over the full array.
       FOUR WORLDS AND NOT TWO, so the row names all four: the old spelling also asked for the bare `feADMIN`
       and `fePUBLIC`, which are substrings of the four it already required and asserted nothing on top of
       them. What the four say is that EACH arm walked the WHOLE array — an arm that forked and then stopped
       iterating shows up as its element-2 world missing, and the message names which. */
    const char *fefork_why = NULL;
 int fefork_tt = 1;
    FORK_ROW(js, &fefork_tt, &fefork_why, "/api/fefork", "e",
             "clone_deep_flow's clone of the JSArrayEvery cont_state, which is what lets a sibling forked "
             "inside the callback go on iterating on its own",
             "1feADMIN", "2feADMIN", "1fePUBLIC", "2fePUBLIC");
    /* SHARED-ARRAY append isolation: each arm's push into the BASELINE array must be COW-isolated. The values
       are matched WHOLE, so the contaminated join `pushA,pushB` satisfies neither world and the row says which
       one it could not find — the quoted-`strstr` spelling was reaching for whole-value equality and this is
       it, scoped to this endpoint's own param as well.
       "PRE-FORK" IS NOW TRUE OF THE ARRAY AND USED TO BE TRUE OF NOTHING. `pfa` was minted one line above its
       own `if`, ~2100 lines BELOW the document's first `cfg.admin` branch — and a second test of one predicate
       is REFINED rather than forked (solver/decide.c's `decide_arm` asks `concolic_branch_decided` above the
       replay and above the fork), so that `if` forked nothing, each arm minted its own `pfa`, cow.c's
       flow-private test skipped every push, and this row read 1 with the append capture deleted. The array is
       minted in the document's first <script> now, which is the only placement that makes it shared. */
    const char *pushfork_why = NULL;
 int pushfork_tt = 1;
    FORK_ROW(js, &pushfork_tt, &pushfork_why, "/api/pushfork", "a",
             "the fast-array-append capture, which is what isolates each arm's push into the pre-fork array "
             "(a leak joins both arms into one value and neither world is then found)",
             "pushA", "pushB");
    /* SHARED-ARRAY element-overwrite isolation. THE WORLDS NAME BOTH SLOTS BECAUSE THE STATEMENT READS
       BOTH, and what the previous pair asserted was reachability: `owA` and `owB` were each an arm reading
       back the slot that arm had just written, which answers the same bytes whether or not the write was
       captured. The pair below cannot be satisfied that way — a leak composes `owA-owP`, which is neither. */
    const char *owfork_why = NULL;
 int owfork_tt = 1;
    FORK_ROW(js, &owfork_tt, &owfork_why, "/api/owfork", "a",
             "the in-bounds element-overwrite capture, which is what isolates two arms writing one array",
             "owA-ow2B", "ow1B-owP");
    /* MAP fork: clean per-arm result arrays, no dropped element. The two canonical arms are matched WHOLE, so
       a dropped element0 (`-mA2`) is no longer that arm's value and the row names the world it lost. The
       leading-dash clause stays as its own fold because it is a claim about the WHOLE document — a third,
       contaminated record existing beside two correct ones — which no per-endpoint value test can make. */
    const char *mapfork_why = NULL;
 int mapfork_tt = 1;
    FORK_ROW(js, &mapfork_tt, &mapfork_why, "/api/mapfork", "r",
             "clone_deep_flow's clone of the JSArrayEvery cont_state over the shared result array",
             "mA1-mA2", "mP1-mP2");
    fold_row(&mapfork_tt, &mapfork_why, !strstr(js, "\"-m"),
             "a map-callback value BEGINNING with the join separator exists somewhere in this document: an arm "
             "lost element 0 of the shared result array, which is the contamination the two world clauses "
             "above cannot see because each of them is satisfied by a correct sibling");
    /* CONCOLIC FORK inside a synchronously-driven GENERATOR body: the branch forks the tramp-driven generator
       activation (the named nested-activation hold-out). Both ggADMIN and ggPUBLIC present ⇒ a branch inside a
       generator body snapshot-forks per arm, never DFAILs / drives to completion. */
    const char *genfork_why = NULL;
 int genfork_tt = 1;
    FORK_ROW(js, &genfork_tt, &genfork_why, "/api/genfork", "v",
             "the snapshot fork of a tramp-driven generator activation (the alternative is a DFAIL or a "
             "drive-to-completion, and neither leaves a second world)",
             "ggADMIN", "ggPUBLIC");
    /* TWO-BRANCH generator fork: the dedup-REPLACE path (a sibling with a gen_data swap re-forks the same
       generator). All four gate combinations present ⇒ each fork advanced its own per-flow generator state. */
    const char *gen2fork_why = NULL;
 int gen2fork_tt = 1;
    FORK_ROW(js, &gen2fork_tt, &gen2fork_why, "/api/gen2fork", "v",
             "the dedup-REPLACE path, which is what lets a sibling carrying a gen_data swap re-fork the same "
             "generator so each of the four gate combinations advances its own per-flow state",
             "g2:AX", "g2:AY", "g2:PX", "g2:PY");
    /* FOR-OF generator-body fork: the generator object is recovered from the caller stack (caller_sp[forof_off]),
       not a held frame ref. Both ofA and ofP present ⇒ a branch inside a for-of-driven generator body forks per arm. */
    const char *genofork_why = NULL;
 int genofork_tt = 1;
    FORK_ROW(js, &genofork_tt, &genofork_why, "/api/genofork", "v",
             "recovery of the generator object from the caller stack rather than from a held frame reference",
             "ofA", "ofP");
    /* Array.from(GEN) consumer fork: the gen body branches while CONSUMED by Array.from on the tramp
       (CONT_ITER_CONSUME) ⇒ clone_deep_flow's gen-branch cloned the JSIterConsume state so each fork arm
       accumulated its own result independently.
       THIS ROW WAS THE SECOND `mapmutfork`, AND THE COMMENT BELOW NAMED IT AS THE COUNTEREXAMPLE TO ITSELF.
       `afA` and `afP` were matched with an unscoped `strstr` over the whole result document, and `/api/paffork`
       — six statements after this one — emits `pafA` and `pafP`, which CONTAIN them. So both world clauses
       were satisfiable by a DIFFERENT statement's records, and all this row asserted was that an
       `/api/afromfork` record existed at all while `paffork` had produced both of ITS worlds. It could report
       1 with the JSIterConsume clone broken. The token was minted; uniqueness was never a property of minting
       it, only of SCOPING the comparison, which is what param_value_is does. */
    const char *afromfork_why = NULL;
 int afromfork_tt = 1;
    FORK_ROW(js, &afromfork_tt, &afromfork_why, "/api/afromfork", "v",
             "clone_deep_flow's clone of the JSIterConsume state Array.from holds across the generator's branch",
             "afA", "afP");
    /* [...GEN] spread consumer fork: the SPREAD-sink variant of CONT_ITER_CONSUME ⇒ the spread consumer forked
       mid-consume and each arm appended to its own COW-isolated array. */
    const char *spreadfork_why = NULL;
 int spreadfork_tt = 1;
    FORK_ROW(js, &spreadfork_tt, &spreadfork_why, "/api/spreadfork", "v",
             "the SPREAD-sink variant of CONT_ITER_CONSUME, whose arms append to their own COW-isolated array",
             "spA", "spP");
    /* SHARED-SET record isolation: a BASELINE Set, each arm adds a different record ⇒ the map_add capture
       isolated each arm's Set.add (JS_MapDeleteRecord on unapply, JS_MapAddRecord on apply). The read is
       `[...(_sad)][0]`, a POSITION rather than a key, so it is the sibling's record that the second arm sees
       when the capture is missing and one of the two worlds then never appears under either ordering.
       THE SET IS MINTED IN THE DOCUMENT'S FIRST <script> AND USED TO BE MINTED BESIDE THIS `if`, which made
       it flow-private in both arms and this row a reachability test — the placement paragraph is there and
       the reading of `decide_arm` that forces it is at `pushfork` above. */
    const char *setaddfork_why = NULL;
 int setaddfork_tt = 1;
    FORK_ROW(js, &setaddfork_tt, &setaddfork_why, "/api/setaddfork", "v",
             "the map_add capture, which is what isolates two arms adding to one pre-fork Set",
             "sadA", "sadP");
    /* new Set(GEN) consumer fork: the Set iterator-consumer (SET sink) forks mid-consume — fork-safe via the
       map_add COW capture ⇒ each arm consumed into its own COW-isolated Set. */
    const char *setfork_why = NULL;
 int setfork_tt = 1;
    FORK_ROW(js, &setfork_tt, &setfork_why, "/api/setfork", "v",
             "the SET-sink variant of CONT_ITER_CONSUME over the map_add capture",
             "seA", "seP");
    /* SHARED-MAP overwrite/delete isolation: one arm overwrites a BASELINE Map key, the other deletes a
       DIFFERENT one, and the read renders BOTH. Worlds 'mmA-has' and 'base-gone' ⇒ the map_mutate undo-log
       capture isolated each arm's mutation.
       THIS ROW COULD NOT DETECT A LEAK AT ALL AND IT IS WHERE THE DEFECT SHAPE WAS NAMED, so the argument is
       rewritten here rather than deleted — a reader who re-derives the old reasoning writes the old row back.
       Both arms mutated ONE key `'k'` and each read back only `'k'`: the overwrite arm read its own write and
       the delete arm read its own delete, so 'mmA' and 'gone' were both emitted under EITHER ordering with
       the undo log deleted. What it measured was that both arms were REACHED, under a name claiming
       isolation. §Solver-half's own repair for it is the weak family's and is now this row's: EACH ARM
       MUTATES ITS OWN KEY AND READS BOTH, so whichever arm runs second sees the first arm's mutation the
       instant the capture is missing and composes `mmA-gone`, which neither world names.
       AND THE OBJECT IT MUTATES HAD TO MOVE FOR THE READ SHAPE TO MEAN ANYTHING. `_mm` was minted one line
       above its own `if`, ~2100 lines below the document's first `cfg.admin` branch, and a second test of one
       predicate is REFINED rather than forked — solver/decide.c's `decide_arm` asks `concolic_branch_decided`
       above the replay and above the fork, because the other arm is contradicted by the flow's own record and
       a bundle testing one flag in twenty places would otherwise cost a million flows. So that `if` forked
       nothing, each arm minted its OWN Map, and cow.c's flow-private test (`JS_ObjFlowGen(obj) >
       d->fork_gen`) skipped every mutation. A fixed read shape over a flow-private Map is still a
       reachability test; the Map is minted in the document's first <script> now.
       THE EARLIER REPAIRS TO THIS ROW STAND AND ARE WHAT MADE THE REST VISIBLE. `gone` is an ENGLISH WORD
       four earlier statements emit — `/api/cegone?v=isgone`, `&removed=gone`, `&del=gone`, `made77gone` — so
       an unscoped `strstr` for it could not fail here at all, and the three-state fold that separates "never
       reached" from "a world was lost" is what stopped a truncated run reading as a COW regression. Both are
       kept by going through FORK_ROW, which scopes every world to this endpoint's own `v` param with
       `param_value_is` and composes the NOT-REACHED clause from the frontier's measured standing rather than
       from a reader's comparison of neighbouring rows. The three hand-rolled folds this replaces were a
       second spelling of exactly that. */
    const char *mapmutfork_why = NULL;
 int mapmutfork_tt = 1;
    FORK_ROW(js, &mapmutfork_tt, &mapmutfork_why, "/api/mapmutfork", "v",
             "the map_mutate undo-log capture, which is what isolates an overwrite in one arm from a delete "
             "in the other over one baseline Map",
             "mmA-has", "base-gone");
    /* WEAK-COLLECTION ISOLATION — the claims the three rows above make for a STRONG Map and Set, made over a
       WeakMap and a WeakSet, whose records are captured through a JSCowWeakRef cell (a BORROWED key and up to
       two owned values) instead of through a dup of the key. The statement and its baseline collections are
       in the document; the two paragraphs there carry why the collections are minted in the first <script>
       and why each arm reads its SIBLING's key.
       `weak-reach` STANDS FIRST FOR `td-reach`'s REASON, and it is the only row of the five that is not an
       absence. The other four are two-world claims, and a two-world claim at 0 is "never reached" OR "a world
       was lost" — which is exactly the pair §AND-THE-SAME-HOLE-SWALLOWS-A-PREDICTION says a run that never
       entered the code satisfies for free. FORK_ROW separates those two at the row, and this one separates
       them for the FAMILY: it is emitted by the PRE-FORK flow, so its 1 is a positive statement that the
       baseline ran, and a family reading 0 across all five is a statement about the schedule and not about
       the capture. */
    const char *weakreach_why = NULL;
 int weakreach_tt = 1;
    fold_row(&weakreach_tt, &weakreach_why, !!strstr(js, "\"/api/weakreach\""),
             "NOT REACHED: there is no /api/weakreach record at all, so the <script> that mints the baseline "
             "weak collections did not run as far as its own fetch. The four rows below are then reporting on "
             "the SCHEDULE and none of them is evidence about the weak-record capture either way");
    fold_row(&weakreach_tt, &weakreach_why,
             param_value_is(js, "/api/weakreach", "v", "wmWEAKMAPSETBASE"),
             "the baseline <script> RAN and did not answer `wmWEAKMAPSETBASE`. A leading `wmSTRONG` is the "
             "one that matters most: it says the collection ACCEPTED a string key, so it is not weak, "
             "JS_IsWeakCollection answers 0 for it, and the four rows below are asserting the STRONG capture "
             "under weak names. `NOMAP`/`NOSET` is the intrinsic itself missing. `NOBASE` is the overwrite "
             "and delete baseline never written, which makes those two arms ADDs wearing another name and "
             "collapses the three mutation kinds into one");
    /* ADD — cow_capture_map_add's weak arm, whose cell has no BEFORE (its inverse deletes and needs no
       value). A leak makes whichever arm runs second read `wa11`, which is neither world. */
    const char *weakadd_why = NULL;
 int weakadd_tt = 1;
    FORK_ROW(js, &weakadd_tt, &weakadd_why, "/api/weakadd", "v",
             "cow_capture_map_add's weak arm, which is what keeps one arm's NEW WeakMap record out of the "
             "sibling that never set it",
             "wa10", "wa01");
    /* OVERWRITE — the one mutation whose cell holds BOTH values, because an overwrite has a before and an
       after and each is a value the page associated with that key. A leak reads `wo1A-wo2P`. */
    const char *weakover_why = NULL;
 int weakover_tt = 1;
    FORK_ROW(js, &weakover_tt, &weakover_why, "/api/weakover", "v",
             "cow_capture_map_mutate's weak OVERWRITE arm, whose cell carries the before AND the after so a "
             "sibling reads the baseline value under the arm that replaced it",
             "wo1A-wo2B", "wo1B-wo2P");
    /* DELETE — the arm that must carry JS_MAP_POS_TAIL and no position, a weak collection not being iterable;
       JS_MapAddRecord asserts a weak restore never arrives carrying anything else. A leak reads `wd00`. */
    const char *weakdel_why = NULL;
 int weakdel_tt = 1;
    FORK_ROW(js, &weakdel_tt, &weakdel_why, "/api/weakdel", "v",
             "cow_capture_map_mutate's weak DELETE arm, which is what leaves the sibling still finding the "
             "record this arm removed",
             "wd01", "wd10");
    /* THE WEAKSET, WHICH IS THE CLASS ID AND NOT A SECOND SPELLING — the one row that asks
       JS_IsWeakCollection about JS_CLASS_WEAKSET, over an add and a delete in each arm. */
    const char *weakset_why = NULL;
 int weakset_tt = 1;
    FORK_ROW(js, &weakset_tt, &weakset_why, "/api/weakset", "v",
             "JS_IsWeakCollection answering for JS_CLASS_WEAKSET, without which a WeakSet record takes the "
             "STRONG arm and its key is dup'd — pinned for the session rather than isolated",
             "ws1001", "ws0110");
    /* NAMED RESIDUAL — THE COLLECTED-KEY ARM.
       WHAT IS NOT COVERED: every key these five rows use is a `var` of the baseline <script> and stays
       strongly reachable for the whole run, so cow_map_live is TRUE at every apply and every unapply they
       produce. The arm where it is FALSE — a weak key collected between the capture and the swap, which makes
       both the apply and the unapply a no-op, exactly and not lossily, because an unreachable key cannot be
       looked up — is reached by nothing in this fixture. The code is RIGHT for what it does and NARROWER than
       the mechanism: a WeakMap entry exists to die with its key, and no entry these rows make ever does.
       WHAT THE NEXT DIFF BUILDS: a runner-own `gc` on THIS fixture's realm, installed beside `hostRead` and
       wrapping JS_RunGC the way wpt_runner.c installs its own `gc` for the WPT realm. That function is static
       to its own file, so this is a SECOND one and not a call to it. It is a residual rather than a TODO
       because the cost is a design question and not typing: the realm it would go on is the one the SOLVER
       drives, so the name joins the surface a forced flow explores — and wpt_runner.c's own reason for
       keeping it off the browser (a page-visible collector is fingerprintable and this engine does not ship
       one) is a thing to weigh rather than to quote past.
       HOW ITS ABSENCE WOULD SHOW: it is observable AT THESE ROWS — the four two-world rows answer identically
       under a correct collected-key arm and under one that never runs, so a 1 from any of them is not
       evidence about it. The only other instruments that have ever looked at a collected weak key are
       JS_FreeCowWeakRef's neutralised-cell DCHECK and JS_FreeRuntime's gc_obj_list walk, and both run at
       TEARDOWN and both report by staying silent, which is the shape this family was added to stop being the
       whole of the evidence. */
    /* WEB IDL §3.7.9.1 "Default iterator objects"' `index` ACROSS A FORK — the weak family's claim for a
       record behind a CLASS OPAQUE, whose write is seen by no property hook and no engine hook and had to be
       captured at the record's own accessor. One iterator, minted baseline in the document's first <script>,
       stepped to exhaustion by BOTH arms.
       A 0 HERE IS THE TWO STATES FORK_ROW SEPARATES AND NOTHING ELSE, which is why it is spelled as one and
       not as a ladder: the statement is synchronous, it carries no reply and no timer, so "never reached" is
       the schedule and "a world was lost" is the capture. There is no third reading — an arm that runs and
       walks nothing emits its own tag with an EMPTY key string, which is neither world, so the row cannot
       pass on the loss by either ordering.
       ITS SUBJECT IS THE ACCESSOR AND NOT THE LAYOUT, and the difference is worth naming because the layout
       invites the wrong reading: IDL_PAIR_ITER_VALS names `target` alone, and `index` is covered because
       cow_state_save memcpy's the record's BYTES before it dups the named values. So this row is 0 when the
       CAPTURE is missing and stays 1 under every correct reading of what the layout names — a second entry
       added to that list would not make it pass and its absence is not what makes it fail. */
    const char *iteriso_why = NULL;
 int iteriso_tt = 1;
    FORK_ROW(js, &iteriso_tt, &iteriso_why, "/api/iteriso", "v",
             "idl_pair_iter_of's capture of the record Web IDL §3.7.9.1's `index` lives in, which lets two arms "
             "sharing ONE iterator each walk the whole list instead of splitting one enumeration between them",
             "itk1itk2-itADMIN", "itk1itk2-itPUBLIC");
    /* for-await(GEN) consumer fork: the sync gen body branches while driven by the async-from-sync consumer
       (CONT_ASYNC_FROM_SYNC) ⇒ clone_deep_flow cloned the JSAsyncFromSync state with a fresh wrapper promise
       per arm, so each for-await arm delivered its OWN value. */
    const char *afsfork_why = NULL;
 int afsfork_tt = 1;
    FORK_ROW(js, &afsfork_tt, &afsfork_why, "/api/afsfork", "v",
             "clone_deep_flow's clone of the JSAsyncFromSync state, with a fresh wrapper promise per arm",
             "afsA", "afsP");
    /* Promise.all(GEN) consumer fork at index==0: the gen branches during the FIRST .next() before any element
       .then is attached (CONT_PROMISE_ALL) ⇒ clone_deep_flow cloned the JSPromiseAll aggregate fresh per arm,
       so each arm's aggregate resolved with its OWN element. */
    const char *paffork_why = NULL;
 int paffork_tt = 1;
    FORK_ROW(js, &paffork_tt, &paffork_why, "/api/paffork", "v",
             "clone_deep_flow's fresh-per-arm clone of the JSPromiseAll aggregate at index 0, before any "
             "element .then is attached",
             "pafA", "pafP");
    /* Promise.all(GEN) consumer fork at index>0: the gen yields element 0 (p0) THEN branches ⇒ the retained
       pre-fork element wrapper was RE-ATTACHED to the sibling aggregate (each arm's a[0]=='p0' shared, a[1] its
       own) — the deep async-COW re-attach path, not just the index==0 base case. */
    const char *paf2fork_why = NULL;
 int paf2fork_tt = 1;
    FORK_ROW(js, &paf2fork_tt, &paf2fork_why, "/api/paf2fork", "v",
             "the deep async-COW RE-ATTACH of a retained pre-fork element wrapper onto the sibling aggregate, "
             "which is the index>0 case and not paffork's base case",
             "p0-pf2A", "p0-pf2P");
    /* …and nothing beside those two worlds: every arm's Promise.all has both elements, so a value outside them
       (`p0-undefined`) is a sibling aggregate that settled without the element its own generator yielded. */
    const char *paf2whole_why = NULL;
    int paf2whole_tt = 1;
    fold_row(&paf2whole_tt, &paf2whole_why,
             param_value_count(js, "/api/paf2fork", "v") > 0 &&
             param_value_count_of(js, "/api/paf2fork", "v", "p0-pf2A") +
             param_value_count_of(js, "/api/paf2fork", "v", "p0-pf2P") == param_value_count(js, "/api/paf2fork", "v"),
             "a /api/paf2fork value is neither `p0-pf2A` nor `p0-pf2P` (or there is none): an arm's Promise.all "
             "settled without one of the two elements its generator yields, so a forked sibling aggregate lost an "
             "element to its parent's");
    /* reduce ACCUMULATOR fork (CONT_ARRAY_REDUCE): the reducer branches on opaque state mid-fold ⇒
       clone_deep_flow cloned the JSArrayReduce state so each arm threaded its OWN accumulator across both
       elements (never a shared/contaminated acc). */
    const char *redfork_why = NULL;
 int redfork_tt = 1;
    FORK_ROW(js, &redfork_tt, &redfork_why, "/api/redfork", "v",
             "clone_deep_flow's clone of the JSArrayReduce accumulator, which is what threads a separate fold "
             "through each arm rather than one contaminated accumulator through both",
             "r:rA1rA2", "r:rP1rP2");
    const char *rerepfork_why = NULL;
 int rerepfork_tt = 1;
    FORK_ROW(js, &rerepfork_tt, &rerepfork_why, "/api/rerepfork", "v",
             "the JSReRep machine's three per-arm holdings across a @@replace callback — the collected match "
             "array, the captures List and the StringBuffer with its nextSourcePosition",
             "xrrA1yrrA2", "xrrP1yrrP2");
    /* MACHINE-MODE ToPrimitive fork: the JSToPrim driving the page's toString has an OUTER requester (the
       JSArrayJoin machine coercing its separator), and that machine owns no frame — it is reachable only
       through `outer`, so nothing but the requester walk clones it. Each arm must finish its own join with
       its own separator off its own machine. */
    const char *toprimfork_why = NULL;
 int toprimfork_tt = 1;
    FORK_ROW(js, &toprimfork_tt, &toprimfork_why, "/api/toprimfork", "v",
             "the requester walk, which is the only thing that clones a frameless JSArrayJoin machine reached "
             "as the OUTER requester of the JSToPrim running the page's toString",
             "xtpAy", "xtpPy");
    const char *sortbranch_why = NULL;
    int sortbranch_tt = 1;
    fold_row(&sortbranch_tt, &sortbranch_why,
             !!strstr(js, "\"/api/sortbranch\""),
             "NOT REACHED: no /api/sortbranch record at all — NEITHER ordering exists, so no world has run "
             "this statement and this row says nothing whatever about forking inside the comparator. Read it "
             "against the run's standing and against the other two-world rows (fefork, owfork, genfork, "
             "redfork, rerepfork, toprimfork, gcallfork): 0 across all of them is a run that stopped");
    fold_row(&sortbranch_tt, &sortbranch_why, !!strstr(js, "cb0cb1"),
             "the statement ran and only the +1 ordering (cb1cb0) exists: the comparator's -1 arm was LOST — "
             "one world reached the sort and its sibling did not survive the fork inside the comparator body");
    fold_row(&sortbranch_tt, &sortbranch_why, !!strstr(js, "cb1cb0"),
             "the statement ran and only the -1 ordering (cb0cb1) exists: the comparator's +1 arm was LOST — "
             "one world reached the sort and its sibling did not survive the fork inside the comparator body");
    /* generator .next() driven via .call (gci.next.call(gci)): the reflection bypass that previously DFAILed as a
       drive-to-completion is now routed onto do_generator_tramp at do_forward_call. Both gcA and gcP present ⇒ the
       branch inside the .call-driven generator body snapshot-forks per arm, never drives to completion. */
    const char *gcallfork_why = NULL;
 int gcallfork_tt = 1;
    FORK_ROW(js, &gcallfork_tt, &gcallfork_why, "/api/gcallfork", "v",
             "do_forward_call's reshape of `gci.next.call(gci)` onto do_generator_tramp — the alternative is "
             "the drive-to-completion this bypass used to DFAIL as, which leaves one world",
             "gcA", "gcP");
    /* generator .next() via Function.prototype.apply and via Reflect.apply — the two apply-reflection bypasses,
       reshaped at OP_call_method to the [this=gen, next, arg0] shape and routed onto do_generator_tramp. Both arms
       of each ⇒ the apply-driven generator body snapshot-forks per arm, never drives to completion. */
    const char *gapplyfork_why = NULL;
 int gapplyfork_tt = 1;
    FORK_ROW(js, &gapplyfork_tt, &gapplyfork_why, "/api/gapplyfork", "v",
             "OP_call_method's reshape of Function.prototype.apply to [this=gen, next, arg0] onto "
             "do_generator_tramp",
             "gapA", "gapP");
    const char *grefapplyfork_why = NULL;
 int grefapplyfork_tt = 1;
    FORK_ROW(js, &grefapplyfork_tt, &grefapplyfork_why, "/api/grefapplyfork", "v",
             "OP_call_method's reshape of Reflect.apply to [this=gen, next, arg0] onto do_generator_tramp",
             "graA", "graP");
    const Probe rows[] = {

        /* KEYED ON THE STATEMENT AND NOT ON AN ENDPOINT, because this row is about a branch and a branch
           emits nothing: `cfg.admin` is what a reader greps for to find the gate it is about. It stands
           FIRST of this family for `td-reach`'s reason — it is the row that says whether the six below it
           are about the schedule, the delta, or a fork that never happened. */
        { "boot-fork", bootfork_tt, "/api/data?role=", SESS_EXPLORE, bootfork_why },
        { "role-admin", role_admin, "/api/data?role=", SESS_EXPLORE },
        { "role-public", role_public, "/api/data?role=", SESS_EXPLORE, role_public_why },
        { "merged", merged, "/api/data?role=", SESS_EXPLORE, merged_why },
        { "pinned", pinned, "/api/region/", SESS_EXPLORE },
        /* THE KEY IS THE STATEMENT THAT REACHES THE ENDPOINT, WHICH IS NOT ALWAYS THE ENDPOINT. This row reads
           `/api/admin/audit-log`, an address that is in a CHUNK the provider serves and in no document at all;
           what the document has is the `loadScript` behind the admin arm. A key is a substring of the PROGRAM,
           never of the answer. */
        { "lazy", lazy, "/chunk/admin.js", SESS_EXPLORE },
        /* EACH CARRIES ITS OWN `why` NOW — a 0 on any of the three names the clause it stopped at, so a reader
           can tell an unscheduled sibling from a lost DOM delta without inferring one from the other.
           `dom-tt` IS GONE and is not replaced: it was `dom_attr && dom_node`, the AND of the two rows either
           side of it, so it was a THIRD zero for two facts and could never carry information they did not.
           A census row that is the conjunction of its neighbours is the same conflation this family was just
           split to end, one level up. */
        { "dom-attr", dom_attr, "/api/whoami", SESS_EXPLORE, domattr_why },
        { "dom-node", dom_node, "/api/kid", SESS_EXPLORE, domnode_why },
        { "accessor", accessor_tt, "/api/flag", SESS_EXPLORE, accessor_why },
        { "async", async_tt, "/api/then", SESS_EXPLORE, async_why },
        { "await", await_tt, "/api/await", SESS_EXPLORE, await_why },
        { "asynccall", asynccall_tt, "/api/asynccall", SESS_EXPLORE, asynccall_why },
        { "throw", async_throw, "/api/caught", SESS_EXPLORE, async_throw_why },
        { "preempt", async_preempt, "/api/asyncloop", SESS_EXPLORE, async_preempt_why },
        { "delete-iso", delete_iso, "/api/tok", SESS_EXPLORE, delete_iso_why },
        { "global-delete", global_delete, "/api/gdel", SESS_EXPLORE, global_delete_why },
        { "floc-iso", floc_iso, "/api/floc", SESS_EXPLORE, floc_iso_why },
        { "floc-skips-private", floc_count, "/api/floc", SESS_EXPLORE, floc_count_why, .gate = "floc-iso" },
        { "pushfork", pushfork_tt, "/api/pushfork", SESS_EXPLORE, pushfork_why },
        { "mapfork", mapfork_tt, "/api/mapfork", SESS_EXPLORE, mapfork_why },
        { "fefork", fefork_tt, "/api/fefork", SESS_EXPLORE, fefork_why },
        { "owfork", owfork_tt, "/api/owfork", SESS_EXPLORE, owfork_why },
        { "genfork", genfork_tt, "/api/genfork", SESS_EXPLORE, genfork_why },
        { "gen2fork", gen2fork_tt, "/api/gen2fork", SESS_EXPLORE, gen2fork_why },
        { "genofork", genofork_tt, "/api/genofork", SESS_EXPLORE, genofork_why },
        { "afromfork", afromfork_tt, "/api/afromfork", SESS_EXPLORE, afromfork_why },
        { "spreadfork", spreadfork_tt, "/api/spreadfork", SESS_EXPLORE, spreadfork_why },
        { "setaddfork", setaddfork_tt, "/api/setaddfork", SESS_EXPLORE, setaddfork_why },
        { "setfork", setfork_tt, "/api/setfork", SESS_EXPLORE, setfork_why },
        { "mapmutfork", mapmutfork_tt, "/api/mapmutfork", SESS_EXPLORE, mapmutfork_why },
        /* THE WEAK SIBLINGS OF THE THREE ROWS ABOVE — one family, so `smokerows`' prefix-before-the-hyphen
           groups them and a reader sees the five together rather than four claims and a stray. `weak-reach`
           is FIRST and is the only one that is a positive statement: the other four are two-world claims and
           cannot tell their own 0 from the family never having run, which is the whole reason this one is
           emitted by the pre-fork flow. See their computation for the residual on the collected-key arm. */
        { "weak-reach", weakreach_tt, "/api/weakreach", SESS_EXPLORE, weakreach_why },
        { "weak-add", weakadd_tt, "/api/weakadd", SESS_EXPLORE, weakadd_why },
        { "weak-over", weakover_tt, "/api/weakover", SESS_EXPLORE, weakover_why },
        { "weak-del", weakdel_tt, "/api/weakdel", SESS_EXPLORE, weakdel_why },
        { "weak-set", weakset_tt, "/api/weakset", SESS_EXPLORE, weakset_why },
        /* THE SAME PER-FLOW-RECORD CLAIM THE FIVE ROWS ABOVE MAKE, over a record behind a CLASS OPAQUE rather
           than one inside a collection. Its baseline is minted in the same <script> as theirs and for the
           same reason. */
        { "iter-iso", iteriso_tt, "/api/iteriso", SESS_EXPLORE, iteriso_why },
        { "afsfork", afsfork_tt, "/api/afsfork", SESS_EXPLORE, afsfork_why },
        { "paffork", paffork_tt, "/api/paffork?", SESS_EXPLORE, paffork_why },
        { "paf2fork", paf2fork_tt, "/api/paf2fork", SESS_EXPLORE, paf2fork_why },
        { "paf2fork-whole", paf2whole_tt, "/api/paf2fork", SESS_EXPLORE, paf2whole_why },
        { "redfork", redfork_tt, "/api/redfork", SESS_EXPLORE, redfork_why },
        { "rerepfork", rerepfork_tt, "/api/rerepfork", SESS_EXPLORE, rerepfork_why },
        { "toprimfork", toprimfork_tt, "/api/toprimfork", SESS_EXPLORE, toprimfork_why },
        { "sortbranch", sortbranch_tt, "/api/sortbranch", SESS_EXPLORE, sortbranch_why },
        { "gcallfork", gcallfork_tt, "/api/gcallfork", SESS_EXPLORE, gcallfork_why },
        { "gapplyfork", gapplyfork_tt, "/api/gapplyfork", SESS_EXPLORE, gapplyfork_why },
        { "grefapplyfork", grefapplyfork_tt, "/api/grefapplyfork", SESS_EXPLORE, grefapplyfork_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_isolation);
