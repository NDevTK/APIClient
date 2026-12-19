#include "test_forced_rows.h"

static void probes_cowkeyorder(const char *js, Probe *tab, int *n) {
    cowkeyorder_rows(js, tab, n, "/api/cowkeyorder-k", "cowkeyorder");
}

TF_ROWS(probes_cowkeyorder);
