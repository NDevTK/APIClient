#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-slice` document (fixture/fileparseslice.h): the decoded slice reaches new Function
   rooted in the seed's reply and, on the query's arm, in location.search. */
static void probes_fileparse_slice(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why, !!strstr(js, "\"/api/fps-parsed\""),
             "NOT REACHED: there is no /api/fps-parsed record, so no arm decoded the sliced body");
    const char *sf_why = NULL; int sf_tt = 1;
    fold_row(&sf_tt, &sf_why, has_seed,
             "no eval @S record carries a source rooted in the seed file's reply, so the slice copied the bytes "
             "without their provenance");
    fold_row(&sf_tt, &sf_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_query,
             "no eval @S record carries a source rooted in location.search, so the slice of the reply to the "
             "address the attacker names stopped at that reply's example extent");
    const Probe rows[] = {
        { "fps-parsed", sp_tt, "/api/fps-parsed", SESS_EXPLORE, sp_why },
        { "fps-sink-file", sf_tt, "function fpsParse", SESS_EXPLORE, sf_why, .gate = "fps-parsed" },
        { "fps-sink-query", sq_tt, "buf.slice(6, 6 + len)", SESS_EXPLORE, sq_why, .gate = "fps-parsed" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_slice);
