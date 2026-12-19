#include "test_forced_rows.h"

/* The rows of the `formsched` document (fixture/formsched.h): a form submission is scheduled on its target
   navigable, by Chrome's reading of §4.10.22.3's planned navigation. */
static void probes_formsched(const char *js, Probe *tab, int *n) {
    static const char want[] = "fa=/fs1/b,fb=/fs2/c,fc=/fs2/d,fd=/fs3/loc";
    static char got[512], msg[768];
    Probe rows[1];
    const char *w = NULL;
    int tt = 1;

    fold_row(&tt, &w, !!strstr(js, "\"/api/fs-done"),
             "NOT REACHED: there is no /api/fs-done record, so the frames did not each load once");
    /* The page's own run is Chrome's; a driven `load` handler reports into its own world's record. */
    if (!param_value_only_observed(js, "/api/fs-done", "frames", want)) {
        param_undriven_values(js, "/api/fs-done", "frames", got, sizeof got);
        snprintf(msg, sizeof msg,
                 "the frames' paths after one task's submissions are not Chrome's `%s` (the undriven records read "
                 "`%s`): Chrome keeps one scheduled submission per target navigable and cancels it for a later "
                 "cross-document navigation of that navigable", want, got);
        fold_row(&tt, &w, 0, msg);
    }
    rows[0] = (Probe){ "formsched-frames", tt, "/api/fs-done", SESS_EXPLORE, w };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_formsched);
