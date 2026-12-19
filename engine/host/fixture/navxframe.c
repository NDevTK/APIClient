#include "test_forced_rows.h"

/* The rows of the `navxframe` document (fixture/navxframe.h): HTML §7.4.2.2's cross-document navigate event for a
   navigation a parent begins into its same-origin frame fires at the frame's Navigation, with Chrome's values. */
static void probes_navxframe(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *src; } nav[] = {
        { "navxframe-location", "/api/nxf-loc", "null" },
        { "navxframe-link", "/api/nxf-link", "nxfLink" },
        { "navxframe-form", "/api/nxf-form", "nxfForm" },
        { "navxframe-open", "/api/nxf-open", "null" },
    };
    Probe rows[5];

    for (int i = 0; i < 4; i++) {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, nav[i].url),
                 "NOT REACHED: the frame's Navigation heard no navigate event for this navigation");
        fold_value_only(&tt, &w, js, nav[i].url, "src", nav[i].src,
                        "the navigate event's sourceElement is not Chrome's");
        fold_row(&tt, &w, param_value_only_all(js, nav[i].url, "ui", "false") &&
                 param_value_only_all(js, nav[i].url, "sd", "false") && param_value_only_all(js, nav[i].url, "c", "true") &&
                 param_value_only_all(js, nav[i].url, "type", "push"),
                 "the navigate event's userInitiated, destination.sameDocument, cancelable or navigationType is "
                 "not Chrome's false, false, true, push");
        fold_value_only(&tt, &w, js, nav[i].url, "realm", "true",
                        "the navigate event was not created in the frame's realm");
        rows[i] = (Probe){ nav[i].row, tt, "/api/nxf-", SESS_EXPLORE, w };
    }
    {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, "\"/api/nxf-done"),
                 "NOT REACHED: there is no /api/nxf-done record, so the parent did not reach its timer");
        fold_value_only(&tt, &w, js, "/api/nxf-done", "same", "true",
                        "a canceled navigation of the frame moved it");
        fold_value_only(&tt, &w, js, "/api/nxf-done", "ow", "true",
                        "HTML §7.2.2.1: open(url, name) did not return the named frame's WindowProxy");
        rows[4] = (Probe){ "navxframe-cancel", tt, "/api/nxf-done", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, 5);
}

TF_ROWS(probes_navxframe);
