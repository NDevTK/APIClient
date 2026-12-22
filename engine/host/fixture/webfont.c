#include "test_forced_rows.h"

/* The rows of the `webfont` document (fixture/webfont.h): each group's values, as Chrome for Testing
   159.0.8154.112 answers them. */
static void probes_webfont(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "wf-format", "/api/wf/format",
          "136,48_136,48_136,48",
          "text in a web font is not measured as Chrome measures it" },
        { "wf-source", "/api/wf/source",
          "198.8125,40_175.578125,44",
          "text in a web font is not measured as Chrome measures it" },
        { "wf-range", "/api/wf/range",
          "64,48_52,48_54,48",
          "text in a web font is not measured as Chrome measures it" },
        { "wf-weight", "/api/wf/weight",
          "52,48_52,48_82.8125,40_82.8125,40",
          "text in a web font is not measured as Chrome measures it" },
        { "wf-metrics", "/api/wf/metrics",
          "1280,52_1280,40_1280,45_179.984375,40_1280,47",
          "text in a web font is not measured as Chrome measures it" },
        { "wf-canvas", "/api/wf/canvas",
          "49.99993896484375,18,6_77.39993286132812,16,4",
          "text in a web font is not measured as Chrome measures it" },
    };
    Probe rows[COUNTOF(R) + 2];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/wf/", SESS_EXPLORE, w };
    }
    for (int k = 0; k < 2; k++) {
        const char *w = NULL; int t = 1;

        fold_row(&t, &w, param_value_is(js, "/api/wf-fork", "w", k ? "86" : "58"),
                 "a world does not measure its text in the font it chose");
        rows[COUNTOF(R) + (size_t)k] = (Probe){ k ? "wf-fork-second" : "wf-fork-first", t, "/api/wf-fork", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_webfont);
