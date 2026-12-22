#include "test_forced_rows.h"

/* The rows of the `operands` document (fixture/operands.h). */
static void probes_operands(const char *js, Probe *tab, int *n) {
    const char *bootfork_why = NULL;
    int bootfork_tt = 1;
    const int bootfork_decided = tf_boot_fork(&bootfork_tt, &bootfork_why);
    /* ─── THE THREE OPERAND-SHAPE STATEMENTS (script id=stk) ───────────────────────────────────────────────
       Each is TWO rows, never one, because each has two independent ways to be wrong and a folded row would
       name neither: whether the path RAN, and whether the operand stack was where the next opcode expected it
       when it came back. Every claim is an exactly-one value, because every one of these values is DETERMINED
       by the code — a second DISTINCT VALUE means the flow forked where the statement says it cannot,
       which is a finding rather than a match, and `param_value_only_all` is what says so. */

    /* THE HEAD REJECTED AND ITS HANDLER RAN: `v` is the rethrown Error's own message, which no other statement
       in this document produces. Nothing else here reaches the head's abrupt handler at all — every other
       `for await` drives a generator that yields — so a 0 in this row is the handler being unreachable and not
       a value being wrong. */
    int faw_handler = param_value_only_all(js, "/api/faw", "v", "fawREJ");
    /* AND THE HANDLER LEFT THE STACK WHERE THE NEXT OPCODE EXPECTS IT. `(1+2)*(3+4)` is evaluated in the same
       frame AFTER the catch, so a handler that dropped one thing too few or too many either aborts on the
       height assert or computes this from the wrong slots. It is a separate row from the one above because
       "the handler ran" and "the handler balanced" are different failures with different fixes. */
    int faw_depth = param_value_only_all(js, "/api/faw", "after", "21");
    /* A CALLBACK FRAME OWNS ITS ARGUMENTS: the rest parameter is the only arg shape that BUILDS an object out
       of the callee's argument slots, so it is the only one that can observe them being someone else's. `n`
       and `t` are the length and the LAST of forEach's three arguments — a frame that lost the tail of its
       arguments still answers `e` and fails these two. */
    int rest_args = (param_value_only_all(js, "/api/rest", "n", "3") &&
                     param_value_only_all(js, "/api/rest", "t", "object"));
    /* AND THE DRIVE IS A LOOP: two invocations, two elements, so `e` carries exactly two values. One means the
       machine ran its callback once; zero means the endpoint is absent and `rest_args` already said so. */
    int rest_loop = (param_value_count(js, "/api/rest", "e") == 2);
    /* ─── THE ACCESSOR, AS A LADDER RATHER THAN TWO ANSWERS ────────────────────────────────────────────────
       THE FIRST VERSION OF THIS WAS TWO ROWS AND THEY CAME BACK 0 AND 0, WHICH IS THREE STATES BEHIND ONE
       ANSWER — the defect this file already names and the one I reproduced building the instrument meant to
       end it. `param_value_count` returns 0 for "no such endpoint" AND for "no such param on it", so a
       collapsed row cannot tell an accessor that never ran from one that ran once from one that returned a
       shape, and every one of those is a different thing to go fix. Four rungs, each with a strictly earlier
       observation site than the one above it, so the LOWEST 0 is the localisation.
       Rung 1 is asked WITHOUT param_values_in deliberately: the helper answers NULL for an absent endpoint
       and for an absent param alike, so the endpoint's own presence has to be read off the document directly
       or the bottom of the ladder collapses in exactly the way the ladder exists to prevent. */
    int getter_url = strstr(js, "\"url\":\"/api/getfork\"") != NULL;
    /* Rung 2: the getter returned a value the run DETERMINED. A 0 here with rung 1 at 1 says the ternary
       propagated its operand instead of forking — the value is a shape, and no count of it is about the
       clone.
       AND THE TERM IS WHOLE-VALUE EQUALITY, BECAUSE THAT IS THE ONLY WAY THIS RUNG STATES ITS OWN CLAIM. The
       failure it exists to report is "the value is a SHAPE", and a shape is composed OVER its operands, so a
       containment test is satisfied by exactly the thing the rung is supposed to refuse. `?v=' + _gx.x` puts
       the accessor's whole answer in the param, so `gxADMIN` is a value or it is not. */
    int getter_concrete = (param_value_is(js, "/api/getfork", "v", "gxADMIN") ||
                           param_value_is(js, "/api/getfork", "v", "gxPUBLIC"));
    /* Rung 3: BOTH arms reached the sink, which is the claim (2b) is in the document to make. */
    int getter_fork = (param_value_is(js, "/api/getfork", "v", "gxADMIN") &&
                       param_value_is(js, "/api/getfork", "v", "gxPUBLIC"));
    /* Rung 4: and exactly two — a third value is a flow that got there some way this fixture does not
       describe, which is a finding rather than a stronger pass.
       IT IS `ONE OF EACH` AND NOT `TWO OF ANYTHING`, AND THE DIFFERENCE IS VISIBLE WITHOUT RUNNING ANYTHING:
       A LADDER'S TOP RUNG MUST IMPLY THE RUNG BELOW IT, or the lowest 0 stops being the localisation and the
       rows stop being readable in order. `param_value_count(...) == 2` does not imply rung 3 — one arm's
       literal beside a value that is neither arm satisfies it while rung 3 refuses — so the two rungs could
       read 1 above 0, which is not a weaker claim standing on a stronger one but two claims about different
       things printed as a ladder. Spelled as a count OF EACH ARM it implies rung 3 by construction, it says
       what the sentence above it always said it said, and the state it used to certify is one this document
       has been measured in: at one revision, in 38 consecutive censuses of one run, the OLD spelling of this
       row read 1 while rung 3 read 0. That figure is a fact about that run and not about the tree — what is
       durable is the implication, which needs no run and cannot go stale. */
    int getter_arms = (param_value_count_of(js, "/api/getfork", "v", "gxADMIN") == 1 &&
                       param_value_count_of(js, "/api/getfork", "v", "gxPUBLIC") == 1);
    /* AND THE CONTROL, WHICH IS WHAT MAKES THE LADDER ABOVE MEAN THE ACCESSOR. The same ternary over the same
       source in the same frame with no accessor in the way: `base_fork` at 1 while `getter_fork` is 0 isolates
       the difference to the accessor, and `base_fork` at 0 says ONE of the two arms that already exist did not
       REACH this statement — which is not one reading but three, because this statement forks nothing of its
       own and so cannot indict a gate at all: see the rungs below for the split and for what the clause that
       stood here ("`cfg.admin` is not two-armed at this point in the document at all") was wrong about.
       Without this row those two are one number, and the wrong one gets worked on. A CONTROL
       ASKS THE SAME QUESTION AS THE THING IT CONTROLS, so this is whole-value equality for rung 3's reason:
       a control that could be satisfied by a shape while the claim could not is a control that answers a
       different question and cannot isolate anything. */
    /* AND IT CARRIES ITS OWN `why`, BECAUSE A CONTROL WHOSE ZERO CANNOT SPEAK CONTROLS NOTHING. The paragraph
       above says the whole point of this row is that without it two states "are one number, and the wrong one
       gets worked on" — and the row as it stood committed that same defect one level down: a bare conjunction
       of two value tests is 0 when the endpoint was never emitted AT ALL, when it was emitted carrying only
       the admin arm, and when it was emitted carrying only the public one, which are three states taking
       three different actions. The first says the statement never ran and the ladder above is unreadable
       rather than negative; the other two say the ternary was DECIDED and name which arm survived, which is
       the concretized gate §Solver-half forbids and is the finding.
       IT WAS THE ONLY ROW IN THIS FAMILY WITH NO TEXT, which is how it went unnoticed: `fold_row` asserts
       that a 0 row carries a diagnostic, and a row that never folds never reaches that assert. */
    /* AND THE RUNG THAT MADE THE SENTENCE BELOW A READING RATHER THAN A GUESS. The `exactly ONE of its two
       arms` clause was folded on `adm && pub` over two MEMBERSHIP tests, and membership cannot see a third
       entry: one arm's literal ALONE and that literal ALONGSIDE some other value both answer `adm=1, pub=0`,
       so the row printed a DECIDED gate for a statement whose sink more than one thing had reached. The two
       readings take opposite work — a decided gate is a branch that never forked, a third value beside one
       arm is a branch that DID fork whose sibling's value never became a literal — and the second is the
       state its own sibling statement was in while this sentence was being read as the first: `/api/getfork`
       answered `getter-concrete` 1 with `getter-fork` 0 while its total stood at TWO — one arm's literal and
       one entry that is neither arm — in the same document, over the same source, in the same run. (That
       total was `getter-arms`' old spelling, which this diff retires, so the row no longer reads that way;
       the STATE is what the sentence is about and the row that named it is not the one to grep for.)
       So the fold counts instead of asking, and `other` is the quantity that separates them. */
    const char *base_fork_why = NULL;
    int base_fork = 1;
    {
        const int adm   = param_value_count_of(js, "/api/getbase", "v", "gbADMIN");
        const int pub   = param_value_count_of(js, "/api/getbase", "v", "gbPUBLIC");
        const int n     = param_value_count(js, "/api/getbase", "v");
        const int other = n - adm - pub;

        /* THE PARTS SUM TO THE TOTAL, which is the one property of this ladder a reader can check without
           re-deriving it — and it is what makes `other` a count rather than an inference. Both counters walk
           ONE array through ONE reader, so a negative residue is those two having stopped counting the same
           thing and every rung below it would then be arithmetic over a quantity that means nothing. */
        DCHECK(other >= 0,
               "this statement's `v` entries matching the two arm literals OUTNUMBER its entries: "
               "param_value_count and param_value_count_of walk one validValues array with one entry reader, "
               "so the parts cannot exceed the total unless one of them has stopped counting what the other "
               "counts, after which every rung of this ladder is arithmetic over a residue that is not a count");

        fold_row(&base_fork, &base_fork_why, n > 0,
                 "NOT REACHED: `/api/getbase` carries no `v` at all, so the control statement never ran. The "
                 "`getter-*` ladder above cannot be read as being about the accessor OR about the fixture "
                 "until this one does — a control that did not execute isolates nothing");
        fold_row(&base_fork, &base_fork_why, adm || pub,
                 "`/api/getbase` was emitted and its `v` is NEITHER arm's value: this control asks for whole-"
                 "value equality on purpose (a shape could satisfy a laxer test while the claim above could "
                 "not), so a `v` that is some third thing means the statement ran and produced a value this "
                 "row cannot recognise, which is a claim about the fixture and not about the engine");
        fold_row(&base_fork, &base_fork_why, other == 0,
                 "`/api/getbase` carries an arm's literal AND at least one `v` that is neither arm's, so more "
                 "than one thing reached this sink and only some of them are values this row can name. THIS "
                 "IS NOT THE RUNG BELOW: a ternary that was DECIDED emits one arm and nothing else, so a "
                 "third entry says the branch FORKED and a sibling's value never became a literal — a "
                 "concretization failure, which is one mechanism further on than a gate that never forked and "
                 "is fixed somewhere else. Read the unnamed entry itself: `param_value_count` counts it, no "
                 "row prints it, and whether it is a derived display shape or a duplicate of the arm beside "
                 "it is the question that decides which of the two mechanisms this is");
        /* AND THE RUNG THAT STOOD HERE PUBLISHED THE STRONGEST VERDICT THIS FILE HAS WITHOUT READING THE
           FRONTIER, WHICH IS THE ONE STATE `probe_frontier_state` EXISTS TO WITHHOLD. It read: "the same
           ternary over the same source in the same frame, with NO accessor in the way, produced exactly ONE
           of its two arms — so `cfg.admin` is not two-armed at this point in the document at all. That is the
           concretized gate §Solver-half forbids for server-injected absent state". Its ENTAILMENT clause was
           exact and is kept below — rung 3 really does establish that no entry here is anything but an arm's
           literal — and the verdict drawn from that does not follow, for two separately fatal reasons.
           (i) THIS STATEMENT FORKS NOTHING OF ITS OWN, which the paragraph beside it in the document says in
           as many words: the ternary is decided inside each arm that already exists. So a missing arm here is
           an arm that did not REACH the document's last `<script>`, and the gate it came from is UPSTREAM —
           `boot-fork` and `role-public` are the rows that measure it, so this row restating their finding is
           one observation under two names rather than a second one.
           (ii) A MISSING WORLD IS THREE STATES AND THE FRONTIER IS WHAT SEPARATES THEM, which is the whole of
           `role_public`'s ladder above and of `fork_row_impl`'s three messages: at a DRAINED frontier a
           missing world was LOST, while members have never been handed the thread the answer is THIS RUN
           CANNOT SAY WHY, and `probe_frontier_state`'s own DCHECK calls the drained verdict "the strongest of
           the three verdicts this rung exists to withhold". The old rung named it at every sample.
           MEASURED, at the terminal census of one dev build's native smoke: `boot-fork`, `role-admin`,
           `role-public` and `merged` all read 1 on the SAME line as `base-fork`=0 — so both worlds existed,
           both reached the branch and their records had merged — while the frontier stood at 83 of 175
           members never once handed the thread. Four rows of one census contradicting a fifth's sentence is
           the sibling diff rather than a run of anybody's, and it needs no build.
           SO IT IS ROUTED AND NOT RE-WORDED. The DECIDED state names `boot-fork`; the two-world claim goes to
           FORK_ROW, which is this file's canonical spelling for one — one reading of the frontier, no second
           copy of its three sentences, and the MISSING ARM NAMED, which no version of this row has ever
           printed and which is the one coordinate a reader of a 0 here most needs. Rungs 1-3 stay, because
           FORK_ROW asks `param_value_is` and cannot see a third entry; rung 3 is the only thing in this file
           that can, which is why this is a split and not a replacement.
           RETIREMENT: this record goes when no rung in this file can name a verdict `probe_frontier_state`
           withholds without having called it — the reading asserted at the fold rather than argued here. */
        fold_row(&base_fork, &base_fork_why, !bootfork_decided,
                 "an arm is missing and the branch BOTH of this control's arms come from was DECIDED rather "
                 "than forked — `boot-fork` on this same line carries the diagnosis. This statement forks "
                 "nothing of its own, so it has nothing to add to that finding and is not a second one. "
                 "EXACTLY ONE ARM IS ENTAILED AND NOT ASSUMED: the rung above has established that no entry "
                 "here is anything but an arm's literal, which is what a membership test could not say");
        FORK_ROW(js, &base_fork, &base_fork_why, "/api/getbase", "v",
                 "the rest of the document", "gbADMIN", "gbPUBLIC");
        fold_row(&base_fork, &base_fork_why, adm == 1 && pub == 1,
                 "BOTH arms reached the sink and one of them reached it MORE THAN ONCE: every `v` is an arm's "
                 "literal and the two do not appear once each, so a flow got to this statement some way the "
                 "fixture does not describe. That is a finding rather than a stronger pass, and it is the "
                 "claim `getter-arms` makes about the accessor asked of the control — a control that "
                 "accepts a document its subject's own ladder would refuse isolates nothing");
    }
    /* THE CONSTRUCT-TIME THROW HAPPENED. Without this row a green `con_shape` below is also what a statement
       that never threw produces, which is the failure mode of asserting only the consequence. */
    int con_threw = param_value_only_all(js, "/api/conshape", "c", "threw");
    /* AND THE NEXT CONSTRUCT IN THE SAME FRAME COMPLETED — TWO RUNGS, AND THE FIRST ONE IS NEW BECAUSE THE
       ROW BELOW CAME BACK 0 IN A STATE THAT CANNOT PRODUCE IT. `con_threw` is 1, so `/api/conshape` was
       emitted and its `c` merged to exactly one value; every emission of that endpoint therefore also carried
       an `s`, computed by `'' + 1 + 2` from two literals, which no flow can disagree about. And the pending-
       call idle check did NOT fire, so the shape this statement is about was not left standing either. A 0
       below under those three facts is not the defect this statement was written for and must not be read as
       it — `param_value_only_all` is false for a value that is WRONG and for a param carrying more than one
       value, and those are different findings. This rung separates them: 1 here says the construct produced
       ONE answer across every flow and the row below is about WHICH answer; 0 here says it produced several
       or none, which is a fact about the flows and not about the operand shape at all. */
    int con_s_one = (param_value_count(js, "/api/conshape", "s") == 1);
    /* AND IT IS THE RIGHT ONE. When the shape IS left standing the dev build never reaches this row at all —
       the idle-register check fires at the first opcode boundary after the catch and names the register — so
       a `@WHY` over the pending-call registers is this statement's signature and this row is the release-
       shaped half of it. */
    int con_shape = param_value_only_all(js, "/api/conshape", "s", "12");
    /* (2d)'s FOUR ROWS, AND THE FIRST IS THE ONE THAT MAKES THE OTHER THREE READABLE. `td_reach` is emitted
       by the statement's own first line, so it separates "the arm ran and answered wrongly" from "the
       statement never began" — which for these three is a live possibility rather than a formality, since a
       document reaches them only if this engine has AsyncDisposableStack at all. `td_reach` at 0 says the
       fixture is what needs fixing; at 1 it says every 0 below is the engine's.
       Each row is `param_value_only_all` and not `_has`, because each of these three settlements is determined —
       the dispose methods run no unknown and take no gate, so a param carrying two values means the flow
       forked where this statement says it cannot, which is a finding rather than a match. `_has` would also
       be the wrong instrument for a second reason: it is a SUBSTRING test, so an `ok` row would be satisfied
       by the failure spelling of a value that contained it. */
    int td_reach = param_value_only_all(js, "/api/tdreach", "d", "ok");
    /* 27.5.4.7.1 step 2's build path with a plain thenable, then 27.5.1.3 step 2.f's `then` read. */
    int td_plain = param_value_only_all(js, "/api/tdplain", "d", "ok");
    /* THE SAME WALK WITH `then` BEHIND AN ACCESSOR — the page code a C activation has no flow base for, and
       the exact shape the deleted selector refused. */
    int td_acc = param_value_only_all(js, "/api/tdacc", "d", "ok");
    /* AND THE CHAIN LINK'S OWN PromiseResolve, reached only under a previous error: `rej` rather than `ok`
       because the stack must still reject once a dispose method has thrown. A row asserting `ok` here would
       be asserting the bug. */
    int td_prev = param_value_only_all(js, "/api/tdprev", "d", "rej");
    /* THE BYOB READ'S THREE WORLDS, AND THE ROW THAT SAYS WHETHER THE STATEMENT RAN AT ALL. `bs-reach` is
       emitted by the statement's own body BEFORE the read, so it separates "the arms answered wrongly" from
       "the statement never began" — which here is a live possibility and not a formality, since a document
       reaches the read only if this engine has ReadableStream, its byte controller and a BYOB reader.
       It is asked with `param_value_only_all` and not `_has`: `d` is `ok` on one path and `no` on the other, so a
       containment test would read 1 for a statement that threw before it began. */
    const char *bs_reach_why = NULL;
 int bs_reach = 1;
    fold_value_only(&bs_reach, &bs_reach_why, js, "/api/bsreach", "d", "ok",
                    "the BYOB read statement did not begin. /api/bsreach's `d` is not exactly `ok`, and its TWO "
                    "readings are told apart by the record itself: NO /api/bsreach record at all means no flow "
                    "reached this statement in this run, so every `bs-min` clause below is about how far the run got "
                    "and not about Streams §4.5.3; a record whose `d` carries `no` means the try block threw before "
                    "the read, and its `n` param NAMES the constructor that is missing — that is this fixture asking "
                    "for a capability, not §4.5.3 answering wrongly");
    /* THE THREE WORLDS THEMSELVES, in ONE row, because they are ONE claim: over an unknown `min` Streams
       §4.5.3's two conditions have both completions feasible, so a run that reaches only one or two of them
       has LOST a sibling — which is what a collapse of the unknown to its example, or a fork gated on whether
       an example exists, looks like from outside. The reach clause is folded FIRST so that a run in which the
       statement never began carries THAT diagnosis rather than FORK_ROW's, which is about the schedule. */
    const char *bsmin_why = NULL;
 int bsmin_tt = 1;
    fold_row(&bsmin_tt, &bsmin_why, bs_reach, bs_reach_why);
    FORK_ROW(js, &bsmin_tt, &bsmin_why, "/api/bsmin", "w",
             /* SHORT ENOUGH THAT NONE OF fork_row_impl's FOUR MESSAGES IS CUT — the assert there is what
                says so, and the fuller statement of the claim is the comment above rather than a longer
                subject, because this string is the TAIL of every one of them and a tail is what a bounded
                `snprintf` drops first. */
             "Streams §4.5.3's read over an unknown `min`: step 4's TypeError, steps 5.1/6.1's RangeError and "
             "the pull-into that survives both are three worlds of ONE read",
             "read", "TypeError", "RangeError");
    /* AND THE SURVIVING ARM DELIVERED A CHUNK RATHER THAN A CLOSE. `done` is the read result's own field and
       is DETERMINED — this stream is never closed and eight bytes are queued — so exactly one value is the
       whole assertion. A 0 here while `w` carries `read` says the pulling world reached §4.9.5 and came back
       with no fill (or forked downstream of a read this statement does not fork); a 0 here while `w` does NOT
       carry `read` is that world lost, and the clause above is the one that names it. */
    /* Undriven: in the two refusing worlds the reaction is a function no path called, so the tool drives it over an
       unknown argument, whose `done` is that argument's member. */
    fold_row(&bsmin_tt, &bsmin_why, param_value_only_undriven(js, "/api/bsdone", "d", "false"),
                    "the pulling world settled without a chunk: /api/bsdone's `d` is not exactly `false`. Read it "
                    "against /api/bsmin's `w` — with `read` present this is §4.9.5's fill answering `done` true or "
                    "answering twice, and with `read` absent it is the clause above's lost world showing up a "
                    "second time");
    /* BOTH WORLDS OF A FORK TAKEN WHILE A CONSTRUCT IS PARKED ON ITS NEW.TARGET'S `prototype` READ, and the
       arguments each world's construct received: a sibling whose borrowed window still named the parent's
       operand stack, or whose owned block was shared, would read stale or freed arguments. */
    const char *ctorfork_why = NULL;
    int ctorfork_tt = 1;
    FORK_ROW(js, &ctorfork_tt, &ctorfork_why, "/api/ctorsuper", "w",
             "a fork inside a new.target `prototype` trap under super(a, b)", "A", "B");
    fold_value_only(&ctorfork_tt, &ctorfork_why, js, "/api/ctorsuper", "v", "xy",
                    "a world of the super() construct forked in its new.target's `prototype` trap did not receive the "
                    "arguments `x`, `y`: /api/ctorsuper's `v` is not exactly `xy`, so the sibling read its borrowed "
                    "argument window somewhere other than its own copy of the derived constructor's operand stack");
    FORK_ROW(js, &ctorfork_tt, &ctorfork_why, "/api/ctorrefl", "w",
             "a fork inside a new.target `prototype` trap under Reflect.construct", "C", "D");
    fold_value_only(&ctorfork_tt, &ctorfork_why, js, "/api/ctorrefl", "v", "xy",
                    "a world of the Reflect.construct forked in its new.target's `prototype` trap did not receive the "
                    "arguments `x`, `y`: /api/ctorrefl's `v` is not exactly `xy`, so the sibling's owned argument "
                    "block is not its own copy");
    const Probe rows[] = {
        /* (2d)'s four. THE KEY IS A SUBSTRING OF THE PROGRAM, so it is the statement's own spelling rather
           than the endpoint it reaches — `asyncDispose` is what a reader greps for to find the statement
           these rows are about. `td-reach` first, because it is the row that says whether the other three
           are about the engine or about the fixture. */
        { "td-reach", td_reach, "Symbol.asyncDispose", SESS_EXPLORE },
        { "td-plain", td_plain, "Symbol.asyncDispose", SESS_EXPLORE },
        { "td-accessor", td_acc, "Object.defineProperty(_tdT", SESS_EXPLORE },
        { "td-preverr", td_prev, "tdboom", SESS_EXPLORE },
        /* THE BYOB READ'S TWO. The key is the statement's own spelling — `bsMin` is what a reader greps for
           to find the statement these rows are about — and `bs-reach` is first for `td-reach`'s reason: it is
           the row that says whether `bs-min`'s 0 is the engine's or this fixture's. */
        { "bs-reach", bs_reach, "bsMin", SESS_EXPLORE, bs_reach_why },
        { "ctor-fork", ctorfork_tt, "/api/ctorsuper", SESS_EXPLORE, ctorfork_why },
        { "bs-min", bsmin_tt, "bsMin", SESS_EXPLORE, bsmin_why },
        /* THE THREE OPERAND-SHAPE STATEMENTS. Each key is the piece of PROGRAM TEXT that only its own statement
           puts in the document — the rejected head's error message, the rest parameter's own read, the accessor
           read, the constructor's name — so a row selects on the statement it is about and on nothing else. */
        { "faw-handler", faw_handler, "fawREJ", SESS_EXPLORE },
        { "faw-depth", faw_depth, "fawREJ", SESS_EXPLORE },
        { "rest-args", rest_args, "_fr.length", SESS_EXPLORE },
        { "rest-loop", rest_loop, "_fr.length", SESS_EXPLORE },
        /* THE ACCESSOR LADDER, LOWEST RUNG FIRST — read them in this order and the lowest 0 is the answer. */
        { "getter-url", getter_url, "_gx.x", SESS_EXPLORE },
        { "getter-concrete", getter_concrete, "_gx.x", SESS_EXPLORE },
        { "getter-fork", getter_fork, "_gx.x", SESS_EXPLORE },
        { "getter-arms", getter_arms, "_gx.x", SESS_EXPLORE },
        /* AND ITS CONTROL, keyed on its OWN statement — it is a different statement making a different claim,
           so it carries its own key rather than borrowing the accessor's. */
        { "base-fork", base_fork, "gbADMIN", SESS_EXPLORE, base_fork_why },
        { "con-threw", con_threw, "_CShape", SESS_EXPLORE },
        { "con-s-one", con_s_one, "_CShape", SESS_EXPLORE },
        { "con-shape", con_shape, "_CShape", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_operands);
