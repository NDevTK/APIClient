#include "test_forced_rows.h"

/* The rows of the `msgjson` document (fixture/msgjson.h): the listener's search fires under a message whose data
   is a String holding the JSON text of an object with `kind` 'render' beside the payload. */
static void probes_msgjson(const char *js, Probe *tab, int *n) {
    static const char *const FIRED[] = { ".JSON.parse().markup\"", "\"handler\":\"mjRender\"", "\"data\":\"{",
                                         "\\\"kind\\\":\\\"render\\\"" };
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, ".JSON.parse().markup\""),
             "NOT REACHED: no @S record searches the listener's parsed markup member, so its write was never "
             "detected");
    fold_row(&tt, &why, s_fired_with(js, "innerHTML", FIRED, 4),
             "the listener's search fired no PoC whose message data is a String holding `kind` 'render': the "
             "payload was not placed in the JSON text the page parses, or the text was composed without its "
             "sibling member");
    const Probe rows[] = { { "mj-json-fired", tt, "function mjRender", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_msgjson);
