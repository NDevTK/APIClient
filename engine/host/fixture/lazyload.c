#include "test_forced_rows.h"

/* The rows of the `lazyload` document (fixture/lazyload.h). */
static void probes_lazyload(const char *js, Probe *tab, int *n) {
    const char *lo_why = NULL; int lo_tt = 1;
    fold_row(&lo_tt, &lo_why, !!strstr(js, "\"/api/ll-offscreen\""),
             "NOT REACHED: there is no /api/ll-offscreen record, so the observer's first notification never ran");
    const char *lv_why = NULL; int lv_tt = 1;
    fold_row(&lv_tt, &lv_why, !!strstr(js, "\"/api/ll-visible\""),
             "NOT REACHED: there is no /api/ll-visible record, so no world scrolled the box into view: the first "
             "frame's geometry decided the observer's arm");
    fold_row(&lv_tt, &lv_why, !!strstr(js, "\"/api/ll-chunk\""),
             "the visible arm ran but its lazy chunk never loaded or its init never ran");
    const char *lh_why = NULL; int lh_tt = 1;
    fold_row(&lh_tt, &lh_why, !!strstr(js, "\"/api/ll-hidden\""),
             "NOT REACHED: there is no /api/ll-hidden record, so no world had the person leave the page");
    const Probe rows[] = {
        { "ll-offscreen", lo_tt, "/api/ll-offscreen", SESS_EXPLORE, lo_why },
        { "ll-visible-chunk", lv_tt, "/api/ll-visible", SESS_EXPLORE, lv_why },
        { "ll-hidden", lh_tt, "/api/ll-hidden", SESS_EXPLORE, lh_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lazyload);
