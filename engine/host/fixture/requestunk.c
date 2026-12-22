#include "test_forced_rows.h"

/* The rows of the `requestunk` document (fixture/requestunk.h): the wrapped request to the address the query
   names reaches new Function as attacker input, and the same-origin-pinned one does not. */
static void probes_requestunk(const char *js, Probe *tab, int *n) {
    char open_src[1024] = "", pinned_src[1024] = "", run_src[1024] = "";
    int has_open = s_rooted_source(js, "eval", "src=", open_src, sizeof open_src);
    int has_run = s_rooted_source(js, "eval", "run=", run_src, sizeof run_src);
    int has_pinned = s_rooted_source(js, "eval", "page=", pinned_src, sizeof pinned_src);
    const char *bt_why = NULL; int bt_tt = 1;
    fold_row(&bt_tt, &bt_why, !!strstr(js, "\"/api/rqu-built\""),
             "NOT REACHED: there is no /api/rqu-built record, so new Request() over the query's address did not "
             "return");
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_open,
             "no eval @S record carries a source rooted in the query's `src=`, so the reply to a Request whose "
             "address the attacker chooses did not reach new Function as attacker input");
    const char *un_why = NULL; int un_tt = 1;
    fold_row(&un_tt, &un_why, has_open && s_stage(js, "eval", open_src) != S_FIRED,
             "the search over the function the page compiles and never calls states a finding, and no act of a person "
             "or of the page runs that function's body");
    const char *rn_why = NULL; int rn_tt = 1;
    fold_row(&rn_tt, &rn_why, has_run,
             "no eval @S record carries a source rooted in the query's `run=`, so the reply the page runs did not "
             "reach new Function as attacker input");
    fold_row(&rn_tt, &rn_why, has_run && s_stage(js, "eval", run_src) == S_FIRED,
             "the search over the reply the page compiles and calls at load states no finding, though the attacker "
             "hosts that reply and its text runs in the page");
    const char *rf_why = NULL; int rf_tt = 1;
    fold_row(&rf_tt, &rf_why, !!strstr(js, "\"/api/rqu-refused\""),
             "NOT REACHED: there is no /api/rqu-refused record, so the origin check over `page=` did not fork");
    const char *pr_why = NULL; int pr_tt = 1;
    fold_row(&pr_tt, &pr_why, !!strstr(js, "\"/api/rqu-pinned\""),
             "NOT REACHED: there is no /api/rqu-pinned record, so the same-origin statement never compiled a reply");
    const char *pn_why = NULL; int pn_tt = 1;
    fold_row(&pn_tt, &pn_why, !has_pinned,
             "an eval @S record carries a source rooted in the query's `page=`, but that Request only reaches "
             "this document's own origin, whose bytes no attacker writes");
    const char *ph_why = NULL; int ph_tt = 1;
    fold_row(&ph_tt, &ph_why, !s_rooted_source(js, "request", "page=", pinned_src, sizeof pinned_src),
             "a request @S record carries a source rooted in the query's `page=`, but the page sends that Request "
             "only after its own origin check pinned the URL record to this document's origin, so no attacker "
             "picks its host");
    /* The same-origin-pinned request's record is marked by the query and verified through it: the delivery is
       composed behind the head the page's own `indexOf('page=')` test states, so the slice reaches the request. */
    const char *pv_why = NULL; int pv_tt = 1;
    fold_row(&pv_tt, &pv_why,
             sq_witness_has(js, "{location.search.slice(location.search.indexOf(\\\"page=\\\")",
                            "{\"verification\":\"verified\"", NULL),
             "no witness of the record of the `page=` Request is verified, so a delivery at the query did not reach "
             "the request carrying it: the value was not composed behind the head the page's slice tests for");
    const Probe rows[] = {
        { "rqu-built", bt_tt, "/api/rqu-built", SESS_EXPLORE, bt_why },
        { "rqu-pinned-verified", pv_tt, "rquParam('page')", SESS_EXPLORE, pv_why },
        { "rqu-sink-query", sq_tt, "rquParam('src')", SESS_EXPLORE, sq_why, .gate = "rqu-built" },
        { "rqu-uncalled-no-finding", un_tt, "rquParam('src')", SESS_EXPLORE, un_why, .gate = "rqu-sink-query" },
        { "rqu-called-finding", rn_tt, "rquParam('run')", SESS_EXPLORE, rn_why, .gate = "rqu-built" },
        { "rqu-refused", rf_tt, "/api/rqu-refused", SESS_EXPLORE, rf_why },
        { "rqu-pinned-reached", pr_tt, "/api/rqu-pinned", SESS_EXPLORE, pr_why },
        { "rqu-pinned-no-query", pn_tt, "rquParam('page')", SESS_EXPLORE, pn_why, .reach = "rqu-pinned-reached" },
        { "rqu-pinned-no-request", ph_tt, "rquParam('page')", SESS_EXPLORE, ph_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_requestunk);
