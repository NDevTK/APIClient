#include "test_forced_rows.h"

/* The row of the `compilestrrest` document (fixture/compilestrrest.h). */
static void probes_compilestrrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-string-rest", "/api/cmp-str", "n", "1000000",
                        "a turn held the thread for a quantum or more between two offers: the compile of a string"
                        " literal of 1,000,000 characters ran a stint that offered no suspend point");
}

TF_ROWS(probes_compilestrrest);
