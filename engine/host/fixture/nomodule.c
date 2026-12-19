#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `nomodule` document (fixture/nomodule.h). */
static void probes_nomodule(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/nm-plain\""),
             "NOT REACHED: there is no /api/nm-plain record, so the document's plain script never ran");
    fold_row(&tt, &why, !!strstr(js, "\"/api/nm-module\""),
             "a module script with `nomodule` did not run — the attribute has no effect on a module script");
    fold_row(&tt, &why, !strstr(js, "/api/nm-inline"),
             "an inline classic script with `nomodule` ran");
    fold_row(&tt, &why, !strstr(js, "/js/nm-classic.js") && !tf_seen_line("https://x.test/js/nm-classic.js",
                                                                         PENDING_PINNED_NO, NULL),
             "a parser-inserted classic script with `nomodule` named or fetched its src");
    fold_row(&tt, &why, !strstr(js, "/js/nm-appended.js") && !tf_seen_line("https://x.test/js/nm-appended.js",
                                                                          PENDING_PINNED_NO, NULL),
             "an appended classic script with `noModule` named or fetched its src");
    const Probe rows[] = {
        { "nomodule-classic-inert", tt, "/api/nm-plain", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nomodule);
