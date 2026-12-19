#include "test_forced_rows.h"

static void probes_domundo(const char *js, Probe *tab, int *n) {
    static const char *const names[3] = { "domundo-iso", "domundo-held", "domundo-own" };
    domundo_rows(js, tab, n, "/api/domundo-k", names);
}

TF_ROWS(probes_domundo);

/* The rows of the `domundosale` document: domundo's rows at the smallest RAM share. */
static void probes_domundosale(const char *js, Probe *tab, int *n) {
    static const char *const names[3] = { "domundosale-iso", "domundosale-held", "domundosale-own" };
    domundo_rows(js, tab, n, "/api/domundosale-k", names);
}

TF_ROWS(probes_domundosale);
