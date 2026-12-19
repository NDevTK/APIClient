#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-sub` document (fixture/fileparsesub.h): the decoded subarray reaches new Function
   rooted in the seed's reply and, on the query's arm, in location.search. */
static void probes_fileparse_sub(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why, !!strstr(js, "\"/api/fpu-parsed\""),
             "NOT REACHED: there is no /api/fpu-parsed record, so no arm decoded the subarray");
    const char *sf_why = NULL; int sf_tt = 1;
    fold_row(&sf_tt, &sf_why, has_seed,
             "no eval @S record carries a source rooted in the seed file's reply, so the subarray lost the bytes' "
             "provenance");
    fold_row(&sf_tt, &sf_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_query,
             "no eval @S record carries a source rooted in location.search, so the subarray of the reply to the "
             "address the attacker names stopped at that reply's example extent");
    const char *st_why = NULL; int st_tt = 1;
    fold_row(&st_tt, &st_why, !!strstr(js, "\"/api/fpu-tail\""),
             "NOT REACHED: there is no /api/fpu-tail record, so no arm built the view at the reply's unknown tail "
             "offset with byteOffset 6 and its first element the body's");
    const Probe rows[] = {
        { "fpu-parsed", sp_tt, "/api/fpu-parsed", SESS_EXPLORE, sp_why },
        { "fpu-tail", st_tt, "/api/fpu-tail", SESS_EXPLORE, st_why, .gate = "fpu-parsed" },
        { "fpu-sink-file", sf_tt, "function fpuParse", SESS_EXPLORE, sf_why, .gate = "fpu-parsed" },
        { "fpu-sink-query", sq_tt, ".subarray(6, 6 + len)", SESS_EXPLORE, sq_why, .gate = "fpu-parsed" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_sub);
