#include "test_forced_rows.h"

/* The rows of the `cutname` document (fixture/cutname.h): the cut-source rows over window.name. */
static void probes_cutname(const char *js, Probe *tab, int *n) {
    tf_cut_source_rows(js, tab, n, "window.name", "cn-fired", "cn-from-cut", "'cnOut'", "cnAcc");
}

TF_ROWS(probes_cutname);
