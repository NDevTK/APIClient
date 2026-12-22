#include "test_forced_rows.h"

/* The rows of the `hitevery` document (fixture/hitevery.h). */
static void probes_hitevery(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][3] = {
        { "over", "heb.hea.body.html", "stacked boxes are not listed front to back without the one no pointer event reaches" },
        { "under", "hei.heo.body.hen.html", "a box of a negative z-index is not listed under the body" },
        { "gen", "hez.body.hez.html", "a generated box is not listed as its originating element" },
        { "doc", "heh.body.html", "the document's list names an element inside a closed shadow tree, or misses its host" },
        { "own", "hes.heh.body.html", "a shadow root's list does not name its own tree's element first" },
        { "clip", "hcu.body.html,hcc.hcr.hcu.body.html,hcu.body.html", "a box is listed at a point its overflow clip cuts away, or missing at one inside it" },
        { "one", "hehhes", "elementFromPoint does not answer each receiver's own view of a shadow tree" },
        { "page", "html", "the root element alone does not answer a point no other box covers" },
        { "none", "0", "a point outside the viewport is not an empty list" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/hitevery", WANT[i][0], WANT[i][1]), WANT[i][2]);
    const Probe rows[] = { { "hitevery", tt, "/api/hitevery", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hitevery);
