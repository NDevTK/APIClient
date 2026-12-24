#include "test_forced_rows.h"

/* The row of the `imgmove` document (fixture/imgmove.h): how often each of its images fired `load`. */
static void probes_imgmove(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int ok = 1;

    fold_row(&ok, &why, param_value_is(js, "/api/imgmove", "n", "1,1,2,1,1"),
             "NOT REACHED: the images that were moved did not load as often as Chrome loads them, 1,1,2,1,1");
    const Probe rows[] = { { "image-moved", ok, "/api/imgmove", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_imgmove);
