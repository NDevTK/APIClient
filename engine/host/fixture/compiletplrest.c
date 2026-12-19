#include "test_forced_rows.h"

/* The row of the `compiletplrest` document (fixture/compiletplrest.h). */
static void probes_compiletplrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-template-rest", "/api/cmp-tpl", "n", "900002-200002",
                        "a turn held the thread for a quantum or more between two offers: the compile of template"
                        " parts of 300,000 and 200,000 characters scanned a part's raw text or cooked value with "
                        "no suspend point offered");
}

TF_ROWS(probes_compiletplrest);
