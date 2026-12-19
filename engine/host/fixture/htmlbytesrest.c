#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `htmlbytesrest` document (fixture/htmlbytesrest.h). innerhtml-bytes-rest: the setting arm's
   innerHTML of 800,007 bytes of markup rests inside the parse's feed (`sliceOverrunGapWork` under one quantum),
   and the arm then reads the `<b>` and its 800,000 characters. innerhtml-bytes-sibling-tree: the sibling arm
   reads the target empty. */
static void probes_htmlbytesrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/hb-done", "c", "1") && param_value_is(js, "/api/hb-done", "l", "800000"),
             "NOT REACHED: no /api/hb-done?c=1&l=800000 record, so the setter did not finish with the parsed `<b>` "
             "holding its text");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an innerHTML of 800,007 bytes was "
             "charged for its bytes in one step instead of as its feed consumed them");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/hb-kept", "t", "0"),
             "NOT REACHED: no /api/hb-kept?t=0 record, so the sibling arm did not read the target empty");
    const Probe rows[] = {
        { "innerhtml-bytes-rest", tt, "hbTarget", SESS_EXPLORE, why },
        { "innerhtml-bytes-sibling-tree", kt, "hbTarget", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_htmlbytesrest);
