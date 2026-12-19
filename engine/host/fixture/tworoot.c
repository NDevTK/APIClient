#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `tworoot` document (fixture/tworoot.h): one markup value joins the fragment with one message's
   data, and another joins a prior message's data, the fragment and a later message's data; each PoC states
   every source the value is a function of, whichever member carries the payload. */
static void probes_tworoot(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    static const char *const join_needles[] = { "\"handler\":\"trJoin\"", "\"trTail\"", "\"equals\":\"dev\"" };
    static const char *const stage_needles[] = { "\"handler\":\"trStage\"", "\"equals\":\"dev\"" };
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    int has2 = s_rooted_source(js, "innerHTML", ".trPre", src, sizeof src) ||
               s_rooted_source(js, "innerHTML", ".trPost", src, sizeof src);
    const char *tl_why = NULL, *tj_why = NULL, *tk_why = NULL, *tp_why = NULL;
    const char *tx_why = NULL, *te_why = NULL, *tq_why = NULL, *tr_why = NULL;
    int tl_tt = 1, tj_tt = 1, tk_tt = 1, tp_tt = 1, tx_tt = 1, te_tt = 1, tq_tt = 1, tr_tt = 1;
    fold_row(&tl_tt, &tl_why, !!strstr(js, "\"/api/tr-listen\""),
             "NOT REACHED: no flow took the arm where the query's `mode` is 'dev', so neither listener was "
             "registered");
    fold_row(&tj_tt, &tj_why, !!strstr(js, "\"/api/tr-join\""),
             "NOT REACHED: there is no /api/tr-join record, so no message whose data holds a String `trTail` "
             "reached trJoin");
    fold_row(&tk_tt, &tk_why, has,
             "NOT REACHED: no innerHTML @S record's source is rooted in the fragment, so trJoin's write of the "
             "fragment joined with message data was never searched");
    fold_row(&tp_tt, &tp_why, s_fired_stating(js, "innerHTML", join_needles, 3, NULL, NULL),
             "no fired innerHTML PoC states the message to trJoin carrying `trTail` and the query's `mode=dev`: "
             "trJoin's value is a function of the fragment and the message, behind the query's gate");
    fold_row(&tx_tt, &tx_why, !!strstr(js, "\"/api/tr-prefix\""),
             "NOT REACHED: there is no /api/tr-prefix record, so no message whose data holds a String `trPre` "
             "reached trStage");
    fold_row(&te_tt, &te_why, !!strstr(js, "\"/api/tr-emit\""),
             "NOT REACHED: there is no /api/tr-emit record, so no flow delivered a `trPost` message after its own "
             "`trPre` message");
    fold_row(&tq_tt, &tq_why, has2,
             "NOT REACHED: no innerHTML @S record's source names `trPre` or `trPost`, so trStage's write of the "
             "kept prefix, the fragment and a later message's data was never searched");
    fold_row(&tr_tt, &tr_why, s_fired_stating(js, "innerHTML", stage_needles, 2, "\"trPre\"", "\"trPost\""),
             "no fired innerHTML PoC states the message carrying `trPre` followed by the message carrying `trPost` "
             "to trStage, under the query's `mode=dev`");
    const Probe rows[] = {
        { "tr-listen", tl_tt, "trJoin", SESS_EXPLORE, tl_why },
        { "tr-join-reached", tj_tt, "trJoin", SESS_EXPLORE, tj_why, .gate = "tr-listen" },
        { "tr-join-sink", tk_tt, "trJoin", SESS_EXPLORE, tk_why, .gate = "tr-join-reached" },
        { "tr-join-poc", tp_tt, "trJoin", SESS_EXPLORE, tp_why, .gate = "tr-join-sink" },
        { "tr-stage-prefix", tx_tt, "trJoin", SESS_EXPLORE, tx_why, .gate = "tr-listen" },
        { "tr-stage-emit", te_tt, "trJoin", SESS_EXPLORE, te_why, .gate = "tr-stage-prefix" },
        { "tr-stage-sink", tq_tt, "trJoin", SESS_EXPLORE, tq_why, .gate = "tr-stage-emit" },
        { "tr-stage-poc", tr_tt, "trJoin", SESS_EXPLORE, tr_why, .gate = "tr-stage-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tworoot);
