#include "test_forced_rows.h"

static void probes_actsheld(const char *js, Probe *tab, int *n) {
    const long arms = tf_json_long(js, "\"drivesUndispatched\":");
    const long framed = tf_json_long(js, "\"drivesUndispatchedFramed\":");
    const char *ck_why = NULL, *ar_why = NULL, *fr_why = NULL;
    int ck_tt = 1, ar_tt = 1, fr_tt = 1;

    fold_row(&ck_tt, &ck_why, !!strstr(js, "\"/api/ah/click\""),
             "NOT REACHED: no /api/ah/click record, so no click on a button was offered");
    fold_row(&ar_tt, &ar_why, arms > 0,
             "NOT REACHED: the result's census holds no minted drive awaiting its first dispatch (or no "
             "`drivesUndispatched`), so the frame count below reads an empty population");
    fold_row(&fr_tt, &fr_why, framed == 0,
             "a minted drive not yet dispatched holds a call frame (`drivesUndispatchedFramed` above 0, or absent): "
             "the act's arm built its call at the ask instead of at its first pick");
    const Probe rows[] = {
        { "acts-held-click", ck_tt, "function ahClick", SESS_EXPLORE, ck_why },
        { "acts-held-arms", ar_tt, "function ahClick", SESS_EXPLORE, ar_why },
        { "acts-held-frames", fr_tt, "function ahClick", SESS_EXPLORE, fr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actsheld);
