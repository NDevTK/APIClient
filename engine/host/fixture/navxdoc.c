#include "test_forced_rows.h"

/* The rows of the `navxdoc` document (fixture/navxdoc.h): HTML §7.4.2.2's cross-document navigate event for
   `location.href`, a script `click()` on a link, `requestSubmit()` and `open(url, '_self')`, with Chrome 155's
   members, each canceled so the document stays. */
static void probes_navxdoc(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *src; } nav[] = {
        { "navxdoc-location", "/api/nxd-loc", "null" },
        { "navxdoc-link", "/api/nxd-link", "nxdLink" },
        { "navxdoc-form", "/api/nxd-form", "nxdForm" },
        { "navxdoc-open", "/api/nxd-open", "null" },
    };
    Probe rows[5];

    for (int i = 0; i < 4; i++) {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, nav[i].url),
                 "NOT REACHED: no navigate event was heard for this navigation, so §7.4.2.2 fired none");
        fold_value_only(&tt, &w, js, nav[i].url, "src", nav[i].src,
                        "the navigate event's sourceElement is not Chrome's");
        fold_row(&tt, &w, param_value_only_all(js, nav[i].url, "ui", "false") &&
                 param_value_only_all(js, nav[i].url, "sd", "false") && param_value_only_all(js, nav[i].url, "c", "true"),
                 "the navigate event's userInitiated, destination.sameDocument or cancelable is not Chrome's "
                 "false, false, true");
        rows[i] = (Probe){ nav[i].row, tt, "/api/nxd-", SESS_EXPLORE, w };   /* the source composes the rest */
    }
    {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, "\"/api/nxd-done"),
                 "NOT REACHED: there is no /api/nxd-done record, so the document did not survive to its timer");
        fold_value_only(&tt, &w, js, "/api/nxd-done", "same", "true",
                        "a canceled cross-document navigation moved the document");
        fold_value_only(&tt, &w, js, "/api/nxd-done", "ow", "true",
                        "HTML §7.2.2.1 step 19: open(url, '_self') did not return this window's WindowProxy");
        rows[4] = (Probe){ "navxdoc-cancel", tt, "/api/nxd-done", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, 5);
}

TF_ROWS(probes_navxdoc);
