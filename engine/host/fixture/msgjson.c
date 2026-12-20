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
    /* The listener is an entry point the attacker's postMessage reaches, handing it the message's data and origin;
       a finished path through the render arm needs the data's string domain (JSON text whose `kind` member is
       'render', the markup free) and reads no origin. */
    static const char *const ENTRY[] = { "\"kind\":\"message\"", "\"handler\":\"mjRender\"", "\"by\":\"attacker\"" };
    const char *entry = tf_entry_row(ENTRY, 3), *ewhy = NULL, *pwhy = NULL;
    int et = 1, pt = 1;

    fold_row(&et, &ewhy, entry != NULL,
             "NOT REACHED: no entry point row states the attacker's message reaching mjRender");
    fold_row(&et, &ewhy,
             entry && strstr(entry, "\"sources\":[{\"name\":\"message.data:") &&
                 strstr(entry, "},{\"name\":\"message.origin:"),
             "the message entry point does not state the message's data and origin as the sources the act hands it");
    fold_row(&pt, &pwhy, entry && strstr(entry, "[\"domain\",\"any\"]"),
             "no finished path through mjRender states the data as a string domain and the origin as any value: "
             "the render arm's path was not noted at its finishing flow, or its classes were read wrong");
    const Probe rows[] = { { "mj-json-fired", tt, "function mjRender", SESS_EXPLORE, why },
                           { "mj-entry-row", et, "function mjRender", SESS_EXPLORE, ewhy },
                           { "mj-entry-path", pt, "function mjRender", SESS_EXPLORE, pwhy } };
    probes_append(tab, n, rows, 3);
}

TF_ROWS(probes_msgjson);
