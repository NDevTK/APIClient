#include "test_forced_rows.h"

/* The row of the `compilererest` document (fixture/compilererest.h). */
static void probes_compilererest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-regexp-rest", "/api/cmp-re", "m", "false",
                        "a turn held the thread for a quantum or more between two offers: the compile of a "
                        "regular expression literal of 200,001 characters ran a stint that offered no suspend "
                        "point");
}

TF_ROWS(probes_compilererest);
