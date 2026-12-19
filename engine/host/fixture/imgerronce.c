#include "test_forced_rows.h"

/* The rows of the `imgerronce` document. */
static void probes_imgerronce(const char *js, Probe *tab, int *n) {
    /* One write of `<img src="">` through innerHTML queues one `error`: every instance of HTML §4.8.4.3.5
       Updating the image data but the last returns at its microtask, so no undriven record counts a second. */
    const char *ie_why = NULL;
    int ie_tt = 1;
    fold_row(&ie_tt, &ie_why, param_undriven_count(js, "/api/imgerronce", "k", "1") >= 1,
             "NOT REACHED: no undriven record carries the first `error` event's ordinal");
    fold_row(&ie_tt, &ie_why, param_value_only_undriven(js, "/api/imgerronce", "k", "1"),
             "an undriven record counts a second `error` from one innerHTML write: two instances of HTML "
             "§4.8.4.3.5 Updating the image data ran their null-source arm");
    const Probe rows[] = {
        { "img-error-once", ie_tt, "/api/imgerronce", SESS_EXPLORE, ie_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_imgerronce);
