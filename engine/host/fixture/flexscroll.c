#include "test_forced_rows.h"

/* The rows of the `flexscroll` document (fixture/flexscroll.h): the script after window.scrollTo() runs, so the
   scrolling-area measurement laid out the unstretched column-flex heading under its resting drive. */
static void probes_flexscroll(const char *js, Probe *tab, int *n) {
    const char *fs_why = NULL;
    int fs_tt = 1;
    fold_row(&fs_tt, &fs_why, !!strstr(js, "\"/api/fxs-scrolled\""),
             "NOT REACHED: there is no /api/fxs-scrolled record, so the script never ran past window.scrollTo()");
    const Probe rows[] = {
        { "fxs-after-scroll", fs_tt, "fxsAfterScroll", SESS_EXPLORE, fs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexscroll);
