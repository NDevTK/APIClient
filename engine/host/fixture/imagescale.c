#include "test_forced_rows.h"

/* The rows of the `imagescale` document (fixture/imagescale.h). */
static void probes_imagescale(const char *js, Probe *tab, int *n) {
    const char *px_why = NULL, *cv_why = NULL;
    int px_tt = 1, cv_tt = 1;

    fold_row(&cv_tt, &cv_why, param_unforced_is(js, "/api/iscomp", "v", "OK"),
             "image-rendering does not compute as Chrome's (the record carries BAD with each value read back)");
    fold_row(&px_tt, &px_why, param_unforced_is(js, "/api/imagescale", "v", "OK"),
             "a scaled image's pixel is not Chrome's (the record carries BAD with each point, its color and Chrome's)");
    const Probe rows[] = {
        { "image-scale-paint", px_tt, "/api/imagescale", SESS_EXPLORE, px_why },
        { "image-rendering-computed", cv_tt, "/api/iscomp", SESS_EXPLORE, cv_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_imagescale);
