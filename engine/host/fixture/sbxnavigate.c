#include "test_forced_rows.h"

/* The rows of the `sbxnavigate` document (fixture/sbxnavigate.h): each value Chrome 155 answered for it. Its report
   is reached only on a run whose top-level document no frame navigated. */
static void probes_sbxnavigate(const char *js, Probe *tab, int *n) {
    static const char *const want[][2] = {
        { "sib2", "sib2" }, { "top", "null" }, { "sib", "null" }, { "link", "clicked" }, { "tlact", "clicked" },
        { "sibdoc", "kept" }, { "loc", "SecurityError" },
    };
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/sbxnav"),
             "NOT REACHED: there is no /api/sbxnav record, so the parent's report timer never ran");
    for (size_t i = 0; i < COUNTOF(want); i++)
        fold_value_only(&tt, &why, js, "/api/sbxnav", want[i][0], want[i][1],
                        "an /api/sbxnav value is not the one Chrome 155 answered (fixture/sbxnavigate.h)");
    /* Chrome 155 with its popup blocker on answers null for the allow-popups frame's open(u, 'sib') without
       activation and a new window ('other') after a click, leaving the sibling frame where it was. */
    fold_row(&tt, &why, param_value_only_observed(js, "/api/sbxnav", "sibp", "null"),
             "the allow-popups frame's open(u, 'sib') did not answer null on the observed run, as Chrome 155 does");
    fold_row(&tt, &why, param_value_count_of(js, "/api/sbxnav", "sibp", "other") > 0,
             "NOT REACHED: no world of the allow-popups frame's open(u, 'sib') opened a new window, which Chrome "
             "155 does with transient activation (§7.3.1.7 step 7 passing a name §7.4.2.4 refuses)");
    fold_row(&tt, &why, param_value_count_of(js, "/api/sbxnav", "sibp", "sib") == 0,
             "an open(u, 'sib') from the allow-popups frame answered the sibling frame §7.4.2.4 refuses it");
    const Probe rows[] = { { "sandboxed-navigation", tt, "/api/sbxnav", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_sbxnavigate);
