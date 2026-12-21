#include "test_forced_rows.h"
#include "fixture/atomicreplaced.h"

/* The row of the `atomicreplaced` document (fixture/atomicreplaced.h): both floats' shrink-to-fit widths, as
   Chrome 155 reads them. */
static void probes_atomicreplaced(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "atomic-replaced-widths", page_verdict(js, "/api/atomicreplaced", "ATOMICREPLACED"), "/api/atomicreplaced", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_atomicreplaced);
