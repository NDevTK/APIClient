#include "test_forced_rows.h"

/* The rows of the `controlstyled` document (fixture/controlstyled.h): each group's values, as Chrome for Testing
   159.0.8154.112 answers them. */
static void probes_controlstyled(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "controlstyled-border", "/api/cstyled/border",
          "39,21,16_39,21,16_37,19,15_39,21,16_39,21,16",
          "a control's size or baseline is not Chrome's" },
        { "controlstyled-background", "/api/cstyled/background",
          "39,21,16_39,21,16_39,21,16_39,21,16_39,21,16",
          "a control's size or baseline is not Chrome's" },
        { "controlstyled-other", "/api/cstyled/other",
          "39,21,16_39,21,16_39,21,16_43,25,18_39,21,16",
          "a control's size or baseline is not Chrome's" },
        { "controlstyled-origin", "/api/cstyled/origin",
          "39,21,16_37,19,15_37,19,15_39,21,16_37,19,15_39,21,16_39,21,16_39,21,16_39,21,16",
          "a control's size or baseline is not Chrome's" },
        { "controlstyled-look", "/api/cstyled/look",
          "19,42,26_19,42,26_39,21,16_39,21,16",
          "a control's size or baseline is not Chrome's" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/cstyled/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_controlstyled);
