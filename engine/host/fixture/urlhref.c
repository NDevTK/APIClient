#include "test_forced_rows.h"

/* The rows of the `urlhref` document (fixture/urlhref.h): a URL record's `href` keeps its input's injection
   identity, so the request and the compiled reply are searched at the page's own parse of `u=`. */
static void probes_urlhref(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    const char *bt_why = NULL; int bt_tt = 1;
    fold_row(&bt_tt, &bt_why, !!strstr(js, "\"/api/uh-built\""),
             "NOT REACHED: there is no /api/uh-built record, so new URL() over the query's `u=` did not return");
    const char *rq_why = NULL; int rq_tt = 1;
    fold_row(&rq_tt, &rq_why, s_rooted_source(js, "request", "u=", src, sizeof src),
             "no request @S record carries a source rooted in the query's `u=`: the fetched `href` was read with "
             "an identity of its own, so the search opened at the whole query, whose candidate has no `u=`");
    const char *ev_why = NULL; int ev_tt = 1;
    fold_row(&ev_tt, &ev_why, s_rooted_source(js, "eval", "u=", src, sizeof src),
             "no eval @S record carries a source rooted in the query's `u=`, so the reply to a URL whose host the "
             "attacker chooses did not reach new Function as attacker input searched at the page's own parse");
    /* Each fragment address is an API record or, where its host is wrongly taken as the attacker's, a request
       search instead, so the record is asserted present rather than named as the search row's premise. */
    const char *hq_why = NULL; int hq_tt = 1;
    fold_row(&hq_tt, &hq_why, !!strstr(js, "/api/uh-q") && !!strstr(js, "/api/uh-r"),
             "there is no /api/uh-q or no /api/uh-r API record: the fragment's URL or Request was not fetched, or "
             "its relative address was taken as one whose host the attacker picks");
    const char *hn_why = NULL; int hn_tt = 1;
    fold_row(&hn_tt, &hn_why, !s_rooted_source(js, "request", "location.hash", src, sizeof src),
             "a request @S record carries a source rooted in the fragment, but `/api/uh-q` and `/api/uh-r` are "
             "relative paths the page wrote, so the document's origin is their host and no attacker picks it");
    const Probe rows[] = {
        { "uh-built", bt_tt, "/api/uh-built", SESS_EXPLORE, bt_why },
        { "uh-hash-fetched", hq_tt, "/api/uh-q?q=", SESS_EXPLORE, hq_why },
        { "uh-hash-no-request", hn_tt, "/api/uh-q?q=", SESS_EXPLORE, hn_why },
        { "uh-request-query", rq_tt, "uhParam('u')", SESS_EXPLORE, rq_why, .gate = "uh-built" },
        { "uh-eval-query", ev_tt, "uhParam('u')", SESS_EXPLORE, ev_why, .gate = "uh-built" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_urlhref);
