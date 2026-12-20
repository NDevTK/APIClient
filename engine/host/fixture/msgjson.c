#include "test_forced_rows.h"

/* Whether the path of entry point row `entry` whose classes are `classes` (its JSON array text) states every one
   of the `n` `needles` inside its own object. */
static int mj_path_has(const char *entry, const char *classes, const char *const *needles, int n) {
    char open[64];
    const char *p, *end;

    snprintf(open, sizeof open, "{\"classes\":%s,", classes);
    if (!entry || !(p = strstr(entry, open))) return 0;
    end = strstr(p + 1, "{\"classes\":");
    if (!end) end = p + strlen(p);
    for (int i = 0; i < n; i++)
        if (!memmem(p, (size_t)(end - p), needles[i], strlen(needles[i]))) return 0;
    return 1;
}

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
    fold_row(&pt, &pwhy, mj_path_has(entry, "[\"domain\",\"any\"]", NULL, 0),
             "no finished path through mjRender states the data as a string domain and the origin as any value: "
             "the render arm's path was not noted at its finishing flow, or its classes were read wrong");
    /* That path states how it is reached: the attacker's one post, its data the JSON text the render arm parses,
       composed from the data's domain, and an origin composed beside it. */
    static const char *const ACTS[] = { "\"acts\":[{\"kind\":\"message\"", "\"origin\":\"",
                                        "\"data\":\"{", "\\\"kind\\\":\\\"render\\\"" };
    const char *awhy = NULL;
    int at = 1;

    fold_row(&at, &awhy, mj_path_has(entry, "[\"domain\",\"any\"]", ACTS, 4),
             "the render path's acts do not post the attacker's message with an origin and a String holding `kind` "
             "'render': the delivery was not composed from the data's domain at the finishing flow");
    const Probe rows[] = { { "mj-json-fired", tt, "function mjRender", SESS_EXPLORE, why },
                           { "mj-entry-row", et, "function mjRender", SESS_EXPLORE, ewhy },
                           { "mj-entry-path", pt, "function mjRender", SESS_EXPLORE, pwhy },
                           { "mj-entry-acts", at, "function mjRender", SESS_EXPLORE, awhy } };
    probes_append(tab, n, rows, 4);
}

TF_ROWS(probes_msgjson);
