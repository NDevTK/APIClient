#include "test_forced_rows.h"
#include "core/frame/location_source.h"
#include "core/frame/window_proxy.h"

/* Whether a PoC over the source `src` fired at `sink`, as a row's verdict. */
static Probe fired_row_of(const char *js, const char *name, const char *sink, const char *src, const char *trace,
                          const char *why) {
    const char *const one[] = { src };
    const int tt = s_fired_with(js, sink, one, 1);

    return (Probe){ name, tt, trace, SESS_EXPLORE, tt ? NULL : why };
}

/* The rows of the `linktwice` and `writeloop` documents (fixture/linktwice.h). */
static void probes_linktwice(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/lt/ran", "r", "ran"), "the program did not run past its four links");
    const Probe rows[] = {
        { "linktwice-ran", tt, "ltd.click()", SESS_EXPLORE, why },
        fired_row_of(js, "linktwice-second", "location", LOCATION_HASH_SRC, "ltb.click()",
                     "no `javascript:` PoC fired at the link written after one whose scheme the page decides"),
        fired_row_of(js, "linktwice-first", "location", LOCATION_SEARCH_SRC, "ltc.click()",
                     "no `javascript:` PoC fired at the link written before one whose scheme the page decides"),
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void probes_writeloop(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    FORK_ROW(js, &tt, &why, "/api/wl/ran", "arm", "the arm taken between the loop's two links", "plain", "far");
    const Probe rows[] = {
        { "writeloop-ran", tt, "/api/wl/ran", SESS_EXPLORE, why },
        fired_row_of(js, "writeloop-link", "location", WINDOW_NAME_SRC, "w[0].click()",
                     "no `javascript:` PoC fired at the second link one call path writes"),
        fired_row_of(js, "writeloop-html", "innerHTML", LOCATION_HASH_SRC, "w[0].innerHTML",
                     "no PoC fired at the second markup string one call path writes"),
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linktwice);
TF_ROWS(probes_writeloop);
