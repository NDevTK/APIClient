#include "test_forced_rows.h"

/* The rows of the `modules` document (fixture/modules.h). */
static void probes_modules(const char *js, Probe *tab, int *n) {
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
    const Probe rows[] = {
        { "mod-entered", mod_entered, "/api/modentered", SESS_EXPLORE, mod_entered_why },
        { "mod-const", mod_const, "/api/modconst", SESS_EXPLORE, mod_const_why, .gate = "mod-entered" },
        { "mod-default", mod_default, "/api/moddefault", SESS_EXPLORE, mod_default_why, .gate = "mod-entered" },
        { "mod-world-reach", mod_world_reach, "/api/modworldreach", SESS_EXPLORE, mod_world_reach_why },
        { "mod-world", mod_world, "/api/modworld", SESS_EXPLORE, mod_world_why, .gate = "mod-world-reach" },
        { "mod-drive-ran", mod_drive_ran, "/api/modentered", SESS_EXPLORE, mod_drive_ran_why },
        { "mod-drive-fn", mod_drive_fn, "/api/modentered", SESS_EXPLORE, mod_drive_fn_why,
          .gate = "mod-drive-ran" },
        { "mod-drive-const", mod_drive_const, "/api/modentered", SESS_EXPLORE, mod_drive_const_why,
          .gate = "mod-drive-fn" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_modules);
