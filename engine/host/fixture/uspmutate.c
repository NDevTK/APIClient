#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `uspmutate` document (fixture/uspmutate.h). */
static void probes_uspmutate(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, src, sizeof src);
    const char *mg_why = NULL; int mg_tt = 1;
    fold_row(&mg_tt, &mg_why, !!strstr(js, "\"/api/uspm-get\""),
             "NOT REACHED: there is no /api/uspm-get record, so a read after append/delete/set did not derive "
             "from the query");
    const char *ms_why = NULL; int ms_tt = 1;
    fold_row(&ms_tt, &ms_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.search, so the read after "
             "the mutations lost the query's provenance");
    const char *ub_why = NULL; int ub_tt = 1;
    fold_row(&ub_tt, &ub_why, !!strstr(js, "\"/api/uspb\""),
             "NOT REACHED: there is no /api/uspb record, so the mutated list was never sent as a body");
    fold_row(&ub_tt, &ub_why, emitted_record_has(js, "/api/uspb", "URLSearchParams.toString()") &&
                              emitted_record_has(js, "/api/uspb", LOCATION_SEARCH_SRC),
             "Fetch §5.2's URLSearchParams arm: the body is not the serialization derived from the query, so the "
             "list's example parse was sent as concrete bytes");
    const Probe rows[] = {
        { "usp-mutate-read", mg_tt, "/api/uspm-get", SESS_EXPLORE, mg_why },
        { "usp-mutate-sink", ms_tt, "'uspOut'", SESS_EXPLORE, ms_why },
        { "usp-body-unknown", ub_tt, "/api/uspb", SESS_EXPLORE, ub_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspmutate);
