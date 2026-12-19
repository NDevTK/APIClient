#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-fetch` document (fixture/fileparsefetch.h). Reach and taint only. */
static void probes_fileparse_fetch(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why, !!strstr(js, "\"/api/fpf-parsed\""),
             "NOT REACHED: there is no /api/fpf-parsed record, so no arm walked the file format to its body");
    const char *ua_why = NULL; int ua_tt = 1;
    { char ua_src[1024] = "";
      fold_row(&ua_tt, &ua_why, s_rooted_source(js, "request", LOCATION_SEARCH_SRC, ua_src, sizeof ua_src),
               "no request-class record is rooted in location.search, so the fetch of the file the query names "
               "was not read as a request whose host the attacker decides"); }
    const char *sf_why = NULL; int sf_tt = 1;
    fold_row(&sf_tt, &sf_why, has_seed,
             "NOT REACHED: no eval @S record carries a source rooted in the seed file's reply, so the file's bytes "
             "lost their provenance between the reply and new Function (ArrayBuffer, DataView, Uint8Array, "
             "TextDecoder)");
    fold_row(&sf_tt, &sf_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_query,
             "NOT REACHED: no eval @S record carries a source rooted in location.search, so the file the attacker "
             "names through the query did not reach new Function as attacker input");
    const Probe rows[] = {
        { "fpf-seed-parsed", sp_tt, "/api/fpf-parsed", SESS_EXPLORE, sp_why },
        { "fpf-url-attacker", ua_tt, "/api/fpf-built", SESS_EXPLORE, ua_why },
        { "fpf-sink-file", sf_tt, "function fpfParse", SESS_EXPLORE, sf_why },
        { "fpf-sink-query", sq_tt, "fpfParse(buf)", SESS_EXPLORE, sq_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_fetch);
