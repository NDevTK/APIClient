#include "test_forced_rows.h"
#include "solver/engine.h"

/* The row of the `jsonstrrest` document (fixture/jsonstrrest.h): the parse's answer reached its record, and no
   turn of the document held the thread for a quantum between two offers (`sliceOverrunGapWork`), so the parse
   rested inside the key's and the value's string bodies. */
static void probes_jsonstrrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/json-str\""), "NOT REACHED: the parse's record is absent");
    fold_row(&tt, &why, param_value_is(js, "/api/json-str", "n", "200000-300000"),
             "the parse's answer is not the text's: the key or the value did not finish with the bytes it began");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: JSON.parse scanned a string body "
             "of 200,000 or 300,000 characters with no suspend point offered");
    const Probe rows[] = { { "json-string-rest", tt, "/api/json-str", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_jsonstrrest);
