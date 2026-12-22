#include "test_forced_rows.h"

/* The rows of the `canvas2d` document (fixture/canvas2d.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_canvas2d(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "canvas2d-rects", "/api/cv/rects", "OK5", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-paths", "/api/cv/paths", "OK8", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-transforms", "/api/cv/transforms", "OK7", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-styles", "/api/cv/styles", "OK6", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-operators", "/api/cv/operators", "OK26", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-shadows", "/api/cv/shadows", "OK4", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-data", "/api/cv/data", "OK6", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-state", "/api/cv/state", "OK4", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-hits", "/api/cv/hits", "OK4", "a painted pixel or an answer is not Chrome's" },
        { "canvas2d-fork-big", "/api/cvFork/big", "0", "the arm that scales the matrix" },
        { "canvas2d-fork-small", "/api/cvFork/small", "255", "the arm that sets the fill style" },
        { "canvas2d-ink-style", "/api/cvInk/style", "yes", "a fill style the fragment names" },
        { "canvas2d-ink-plain", "/api/cvInk/plain", "no", "a fragment that is no colour" },
        { "canvas2d-ink-wide", "/api/cvInk/wide", "yes", "the width of the fragment's text over the limit" },
        { "canvas2d-ink-narrow", "/api/cvInk/narrow", "no", "the width of the fragment's text within it" },
        { "canvas2d-ink-inked", "/api/cvInk/inked", "yes", "a pixel the fragment's text covers" },
        { "canvas2d-ink-blank", "/api/cvInk/blank", "no", "a pixel it leaves" },
        { "canvas2d-ink-clear", "/api/cvInk/clear", "no", "a bitmap cleared of the fragment's text" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row of the forks is an arm's own. */
        fold_row(&t, &w, !strstr(R[i].addr, "/api/cv/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i < COUNTOF(R) - 9 ? "/api/cv/" : i < COUNTOF(R) - 7 ? "/api/cvFork/" : "/api/cvInk/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_canvas2d);
