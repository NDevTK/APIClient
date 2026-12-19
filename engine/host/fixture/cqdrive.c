#include "test_forced_rows.h"

/* The rows of the `cqdrive` document (fixture/cqdrive.h): the img's and span's widths an `@container` rule over a
   flex item query container gives, the container's width and the animation count; Chrome for Testing
   155.0.8059.84 gives every value they expect. */
static void probes_cqdrive(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "w", "50", "the img's style did not take the @container rule its flex item container matches" },
        { "s", "7", "the span's style did not take the @container rule its flex item container matches" },
        { "c", "300", "the query container is not its flex line's used main size" },
        { "n", "0", "getAnimations({ subtree: true }) answered animations the document does not run" },
    };
    const char *cd_why = NULL; int cd_tt = !!strstr(js, "\"/api/cqdrive\"");
    unsigned i;

    fold_row(&cd_tt, &cd_why, cd_tt,
             "NOT REACHED: there is no /api/cqdrive record, so the document aborted before its fetch; a resting "
             "step's style ask deferred its query container's width and the step did not drive the question");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&cd_tt, &cd_why, param_value_is(js, "/api/cqdrive", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "container-query-drive", cd_tt, "/api/cqdrive", SESS_EXPLORE, cd_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cqdrive);
