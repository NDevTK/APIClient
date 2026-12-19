#include "test_forced_rows.h"

/* The rows of the `cutref` document (fixture/cutref.h): the cut-source rows over document.referrer. */
static void probes_cutref(const char *js, Probe *tab, int *n) {
    tf_cut_source_rows(js, tab, n, "document.referrer", "cr-fired", "cr-from-cut", "'crOut'", "crAcc");
}

TF_ROWS(probes_cutref);
