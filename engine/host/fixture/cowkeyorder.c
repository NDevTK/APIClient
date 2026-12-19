#include "test_forced_rows.h"

static void probes_cowkeyorder(const char *js, Probe *tab, int *n) {
    cowkeyorder_rows(js, tab, n, "/api/cowkeyorder-k", "cowkeyorder");
}

TF_ROWS(probes_cowkeyorder);

/* The rows of the `cowkeyordersale` document: cowkeyorder's rows at the smallest RAM share. */
static void probes_cowkeyordersale(const char *js, Probe *tab, int *n) {
    cowkeyorder_rows(js, tab, n, "/api/cowkeyordersale-k", "cowkeyordersale");
}

TF_ROWS(probes_cowkeyordersale);
