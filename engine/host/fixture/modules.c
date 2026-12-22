#include "test_forced_rows.h"

/* The rows of the `modules` document. */
static void probes_modules(const char *js, Probe *tab, int *n) {
    /* ─── THE DYNAMIC `import()` ROWS, AND THEY EXIST BECAUSE THE WITNESSES ALONE WERE NOT SCORABLE ───
     *
     * THE STATEMENTS WERE WRITTEN WITH `fetch()` WITNESSES AND NO ROWS, which made them readable only by a
     * human grepping tokens out of the log — so three predictions came back UNSCORED that a row would have
     * scored on the spot. `engine/smokerows.mjs` and `engine/build.mjs`'s `answered/asked` line read THIS
     * table and nothing else; a witness in a channel no committed reader reads is a witness scored by hand,
     * which is the §a-coverage-figure defect arriving in the fixture's own authoring rather than in a count.
     *
     * THE ENTRY ROWS ARE UNGATED AND THE READING ROWS ARE GATED ON THEM, which is `orphan-gate`'s argument
     * exactly: `/api/modentered` is the statement's FIRST and UNCONDITIONAL emission and `/api/modconst` is
     * behind an `await import(...)` inside it, so `mod-entered == 0` ENTAILS the other two under every
     * reading — the statement did not run, and counting its zeros as three findings is the evidence inflation
     * the gate field exists to declare away. An abort between them emits neither, which is what every row in
     * this table already relies on.
     *
     * THE MIME ROW IS A CONJUNCTION BECAUSE THE GATE IT MEASURES HAS TWO OBSERVABLE HALVES, and either alone
     * passes for the wrong reason: `w=TypeError` without the second half is also what a compile of
     * unparseable bytes gives, and `/api/modbadran` ABSENT without the first is also what a statement that
     * never ran gives. HTML §8.1.4.2's fetch a single module script leaves `moduleScript` null for a reply
     * that is not a JavaScript MIME type, so §8.1.6.7.3 HostLoadImportedModule's onSingleFetchComplete
     * rejects the LOAD — and a rejected load cannot have run the body, which is what makes the two halves one
     * claim rather than two. */
    /* ─── AND THE SCRIPT-LEVEL HALF OF THE SAME PAIR, WHICH HAD NO ROWS EITHER ───
     *
     * THESE EXIST TO BE COMPARED WITH `mod-const` AND THAT IS THE WHOLE REASON THEY ARE ROWS. A script's
     * lexical bindings and a module's are different cells written by different algorithms — a module's inside
     * §16.2.1.6.1.3 Evaluate ( )'s own body with the link phase's prologue ahead of them — so `md-self` reading
     * 1 while `mod-const` reads 0 LOCALISES the defect to the module phase, and both reading 0 localises it to
     * the self-referential default parameter instead. Neither reading is available while one of the two is
     * scored by a human grepping the log, which is what both were.
     *
     * THE FORK HALF IS THREE ROWS BECAUSE IT IS THREE MECHANISMS AND THEIR ZEROS TAKE DIFFERENT WORK: whether
     * the statement RAN at all, whether `cfg.admin` FORKED so both arms exist, and whether the binding read
     * INITIALISED on the arms that ran. Folded into one, a 0 would say "something about the forked read is
     * wrong", which is the three-states-behind-one-answer shape this table exists to refuse — and the two
     * readings are gated on the first for `orphan-gate`'s reason, since a statement that did not run emits
     * neither arm. */
    const char *md_self_why = NULL;
 int md_self = 1;
    fold_row(&md_self, &md_self_why, param_value_is(js, "/api/selfdefault", "w", "mdOK"),
             "a SCRIPT-level `const` read UNINITIALISED at the arrow's call — `mdWRONG` means the default "
             "parameter `m = mdSelf` saw the TDZ, which for a script-level binding is one cell written by one "
             "algorithm, so this is not the module phase and not a world the write is missing from");
    const char *md_fork_ran_why = NULL;
 int md_fork_ran = 1;
    fold_row(&md_fork_ran, &md_fork_ran_why, !!strstr(js, "\"/api/mdforkpath\""),
             "NOT REACHED: there is no /api/mdforkpath record at all, so the statement never ran and the two "
             "rows gated on this one are unaskable. That is the SCHEDULE");
    const char *md_fork_reach_why = NULL;
 int md_fork_reach = 1;
    fold_row(&md_fork_reach, &md_fork_reach_why,
             param_value_is(js, "/api/mdforkreach", "w", "A") &&
             param_value_is(js, "/api/mdforkreach", "w", "P"),
             "only ONE world reached this continuation: `/api/mdforkreach` carries one arm letter of "
             "`cfg.admin` and not both. That is the SCHEDULE -- the other world's `await 0` continuation is a "
             "flow of its own and was not handed the thread -- and it is why the binding rows gated on this "
             "one cannot be read as the fork collapsing. The letters carry the world and NO binding read, so "
             "this row moves for scheduling reasons alone");
    const char *md_fork_both_why = NULL;
 int md_fork_both = 1;
    fold_row(&md_fork_both, &md_fork_both_why,
             param_value_is(js, "/api/mdforkpath", "w", "AmdfOK") &&
             param_value_is(js, "/api/mdforkpath", "w", "PmdfOK"),
             "BOTH worlds reached this continuation and only ONE of them is in `/api/mdforkpath`: the gate "
             "above proves two arm letters arrived, so this is the emission carrying the binding read being "
             "lost in one world rather than the fork not happening. The retired wording said a single arm "
             "meant `cfg.admin` had not forked, and it is kept because a reader re-derives it from "
             "§Learning-from-replies: a config field IS opaque-for-control-flow, and this statement is not "
             "the document's FIRST test of it, so the per-document branch key means the later tests are "
             "DECIDED inside the arm that already exists -- which is correct and is not this row's subject");
    const char *md_fork_bind_why = NULL;
 int md_fork_bind = 1;
    /* THE PRESENCE CLAUSE IS FOLDED FIRST, AND THAT IS WHAT MAKES THIS A ROW RATHER THAN A FALSE CLEAN BILL:
       A BARE NEGATIVE IS SATISFIED BY THE STATEMENT NOT RUNNING. `!strstr(js, "mdfWRONG")` reads 1 on a table
       composed before anything has happened, so this row published a 1 meaning "no arm read the `const`
       uninitialised" about a statement no arm had reached. It was caught by its own declared gate's two-sided
       assert -- `md-fork-ran` at 0 beside this row at 1 -- at `work_at` 1, which is the earliest instant any
       table is composed, and THE ASSERT WAS RIGHT WHILE THE ROW WAS WRONG. The direction is the one that
       costs: an absent token is evidence of nothing, and reading it as a bound world is an under-claim
       nobody discovers by acting on it, because acting on it means not looking here again.
       THE SPELLING IS `has_uid_param`'s AND NOT A SECOND ANSWER TO ONE QUESTION. That row states the reason
       verbatim -- the two failures take opposite actions, no record at all being the SCHEDULE and a record
       carrying the wrong value being the mechanism -- so the existence clause is split off and folded into
       the SAME variable ahead of the claim. It is the clause `fork_row_impl` folds for every FORK_ROW, which
       is why `mapfork_tt`'s bare negative is sound where this one standing alone was not: a FORK_ROW has
       already written 0 and a NOT REACHED why by the time the negative is asked.
       AND IT MAKES THE DECLARED GATE TRUE BY CONSTRUCTION rather than by coincidence: this row can no longer
       read 1 while `md-fork-ran` reads 0, which is precisely what `.gate` asserts of it.
       NAMED RESIDUAL -- WHAT IS NOT COVERED: nothing in this table REFUSES the next bare negative. The three
       variables whose every fold is a negation were derived rather than remembered, with `md_fork_bind`
       itself as the armed control, and of the other two one is sound by FORK_ROW and one (`nwiso_iso`) is a
       DECISION whose own banner declines the fold and names `/api/nwiso/reach` as the witness that separates
       its weak green -- so the population today is empty and the authoring hazard is not.
       WHAT THE NEXT DIFF BUILDS: a reach token DECLARED on the Probe row and folded by `probes_eval` itself,
       so a row cannot be written without one. It is NOT `key`: `key` is matched against `g_doc` at the
       selection `if (!strstr(g_doc, probes[pi].key)) continue;`, which is the fixture's own SOURCE and
       therefore a document selector rather than a witness that any statement ran.
       HOW ITS ABSENCE WOULD SHOW: a row reading 1 in a table whose `work_at` is 1, or a row reading 1 while
       no record its claim is about is in the document -- observable by reading any @H table's standing
       against the rows it publishes, and not by which row happens to exhibit it. */
    fold_row(&md_fork_bind, &md_fork_bind_why, !!strstr(js, "\"/api/mdforkpath\""),
             "NOT REACHED: there is no /api/mdforkpath record, so no arm reached the binding read at all and "
             "the absence of `mdfWRONG` is an artifact of the statement not running rather than a world that "
             "bound correctly. That is the SCHEDULE and says nothing about the binding");
    fold_row(&md_fork_bind, &md_fork_bind_why, !strstr(js, "mdfWRONG"),
             "an arm of the forked path read the `const` UNINITIALISED — `mdfWRONG` is in the document. The "
             "binding is the PROGRAM's and neither world wrote it, so a world that reads it uninitialised is "
             "reading its own timeline wrongly rather than another world's state");
    const char *mod_entered_why = NULL;
 int mod_entered = 1;
    fold_row(&mod_entered, &mod_entered_why, param_value_is(js, "/api/modentered", "w", "mmENTER"),
             "NOT REACHED: there is no /api/modentered record, so the statement holding the dynamic "
             "`import()` never ran its FIRST and unconditional emission. That is the SCHEDULE and not the "
             "module subsystem — the two rows gated on this one are unaskable until it answers");
    const char *mod_const_why = NULL;
 int mod_const = 1;
    fold_row(&mod_const, &mod_const_why, param_value_is(js, "/api/modconst", "w", "mmOK"),
             "the module's top-level `const` read UNINITIALISED at the arrow's call — `mmBAD` is the real "
             "bundle's `<name> is not initialized` reproduced here, which means the §16.2.1.6.1.3 Evaluate ( ) "
             "body that writes that cell ran in a world this read is not in (solver/cow.c's module_eval)");
    const char *mod_default_why = NULL;
 int mod_default = 1;
    fold_row(&mod_default, &mod_default_why, param_value_is(js, "/api/moddefault", "w", "mmDEF"),
             "the module's namespace carries no usable `default` — `mmNODEF` is the ESM-interop read the real "
             "bundle also fails, which is a namespace whose exports were linked in one world and read in "
             "another rather than a defect in the export itself");
    const char *mod_typeask_why = NULL;
 int mod_typeask = 1;
    fold_row(&mod_typeask, &mod_typeask_why, param_value_is(js, "/api/modtypeask", "w", "mtASK"),
             "NOT REACHED: there is no /api/modtypeask record, so the statement that imports the "
             "`application/json`-served module never ran and the MIME gate was never asked");
    const char *mod_type_why = NULL;
 int mod_type = 1;
    fold_row(&mod_type, &mod_type_why, param_value_is(js, "/api/modtype", "w", "TypeError"),
             "the import of an `application/json`-served module did not reject with a TypeError. "
             "`SyntaxError` is a COMPILE of the bytes, which is HTML §8.1.4.2's gate not being asked; "
             "`mtLOADED` is the module having loaded and evaluated, which is that gate inverted");
    fold_row(&mod_type, &mod_type_why, !strstr(js, "\"/api/modbadran\""),
             "the `application/json`-served module's BODY RAN — /api/modbadran is in the document, so this "
             "engine compiled and evaluated a reply a browser refuses before any source text exists. That is "
             "the half a status or a parse error cannot report, and it is why this row is a conjunction");
    /* HTML §8.1.5.1 "The resolution algorithm" — core/loader/module_loader.c's module_normalize. */
    const char *ms_bare_ask_why = NULL;
 int ms_bare_ask = 1;
    fold_row(&ms_bare_ask, &ms_bare_ask_why, param_value_is(js, "/api/modbareask", "w", "msASK"),
             "NOT REACHED: there is no /api/modbareask record, so the bare-specifier statement never ran");
    const char *ms_bare_why = NULL;
 int ms_bare = 1;
    fold_row(&ms_bare, &ms_bare_why, param_value_is(js, "/api/modbare", "w", "TypeError")
                                     && param_value_count_of(js, "/api/modbare", "w", "msLOADED") == 0,
             "`import('chunk/mdmod.js')` did not reject with step 14's TypeError alone — `msLOADED` is the "
             "bare specifier fetched as a document-relative address, which no import map remapped");
    const char *ms_same_ask_why = NULL;
 int ms_same_ask = 1;
    fold_row(&ms_same_ask, &ms_same_ask_why, param_value_is(js, "/api/modsameask", "w", "muASK"),
             "NOT REACHED: there is no /api/modsameask record, so the two-spelling statement never ran");
    const char *ms_same_why = NULL;
 int ms_same = 1;
    fold_row(&ms_same, &ms_same_why, param_value_is(js, "/api/modsame", "w", "muSAME")
                                     && param_value_count_of(js, "/api/modsame", "w", "muTWO") == 0,
             "`/chunk/mdmod.js` and `./chunk/../chunk/mdmod.js` did not answer one namespace — `muTWO` is a "
             "module map keyed by the specifier rather than by the URL resolve a module specifier returns; an "
             "error name is a load of one spelling failing");
    const char *ms_handler_ask_why = NULL;
 int ms_handler_ask = 1;
    fold_row(&ms_handler_ask, &ms_handler_ask_why, param_value_is(js, "/api/modhandlerask", "w", "ehASK"),
             "NOT REACHED: there is no /api/modhandlerask record, so the dispatched click ran no handler body");
    const char *ms_handler_why = NULL;
 int ms_handler = 1;
    fold_row(&ms_handler, &ms_handler_why, param_value_is(js, "/api/modhandler", "w", "ehDEF"),
             "an `import()` inside an event handler, whose referrer is null, did not load the module its API "
             "base URL names");
    const char *ms_eval_ask_why = NULL;
 int ms_eval_ask = 1;
    fold_row(&ms_eval_ask, &ms_eval_ask_why, param_value_is(js, "/api/modevalask", "w", "meASK"),
             "NOT REACHED: there is no /api/modevalask record, so the dynamic-function statement never ran");
    const char *ms_eval_why = NULL;
 int ms_eval = 1;
    fold_row(&ms_eval, &ms_eval_why, param_value_is(js, "/api/modeval", "w", "meDEF"),
             "an `import()` inside a dynamic function's body did not load the module — its referrer is "
             "JS_EVAL_SCRIPT_NAME, which module_loader.c resolves against the API base URL");
    /* HTML §8.1.5.3 "Import map processing model" — core/loader/import_map.c. */
    const char *im_ask_why = NULL;
 int im_ask = 1;
    fold_row(&im_ask, &im_ask_why, param_value_is(js, "/api/imask", "w", "imASK"),
             "NOT REACHED: there is no /api/imask record, so the import-map statement never ran");
    const char *im_map_why = NULL;
 int im_map = 1;
    fold_row(&im_map, &im_map_why, param_value_is(js, "/api/immap", "w", "imDEF"),
             "a bare specifier the first import map maps did not load its module — `TypeError` is either no map "
             "registered or the second map's conflicting rule (to the JSON-served `/chunk/mdbad.js`) having "
             "replaced the first's");
    const char *im_merge_why = NULL;
 int im_merge = 1;
    fold_row(&im_merge, &im_merge_why, param_value_is(js, "/api/immerge", "w", "imgDEF"),
             "a bare specifier only the second import map maps did not load — the merge did not add a new map's "
             "rule for a specifier the existing map lacks");
    const char *im_skip_why = NULL;
 int im_skip = 1;
    fold_row(&im_skip, &im_skip_why, param_value_is(js, "/api/imskip", "w", "isGOOD"),
             "an import map whose other entries are invalid did not register its valid one — an invalid address, "
             "an empty key or an unknown top-level key is skipped or nulled, never thrown");
    const char *im_null_why = NULL;
 int im_null = 1;
    fold_row(&im_null, &im_null_why, param_value_is(js, "/api/imnull", "w", "TypeError"),
             "a specifier whose import map address is invalid did not reject with TypeError — sort and normalize a"
             " module specifier map sets it to null, and resolve an imports match throws on a null entry");
    const char *im_scope_out_why = NULL;
 int im_scope_out = 1;
    fold_row(&im_scope_out, &im_scope_out_why, param_value_is(js, "/api/imscopeout", "w", "TypeError"),
             "a mapping scoped to `/chunk/` applied to the document's own referrer");
    const char *im_scope_in_why = NULL;
 int im_scope_in = 1;
    fold_row(&im_scope_in, &im_scope_in_why, param_value_is(js, "/api/imscopein", "w", "siLOADED"),
             "a mapping scoped to `/chunk/` did not apply to a module served from under `/chunk/`");
    const char *im_late1_why = NULL;
 int im_late1 = 1;
    fold_row(&im_late1, &im_late1_why, param_value_is(js, "/api/imlate1", "w", "TypeError"),
             "`/chunk/mdlate.js`, served as JSON, did not reject with TypeError — the reach witness for the resolved "
             "module set record the second import map is merged against");
    const char *im_late2_why = NULL;
 int im_late2 = 1;
    fold_row(&im_late2, &im_late2_why, param_value_is(js, "/api/imlate2", "w", "TypeError"),
             "a later import map's rule for a specifier already in the resolved module set was merged — `ilLOADED` "
             "is `/chunk/mdlate.js` remapped to `/chunk/mdmod.js`, where the merge removes rules that impact an "
             "already resolved module");
    const char *im_err_why = NULL;
 int im_err = 1;
    fold_row(&im_err, &im_err_why, param_value_is(js, "/api/imerr", "w", "imSYNTAX")
                                   && param_value_count_of(js, "/api/imerr", "w", "imNONE") == 0,
             "an import map that does not parse was not reported at the global as its SyntaxError (HTML §8.1.4.8's"
             " register an import map)");
    /* §9.3.3's CROSS-DOCUMENT MESSAGE, IN TWO ROWS BECAUSE A MISSING FORK TOKEN HAS TWO READINGS. The first
       is that the DELIVERY ran at all: step 7 serializes in the posting turn and step 8 delivers in a LATER
       task, so an absent handler emission is the SCHEDULE and says nothing whatever about what the record
       carried. The second is the claim: the delivered `e.data` is still the TRIPLE, so the `===` over it is a
       branch an unknown cannot decide and §Solver-half forks it, putting BOTH constant tokens in the
       document. Exactly one of them is the record having carried the EXAMPLE alone — a wrong answer rather
       than a lossy one, because the arm it deletes is the gated surface this tool exists to reach. */
    const char *mod_world_reach_why = NULL;
 int mod_world_reach = 1;
    fold_row(&mod_world_reach, &mod_world_reach_why,
             param_value_is(js, "/api/modworldreach", "w", "A") &&
             param_value_is(js, "/api/modworldreach", "w", "P"),
             "only ONE world reached the continuation after `await import()`: `/api/modworldreach` carries one "
             "arm letter of `cfg.admin` and not both. That is the SCHEDULE, and it is why the row gated on this "
             "one cannot be read as a module binding lost across worlds — the letters carry the world and no "
             "module read, so this row moves for scheduling reasons alone");
    const char *mod_world_why = NULL;
 int mod_world = 1;
    fold_row(&mod_world, &mod_world_why,
             param_value_is(js, "/api/modworld", "w", "AmmOK") &&
             param_value_is(js, "/api/modworld", "w", "PmmOK"),
             "BOTH worlds reached the continuation and the module's top-level `const` did not read back in "
             "both: the gate above proves two arm letters arrived, so a missing `mmOK` is one world reading a "
             "cell its own timeline never wrote. `mmBAD` is the default parameter having seen a DIFFERENT "
             "value; the token ABSENT WITH ITS REACH LETTER PRESENT is the read having THROWN, which is the "
             "real bundle's `is not initialized` reproduced with no network and no bundle in it. A module is "
             "linked once and its status is a C record field, while the cells its body writes are per-flow");
    /* ——— THE SAME TWO-WORLD READ WITH NO MODULE IN IT, WHICH IS WHAT THE REAL BUNDLE'S `.default` IS ———
     *
     * THE LADDER IS ENTAILED BY PROGRAM ORDER AND THE RUNGS ARE NOT INTERCHANGEABLE. `/api/cjreach` is the
     * statement's FIRST emission and reads NEITHER of the two writes, so it cannot fail for the reason the two
     * rows gated on it are about; the claim is second and reads both. A world that reached the statement
     * emitted its reach letter whatever the cache said, so `cj-reach` at 0 ENTAILS `cj-world` at 0 (one world
     * can contribute at most one of the two tokens the claim needs) and `cj-ran` at 0 entails both. That is
     * what makes the LOWEST 0 the localisation and what each `.gate` asserts two-sidedly.
     * `cj-ran` IS KEYED ON THE REACH EMISSION AND NOT ON THE CLAIM, which is `mod-drive-ran`'s design and NOT
     * `md-fork-ran`'s. Keying a ran-row on the claim's address makes the entailment FALSE in exactly the run
     * that matters: a claim lost for its own reason leaves the reach records standing, so the gate's own
     * two-sided assert would abort on a 1 above a 0. A gate is an entailment or it is a label.
     * ALL THREE ARE POSITIVE ROWS, SO NONE OWES A `reach`: a row whose claim is a token being PRESENT reads 0
     * when its statement did not run, which is the correct polarity and is its own finding. */
    const char *cj_ran_why = NULL;
 int cj_ran = 1;
    fold_row(&cj_ran, &cj_ran_why, !!strstr(js, "\"/api/cjreach\""),
             "NOT REACHED: there is no /api/cjreach record at all, so no world ran the statement and the two "
             "rows gated on this one are unaskable. That is the SCHEDULE. This emission reads neither the "
             "closure cell nor the cached object's property, so entering the statement cannot have failed for "
             "the reason those rows are about");
    const char *cj_reach_why = NULL;
 int cj_reach = 1;
    fold_row(&cj_reach, &cj_reach_why,
             param_value_is(js, "/api/cjreach", "w", "A") &&
             param_value_is(js, "/api/cjreach", "w", "P"),
             "only ONE world ran this statement: `/api/cjreach` carries one arm letter of `cfg.admin` and not "
             "both. That is the SCHEDULE, and it is why the row gated on this one cannot be read as the cache "
             "disagreeing across worlds — the letters carry the world and read neither write, so this row "
             "moves for scheduling reasons alone");
    const char *cj_world_why = NULL;
 int cj_world = 1;
    fold_row(&cj_world, &cj_world_why,
             param_value_is(js, "/api/cjworld", "w", "AcjOK") &&
             param_value_is(js, "/api/cjworld", "w", "PcjOK"),
             "BOTH worlds ran this statement and the cached object's PROPERTY did not read back in both: the "
             "gate above proves two arm letters arrived, so a `cjLOST` is one world finding the closure CELL "
             "filled and the property on the object that cell names NOT filled — two writes of one "
             "expression isolated from each other, which is `De.default` reading undefined on a real bundle "
             "with no module, no import and no network in it. A `cjLOST` NAMES ITS WORLD, so which arm lost "
             "it is in the record; the token absent with its reach letter present would be the emission "
             "having thrown, which this statement is written not to be able to do");
    /* ─── AND THE SAME TWO BINDINGS READ BY A FLOW THAT NEVER IMPORTED THE MODULE, WHICH IS THE POPULATION
     * EVERY ROW ABOVE IS OUTSIDE OF ───
     *
     * `mod-const` and `mod-world` are read by CONTINUATIONS OF THE IMPORTING STATEMENT, so their flows are the
     * linking world or its descendants whatever else is true of them. engine_orphan_call's NAMED RESIDUAL names
     * a different population and NO ROW ABOVE IS IN IT — said that way rather than as an absence, because a
     * sentence recording that nothing reaches a population is self-invalidating in the commit that reaches it
     * (CLAUDE.md §THE-TELL-IS-FREE-AND-NEEDS-NO-TREE): a DRIVE has no import of its own, being
     * `engine_sibling_assemble`'d from whichever flow ran out of work, so §16.2.1.6.1.2 "Link ( )" is owed in
     * its world and nothing performs it. `mmDrive` is that statement — a module-level export nothing calls, so
     * the orphan surface is its only caller — and see the served body for why its three emissions are three
     * rows and not one.
     *
     * THE LADDER IS ENTAILED BY PROGRAM ORDER AND THE RUNGS ARE NOT INTERCHANGEABLE. `mdrENTER` is the body's
     * FIRST emission and reads no module binding at all; the `mmProbe` read is second; the `mmDeps` read is
     * third. A read that throws ends the body, so each token present implies the one before it, which is what
     * makes the LOWEST 0 the localisation and what `.gate` asserts of each pair.
     * AND THE ONE STATE IN WHICH THE SECOND PAIR WOULD ABORT RATHER THAN READ 0 IS NAMED HERE RATHER THAN
     * DISCOVERED, because a gate is a two-sided DCHECKF and a declaration whose counterexample its author can
     * name is a declaration that owes it. `mod-drive-const == 1` beside `mod-drive-fn == 0` needs `mdrNOFN`:
     * the `mmProbe` cell INITIALISED to something that is not a function while `mmDeps` reads back correctly.
     * Nothing writes that cell after the prologue — the module body assigns it never, and an UNinitialised cell
     * throws rather than answering — so the state is a should-never-happen and the abort is the right outcome
     * for it, which is why the gate is declared on the read ABOVE rather than weakened to `mod-drive-ran`.
     *
     * `mod-drive-ran` IS UNGATED AND THAT IS A STATEMENT ABOUT THIS TABLE RATHER THAN A CHOICE. Its 0 is
     * entailed by "no world linked this module", and no row states that: MORE THAN ONE document statement
     * imports `/chunk/mdmod.js` (the derivation is a grep of that address over this file, which answers the
     * served body and every importer), so `mod-entered == 0` leaves the other importer able to link it and the
     * gate's two-sided DCHECKF would ABORT on a 1 here beside a 0 there. A gate is an entailment or it is a
     * label, and this one would be false in exactly the run that makes it matter. Its own `why` carries the
     * three readings instead.
     * RETIREMENT: this clause goes when ONE row of this table reads "some world linked this module", because
     * the gate is then a true entailment and the argument for leaving the row ungated is gone with it.
     *
     * ALL THREE ARE POSITIVE ROWS, SO NONE OWES A `reach`. A row whose claim is a token being PRESENT reads 0
     * when its statement did not run, which is the correct polarity and is its own finding; `reach` exists for
     * a row that reads 1 then, and the band's own assert refuses a positive row declared with one. */
    const char *mod_drive_ran_why = NULL;
 int mod_drive_ran = 1;
    fold_row(&mod_drive_ran, &mod_drive_ran_why,
             param_value_is(js, "/api/moddriveran", "w", "mdrENTER"),
             "NOT REACHED: there is no /api/moddriveran record, so no drive of `mmDrive` ever entered its "
             "body. This emission reads NO module binding and the take hands over a function OBJECT, so "
             "entering the body cannot have failed for the reason the two rows gated on this one are about. "
             "The three readings are: no flow of this run ran out of work (the SCHEDULE, which the `orphan` "
             "rows' shared `why` splits with engine_orphan_census), no world linked `/chunk/mdmod.js` so the "
             "prologue minted no function object for the walk to find (read `mod-entered` and "
             "`mod-world-reach` beside this row), or the walk ran and took some other body");
    const char *mod_drive_fn_why = NULL;
 int mod_drive_fn = 1;
    fold_row(&mod_drive_fn, &mod_drive_fn_why,
             param_value_is(js, "/api/moddrivefn", "w", "mdrFN"),
             "the drive entered the body and could not read a module-level FUNCTION DECLARATION: §16.2.1.7.3.1 "
             "\"InitializeEnvironment ( )\" is the only step that writes `mmProbe`'s cell and it runs in the "
             "LINK phase, so this is a world in which §16.2.1.6.1.2 \"Link ( )\" never happened. `mdrNOFN` "
             "would be the cell holding something that is not a function, which is a different defect; the "
             "token ABSENT with `mdrENTER` present is the read having THROWN, which is what "
             "engine_orphan_call's residual predicts for a drive");
    const char *mod_drive_const_why = NULL;
 int mod_drive_const = 1;
    fold_row(&mod_drive_const, &mod_drive_const_why,
             param_value_is(js, "/api/moddriveconst", "w", "mmOK"),
             "the drive read a module-level FUNCTION DECLARATION and could not read a module-level `const`: "
             "§16.2.1.7.3.1 \"InitializeEnvironment ( )\" creates `mmDeps`'s binding and initializes it "
             "NEVER — a constant declaration gets `CreateImmutableBinding` and no `InitializeBinding` — so the "
             "value is written by the module BODY under §16.2.1.7.3.2 \"ExecuteModule ( [ capability ] )\", "
             "which §16.2.1.6.1.3 \"Evaluate ( )\" runs. This row at 0 beside `mod-drive-fn` at 1 is the ONE "
             "state that says a drive was given Link and not Evaluate, and it becomes reachable exactly when "
             "something issues one without the other — which is a property of the cure and not a date. "
             "`mmBAD` is the default parameter having seen a DIFFERENT value, which is neither phase. "
             "Compare with `mod-const`, read by the importing world: the two reading "
             "differently localises the defect to the WORLD rather than to the binding");
    /* ─── THE STATIC `import`'S FIVE, WHICH ARE ABOUT THE MODULE *GRAPH* AND NOT ABOUT A MODULE ────────
     *
     * EVERY ROW ABOVE READS A ONE-NODE GRAPH, WHICH SATISFIES THE LOAD PHASE VACUOUSLY. ECMAScript §16.2.1.6.1.1
     * "LoadRequestedModules ( [ hostDefined ] )" is the only phase that talks to the host and what it does is
     * stated in its own words — "It populates the [[LoadedModules]] of all the Module Records in the dependency
     * graph of module" — so a module with no requested modules has nothing populated, asks the host for nothing,
     * and leaves ECMAScript §16.2.1.6.1.1.1 "InnerModuleLoading ( state, module )"'s descent, its park and
     * its re-entry ("HostLoadImportedModule will call FinishLoadingImportedModule, which re-enters the graph
     * loading process through ContinueModuleLoading") unreached. Likewise
     * ECMAScript §16.2.1.6.1.2.1 "InnerModuleLinking ( module, stack, index )" and
     * ECMAScript §16.2.1.6.1.3.1 "InnerModuleEvaluation ( module, stack, index )" recurse over the same
     * graph — the second "is used by Evaluate to perform the actual evaluation process for module, as well
     * as recursively on all other modules in the dependency graph" — and over one node neither recurses
     * either.
     * SO THESE ROWS ARE NOT A SECOND SPELLING OF `mod-entered`'S LADDER, AND THEY ARE ITS COMPARISON. That row
     * reads a DYNAMIC load of a one-node module through this same serve path and this same park kind, so
     * `mod-const` at 1 beside `mh-dep` at 0 localises the defect to the STATIC child-load — the only thing the
     * two statements do differently — while both at 0 localises it to the serve path or the park and says
     * nothing about the graph at all.
     *
     * THE LADDER IS ENTAILED BY PROGRAM ORDER AND BY THE SPEC'S EVALUATION ORDER, WHICH IS WHY EACH `.gate` IS
     * A TRUE IMPLICATION RATHER THAN A LABEL. `mhASK` is the statement's own first and unconditional emission;
     * `mhDEP` is the DEP'S body, which InnerModuleEvaluation runs BEFORE the importer's; `mhHOST` is the
     * importer's body's own first emission; and the two reads follow it in source order. Nothing else in this
     * fixture imports either address, so no other statement can supply a token and leave a gate open under a
     * row that answered.
     * `mh-default` IS GATED ON `mh-host` AND NOT ON `mh-bind`, AND THAT IS THE ONE PLACE THIS CHAIN WOULD HAVE
     * BEEN A LABEL. `mh-bind` reads 0 in TWO states — the read THREW, which ends the body and loses the default
     * emission too, and the read answered `mhWRONG`, which does NOT — so the second state is a 0 beside a 1 and
     * the gate's own two-sided DCHECKF would abort on it. `mh-host` bounds both, exactly as `mod-entered`
     * bounds `mod-const` and `mod-default` together rather than chaining them.
     *
     * `mh-nofail` IS THE SECOND READING OF A SHUT LADDER AND IS DELIBERATELY NOT GATED. A `mh-dep` of 0 under an
     * open `mh-ask` has two causes that take opposite work: the graph load REJECTED, or it never settled (a park
     * nothing answered, which is the SCHEDULE). It is NEGATIVE — satisfied by an absence — so it reads a free 1
     * on a run that never made the statement and owes a `reach` rather than a `gate`, which is the whole of what
     * that field is for. Its 0 and `mh-dep`'s are two facts and not one: one says the child never evaluated and
     * the other names why. */
    const char *mh_ask_why = NULL;
 int mh_ask = 1;
    fold_row(&mh_ask, &mh_ask_why, param_value_is(js, "/api/mhask", "w", "mhASK"),
             "NOT REACHED: there is no /api/mhask record, so the statement holding the only STATIC-import graph "
             "in this fixture never ran its FIRST and unconditional emission. That is the SCHEDULE and not the "
             "module graph — every row gated on this one is unaskable until it answers");
    const char *mh_dep_why = NULL;
 int mh_dep = 1;
    fold_row(&mh_dep, &mh_dep_why, param_value_is(js, "/api/mhdep", "w", "mhDEP"),
             "the statement RAN and the STATICALLY IMPORTED dependency never evaluated: no /api/mhdep record, so "
             "ECMAScript §16.2.1.6.1.1 \"LoadRequestedModules ( [ hostDefined ] )\" either never asked the host for "
             "`./mddep.js` or asked for an address this host does not serve. TWO READINGS THIS ROW CANNOT "
             "SEPARATE, named here because no fixture edit can: the child-load phase did not descend at all, or "
             "it descended and the RELATIVE specifier resolved against something other than the referrer's own "
             "module name — js_host_resolve_imported_module states that "
             "`the module name is also its resolution base for nested imports`, backticked because it is this "
             "tree's own prose and a quoted run would be compared against the nearest cited standard. "
             "READ `mod-const` BESIDE THIS ROW: it loads a one-node module dynamically "
             "through the same serve path and the same park kind, so its 1 excludes both of those and leaves "
             "the static descent, while its 0 means this row is not about the graph at all. READ `mh-nofail` "
             "TOO: a 0 there says the load REJECTED and names the reason, where a 1 says it never settled");
    const char *mh_host_why = NULL;
 int mh_host = 1;
    fold_row(&mh_host, &mh_host_why, param_value_is(js, "/api/mhhost", "w", "mhHOST"),
             "the dependency evaluated and the IMPORTER did not: no /api/mhhost record. ECMAScript §16.2.1.6.1.3.1 "
             "\"InnerModuleEvaluation ( module, stack, index )\" evaluates a module's dependencies before the "
             "module itself, so a child that ran with no parent behind it is a walk that stopped between them — "
             "which is a LINK failure rather than a load one, since ECMAScript §16.2.1.6.1.2 \"Link ( )\" runs in "
             "between and ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" throws a SyntaxError for an "
             "export it cannot resolve");
    const char *mh_bind_why = NULL;
 int mh_bind = 1;
    fold_row(&mh_bind, &mh_bind_why, param_value_is(js, "/api/mhbind", "w", "mhBIND"),
             "the importer's body ran and could not read the NAMED imported binding: ECMAScript §16.2.1.7.2.2 "
             "\"ResolveExport ( exportName [ , resolveSet ] )\" is the arm that answers it — \"ResolveExport "
             "attempts to resolve an imported binding to the actual defining module and local binding name\" — "
             "and ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" is what puts the resulting "
             "cell in the importing module's environment. `mhWRONG` is that cell holding something other "
             "than the dependency's own "
             "value, which is a resolution that answered the wrong module or the wrong name; the token ABSENT "
             "with `mhHOST` present is the read having THROWN, which is the real bundle's "
             "`<name> is not initialized` on an imported binding rather than on a local one");
    const char *mh_default_why = NULL;
 int mh_default = 1;
    fold_row(&mh_default, &mh_default_why, param_value_is(js, "/api/mhdefault", "w", "mhDEF"),
             "the importer's body ran and the STATIC DEFAULT import read back no usable value: `mhNODEF` is the "
             "ESM-interop read a real bundle also fails. It is a DIFFERENT cell from the one `mod-default` "
             "reads — that row reads `default` off a namespace OBJECT, which ECMAScript §16.2.1.13 "
             "\"GetModuleNamespace ( module )\" mints, and this one reads an imported BINDING resolved at link "
             "time — so the two reading differently localises the defect to whichever of the two mints the cell. "
             "The token ABSENT with `mh-bind` answered is the read having THROWN");
    const char *mh_nofail_why = NULL;
 int mh_nofail = 1;
    fold_row(&mh_nofail, &mh_nofail_why, !strstr(js, "\"/api/mhfail\""),
             "the graph load REJECTED: /api/mhfail is in this document, so `await import('/chunk/mdhost.js')` "
             "threw and its `w` carries the error NAME. A `TypeError` is HTML §8.1.6.7.3 "
             "HostLoadImportedModule's onSingleFetchComplete refusing a reply — which for a `text/javascript` "
             "body means the child's address was never served rather than that its type was wrong — and a "
             "`SyntaxError` is ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" having failed to "
             "resolve an export, "
             "which is a LINK failure and the one state that reaches this row with `mh-dep` answered");
    /* §8.1.4.4's MODULE ENTRY AND ITS PARK SEAM — TWO ROWS, BECAUSE THEY ARE TWO DIFFERENT DIFFS.
       THIS DOCUMENT'S MODULE OBSERVATIONS WERE ALL BEHIND A RUNG ABOUT SOMETHING ELSE. `/api/csmod` above is
       rung TWO of `current-script-restore`, whose rung ONE is a TIMER record, so while the timer is unreached
       nothing reports on the module arm at all — it could stop running entirely and no row here would move.
       That is the three-states-behind-one-answer this file's readers exist to refuse, and it is why the rows
       below ask of an endpoint NO other statement in this document can emit.
       THE STATEMENT COMPILES ONLY THROUGH THE MODULE ENTRY, which is what makes rung 1 a claim about
       §8.1.4.4 rather than about a counter: it carries a TOP-LEVEL `await`, which ECMAScript §16.2.1.6
       ParseModule accepts and §16.1.6 ParseScript refuses. A loader that classified the row CLASSIC would
       fail the compile and emit neither record, so a record here IS the module algorithm having run.
       THE TWO ROWS ARE ENTAILED AND ARE STILL TWO ROWS. `module-tla` implies `module-entry` — a body cannot
       resume past an await it never reached — so folded they would read as one 0 for either of two opposite
       repairs: the loader's classification of the row, and the flow machinery's park/resume of an async
       module body. Split, the pair NAMES which. */
    const char *modentry_why = NULL;
 int modentry_tt = 1;
    fold_row(&modentry_tt, &modentry_why, !!strstr(js, "\"/api/modreach\""),
             "NOT REACHED: there is no /api/modreach record at all, so §8.1.4.4's MODULE entry never ran this "
             "document's module. The source carries a top-level `await`, which §16.1.6 ParseScript refuses, so "
             "a CLASSIC classification of this row fails the compile and emits nothing — read the "
             "`program-did-not-compile` step-unit row beside this one to tell that from the SCHEDULE");
    const char *modtla_why = NULL;
 int modtla_tt = 1;
    fold_row(&modtla_tt, &modtla_why, !!strstr(js, "\"/api/modreach\""),
             "NOT REACHED: there is no /api/modreach record at all, so the module body never began and the "
             "await below it was never reached. That is `module-entry`'s finding, not this row's");
    fold_row(&modtla_tt, &modtla_why, param_value_is(js, "/api/modtla", "w", "resumed"),
             "the module body BEGAN and did not come back from its top-level `await`: /api/modreach is here "
             "and /api/modtla is not. §16.2.1.6.1.3.1's async-evaluated body parks into the slot "
             "JS_ResumeParkedFlow drains at the top of the scheduler loop, so a continuation that never "
             "resumed is the park seam dropping a module's frame where it carries every other flow's — and "
             "a module whose evaluation never completes leaves its promise pending for ever");
    /* HTML §8.1.6.7.1 HostGetImportMetaProperties, read in an inline module and in an external one. `u=TypeError`
       is `import.meta.resolve` missing; a `Bad` token names which member answered wrong. */
    const char *mmetain_why = NULL;
    int mmetain_tt = 1;
    fold_row(&mmetain_tt, &mmetain_why, !!strstr(js, "\"/api/mmetain\""),
             "NOT REACHED: no /api/mmetain record, so the inline module did not run past its await");
    fold_row(&mmetain_tt, &mmetain_why,
             param_value_is(js, "/api/mmetain", "u", "miURL") && param_value_is(js, "/api/mmetain", "r", "miRES") &&
                 param_value_is(js, "/api/mmetain", "p", "miNULL"),
             "an inline module's import.meta is not `{ url: document.baseURI, resolve }` over a null prototype");
    const char *mmetaext_why = NULL;
    int mmetaext_tt = 1;
    fold_row(&mmetaext_tt, &mmetaext_why, !!strstr(js, "\"/api/mmetaext\""),
             "NOT REACHED: no /api/mmetaext record, so `/chunk/mdmeta.js` was not loaded or did not run");
    fold_row(&mmetaext_tt, &mmetaext_why,
             param_value_is(js, "/api/mmetaext", "u", "mxURL") && param_value_is(js, "/api/mmetaext", "r", "mxRES"),
             "an external module's import.meta.url is not its own address, or `resolve` did not resolve against it");
    /* ECMAScript §27.5.1.3 resolveSteps step 2.f over the page's code. `then-getter`: the getter's function
       receives the resolving functions in a rest parameter and fulfils with `tgOK`. `import-unknown`: the
       unknown namespace is adopted on the trampoline, and an arm that fulfils runs the `then` callback. */
    const char *thengetter_why = NULL;
    int thengetter_tt = 1;
    fold_row(&thengetter_tt, &thengetter_why, param_value_is(js, "/api/tgetter", "w", "tgOK"),
             "a promise resolved with a thenable whose `then` is a getter did not fulfil with `tgOK` — no "
             "/api/tgetter record means the getter, its rest-parameter call or the reaction did not run");
    const char *impunk_why = NULL;
    int impunk_tt = 1;
    fold_row(&impunk_tt, &impunk_why, param_value_is(js, "/api/impunk", "w", "iuRES"),
             "no arm of `import()` over an unknown specifier fulfilled — a `TypeError` value is the rejection "
             "arm alone, and no record means the resolve never ran");
    /* §16.2.1.7.3.1 InitializeEnvironment's BINDING, asked at the module body's own level and again from two
       closures down. The pair is entailed — the nested read cannot be reported on while the statement has not
       run — and the statement that answers them names WHICH of two opposite repairs a 0 is: the prologue that
       initializes the cell, or the closure-variable chain that reaches it. */
    const char *mfdtop_why = NULL;
 int mfdtop_tt = 1;
    fold_row(&mfdtop_tt, &mfdtop_why, param_value_is(js, "/api/mfdtop", "d", "ok"),
             "the module's top-level FUNCTION DECLARATION is not a function at the module body's own level. "
             "§16.2.1.7.3.1's lexical pass runs InstantiateFunctionObject and InitializeBinding for it BEFORE "
             "§16.2.1.7.3.2 ExecuteModule, so no point in this body can observe a pre-instantiation value — "
             "read the `d` param: `undefined` is the binding born VAR-shaped and read as a plausible datum, "
             "and an ABSENT record is the statement not having run at all, which this row cannot tell from a "
             "document whose tail no program reached");
    const char *mfdnest_why = NULL;
 int mfdnest_tt = 1;
    fold_row(&mfdnest_tt, &mfdnest_why, !!strstr(js, "\"/api/mfdtop\""),
             "NOT REACHED: there is no /api/mfdtop record at all, so the module statement this row is about "
             "never ran and the closure chain below it was never exercised. That is `mfd-top`'s finding, not "
             "this row's");
    fold_row(&mfdnest_tt, &mfdnest_why, param_value_is(js, "/api/mfdnest", "d", "Fok"),
             "the module's top-level FUNCTION DECLARATION resolved at the module body's own level and NOT from "
             "two FunctionExpression levels below it: /api/mfdtop carries `ok` and /api/mfdnest does not carry "
             "`Fok`. The binding is one Module Environment Record cell either way, so the two reads cannot "
             "disagree about §16.2.1.7.3.1 — what differs is the CHAIN get_closure_var builds from the use "
             "down through each nesting level, which is where a lost or mis-indexed closure variable makes a "
             "correctly-initialized cell read as `undefined` at a call the page then reports as `not a "
             "function` arbitrarily far from the module. This is the shape a real ESM chunk's `@swc/helpers` "
             "shim has, so a 0 here is a whole bundle's endpoints lost on line 1");
    /* ─── HTML §4.12.1.1's PARK FOR A CONNECTED `<script src>`, AND THE PROGRAM ITS REPLY BECOMES ──────────
       FOUR CLAUSES IN THE ORDER THE FACT IS BUILT, so a 0 names which of four things happened — and they are
       four different repairs. (1) the injecting statement RAN at all, which is the SCHEDULE. (2) the `src` IDL
       setter reflected to the content attribute, which is the one failure that is THIS FIXTURE's: with no `src`
       on the element §4.12.1.1 takes its no-source arm and parks nothing, and every clause below would then
       read zero for a defect in the document rather than in the engine. (3) the PARK happened — the endpoint
       record for the served address is emitted by `pending_park_request` at the one park door, so its presence
       says the post-connection steps ran over a CONNECTED element, `prepare` reached the as-soon-as-possible
       destination, and `engine_pending_script_url` pushed the only `FLOW_PENDING_SCRIPT` record there is. (4)
       the reply was DELIVERED and its bytes became a program of this flow.
       CLAUSE 3 ASKS THE ABSOLUTE ADDRESS AND THAT IS THE WHOLE POINT OF THE SPELLING. The park carries the
       result of §4.12.1.1's "encoding-parsing a URL given src, relative to el's node document", so the record
       the door emits names `https://x.test/chunk/injsrc.js` and never the relative reference this document
       wrote — a row asking the relative spelling would be asking for a string no park has ever held.
       A 0 AT CLAUSE 4 HAS TWO READINGS AND THE RUN'S OWN STREAM SEPARATES THEM, which is why the text names
       the command rather than a conclusion. Either this host served the address as DATA — `tf_served_at` did
       not match, and the delivery compiled `{"region":"us-west-2"}`, which is not a Script — or the delivery
       arm did not compile a JavaScript-typed reply at all. The first raises an UNCAUGHT page error at an
       address this fixture declares nothing for, so it prints `@PAGEERR at=https://x.test/chunk/injsrc.js` in
       the run's own stream and appears in no `@PAGEERR-STAGED` line; the second prints nothing. That is the
       discriminator, and it is in the log rather than in the result document, which is why no clause here can
       ask it: a clause over `pageErrors` would have to match the address inside a message this reader has
       never been shown, and a clause that cannot fail is not a check. */
    const char *injsrc_why = NULL;
 int injsrc_tt = 1;
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"/api/injmade\""),
             "NOT REACHED: there is no /api/injmade record at all, so the statement that creates and appends "
             "the `<script src>` never ran. That is the SCHEDULE, and it says nothing whatever about whether "
             "§4.12.1.1's prepare reaches this engine's one injected-script park. Read `completed` on the "
             "@COLD line beside it: this program stands at the TAIL of the document, so a `completed` below "
             "its own index is this row not having been asked");
    fold_row(&injsrc_tt, &injsrc_why, param_value_is(js, "/api/injmade", "d", "ok"),
             "the statement RAN and `s.src = ...` did not reflect to the content attribute: /api/injmade's "
             "`d` is `wrong`, so `s.getAttribute('src')` was not the address this line assigned. §4.12.1.1 "
             "reads the ATTRIBUTE, so prepare would take the no-source arm and park nothing — THAT IS A "
             "DEFECT IN THIS FIXTURE OR IN THE `src` REFLECTION AND NOT IN THE PARK, and it is its own clause "
             "for exactly that reason");
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"https://x.test/chunk/injsrc.js\""),
             "THE ELEMENT WAS CONNECTED WITH A `src` AND NO PARK WAS TAKEN. The two clauses above say the "
             "statement ran and the attribute was there before the append, so §4.12.1.1's post-connection "
             "steps either did not run over this element or `prepare` did not reach the as-soon-as-possible "
             "destination. The endpoint record is emitted by solver/engine.c's one park door, so its absence "
             "is the absence of the park itself and not of a reply — read core/dom/element.c's insertion walk "
             "and `script_block_schedule`, whose FIRST arm this element takes because `force async` is "
             "initially true and nothing here writes `async`");
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"/api/injran\""),
             "AN INJECTED `<script src>` PARKED AND ITS REPLY DID NOT BECOME A PROGRAM. The clause above says "
             "the park was taken, so either this host served the address as DATA (`tf_served_at` did not "
             "match, and the delivery compiled `{\"region\":\"us-west-2\"}`, which is not a Script) or "
             "solver/engine.c's FLOW_PENDING_SCRIPT delivery arm did not queue the bytes. THE RUN'S OWN "
             "STREAM SAYS WHICH: the first raises an undeclared page error, so `@PAGEERR "
             "at=https://x.test/chunk/injsrc.js` is printed and matches no `@PAGEERR-STAGED` line, and the "
             "second prints nothing. `/api/injran` is emitted by the served body alone and by no statement of "
             "any document here");
    /* …AND §3.1.7 "DOM tree accessors"' `currentScript` FOR A PROGRAM THAT CAME OFF THE WIRE, WHICH IS THE ONE
       THING NO HOST EDGE CAN BUY. A chunk queued by `loadScript` or by the `fetch()` delivery arm has no
       element behind it, so the slot is null while it runs; this park carries the element (solver/pending.h's
       `scriptEl`) and §4.12.1.1's classic arm sets the slot to it. A bundler's public-path preamble reads
       exactly that member, so an engine answering null there computes every lazy-chunk URL wrong.
       GATED ON THE ROW ABOVE AND THE ENTAILMENT IS BY PROGRAM ORDER, not by assertion: `/api/injran` is the
       only record either clause here can be answered by, and nothing emits it but the served program — so a 0
       up there is a 0 down here in every one of its four readings.
       TWO CLAUSES, BECAUSE A WRONG ELEMENT AND AN EMPTY SLOT ARE DIFFERENT DEFECTS. The first is a slot that
       answered the wrong element — `injhost` is the near-miss and is the program that INJECTED this one, which
       is what a slot written by the injecting program rather than by the running one gives. The second is the
       slot standing EMPTY, asked as an ABSENCE over the whole document for `current-script-restore`'s reason:
       the served body emits `injnull` in place of an id when the slot is null, so the marker is a POSITIVE
       statement about an empty slot and not the silence an absent param would be. It is armed by the clause
       above it, which establishes that the observer ran at all. */
    const char *injel_why = NULL;
 int injel_tt = 1;
    fold_row(&injel_tt, &injel_why, param_value_is(js, "/api/injran", "el", "injel"),
             "§4.12.1.1's classic arm did not answer §3.1.7's `currentScript` for a program fetched off an "
             "injected `<script src>`: /api/injran's `el` is not `injel`. `injhost` is the near-miss and names "
             "the defect — that is the program which INJECTED this one, so the slot was written by the "
             "injecting program rather than by the running one");
    fold_row(&injel_tt, &injel_why, !strstr(js, "\"injnull\""),
             "§4.12.1.1's classic arm left `currentScript` EMPTY for an injected program that ran: some arm "
             "reached the served body with a null slot, which the body reports as `injnull` rather than as a "
             "missing param. Asked of the WHOLE document deliberately — one arm seeing an empty slot is the "
             "finding, and an absence is the only thing that can prove this half — and ARMED by the clause "
             "above, which says the observer ran");
    /* WEB CRYPTOGRAPHY §29.4.5 AES-GCM EXPORT KEY'S THREE ARMS, AND THE ROW THAT SAYS WHETHER ANY OF THEM RAN.
       `xk-reach` stands FIRST for `td-reach`'s and `bs-reach`'s reason, and here it carries MORE than those
       two do: it is emitted after §14.3.6 generateKey RESOLVES, so it is simultaneously the reachability
       witness for the generateKey landing that preceded this one — which had none at all, and whose "no abort
       fires" prediction was therefore satisfied identically by a correct implementation and by a statement
       nobody executed.
       ITS TWO ZEROS ARE TOLD APART BY THE RECORD ITSELF, which is why the arms below can be read at all. NO
       /api/xkreach record means no flow reached this statement in this run — every row below is then about how
       far the run got and not about §29.4.5. A record whose `d` carries `no` means generateKey itself rejected
       and its `n` param NAMES the DOMException, which is this fixture asking for a capability rather than the
       export answering wrongly.
       Each arm is `param_value_only_all` and not `_has`: every one of these settlements is determined — the key's
       length, its usages and its extractability are all fixed by the statement's own literals and §29.4.5
       branches on nothing else — so a param carrying two values means the flow forked where this statement
       says it cannot, which is a finding and not a match. `_has` is also a SUBSTRING test, so an `ok` row
       would be satisfied by a failure spelling that happened to contain it. */
    const char *xkreach_why = NULL;
 int xk_reach = 1;
    fold_value_only(&xk_reach, &xkreach_why, js, "/api/xkreach", "d", "ok",
                    "§14.3.6 generateKey over §29.4.3 AES-GCM did not resolve, so NOTHING below is about §29.4.5. "
                    "Its TWO readings are told apart by the record: no /api/xkreach record at all means no flow "
                    "reached this statement — check `jobs run` before reading it as a defect, because every record "
                    "here is behind an await and settles through sc_resolve's JS_EnqueueCallJob, so a run with zero "
             "jobs cannot answer it however much `schedEvents` it reports; a record whose `d` carries `no` means "
                    "generateKey REJECTED and its `n` param names the DOMException");
    /* STEP 2's `raw` ARM, BOTH SUB-STEPS. The length is asked as a COMPARISON so the emitted byte is a literal
       on both paths — a concolic byteLength would show as TWO values of `d` rather than as an absent record,
       which is the failure this fixture must be able to SEE rather than be silenced by. */
    const char *xkraw_why = NULL;
 int xk_raw = 1;
    fold_row(&xk_raw, &xkraw_why, xk_reach, xkreach_why);
    fold_value_only(&xk_raw, &xkraw_why, js, "/api/xkraw", "d", "ok",
                    "§29.4.5 step 2's `raw` arm did not hand back the key's 32 octets: `d` carries `wrong` (the "
                    "ArrayBuffer came back a different length than §29.4.3 step 3 drew), or a DOMException name (the "
                    "arm threw where the standard defines no throw for `raw`), or two values (the flow forked over a "
                    "length this statement pins with a literal)");
    /* STEP 2's `jwk` ARM — ALL SEVEN SUB-STEPS, as four params of one record. `kty` and `alg` are the two
       this chapter WRITES ("oct", and "A256GCM" for a 256-bit key); `ext` and `ops` are the two it copies off
       the key, and `ops` asserts the ORDER as well as the membership, which core/crypto/crypto_key.h names as
       the load-bearing half — §9's recognized order is `encrypt, decrypt, …`, so two walks agreeing on which
       usages a key has could still disagree here and no membership test would report it. */
    const char *xkjwk_why = NULL;
 int xk_jwk = 1;
    fold_row(&xk_jwk, &xkjwk_why, xk_reach, xkreach_why);
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "kty", "oct",
                    "§29.4.5 step 2's `jwk` arm did not set `kty` to \"oct\" — or it threw, in which case `kty` "
                    "carries the DOMException name instead, which is the same param deliberately so that a throw "
                    "cannot read as an absent record");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "alg", "A256GCM",
                    "§29.4.5's `alg` sub-step answered the wrong clause for a 256-bit key. Its three clauses are "
                    "128/192/256 against A128GCM/A192GCM/A256GCM and it has NO Otherwise, so a wrong value here is "
                    "the length selector disagreeing with §29.4.3 step 8's `length`, not a page's input");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "ext", "true",
                    "§29.4.5's `ext` sub-step did not copy the [[extractable]] slot this statement set to true");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "ops", "encrypt.decrypt",
                    "§29.4.5's `key_ops` sub-step did not answer §9's recognized ORDER. The statement asked for "
                    "['encrypt','decrypt'] and §9 lists encrypt before decrypt, so `decrypt.encrypt` here is the two "
                    "walks core/crypto/crypto_key.h keeps as one having come apart, and a membership test would miss "
                    "it");
    /* STEP 2's `Otherwise`, WHICH IS THE ONLY THROW §29.4.5 DEFINES. It is a separate row and not a clause of
       the jwk one because it is the arm a page reaches with an ordinary call and the two DER formats are its
       whole population: §14.1's KeyFormat has four values and Web IDL §3.2.18 refused every other string
       before §14.3.10 step 1 ran, so `spki` is a page's own input and this is the refusal the standard names
       for it. A row asserting `resolved` here would be asserting the bug. */
    const char *xkspki_why = NULL;
 int xk_spki = 1;
    fold_row(&xk_spki, &xkspki_why, xk_reach, xkreach_why);
    fold_value_only(&xk_spki, &xkspki_why, js, "/api/xkspki", "d", "NotSupportedError",
                    "§29.4.5 step 2's `Otherwise: throw a NotSupportedError` did not fire for \"spki\": `d` carries "
                    "`resolved` (an AES-GCM key was exported in a format §29.4.5 defines no arm for) or another "
                    "DOMException name (the refusal happened for a different reason than the format)");
    const Probe rows[] = {
        /* THE SAME DELIVERY AT THE THIRD DOOR, and the KEY is this statement's own spelling for `lazy`'s
           reason exactly: `/api/injran` is in a body this host serves and in no document at all, and
           `/api/injmade` is composed by the statement rather than being its name. `/chunk/injsrc.js` is what
           a reader greps for to find the `injhost` statement these two rows are about.
           `injected-script-el` IS GATED ON `injected-script` because its only answerable record is the one
           that row's last clause asserts: a 0 above it is a 0 here under every reading, and the declaration
           is what stops a reader counting the pair as two independent findings. */
        { "injected-script", injsrc_tt, "/chunk/injsrc.js", SESS_EXPLORE, injsrc_why },
        { "injected-script-el", injel_tt, "/chunk/injsrc.js", SESS_EXPLORE, injel_why,
          .gate = "injected-script" },
        /* THE FIVE `import()` ROWS. The two entry rows are ungated — their 0 is a finding about the SCHEDULE —
           and the three readings are gated on them, for `orphan-gate`'s reason: an unconditional first emission
           that did not happen entails everything behind the `await` in the same statement. */
        /* THE SCRIPT-LEVEL `const` ROWS, whose whole value is being read BESIDE `mod-const` — see where they
           are folded for what each pairing localises. */
        { "md-self", md_self, "/api/selfdefault", SESS_EXPLORE, md_self_why },
        { "md-fork-ran", md_fork_ran, "/api/mdforkpath", SESS_EXPLORE, md_fork_ran_why },
        { "md-fork-reach", md_fork_reach, "/api/mdforkreach", SESS_EXPLORE, md_fork_reach_why, .gate = "md-fork-ran" },
        { "md-fork-both", md_fork_both, "/api/mdforkpath", SESS_EXPLORE, md_fork_both_why, .gate = "md-fork-reach" },
        { "md-fork-bind", md_fork_bind, "/api/mdforkpath", SESS_EXPLORE, md_fork_bind_why, .gate = "md-fork-ran" },
        { "mod-entered", mod_entered, "/api/modentered", SESS_EXPLORE, mod_entered_why },
        { "mod-const", mod_const, "/api/modconst", SESS_EXPLORE, mod_const_why, .gate = "mod-entered" },
        { "mod-default", mod_default, "/api/moddefault", SESS_EXPLORE, mod_default_why, .gate = "mod-entered" },
        { "mod-typeask", mod_typeask, "/api/modtypeask", SESS_EXPLORE, mod_typeask_why },
        { "mod-type", mod_type, "/api/modtype", SESS_EXPLORE, mod_type_why, .gate = "mod-typeask" },
        { "im-ask", im_ask, "/api/imask", SESS_EXPLORE, im_ask_why },
        { "im-map", im_map, "/api/imask", SESS_EXPLORE, im_map_why, .gate = "im-ask" },
        { "im-merge", im_merge, "/api/imask", SESS_EXPLORE, im_merge_why, .gate = "im-ask" },
        { "im-skip", im_skip, "/api/imask", SESS_EXPLORE, im_skip_why, .gate = "im-ask" },
        { "im-null", im_null, "/api/imask", SESS_EXPLORE, im_null_why, .gate = "im-ask" },
        { "im-scope-out", im_scope_out, "/api/imask", SESS_EXPLORE, im_scope_out_why, .gate = "im-ask" },
        { "im-scope-in", im_scope_in, "/api/imask", SESS_EXPLORE, im_scope_in_why, .gate = "im-ask" },
        { "im-late1", im_late1, "/api/imlate1", SESS_EXPLORE, im_late1_why },
        { "im-late2", im_late2, "/api/imask", SESS_EXPLORE, im_late2_why, .gate = "im-ask" },
        { "im-err", im_err, "/api/imerr", SESS_EXPLORE, im_err_why },
        { "mod-spec-bare-ask", ms_bare_ask, "/api/modbareask", SESS_EXPLORE, ms_bare_ask_why },
        { "mod-spec-bare", ms_bare, "/api/modbareask", SESS_EXPLORE, ms_bare_why, .gate = "mod-spec-bare-ask" },
        { "mod-spec-same-ask", ms_same_ask, "/api/modsameask", SESS_EXPLORE, ms_same_ask_why },
        { "mod-spec-same", ms_same, "/api/modsameask", SESS_EXPLORE, ms_same_why, .gate = "mod-spec-same-ask" },
        { "mod-spec-handler-ask", ms_handler_ask, "/api/modhandlerask", SESS_EXPLORE, ms_handler_ask_why },
        { "mod-spec-handler", ms_handler, "/api/modhandlerask", SESS_EXPLORE, ms_handler_why,
          .gate = "mod-spec-handler-ask" },
        { "mod-spec-eval-ask", ms_eval_ask, "/api/modevalask", SESS_EXPLORE, ms_eval_ask_why },
        { "mod-spec-eval", ms_eval, "/api/modevalask", SESS_EXPLORE, ms_eval_why, .gate = "mod-spec-eval-ask" },
        { "mod-world-reach", mod_world_reach, "/api/modworldreach", SESS_EXPLORE, mod_world_reach_why },
        { "mod-world", mod_world, "/api/modworld", SESS_EXPLORE, mod_world_why, .gate = "mod-world-reach" },
        /* THE TWO-WORLD CACHE ROWS, WHOSE WHOLE VALUE IS BEING READ BESIDE `mod-world`: that row's subject is a
           module cell two spec phases write, and this one's is an ordinary closure cell and an ordinary
           property. Both at 0 says a world reads ANY state it did not write itself; `mod-world` at 0 with
           `cj-world` at 1 localises it to the module phases. */
        { "cj-ran", cj_ran, "/api/cjreach", SESS_EXPLORE, cj_ran_why },
        { "cj-reach", cj_reach, "/api/cjreach", SESS_EXPLORE, cj_reach_why, .gate = "cj-ran" },
        { "cj-world", cj_world, "/api/cjworld", SESS_EXPLORE, cj_world_why, .gate = "cj-reach" },
        /* THE DRIVE'S THREE, AND THE KEY IS `/chunk/mdmod.js` FOR `reply-program`'S REASON EXACTLY:
           `/api/moddriveran` is in a body this host SERVES and in no document at all, and what the document
           contributes is the `import()` that links the module and so mints the function object the orphan walk
           can find. A key is a substring of the PROGRAM, never of the answer.
           THE SAME KEY AS NO ROW ABOVE, DELIBERATELY. `mod-entered` and `mod-world-reach` are keyed on their
           own emissions because those statements are the document's; these three are keyed on the chunk because
           the statement is the module's, and the two importing statements are merely what makes it exist. */
        { "mod-drive-ran", mod_drive_ran, "/chunk/mdmod.js", SESS_EXPLORE, mod_drive_ran_why },
        { "mod-drive-fn", mod_drive_fn, "/chunk/mdmod.js", SESS_EXPLORE, mod_drive_fn_why,
          .gate = "mod-drive-ran" },
        { "mod-drive-const", mod_drive_const, "/chunk/mdmod.js", SESS_EXPLORE, mod_drive_const_why,
          .gate = "mod-drive-fn" },
        /* THE STATIC IMPORT'S FIVE. `mh-ask` is keyed on the DOCUMENT'S own emission because the statement is
           the document's; the other four are keyed on `/chunk/mdhost.js` for the drive rows' reason exactly —
           their emissions are in bodies this host SERVES and in no document at all, and what the document
           contributes is the `import()` that makes the graph exist. A key is a substring of the PROGRAM, never
           of the answer, and `/api/mhdep` appears in no document so a row keyed on it would be selected by no
           run while the table it sits in read as complete.
           `mh-nofail` IS KEYED ON ITS OWN ADDRESS BECAUSE ITS EMISSION IS THE DOCUMENT'S, in the `catch` arm,
           so unlike the four above it names a statement this file writes rather than one it serves. */
        { "mh-ask", mh_ask, "/api/mhask", SESS_EXPLORE, mh_ask_why },
        { "mh-dep", mh_dep, "/chunk/mdhost.js", SESS_EXPLORE, mh_dep_why, .gate = "mh-ask" },
        { "mh-host", mh_host, "/chunk/mdhost.js", SESS_EXPLORE, mh_host_why, .gate = "mh-dep" },
        { "mh-bind", mh_bind, "/chunk/mdhost.js", SESS_EXPLORE, mh_bind_why, .gate = "mh-host" },
        { "mh-default", mh_default, "/chunk/mdhost.js", SESS_EXPLORE, mh_default_why, .gate = "mh-host" },
        { "mh-nofail", mh_nofail, "/api/mhfail", SESS_EXPLORE, mh_nofail_why, .reach = "mh-ask" },
        /* §29.4.5's THREE ARMS AND THEIR REACH ROW. The key is each row's own endpoint, so a 0 is already a
           localisation; `xk-reach` is keyed on the same statement and stands first because it is what says
           whether the three below it are about §29.4.5 or about how far the run got. */
        { "xk-reach", xk_reach, "/api/xkreach", SESS_EXPLORE, xkreach_why },
        { "xk-raw", xk_raw, "/api/xkraw", SESS_EXPLORE, xkraw_why },
        { "xk-jwk", xk_jwk, "/api/xkjwk", SESS_EXPLORE, xkjwk_why },
        { "xk-spki", xk_spki, "/api/xkspki", SESS_EXPLORE, xkspki_why },
        { "module-entry", modentry_tt, "/api/modreach", SESS_EXPLORE, modentry_why },
        { "module-tla", modtla_tt, "/api/modtla", SESS_EXPLORE, modtla_why },
        { "module-meta-inline", mmetain_tt, "/api/mmetain", SESS_EXPLORE, mmetain_why },
        { "module-meta-external", mmetaext_tt, "/chunk/mdmeta.js", SESS_EXPLORE, mmetaext_why },
        { "then-getter", thengetter_tt, "/api/tgetter", SESS_EXPLORE, thengetter_why },
        { "import-unknown", impunk_tt, "/api/impunk", SESS_EXPLORE, impunk_why },
        /* §16.2.1.7.3.1's BINDING. `mfd-top` stands first because it is what says whether the row below it is
           about the closure chain or about how far the run got. */
        { "mfd-top", mfdtop_tt, "/api/mfdtop", SESS_EXPLORE, mfdtop_why },
        { "mfd-nest", mfdnest_tt, "/api/mfdnest", SESS_EXPLORE, mfdnest_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_modules);
