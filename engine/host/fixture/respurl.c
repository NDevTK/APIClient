#include "test_forced_rows.h"

/* The rows of the `respurl` document (fixture/respurl.h): `url` over the reply no server sent to a request whose
   address the query names answers, and the request built from it is rooted in that query value. */
static void probes_respurl(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    const char *rd_why = NULL; int rd_tt = 1;
    fold_row(&rd_tt, &rd_why, !!strstr(js, "\"/api/respurl-read\""),
             "NOT REACHED: there is no /api/respurl-read record, so `url` over the reply to the query's unknown "
             "address did not return");
    const char *rt_why = NULL; int rt_tt = 1;
    fold_row(&rt_tt, &rt_why, s_rooted_source(js, "request", "ru=", src, sizeof src),
             "no request @S record carries a source rooted in the query's `ru=`, so `url` over the reply did not "
             "answer the serialization of the request's current URL parsed from that value");
    const Probe rows[] = {
        { "respurl-read", rd_tt, "/api/respurl-read", SESS_EXPLORE, rd_why },
        { "respurl-rooted", rt_tt, "/api/respurl-url", SESS_EXPLORE, rt_why, .gate = "respurl-read" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_respurl);
