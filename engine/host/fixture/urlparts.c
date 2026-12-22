#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `urlparts` document (fixture/urlparts.h). */
static void probes_urlparts(const char *js, Probe *tab, int *n) {
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    const char *swhy = NULL, *kwhy = NULL, *pwhy = NULL;
    int same = 1, known = 1, poc = 1;

    fold_value_only(&same, &swhy, js, "/api/up-path", "same", "true", "a URL's pathname is not the address's own");
    fold_value_only(&same, &swhy, js, "/api/up-search", "same", "true", "a URL's search is not the address's own");
    fold_value_only(&same, &swhy, js, "/api/up-hash", "same", "true", "a URL's hash is not the address's own");
    fold_value_only(&same, &swhy, js, "/api/up-param", "same", "true",
                    "a parameter read through a URL is not the one read from location.search");
    fold_row(&same, &swhy, !!strstr(js, "\"/api/up-mixed"), "a path joined of page bytes and the address's was not explored");
    fold_value_only(&known, &kwhy, js, "/api/up-known", "h", "x.test", "a known host beside an unknown query is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-known", "p", "/known/dir", "a known path beside an unknown query is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-query", "s", "%3Fk%3D1%26k%3D2", "a known query between unknown parts is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-query", "g", "1", "get() over a known query is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-query", "a", "1.2", "getAll() over a known query is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-query", "i", "k,1.k,2", "iterating a known query is unknown");
    fold_value_only(&known, &kwhy, js, "/api/up-query", "n", "false", "has() over a known query is unknown");
    fold_row(&poc, &pwhy, s_fired_with(js, "innerHTML", HASH, 1), "no PoC of the hash read through a URL fired");
    const Probe rows[] = { { "urlparts-same", same, "/api/up-path", SESS_EXPLORE, swhy },
                           { "urlparts-known", known, "/api/up-query", SESS_EXPLORE, kwhy },
                           { "urlparts-poc", poc, "upH.innerHTML = decode", SESS_EXPLORE, pwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_urlparts);
