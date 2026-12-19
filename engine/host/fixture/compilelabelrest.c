#include "test_forced_rows.h"

/* The row of the `compilelabelrest` document (fixture/compilelabelrest.h). */
static void probes_compilelabelrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-label-rest", "/api/cmp-label", "r", "1",
                        "a turn held the thread for a quantum or more between two offers: the compile of a "
                        "function body of 100,000 conditional jumps ran a stint that offered no suspend point");
}

TF_ROWS(probes_compilelabelrest);
