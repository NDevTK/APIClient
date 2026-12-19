#include "test_forced_rows.h"

/* The rows of the `paintcv` document (fixture/paintcv.h): SVG 2 §13.2's <paint> through getComputedStyle's fill and
   stroke against Chrome 155's strings, twenty-two values, `bad` naming each that differs. */
static void probes_paintcv(const char *js, Probe *tab, int *n) {
    const char *pc_why = NULL; int pc_tt = 1;
    int reached = !!strstr(js, "\"/api/paintcv\"");

    fold_row(&pc_tt, &pc_why, reached, "NOT REACHED: no /api/paintcv record, so the document aborted before its fetch");
    fold_row(&pc_tt, &pc_why, param_value_is(js, "/api/paintcv", "n", "22"),
             "the paint document did not compare its twenty-two values");
    fold_row(&pc_tt, &pc_why, param_value_is(js, "/api/paintcv", "bad", "none"),
             "css-color-4 §15: a resolved fill or stroke differs from Chrome 155's; the record's `bad` names each as "
             "index and f or s:value");
    const Probe rows[] = {
        { "paint-resolved", pc_tt, "/api/paintcv", SESS_EXPLORE, pc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_paintcv);
