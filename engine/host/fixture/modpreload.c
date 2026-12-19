#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The rows of the `modpreload` document (fixture/modpreload.h): the graph evaluates, every preload fires `load`,
   the chunk reached only by `import()` loads, and no chunk a preload names is fetched a second time by an import
   (HTML §8.1.4.2 "Fetching scripts"' fetch a single module script keys one fetch per (url, module type)), read
   as how many times this host answered the chunk's address. */
static void probes_modpreload(const char *js, Probe *tab, int *n) {
    static const char *const chunks[] = { "https://x.test/chunk/mp-a.js", "https://x.test/chunk/mp-b.js",
                                          "https://x.test/chunk/mp-c.js", "https://x.test/chunk/mp-d.js" };
    static const char *const loads[] = { "mpLa", "mpLb", "mpLc", "mpLd" };
    static char one_buf[256];
    const char *g_why = NULL, *l_why = NULL, *d_why = NULL, *o_why = NULL;
    int g_tt = 1, l_tt = 1, d_tt = 1, o_tt = 1;

    fold_row(&g_tt, &g_why, param_value_is(js, "/api/mpmark", "w", "mpAmpBmpC"),
             "the root module's graph did not evaluate with each imported binding: no `/api/mpmark` carrying "
             "`mpAmpBmpC`");
    for (size_t i = 0; i < COUNTOF(loads); i++)
        fold_row(&l_tt, &l_why, param_value_is(js, "/api/mpload", "w", loads[i]),
                 "a `<link rel=modulepreload>` did not fire `load` (HTML §4.6.8.12 Link type \"modulepreload\" "
                 "step 14.2)");
    fold_row(&d_tt, &d_why, param_value_is(js, "/api/mpdyn", "w", "mpD"),
             "the `import()` of the chunk only a preload had fetched did not settle with its namespace");
    for (size_t i = 0; i < COUNTOF(chunks) && o_tt; i++) {
        int answered = tf_served_answers(chunks[i]);

        snprintf(one_buf, sizeof one_buf, "this host answered `%s` %d time(s): a preload and an import of one "
                 "(url, module type) are one fetch", chunks[i], answered);
        fold_row(&o_tt, &o_why, answered == 1, one_buf);
    }
    const Probe rows[] = {
        { "mp-graph", g_tt, "/chunk/mp-main.js", SESS_EXPLORE, g_why },
        { "mp-preload-load", l_tt, "/chunk/mp-main.js", SESS_EXPLORE, l_why },
        { "mp-dynamic", d_tt, "/chunk/mp-main.js", SESS_EXPLORE, d_why, .gate = "mp-graph" },
        { "mp-one-fetch", o_tt, "/chunk/mp-main.js", SESS_EXPLORE, o_why, .gate = "mp-graph" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_modpreload);
