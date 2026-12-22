#include "test_forced_rows.h"
#include "core/frame/location_source.h"
#include "solver/engine.h"

/* The rows of the `locunk` document (fixture/locunk.h). */
static void probes_locunk(const char *js, Probe *tab, int *n) {
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    const char *why = NULL, *cwhy = NULL, *nwhy = NULL;
    int at = 1, ct = 1, nt = 1;

    fold_row(&at, &why, tf_seen_unforced("https://x.test/ifrunk/en-US.html?a"),
             "no unforced load of the example address `href` was given");
    fold_row(&at, &why, tf_seen_unforced("https://x.test/ifrunk/en-US.html?b"),
             "no unforced load of the example address window.open was given");
    fold_row(&ct, &cwhy, param_value_is(js, "/api/ifu-child", "q", "?a") &&
                             param_value_is(js, "/api/ifu-child", "q", "?b"),
             "NOT REACHED: a navigated frame's Document ran no script");
    fold_row(&ct, &cwhy, !!strstr(js, "\"/api/ifu-childfork"),
             "no child's pathname forked: its Document's address lost what it was computed from");
    fold_value_only(&nt, &nwhy, js, "/api/locu-after", "same", "true",
                    "the program did not run on past the navigations to an unknown");
    fold_value_only(&nt, &nwhy, js, "/api/locu-after", "c", "about:", "assign() of no address navigated `loc`");
    fold_value_only(&nt, &nwhy, js, "/api/locu-after", "e", "about:", "window.open of no address navigated `loe`");
    fold_row(&nt, &nwhy, s_fired_with(js, "location", HASH, 1), "no `javascript:` PoC of the hash fired");
    const Probe rows[] = { { "locunk-address", at, "frames.loa.location.href", SESS_EXPLORE, why },
                           { "locunk-child", ct, "window.open(to", SESS_EXPLORE, cwhy },
                           { "locunk-none", nt, "frames.loc.location.assign", SESS_EXPLORE, nwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_locunk);
