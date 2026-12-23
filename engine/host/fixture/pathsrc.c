#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `pathsrc` document (fixture/pathsrc.h). */
static void probes_pathsrc(const char *js, Probe *tab, int *n) {
    static const char *const PATH[] = { LOCATION_PATHNAME_SRC, "\"notAsked\":[{\"what\":\"path\"}]" };
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    static const char *const QUERY[] = { "[q]", "\"notAsked\":[{\"what\":\"query\"}]" };
    static const char *const HASH_ASKS[] = { LOCATION_HASH_SRC, "\"notAsked\"" };
    const char *why = NULL, *swhy = NULL, *owhy = NULL;
    int tt = 1, st = 1, ot = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ps-admin", "at", "/admin/panel"),
             "a route the page compares its path with was not reached, or its read did not answer the route");
    fold_row(&tt, &why, !!strstr(js, "\"/api/ps-url"), "a token in the path read through document.URL was not reached");
    fold_row(&tt, &why, !!strstr(js, "\"/api/ps-query"), "a query read through new URL(location.href) was not reached");
    fold_row(&tt, &why, !!strstr(js, "\"/api/ps-kept"), "a path replaceState kept is no longer the attacker's");
    fold_row(&st, &swhy, s_fired_with(js, "innerHTML", PATH, 2),
             "no PoC in the path fired, or it does not state that no run asked for its path");
    fold_row(&st, &swhy, s_fired_with(js, "innerHTML", HASH, 1), "no PoC in the hash fired");
    fold_row(&st, &swhy, s_fired_with(js, "innerHTML", QUERY, 2), "no PoC in the query's tuple fired, or it does not state that no run asked for its query");
    fold_row(&st, &swhy, !s_fired_with(js, "innerHTML", HASH_ASKS, 2), "a PoC in the hash says its page was not asked for");
    fold_value_only(&ot, &owhy, js, "/api/ps-own", "p", "/own/route", "a path the page wrote reads as another");
    fold_value_only(&ot, &owhy, js, "/api/ps-own", "eq", "false", "a path the page wrote forked");
    const Probe rows[] = { { "pathsrc-explore", tt, "/api/ps-admin", SESS_EXPLORE, why },
                           { "pathsrc-poc", st, "location.pathname.slice(1)", SESS_EXPLORE, swhy },
                           { "pathsrc-own", ot, "/api/ps-own", SESS_EXPLORE, owhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pathsrc);
