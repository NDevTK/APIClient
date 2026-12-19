#include "test_forced_rows.h"

static void probes_domundo(const char *js, Probe *tab, int *n) {
    static const char *const names[3] = { "domundo-iso", "domundo-held", "domundo-own" };
    domundo_rows(js, tab, n, "/api/domundo-k", names);
}

TF_ROWS(probes_domundo);
