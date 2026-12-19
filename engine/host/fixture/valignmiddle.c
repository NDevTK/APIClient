#include "test_forced_rows.h"

/* The rows of the `valignmiddle` document (fixture/valignmiddle.h). */
static void probes_valignmiddle(const char *js, Probe *tab, int *n) {
    const char *vm_why = NULL; int vm_tt = !!strstr(js, "\"/api/valignmiddle\"");

    fold_row(&vm_tt, &vm_why, vm_tt,
             "NOT REACHED: there is no /api/valignmiddle record at all, so the document aborted before its fetch");
    fold_row(&vm_tt, &vm_why, param_value_is(js, "/api/valignmiddle", "h1", "100"),
             "CSS 2.2 §10.8.1: the line holding a 100px `middle` inline-block is not its 100px margin box");
    fold_row(&vm_tt, &vm_why, param_value_is(js, "/api/valignmiddle", "b1", "0"),
             "CSS 2.2 §10.8.1: the 100px `middle` inline-block is not at its line's top");
    fold_row(&vm_tt, &vm_why, param_value_is(js, "/api/valignmiddle", "h2", "106"),
             "CSS 2.2 §10.8.1: the line holding a `middle` inline-block with a 6px top margin is not its 106px margin box");
    fold_row(&vm_tt, &vm_why, param_value_is(js, "/api/valignmiddle", "b2", "6"),
             "CSS 2.2 §10.8.1: that inline-block's border box is not 6px below its line's top");
    fold_row(&vm_tt, &vm_why, param_value_is(js, "/api/valignmiddle", "h3", "19"),
             "CSS 2.2 §10.8.1: the line holding a 4px `middle` inline-block is not the strut's 19px");
    const Probe rows[] = {
        { "vertical-align-middle", vm_tt, "/api/valignmiddle", SESS_EXPLORE, vm_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_valignmiddle);
