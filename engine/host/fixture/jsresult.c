#include "test_forced_rows.h"

/* The rows of the `jsresult` document (fixture/jsresult.h). */
static void probes_jsresult(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *title, *text; } PATHS[] = {
        { "/api/jr-done-one", "tone,UTF-8,BackCompat,complete,233", "one" },
        { "/api/jr-done-two", "ttwo,UTF-8,BackCompat,complete,233", "two" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(PATHS); i++) {
        const char *url = PATHS[i].url;

        /* A world that asks before a frame's reply has arrived reads other values, so a path states its own among them. */
        fold_row(&tt, &why, param_undriven_count(js, url, "f",
                                "true.false.false.1./jr-kid.html_q_h,true.false.false.1.about:blank,"
                                "true.true.true.0./jr-kid.html,true.false.false.1./jr-other.html") > 0,
                 "NOT REACHED, or a frame's Window, Document, `load` or address is not what its program left");
        fold_row(&tt, &why, param_undriven_count(js, url, "a", PATHS[i].title) > 0,
                 "the String's Document has another title, encoding, mode, readiness or text");
        fold_row(&tt, &why, param_value_only_undriven(js, url, "b", PATHS[i].text),
                 "a path's frame shows another path's String");
        fold_row(&tt, &why, param_undriven_count(js, url, "s", "loadinghttps://x.test/jr-kid.html_q_h") > 0,
                 "the String's script did not run once, while its Document loaded");
    }
    fold_row(&tt, &why, param_undriven_count(js, PATHS[0].url, "a", PATHS[1].title) == 0 &&
                            param_undriven_count(js, PATHS[1].url, "a", PATHS[0].title) == 0,
             "a path's frame shows another path's title");
    const Probe rows[] = { { "javascript-url-string", tt, "/api/jr-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsresult);
