#include "test_forced_rows.h"

/* The rows of the `personleave` document (fixture/personleave.h): the relayed navigation away unloaded the document,
   whose `pagehide` read the visibility state "visible" and whose `visibilitychange` read "hidden" and `hidden`
   true, each read its own identity (one identity naming both values stops the run in mint_examples). */
static void probes_personleave(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, g_plv_relayed, "the person's navigation away was never relayed to the exploring session");
    fold_row(&tt, &why, strstr(js, "/api/plv-hide") != NULL,
             "NOT REACHED: there is no /api/plv-hide record, so the unload's pagehide never ran");
    fold_row(&tt, &why, param_value_is(js, "/api/plv-hide", "v", "visible"),
             "no /api/plv-hide record carries v=visible, the state HTML §7.5.9's pagehide reads");
    fold_row(&tt, &why, param_value_is(js, "/api/plv-change", "v", "hidden"),
             "no /api/plv-change record carries v=hidden, the state §6.2's update moved the document to");
    fold_row(&tt, &why, param_value_is(js, "/api/plv-change", "h", "true"),
             "no /api/plv-change record carries h=true, `document.hidden` over the hidden state");
    const Probe rows[] = {
        { "plv-visibility", tt, "/api/plv-change", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personleave);
