#include "test_forced_rows.h"

/* The rows of the `msgprefix` document (fixture/msgprefix.h): a first message's member kept in a binding reaches
   markup joined with a later message's member, and the PoC states both messages in order. */
static void probes_msgprefix(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    static const char *const needles[] = { "\"handler\":\"mpStage\"" };
    int has = s_rooted_source(js, "innerHTML", ".mpPre", src, sizeof src) ||
              s_rooted_source(js, "innerHTML", ".mpPost", src, sizeof src);
    const char *px_why = NULL, *pe_why = NULL, *pk_why = NULL, *pp_why = NULL;
    int px_tt = 1, pe_tt = 1, pk_tt = 1, pp_tt = 1;
    fold_row(&px_tt, &px_why, !!strstr(js, "\"/api/mp-prefix\""),
             "NOT REACHED: there is no /api/mp-prefix record, so no message whose data holds a String `mpPre` "
             "reached mpStage");
    fold_row(&pe_tt, &pe_why, !!strstr(js, "\"/api/mp-emit\""),
             "NOT REACHED: there is no /api/mp-emit record, so no flow delivered an `mpPost` message after its own "
             "`mpPre` message");
    fold_row(&pk_tt, &pk_why, has,
             "NOT REACHED: no innerHTML @S record's source names `mpPre` or `mpPost`, so the joined write was never "
             "searched");
    fold_row(&pp_tt, &pp_why, s_fired_stating(js, "innerHTML", needles, 1, "\"mpPre\"", "\"mpPost\""),
             "no fired innerHTML PoC states the message carrying `mpPre` followed by the message carrying `mpPost`");
    const Probe rows[] = {
        { "mp-prefix", px_tt, "mpStage", SESS_EXPLORE, px_why },
        { "mp-emit", pe_tt, "mpStage", SESS_EXPLORE, pe_why, .gate = "mp-prefix" },
        { "mp-sink", pk_tt, "mpStage", SESS_EXPLORE, pk_why, .gate = "mp-emit" },
        { "mp-poc", pp_tt, "mpStage", SESS_EXPLORE, pp_why, .gate = "mp-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgprefix);
