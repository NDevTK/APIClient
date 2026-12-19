#include "test_forced_rows.h"

/* The rows of the `btnact` document (fixture/btnact.h): DOM §2.9 runs a form control's activation behaviour
   before a hyperlink around it, by Chrome's reading of which controls have one. */
static void probes_btnact(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *src, *ui; } nav[] = {
        { "btnact-button", "/api/bta-form1", "bb1", "true" },
        { "btnact-input", "/api/bta-form2", "bi2", "true" },
        { "btnact-typebutton", "/api/bta-link3", "ba3", "false" },
        { "btnact-noform", "/api/bta-link5", "ba5", "false" },
    };
    Probe rows[5];

    for (int i = 0; i < 4; i++) {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, nav[i].url),
                 "NOT REACHED: the click's activation behaviour began no navigation to this destination");
        fold_value_only(&tt, &w, js, nav[i].url, "src", nav[i].src,
                        "the navigate event's sourceElement is not Chrome's");
        fold_value_only(&tt, &w, js, nav[i].url, "ui", nav[i].ui,
                        "the navigate event's userInitiated is not Chrome's");
        rows[i] = (Probe){ nav[i].row, tt, "/api/bta-", SESS_EXPLORE, w };
    }
    {
        const char *w = NULL; int tt = 1;

        fold_row(&tt, &w, !!strstr(js, "\"/api/bta-done"),
                 "NOT REACHED: there is no /api/bta-done record, so the page did not reach its timer");
        static char got[512], msg[768];
        /* The page's own run is Chrome's: an orphan drive of the `submit` listener pushes its own entry in a
           driven world, whose /api/bta-done is a separate record. */
        if (!param_value_only_observed(js, "/api/bta-done", "submits", "bf1:bb1.bf2:bi2")) {
            param_undriven_values(js, "/api/bta-done", "submits", got, sizeof got);
            snprintf(msg, sizeof msg,
                     "the page's own submit events are not Chrome's `bf1:bb1.bf2:bi2`, one per submit control with "
                     "the control as submitter (its undriven records read `%s`)", got);
            fold_row(&tt, &w, 0, msg);
        }
        fold_row(&tt, &w, !strstr(js, "\"/api/bta-link1") && !strstr(js, "\"/api/bta-link2"),
                 "a hyperlink around a submit control navigated as well as the form");
        rows[4] = (Probe){ "btnact-submits", tt, "/api/bta-done", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, 5);
}

TF_ROWS(probes_btnact);
