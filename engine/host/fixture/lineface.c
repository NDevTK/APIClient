#include "test_forced_rows.h"

/* The rows of the `lineface` document (fixture/lineface.h): six boxes' heights and baselines each, as Chrome 159.0.8154.112 answers
   them. */
static void probes_lineface(const char *js, Probe *tab, int *n) {
    static const char *const LINES[] = {
        "18/14,19/15,19/15,28/22,47/37,16/12",
        "19.19/15,20/15,18/14,28/22,20/15,18/14",
        "22.19/14,19/14,21/14,55/51,19/15,19/15",
        "19/15,20/15,37/33,19/15,19/1,19/15",
    };
    const char *why = NULL;
    char url[32];
    int ok = 1;

    for (unsigned i = 0; i < COUNTOF(LINES); i++) {
        CHECK((size_t)snprintf(url, sizeof url, "/api/lineface/%u", i) < sizeof url, "an address did not fit its buffer");
        fold_row(&ok, &why, param_value_is(js, url, "v", LINES[i]), "NOT REACHED: a line of two fonts is not as high as in Chrome");
    }
    {
        const Probe rows[] = { { "line-fallback-face", ok, "/api/lineface/", SESS_EXPLORE, why } };

        probes_append(tab, n, rows, 1);
    }
}

TF_ROWS(probes_lineface);
