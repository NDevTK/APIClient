#include "test_forced_rows.h"

/* The row of the `compileparenrest` document (fixture/compileparenrest.h). */
static void probes_compileparenrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-paren-rest", "/api/cmp-paren", "r", "30000",
                        "a turn held the thread for a quantum or more between two offers: the compile of a "
                        "parenthesized function of 30,000 statements ran a stint that offered no suspend point");
}

TF_ROWS(probes_compileparenrest);
