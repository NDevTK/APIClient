#include "test_forced_rows.h"

/* The row of the `compilearrayrest` document (fixture/compilearrayrest.h). */
static void probes_compilearrayrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-array-rest", "/api/cmp-array", "n", "100000",
                        "a turn held the thread for a quantum or more between two offers: the compile of an array"
                        " literal of 100,000 elements ran a stint that offered no suspend point");
}

TF_ROWS(probes_compilearrayrest);
