#include "test_forced_rows.h"
#include "core/frame/location_source.h"
#include "solver/engine.h"

/* The rows of the `locunk` and `openunk` documents (fixture/locunk.h), told apart by the query of their address. */
static void probes_locunk(const char *js, Probe *tab, int *n) {
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    static const struct { const char *at, *q, *row[3], *via; } DOCS[] = {
        { "https://x.test/ifrunk/en-US.html?a", "?a", { "locunk-address", "locunk-child", "locunk-none" },
          "frames.loa.location.href" },
        { "https://x.test/ifrunk/en-US.html?b", "?b", { "openunk-address", "openunk-child", "openunk-none" },
          "window.open(to" },
    };

    for (size_t i = 0; i < COUNTOF(DOCS); i++) {
        const char *why = NULL, *cwhy = NULL, *nwhy = NULL;
        int at = 1, ct = 1, nt = 1;

        fold_row(&at, &why, tf_seen_unforced(DOCS[i].at), "no unforced load of the example address");
        fold_row(&at, &why, !!strstr(js, "\"url\":\"https://x.test/ifrunk/{navigator.language.html}\""),
                 "the navigation's record does not state the origin and path the page wrote around the unknown");
        fold_row(&ct, &cwhy, param_value_is(js, "/api/ifu-child", "q", DOCS[i].q),
                 "NOT REACHED: the navigated frame's Document ran no script");
        fold_row(&ct, &cwhy, !!strstr(js, "\"/api/ifu-childfork"),
                 "no child's pathname forked: its Document's address lost what it was computed from");
        fold_value_only(&nt, &nwhy, js, "/api/locu-after", "same", "true",
                        "the program did not run on past the navigation to an unknown");
        fold_value_only(&nt, &nwhy, js, "/api/locu-after", "at", "about:", "a navigation to no address was made");
        fold_row(&nt, &nwhy, s_fired_with(js, "location", HASH, 1), "no `javascript:` PoC of the hash fired");
        const Probe rows[] = { { DOCS[i].row[0], at, DOCS[i].via, SESS_EXPLORE, why },
                               { DOCS[i].row[1], ct, DOCS[i].via, SESS_EXPLORE, cwhy },
                               { DOCS[i].row[2], nt, DOCS[i].via, SESS_EXPLORE, nwhy } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_locunk);
