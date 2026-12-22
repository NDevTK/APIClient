#include "test_forced_rows.h"

/* The rows of the `canvasimg` document (fixture/canvasimg.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_canvasimg(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "canvasimg-fonts", "/api/ci/fonts", "OK9", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-measure", "/api/ci/measure", "OK15", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-text", "/api/ci/text", "OK7", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-images", "/api/ci/images", "OK14", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-patterns", "/api/ci/patterns", "OK8", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-filters", "/api/ci/filters", "OK20", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-round", "/api/ci/round", "OK12", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-files", "/api/ci/files", "OK7", "a painted pixel or an answer is not Chrome's" },
        { "canvasimg-file-red", "/api/ciFile/red", "40-255-0-0-255-255-0-0-255-0", "the exported file drawn back" },
        { "canvasimg-file-green", "/api/ciFile/green", "40-0-255-0-255-0-255-0-255-0", "the exported file drawn back" },
        { "canvasimg-blob-red", "/api/ciBlob/red", "image/pngtrue", "the Blob the callback received" },
        { "canvasimg-blob-green", "/api/ciBlob/green", "image/pngtrue", "the Blob the callback received" },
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
        fold_row(&t, &w, !strstr(R[i].addr, "/api/ci/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i < COUNTOF(R) - 4 ? "/api/ci/" : i < COUNTOF(R) - 2 ? "/api/ciFile/" : "/api/ciBlob/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_canvasimg);
