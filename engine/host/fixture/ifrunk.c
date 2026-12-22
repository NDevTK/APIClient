#include "test_forced_rows.h"
#include "core/frame/location_source.h"
#include "solver/engine.h"

/* The rows of the `ifrunk` document (fixture/ifrunk.h). */
static void probes_ifrunk(const char *js, Probe *tab, int *n) {
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    const char *why = NULL, *cwhy = NULL, *fwhy = NULL, *nwhy = NULL, *swhy = NULL;
    int at = 1, ct = 1, ft = 1, nt = 1, st = 1;

    fold_row(&at, &why, tf_seen_unforced("https://x.test/ifrunk/en-US.html?a"),
             "no unforced load of the inserted frame's example address");
    fold_row(&at, &why, tf_seen_unforced("https://x.test/ifrunk/en-US.html?b"),
             "no unforced load of the example address an attribute change gave the frame");
    fold_row(&at, &why, !!strstr(js, "\"url\":\"https://x.test/ifrunk/{navigator.language.html}\""),
             "the frame's record does not state the origin and path the page wrote around the unknown");
    fold_row(&ct, &cwhy, param_value_is(js, "/api/ifu-child", "q", "?a"),
             "NOT REACHED: the inserted frame's Document ran no script");
    fold_row(&ct, &cwhy, !!strstr(js, "\"/api/ifu-childfork"),
             "the child's pathname held only its example: its Document's address lost what it was computed from");
    fold_row(&ft, &fwhy, param_env_arm_is(js, "/api/ifu-end", "b", "?b"),
             "the arm that kept the frame does not show the Document it navigated to");
    fold_row(&ft, &fwhy, param_env_arm_is(js, "/api/ifu-end", "b", "?c"),
             "the arm that changed the frame again does not show that Document");
    fold_value_only(&nt, &nwhy, js, "/api/ifu-end", "n", "about:",
                    "the frame whose `src` holds no example did not stay at about:blank");
    fold_row(&st, &swhy, param_value_is(js, "/api/ifu-srcdoc", "t", "function"),
             "NOT REACHED: the unknown srcdoc's Document did not run its script in this origin");
    fold_row(&nt, &nwhy, s_fired_with(js, "location", HASH, 1),
             "no `javascript:` PoC of the hash `src` fired");
    fold_row(&st, &swhy, s_fired_with(js, "innerHTML", HASH, 1),
             "no PoC of the srcdoc's markup fired in the frame");
    const Probe rows[] = { { "ifrunk-address", at, "ifuFrame('ifa'", SESS_EXPLORE, why },
                           { "ifrunk-child", ct, "ifuFrame('ifb'", SESS_EXPLORE, cwhy },
                           { "ifrunk-fork", ft, "/api/ifu-end", SESS_EXPLORE, fwhy },
                           { "ifrunk-none", nt, "ifuFrame('ifn'", SESS_EXPLORE, nwhy },
                           { "ifrunk-srcdoc", st, "ifuFrame('ifs'", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ifrunk);
