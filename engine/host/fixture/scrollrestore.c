#include "test_forced_rows.h"

/* The rows of the four scroll restoration documents (fixture/scrollrestore.h), as Chrome 159.0.8154.112 reads them. */
static void probes_scrollrestore(const char *js, Probe *tab, int *n) {
    const char *sr_why = NULL; int sr_tt = !!strstr(js, "\"/api/scrollrestore\"");
    const char *sc_why = NULL; int sc_tt = !!strstr(js, "\"/api/scrollclamp\"");

    fold_row(&sr_tt, &sr_why, sr_tt,
             "NOT REACHED: there is no /api/scrollrestore record at all, so the document aborted before its fetch");
    fold_value_only(&sr_tt, &sr_why, js, "/api/scrollrestore", "r1", "400",
             "going back did not restore the 400 the first entry was left at by pushState, which Chrome keeps at the push");
    fold_row(&sc_tt, &sc_why, sc_tt,
             "NOT REACHED: there is no /api/scrollclamp record at all, so the document aborted before its fetch");
    fold_row(&sc_tt, &sc_why, param_value_is(js, "/api/scrollclamp", "r2", "0"),
             "HTML §7.4.6.5: a restored position past the shrunk document's scrolling area did not land at 0");
    /* A restore runs after popstate and clamps into the scrolling area as laid out when it runs. */
    const char *sf_why = NULL; int sf_tt = !!strstr(js, "\"/api/scrollfwd\"");
    const char *sfc_why = NULL; int sfc_tt = !!strstr(js, "\"/api/scrollfwdclamp\"");

    fold_row(&sf_tt, &sf_why, sf_tt,
             "NOT REACHED: there is no /api/scrollfwd record at all, so the document aborted before its fetch");
    fold_value_only(&sf_tt, &sf_why, js, "/api/scrollfwd", "p", "400",
             "the second popstate did not see the first entry's 400: HTML §7.4.6.2 restores it at step 6.4.4, after "
             "step 6.4.3's popstate, whose listener had scrolled to 200");
    fold_value_only(&sf_tt, &sf_why, js, "/api/scrollfwd", "r3", "900",
             "going forward did not restore the 900 that going back saved into the pushed entry (HTML §7.4.6.5)");
    fold_row(&sfc_tt, &sfc_why, sfc_tt,
             "NOT REACHED: there is no /api/scrollfwdclamp record at all, so the document aborted before its fetch");
    fold_value_only(&sfc_tt, &sfc_why, js, "/api/scrollfwdclamp", "p", "400",
                    "the second popstate did not see the first entry's 400, restored after the first one's listener ran");
    fold_value_only(&sfc_tt, &sfc_why, js, "/api/scrollfwdclamp", "r4", "0",
                    "the restored 900 did not clamp to 0 in the document the popstate listener shrank — the restore "
                    "measured a layout from before the listener ran");
    const Probe rows[] = {
        { "scroll-restore", sr_tt, "/api/scrollrestore", SESS_EXPLORE, sr_why },
        { "scroll-restore-clamp", sc_tt, "/api/scrollclamp", SESS_EXPLORE, sc_why },
        { "scroll-restore-forward", sf_tt, "/api/scrollfwd?", SESS_EXPLORE, sf_why },
        { "scroll-restore-forward-clamp", sfc_tt, "/api/scrollfwdclamp", SESS_EXPLORE, sfc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollrestore);
