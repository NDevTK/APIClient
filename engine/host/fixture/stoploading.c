#include "test_forced_rows.h"

/* The rows of the `stoploading` document (fixture/stoploading.h): what each child reported, in order. */
static void probes_stoploading(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "stoploading-parse", "/api/stoploading/parse",
          "loading~state%20complete~stopped" },
        { "stoploading-navigate", "/api/stoploading/navigate",
          "loading~state%20interactive~state%20complete~navigate~asked~signal%20AbortError~error%20AbortError~stopp"
          "ed~about%3Asrcdoc" },
        { "stoploading-idle", "/api/stoploading/idle",
          "loading~state%20interactive~state%20complete~call%20undefined" },
    };

    for (size_t i = 0; i < COUNTOF(WANT); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].path, "v", WANT[i].v),
                 "NOT REACHED, or what a child reported is not what Chrome's does");
        const Probe rows[] = { { WANT[i].row, tt, WANT[i].path, SESS_EXPLORE, why } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_stoploading);
