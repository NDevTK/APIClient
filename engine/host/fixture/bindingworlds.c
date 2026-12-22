#include "test_forced_rows.h"

/* The rows of the `bindingworlds` document (fixture/bindingworlds.h). */
static void probes_bindingworlds(const char *js, Probe *tab, int *n) {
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
             "lost in one world rather than the fork not happening");
    const char *md_fork_bind_why = NULL;
    int md_fork_bind = 1;
    fold_row(&md_fork_bind, &md_fork_bind_why, !!strstr(js, "\"/api/mdforkpath\""),
             "NOT REACHED: there is no /api/mdforkpath record, so no arm reached the binding read at all and "
             "the absence of `mdfWRONG` is an artifact of the statement not running rather than a world that "
             "bound correctly. That is the SCHEDULE and says nothing about the binding");
    fold_row(&md_fork_bind, &md_fork_bind_why, !strstr(js, "mdfWRONG"),
             "an arm of the forked path read the `const` UNINITIALISED — `mdfWRONG` is in the document. The "
             "binding is the PROGRAM's and neither world wrote it, so a world that reads it uninitialised is "
             "reading its own timeline wrongly rather than another world's state");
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
    const Probe rows[] = {
        { "md-self", md_self, "/api/selfdefault", SESS_EXPLORE, md_self_why },
        { "md-fork-ran", md_fork_ran, "/api/mdforkpath", SESS_EXPLORE, md_fork_ran_why },
        { "md-fork-reach", md_fork_reach, "/api/mdforkreach", SESS_EXPLORE, md_fork_reach_why, .gate = "md-fork-ran" },
        { "md-fork-both", md_fork_both, "/api/mdforkpath", SESS_EXPLORE, md_fork_both_why, .gate = "md-fork-reach" },
        { "md-fork-bind", md_fork_bind, "/api/mdforkpath", SESS_EXPLORE, md_fork_bind_why, .gate = "md-fork-ran" },
        { "cj-ran", cj_ran, "/api/cjreach", SESS_EXPLORE, cj_ran_why },
        { "cj-reach", cj_reach, "/api/cjreach", SESS_EXPLORE, cj_reach_why, .gate = "cj-ran" },
        { "cj-world", cj_world, "/api/cjworld", SESS_EXPLORE, cj_world_why, .gate = "cj-reach" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bindingworlds);
