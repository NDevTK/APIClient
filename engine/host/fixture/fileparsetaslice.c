#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-taslice` document (fixture/fileparsetaslice.h): the decoded typed-array slice reaches
   new Function rooted in the seed's reply and, on the query's arm, in location.search, and the fragment's start
   index reaches the arm whose copy is three elements long. */
static void probes_fileparse_taslice(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why, !!strstr(js, "\"/api/fpy-parsed\""),
             "NOT REACHED: there is no /api/fpy-parsed record, so no arm decoded the typed-array slice");
    const char *sf_why = NULL; int sf_tt = 1;
    fold_row(&sf_tt, &sf_why, has_seed,
             "no eval @S record carries a source rooted in the seed file's reply, so the typed-array slice copied "
             "the bytes without their provenance");
    fold_row(&sf_tt, &sf_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_query,
             "no eval @S record carries a source rooted in location.search, so the typed-array slice of the reply "
             "to the address the attacker names stopped at that reply's example extent");
    const char *sh_why = NULL; int sh_tt = 1;
    fold_row(&sh_tt, &sh_why, !!strstr(js, "\"/api/fpy-hash3\""),
             "NOT REACHED: there is no /api/fpy-hash3 record, so no arm sliced the page's array from the "
             "fragment's index to a three-element copy");
    const Probe rows[] = {
        { "fpy-parsed", sp_tt, "/api/fpy-parsed", SESS_EXPLORE, sp_why },
        { "fpy-hash3", sh_tt, "/api/fpy-hash3", SESS_EXPLORE, sh_why },
        { "fpy-sink-file", sf_tt, "function fpyParse", SESS_EXPLORE, sf_why, .gate = "fpy-parsed" },
        { "fpy-sink-query", sq_tt, "Uint8Array(buf).slice(6, 6 + len)", SESS_EXPLORE, sq_why, .gate = "fpy-parsed" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_taslice);
