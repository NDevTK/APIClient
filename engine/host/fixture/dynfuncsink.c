#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `dynfuncsink` document (fixture/dynfuncsink.h). */
static void probes_dynfuncsink(const char *js, Probe *tab, int *n) {
    char hsrc[1024] = "", qsrc[1024] = "";
    int ev = s_rooted_source(js, "eval", LOCATION_HASH_SRC, hsrc, sizeof hsrc);
    int fn = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, qsrc, sizeof qsrc);
    const Probe rows[] = {
        { "dfs-eval-source", ev, "eval(decodeURIComponent(location.hash", SESS_EXPLORE,
          ev ? NULL : "NOT REACHED: no eval @S record is rooted in location.hash, so the control did not arm" },
        { "dfs-function-source", fn, "new Function('x', decodeURIComponent(location.search", SESS_EXPLORE,
          fn ? NULL : "no eval @S record is rooted in location.search: new Function's source reached the sink "
                      "without the query's provenance" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dynfuncsink);
