#include "test_forced_rows.h"

/* The row of the `envlength` document (fixture/envlength.h): the second box's resolved width is its own value on
   the arm that compared the first box's, so it reports `320px`. */
static void probes_envlength(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/envlenq", "derived", "\"name\":\"b\""),
             "NOT REACHED: no derived /api/envlenq record, so the second width crossed as a concrete value or the "
             "document aborted first (a length named by its fact set, not its form, is one identity for two widths)");
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/envlenq", "derived", "\"validValues\":[\"320px\"]"),
             "the observed run did not report `320px` for the 25vw box: a comparison of the 50vw box's width "
             "answered the second box's read");
    const Probe rows[] = {
        { "envlength", tt, "/api/envlenq", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envlength);
