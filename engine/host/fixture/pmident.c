#include "test_forced_rows.h"

/* The row of the `pmident` document (fixture/pmident.h): a posted JSON.stringify of the page's address arrives as
   that derivation, so the observed run reads Chrome's n=1 out of it. */
static void probes_pmident(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, !!strstr(js, "\"/api/pmident"),
             "NOT REACHED: there is no /api/pmident record, so the posted derivation was rebuilt as a read of "
             "the address's query and the path named one identity with two examples");
    fold_row(&p_tt, &p_why, param_undriven_count(js, "/api/pmident", "n", "1") > 0,
             "no undriven record answers Chrome's n=1 out of the posted list");
    const Probe rows[] = {
        { "pmident", p_tt, "/api/pmident", SESS_EXPLORE, p_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pmident);
