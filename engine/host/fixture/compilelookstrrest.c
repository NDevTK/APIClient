#include "test_forced_rows.h"

/* The row of the `compilelookstrrest` document (fixture/compilelookstrrest.h). */
static void probes_compilelookstrrest(const char *js, Probe *tab, int *n) {
    tf_compile_rest_row(js, tab, n, "compile-lookahead-string-rest", "/api/cmp-lookstr", "n", "100000",
                        "a turn held the thread for a quantum or more between two offers: the lookahead over an "
                        "object literal holding a string of 100,000 characters scanned the string with no suspend"
                        " point offered");
}

TF_ROWS(probes_compilelookstrrest);
