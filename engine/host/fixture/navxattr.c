#include "test_forced_rows.h"

/* The rows of the `navxattr` document (fixture/navxattr.h): HTML §4.8.5's attribute change steps navigate a
   same-origin frame, and §7.4.2.2's navigate event fires at its Navigation inside each write, with Chrome's values. */
static void probes_navxattr(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *type; } nav[] = {
        { "navxattr-srcdoc", "/api/nxa-srcdoc", "replace" },
        { "navxattr-blank", "/api/nxa-blank", "push" },
        { "navxattr-setattr", "/api/nxa-attr", "push" },
        { "navxattr-prop", "/api/nxa-prop", "push" },
    };
    Probe rows[5];

    for (int i = 0; i < 4; i++) {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, nav[i].url),
                 "NOT REACHED: the frame's Navigation heard no navigate event for this attribute write");
        fold_row(&tt, &w, param_value_only_all(js, nav[i].url, "ui", "false") &&
                 param_value_only_all(js, nav[i].url, "sd", "false") && param_value_only_all(js, nav[i].url, "c", "true") &&
                 param_value_only_all(js, nav[i].url, "src", "null"),
                 "the navigate event's userInitiated, destination.sameDocument, cancelable or sourceElement is not "
                 "Chrome's false, false, true, null");
        fold_value_only(&tt, &w, js, nav[i].url, "type", nav[i].type,
                        "the navigate event's navigationType is not Chrome's");
        fold_value_only(&tt, &w, js, nav[i].url, "realm", "true",
                        "the navigate event was not created in the frame's realm");
        rows[i] = (Probe){ nav[i].row, tt, "/api/nxa-", SESS_EXPLORE, w };
    }
    {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, "\"/api/nxa-done"),
                 "NOT REACHED: there is no /api/nxa-done record, so the parent did not reach its timer");
        fold_value_only(&tt, &w,
                        js, "/api/nxa-done", "seq", "srcdoc.w1.blank.w2.attr.w3.prop.w4.blank.w5",
                        "the navigate events did not fire inside the writes, one per write, in Chrome's order");
        fold_value_only(&tt, &w, js, "/api/nxa-done", "same", "true",
                        "a canceled navigation of the frame moved it");
        rows[4] = (Probe){ "navxattr-order", tt, "/api/nxa-done", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, 5);
}

TF_ROWS(probes_navxattr);
