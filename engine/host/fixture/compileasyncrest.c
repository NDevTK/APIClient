#include "test_forced_rows.h"

/* The row of the `compileasyncrest` document (fixture/compileasyncrest.h). */
static void probes_compileasyncrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-async-rest", "/api/cmp-async", "n", "100001",
                        "a turn held the thread for a quantum or more between two offers: the compile of `async "
                        "(` before an argument list of 100,001 elements ran a stint that offered no suspend point");
}

TF_ROWS(probes_compileasyncrest);
