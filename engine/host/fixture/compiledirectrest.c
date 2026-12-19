#include "test_forced_rows.h"

/* The row of the `compiledirectrest` document (fixture/compiledirectrest.h). */
static void probes_compiledirectrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-direct-eval-rest", "/api/cmp-direct", "n", "100000-100000",
                        "a turn held the thread for a quantum or more between two offers: the parse of a direct "
                        "eval's program of 100,000 statements ran a stint that offered no suspend point");
}

TF_ROWS(probes_compiledirectrest);
