#include "test_forced_rows.h"

/* The rows of the `scrollicb` document (fixture/scrollicb.h). */
static void probes_scrollicb(const char *js, Probe *tab, int *n) {
    const char *si_why = NULL; int si_tt = !!strstr(js, "\"/api/scrollicb\"");

    fold_row(&si_tt, &si_why, si_tt,
             "NOT REACHED: there is no /api/scrollicb record at all, so the document aborted before its fetch");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s1w", "100"),
             "CSSOM VIEW §2: an `overflow: scroll` element's scrollWidth counts an inset box laid out in the initial containing block");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s1h", "50"),
             "CSSOM VIEW §2: that element's scrollHeight is not its 50px padding box");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s2w", "100"),
             "CSSOM VIEW §2: a nested box laid out in the initial containing block widens the element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s2h", "50"),
             "CSSOM VIEW §2: a nested box laid out in the initial containing block below the element deepens its scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s3w", "100"),
             "CSSOM VIEW §2: a box at its static position in the initial containing block widens the element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s3h", "50"),
             "CSSOM VIEW §2: that element's scrollHeight is not its 50px padding box");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s4w", "100"),
             "CSSOM VIEW §2: a visually hidden absolute `h1` laid out in the initial containing block widens an `overflow: hidden` element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s4h", "50"),
             "CSSOM VIEW §2: that element's scrollHeight is not its 50px padding box");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s5w", "100"),
             "CSSOM VIEW §2: a `position: fixed` box widens the element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s5h", "50"),
             "CSSOM VIEW §2: a `position: fixed` box deepens the element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s6w", "100"),
             "CSSOM VIEW §2: a `position: fixed` box at its static position widens the element's scrolling area");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/scrollicb", "s6h", "50"),
             "CSSOM VIEW §2: that element's scrollHeight is not its 50px padding box");
    const Probe rows[] = {
        { "scrolling-area-icb-excluded", si_tt, "/api/scrollicb", SESS_EXPLORE, si_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollicb);
