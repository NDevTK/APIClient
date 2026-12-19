#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-set` document (fixture/fileparseset.h): the copy set from the reply reaches new
   Function rooted in the seed's reply and in location.search, its byte past the seed's length is unknown, and a
   4-byte target fits on the arm where the reply is that short. */
static void probes_fileparse_set(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, !!strstr(js, "\"/api/fpz-parsed\""),
             "NOT REACHED: there is no /api/fpz-parsed record, so no arm decoded the set copy");
    const char *x_why = NULL; int x_tt = 1;
    fold_row(&x_tt, &x_why, !!strstr(js, "\"/api/fpz-past\""),
             "no /api/fpz-past record: the copy's byte past the seed's length read as the target's own 0, so set "
             "copied only the source's example extent");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, !!strstr(js, "\"/api/fpz-fit\""),
             "no /api/fpz-fit record: setting the reply into a 4-byte view threw on every arm, so step 14's range "
             "test was decided on the example length");
    const char *sf_why = NULL; int sf_tt = 1;
    fold_row(&sf_tt, &sf_why, has_seed,
             "no eval @S record carries a source rooted in the seed file's reply, so set lost the bytes' provenance");
    fold_row(&sf_tt, &sf_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_query,
             "no eval @S record carries a source rooted in location.search, so the set copy of the reply to the "
             "address the attacker names stopped at that reply's example");
    const Probe rows[] = {
        { "fpz-parsed", p_tt, "/api/fpz-parsed", SESS_EXPLORE, p_why },
        { "fpz-past", x_tt, "/api/fpz-past", SESS_EXPLORE, x_why },
        { "fpz-fit", f_tt, "/api/fpz-fit", SESS_EXPLORE, f_why },
        { "fpz-sink-file", sf_tt, "function fpzParse", SESS_EXPLORE, sf_why, .gate = "fpz-parsed" },
        { "fpz-sink-query", sq_tt, "out.set(src)", SESS_EXPLORE, sq_why, .gate = "fpz-parsed" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_set);
