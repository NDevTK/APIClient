#include "test_forced_rows.h"

/* The rows of the `ioask` document (fixture/ioask.h): Intersection Observer §3.2.10 step 2.2.2's throttle over an
   unknown delay and step 2.2.13's threshold walk over an unknown threshold are forks, so each reaches both of its
   outcomes: observer A reported on one arm and skipped on the other, observer B's index moved on one and held on
   the other. */
static void probes_ioask(const char *js, Probe *tab, int *n) {
    const char *dl_why = NULL, *th_why = NULL;
    int dl_tt = 1, th_tt = 1;

    fold_row(&dl_tt, &dl_why, !!strstr(js, "\"/api/ioask-delay-ran\""),
             "NOT REACHED: there is no /api/ioask-delay-ran record, so no arm of step 2.2.2 over the fragment's "
             "delay let observer A report");
    fold_row(&dl_tt, &dl_why, !!strstr(js, "\"/api/ioask-delay-skipped\""),
             "NOT REACHED: there is no /api/ioask-delay-skipped record, so no arm of step 2.2.2 over the fragment's "
             "delay skipped observer A through the second frame");
    fold_row(&th_tt, &th_why, !!strstr(js, "\"/api/ioask-threshold-held\""),
             "NOT REACHED: there is no /api/ioask-threshold-held record, so no arm of step 2.2.13 over window.name's "
             "threshold kept observer B's index when the ratio moved from 0.5 to 1");
    fold_row(&th_tt, &th_why, !!strstr(js, "\"/api/ioask-threshold-crossed\""),
             "NOT REACHED: there is no /api/ioask-threshold-crossed record, so no arm of step 2.2.13 over "
             "window.name's threshold put it above the first frame's ratio of 0.5");
    const Probe rows[] = {
        { "io-throttle-ask", dl_tt, "/api/ioask-delay-ran", SESS_EXPLORE, dl_why },
        { "io-threshold-ask", th_tt, "/api/ioask-threshold-held", SESS_EXPLORE, th_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ioask);
