#include "test_forced_rows.h"

/* The rows of the `gradient` document (fixture/gradient.h): css-images-4 §3's computed gradients against Chrome
   155's getComputedStyle strings, fifty-one rows, `bad` naming each row that differs. */
static void probes_gradient(const char *js, Probe *tab, int *n) {
    const char *gr_why = NULL; int gr_tt = 1;
    int reached = !!strstr(js, "\"/api/gradient\"");

    fold_row(&gr_tt, &gr_why, reached, "NOT REACHED: no /api/gradient record, so the document aborted before its fetch");
    fold_row(&gr_tt, &gr_why, param_value_is(js, "/api/gradient", "n", "51"),
             "the gradient document did not compare its fifty-one rows");
    fold_row(&gr_tt, &gr_why, param_value_is(js, "/api/gradient", "bad", "none"),
             "css-images-4 §3: a computed background-image gradient differs from Chrome 155's; the record's `bad` "
             "names each row as index:value");
    const Probe rows[] = {
        { "gradient-computed", gr_tt, "/api/gradient", SESS_EXPLORE, gr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gradient);
