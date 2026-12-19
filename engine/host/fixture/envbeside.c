#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `envbeside` document (fixture/envbeside.h): the markup search over the decoded fragment fires
   though the delivered string stands beside an environment unknown. */
static void probes_envbeside(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *fw_why = NULL; int fw_tt = 1;

    fold_row(&fw_tt, &fw_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.hash, so the decoded fragment "
             "never reached the markup write tainted");
    fold_row(&fw_tt, &fw_why, has && s_stage(js, "innerHTML", hs) == S_FIRED,
             "the innerHTML <- location.hash search did not fire a PoC: a candidate's write beside Math.random() is "
             "unknown through the environment alone, and solve.c's cand_sink_cstr measures its example");
    const Probe rows[] = {
        { "eb-fired", fw_tt, "'ebOut'", SESS_EXPLORE, fw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envbeside);
