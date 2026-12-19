#include "test_forced_rows.h"

/* The rows of the `actskey` document (fixture/actskey.h): a click on `tkBtn` runs both of its listeners and a
   click on the page, located at the document and landing on the document element, reaches the Window's (the
   armed controls), and no act is asked through a second click
   listener of a target whose click was already asked. */
static void probes_actskey(const char *js, Probe *tab, int *n) {
    static const char btn[] = "\"kind\":\"click\",\"target\":\"#tkBtn\"";
    static const char doc[] = "\"kind\":\"click\",\"target\":\"document\"";
    const char *sc_why = NULL, *wn_why = NULL, *k2_why = NULL, *kw_why = NULL;
    int sc_tt = 1, wn_tt = 1, k2_tt = 1, kw_tt = 1;

    fold_row(&sc_tt, &sc_why, sq_witness_has(js, "/api/tk/second", btn, NULL),
             "NOT REACHED: no witness of an /api/tk/second record states a click on #tkBtn");
    fold_row(&wn_tt, &wn_why, sq_witness_has(js, "/api/tk/win", doc, NULL),
             "NOT REACHED: no witness of an /api/tk/win record states a click at the document");
    fold_row(&k2_tt, &k2_why, !strstr(js, "\"handler\":\"tkSecond\""),
             "an act found through tkSecond: #tkBtn's click was asked once per listener, so two arms dispatch the "
             "same click (DOM §2.9 dispatches one event along the path)");
    fold_row(&kw_tt, &kw_why, !strstr(js, "\"handler\":\"tkWin\""),
             "an act found through tkWin: the Window's click was asked apart from the document's, whose dispatch "
             "path ends at the Window, so two arms dispatch the same click");
    const Probe rows[] = {
        { "acts-key-second", sc_tt, "function tkSecond", SESS_EXPLORE, sc_why },
        { "acts-key-window", wn_tt, "function tkWin", SESS_EXPLORE, wn_why },
        { "acts-key-one-per-target", k2_tt, "function tkSecond", SESS_EXPLORE, k2_why },
        { "acts-key-window-at-document", kw_tt, "function tkWin", SESS_EXPLORE, kw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actskey);
