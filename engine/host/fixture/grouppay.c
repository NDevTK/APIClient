#include "test_forced_rows.h"

/* The rows of the `grouppay` document (fixture/grouppay.h). */
static void probes_grouppay(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int ok = 1;

    fold_row(&ok, &why, emitted_record_has(js, "/gpay/6/of", "\"x-gpay\"") && emitted_record_has(js, "/gpay/word/of", "\"kind\""),
             "NOT REACHED: a fetch() of the page has no record");
    fold_row(&ok, &why, strstr(js, "\"kind\":\"group\",\"asks\":9,\"paid\":2,") != NULL,
             "nine calls at two endpoints did not earn two points, or an asset earned one");
    fold_row(&ok, &why, strstr(js, "\"kind\":\"param\",\"asks\":2,\"paid\":1,") != NULL,
             "a parameter's name on a known endpoint did not earn one point at its first sighting alone");
    fold_row(&ok, &why, strstr(js, "\"kind\":\"header\",\"asks\":2,\"paid\":1,") != NULL,
             "a header's name on a known endpoint did not earn one point at its first sighting alone");
    fold_row(&ok, &why, strstr(js, "\"kind\":\"script\",\"asks\":3,\"paid\":1,") != NULL,
             "one script served at three addresses did not earn one point");
    const Probe rows[] = { { "group-pay", ok, "/gpay/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_grouppay);
