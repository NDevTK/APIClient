#include "test_forced_rows.h"

/* The rows of the `clockbytes` document (fixture/clockbytes.h). */
static void probes_clockbytes(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_unforced_is(js, "/api/clk-text", "n", "12"),
             "the page's own run spelled the clock's six bytes in other than twelve digits: an element read back as the "
             "value stored, not as the element type's conversion of it");
    fold_row(&tt, &why, param_unforced_is(js, "/api/clk-sum", "off", "0"),
             "the six bytes read back do not make the clock's milliseconds");
    const Probe rows[] = { { "clock-bytes", tt, "/api/clk-text", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clockbytes);
