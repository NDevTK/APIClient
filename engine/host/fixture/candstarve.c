#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `candstarve` document (fixture/candstarve.h): the markup search over the decoded fragment fires
   while the family that detected it emits on every task, from an arm of the fragment's snapshot. */
static void probes_candstarve(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *fw_why = NULL; int fw_tt = 1;

    fold_row(&fw_tt, &fw_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.hash, so the decoded fragment "
             "never reached the markup write tainted");
    fold_row(&fw_tt, &fw_why, sr_census(js, "armsSeeded") > 0,
             "NOT REACHED: no candidate was forked off the fragment's snapshot");
    fold_row(&fw_tt, &fw_why, has && s_stage(js, "innerHTML", hs) == S_FIRED,
             "the innerHTML <- location.hash search did not fire while its document's family kept emitting: its "
             "candidates were not served as arms of that family");
    const Probe rows[] = {
        { "fst-fired", fw_tt, "'fstOut'", SESS_EXPLORE, fw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_candstarve);
