#include "test_forced_rows.h"

/* The rows of the `cuthold` document (fixture/cuthold.h): the markup search over the fragment fires, which from an
   arm of the fragment's snapshot needs the peer's post held until the replay passed the timer's branch that marks
   the step; and an arm delivered a held record where its frozen path did. */
static void probes_cuthold(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *fw_why = NULL, *hd_why = NULL;
    int fw_tt = 1, hd_tt = 1;

    fold_row(&fw_tt, &fw_why, !!strstr(js, "\"/api/ch-recv\""),
             "NOT REACHED: there is no /api/ch-recv record, so no poll saw the post arrive after the step was marked");
    fold_row(&fw_tt, &fw_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.hash");
    fold_row(&fw_tt, &fw_why, has && s_stage(js, "innerHTML", hs) == S_FIRED,
             "the innerHTML <- location.hash search behind the peer's post did not fire a PoC");
    fold_row(&hd_tt, &hd_why, sr_census(js, "armsSeeded") > 0,
             "NOT REACHED: no candidate was forked off the fragment's snapshot");
    fold_row(&hd_tt, &hd_why, sr_census(js, "holdsMet") > 0,
             "no arm delivered a held record where its frozen path did: the peer's post reached the listener at "
             "the arm's first task boundary, before the timer's branch its path took first");
    const Probe rows[] = {
        { "ch-fired", fw_tt, "'chOut'", SESS_EXPLORE, fw_why },
        { "ch-held", hd_tt, "chStep", SESS_EXPLORE, hd_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cuthold);
