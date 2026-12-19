#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `fileparse-worker` document (fixture/fileparseworker.h); the worker's witnesses are in
   TF_SERVED's body, so those rows are keyed by the document's own construction of it. Reach and taint only. */
static void probes_fileparse_worker(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *wp_why = NULL; int wp_tt = 1;
    fold_row(&wp_tt, &wp_why, !!strstr(js, "\"/api/fpw-posted\""),
             "NOT REACHED: there is no /api/fpw-posted record, so the page never constructed its Worker and posted "
             "the file's buffer to it");
    fold_row(&wp_tt, &wp_why, param_undriven_count(js, "/api/fpw-posted", "det", "true") > 0,
             "the page's buffer is still attached after postMessage(buf, [buf]) — HTML §2.7.8's transfer steps "
             "detach it");
    const char *wr_why = NULL; int wr_tt = 1;
    fold_row(&wr_tt, &wr_why, !!strstr(js, "\"/api/fpw-worker\""),
             "NOT REACHED: there is no /api/fpw-worker record, so the worker's message handler never ran");
    fold_row(&wr_tt, &wr_why, !!strstr(js, "\"/api/fpw-parsed\""),
             "the worker's handler ran but its walk never reached the format's body");
    const char *ws_why = NULL; int ws_tt = 1;
    fold_row(&ws_tt, &ws_why, has_seed,
             "NOT REACHED: no eval @S record carries a source rooted in the seed file's reply, so the bytes lost "
             "their provenance across the transfer into the worker");
    fold_row(&ws_tt, &ws_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *wq_why = NULL; int wq_tt = 1;
    fold_row(&wq_tt, &wq_why, has_query,
             "NOT REACHED: no eval @S record carries a source rooted in location.search, so the file the query "
             "names did not reach the worker's new Function as attacker input");
    const Probe rows[] = {
        { "fpw-posted", wp_tt, "/api/fpw-posted", SESS_EXPLORE, wp_why },
        { "fpw-worker-ran", wr_tt, "new Worker('/chunk/fpworker.js')", SESS_EXPLORE, wr_why },
        { "fpw-sink-file", ws_tt, "fpwWorker.postMessage(buf", SESS_EXPLORE, ws_why },
        { "fpw-sink-query", wq_tt, "var fpwWorker", SESS_EXPLORE, wq_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_worker);

/* The rows of the `fileparse-worker-copy` document (fixture/fileparseworker.h): the same file posted without a
   transfer list, so the bytes are copied and their provenance must cross with the copy. */
static void probes_fileparse_worker_copy(const char *js, Probe *tab, int *n) {
    char seed[1024] = "", query[1024] = "";
    int has_seed = s_rooted_source(js, "eval", "fpseed", seed, sizeof seed);
    int has_query = s_rooted_source(js, "eval", LOCATION_SEARCH_SRC, query, sizeof query);
    const char *cp_why = NULL; int cp_tt = 1;
    fold_row(&cp_tt, &cp_why, param_undriven_count(js, "/api/fpc-posted", "det", "false") > 0,
             "NOT REACHED: no undriven /api/fpc-posted?det=false, so the page did not post its buffer by copy and "
             "keep it attached");
    const char *cs_why = NULL; int cs_tt = 1;
    fold_row(&cs_tt, &cs_why, has_seed,
             "NOT REACHED: no eval @S record carries a source rooted in the seed file's reply, so the copied bytes "
             "lost their provenance on the way into the worker");
    fold_row(&cs_tt, &cs_why, !has_seed || s_field(js, "eval", seed, "\"precondition\":\"application-state\""),
             "the eval record rooted in the seed file's reply is not labelled a precondition: a reply's bytes are "
             "server-held application state, so the sink they reach is that precondition's result, never a PoC");
    const char *cq_why = NULL; int cq_tt = 1;
    fold_row(&cq_tt, &cq_why, has_query,
             "NOT REACHED: no eval @S record carries a source rooted in location.search through the copied bytes");
    const Probe rows[] = {
        { "fpc-posted", cp_tt, "/api/fpc-posted", SESS_EXPLORE, cp_why },
        { "fpc-sink-file", cs_tt, "fpcWorker.postMessage(buf)", SESS_EXPLORE, cs_why },
        { "fpc-sink-query", cq_tt, "var fpcWorker", SESS_EXPLORE, cq_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_worker_copy);
