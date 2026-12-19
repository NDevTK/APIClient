#include "test_forced_rows.h"

/* The rows of the `loaddelay` document (fixture/loaddelay.h): in the observed run each element's `load` listener ran
   before the window's, because HTML §13.2.7 step 10 waits for the images' and the stylesheet's fetches. */
static void probes_loaddelay(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *what; } img[] = {
        { "loaddelay-img", "a", "the markup <img>" },
        { "loaddelay-new-image", "b", "the `new Image()`" },
        { "loaddelay-image-button", "c", "the Image Button" },
        { "loaddelay-link-stylesheet", "d", "the stylesheet <link>" },
    };
    Probe rows[4];
    static char why[4][256];

    for (int i = 0; i < 4; i++) {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, "\"/api/ldload"),
                 "NOT REACHED: there is no /api/ldload record, so the window's `load` listener never ran");
        snprintf(why[i], sizeof why[i], "the window's `load` ran before %s fired its own `load` in the observed "
                 "run: its fetch did not delay the load event", img[i].what);
        fold_row(&tt, &w, param_value_only_observed(js, "/api/ldload", img[i].param, "1"), why[i]);
        rows[i] = (Probe){ img[i].row, tt, "/api/ldload", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, 4);
}

TF_ROWS(probes_loaddelay);
