#include "test_forced_rows.h"

/* The rows of the `navrealm` document (fixture/navrealm.h): both arms ran, and the two scripts written into the
   frame in the '#nr' arm ran in that arm's own realm for the frame's document after the other arm's realm for it
   was collected. */
static void probes_navrealm(const char *js, Probe *tab, int *n) {
    const char *r_why = NULL, *q_why = NULL, *f_why = NULL, *i_why = NULL;
    int r_tt = 1, q_tt = 1, f_tt = 1, i_tt = 1;
    fold_row(&r_tt, &r_why, !!strstr(js, "\"/api/nr-removed\""),
             "NOT REACHED: there is no /api/nr-removed record, so the arm that removed the frame never ran");
    fold_row(&q_tt, &q_why, !!strstr(js, "\"/api/nr-queued\""),
             "NOT REACHED: there is no /api/nr-queued record, so no arm wrote the frame's scripts");
    fold_row(&f_tt, &f_why, !!strstr(js, "\"/api/nr-frame-ran\""),
             "NOT REACHED: there is no /api/nr-frame-ran record, so the external script written into the frame in "
             "the '#nr' arm never ran");
    fold_row(&i_tt, &i_why, !!strstr(js, "\"/api/nr-inline-ran\""),
             "NOT REACHED: there is no /api/nr-inline-ran record, so the inline script queued behind it never ran");
    const Probe rows[] = {
        { "nr-removed", r_tt, "nrArm", SESS_EXPLORE, r_why },
        { "nr-queued", q_tt, "nrArm", SESS_EXPLORE, q_why },
        { "nr-frame-ran", f_tt, "nrArm", SESS_EXPLORE, f_why, .gate = "nr-queued" },
        { "nr-inline-ran", i_tt, "nrArm", SESS_EXPLORE, i_why, .gate = "nr-queued" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_navrealm);
