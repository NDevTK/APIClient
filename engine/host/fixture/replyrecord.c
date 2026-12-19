#include "test_forced_rows.h"

/* The rows of the four reply-record documents (fixture/replyrecord.h), read off the census's `replyRecords` and
   `replyTrailRows`. reply-record-trailed: both of the page's requests were recorded and the flow's trail took a
   row. reply-record-none, the control: a document that asks for nothing records nothing, read once its
   script has run (`_unitsDone`), so the row is not answered before the run starts. reply-record-replay-referrer:
   in replyreferrer a member sold at the floor was rebuilt (`rebuilt`), so its replay re-made the head script's
   park its trail answers, and the owing member reported with the script's global. reply-record-replay-csp: the
   same in replycsp, whose head script is fetched before the meta policy that would block it.
   reply-timer-rebuilt: in replytimer the members waiting on /api/rr-tm-owed were sold at the floor with it in
   flight, it was answered while they were cold, and a sold member was rebuilt. reply-timer-reports: both owing
   arms reported the reply after that, the timer-first one (`f=1`) and the reply-first one (`f=0`).
   reply-wake-rebuilt: in replywake the synchronous send was answered before /api/rr-wk-x, and after
   /api/rr-wk-x's callback the members waiting on /api/rr-wk-owed were sold at the floor and one was rebuilt, so
   its replay waited where its path was woken by one record and took the other later. reply-wake-reports: both
   arms (`s=true`, `s=false`) reported the owed reply after that. */
static void probes_replyrecord(const char *js, Probe *tab, int *n) {
    const char *twhy = NULL, *nwhy = NULL, *pwhy = NULL, *cwhy = NULL;
    int pt = 1, ct = 1;
    const char *ra = strstr(js, "\"replyRecords\":"), *ta = strstr(js, "\"replyTrailRows\":");
    long recs = ra ? strtol(ra + strlen("\"replyRecords\":"), NULL, 10) : -1;
    long rows = ta ? strtol(ta + strlen("\"replyTrailRows\":"), NULL, 10) : -1;
    const char *ua = strstr(js, "\"_unitsDone\":");
    long units = ua ? strtol(ua + strlen("\"_unitsDone\":"), NULL, 10) : -1;
    int tt = 1, nt = 1;

    fold_row(&tt, &twhy, param_value_is(js, "/api/rr-done", "b", "22"),
             "NOT REACHED: no /api/rr-done?b=22 record, so the page never held the reply the row is about");
    fold_row(&tt, &twhy, recs >= 2,
             "the census counts fewer than the two answered sends the page made as reply records");
    fold_row(&tt, &twhy, rows >= 1,
             "the census counts no reply trail row, so the flow that took /api/rr-owed's reply did not trail it");
    fold_row(&nt, &nwhy, units >= 1,
             "NOT REACHED: the document has completed no unit of work, so its script has not run");
    fold_row(&nt, &nwhy, recs == 0 && rows == 0,
             "a document that asks for nothing has a reply record or a trail row");
    fold_row(&pt, &pwhy, g_tf_sale.listed && g_tf_sale.floor == 1 && g_tf_sale.gave > 0,
             "NOT ARMED: no bill listed /api/rr-rp-owed with a member to sell at the floor");
    fold_row(&pt, &pwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`), so no replay re-made the script's park");
    fold_row(&pt, &pwhy, param_value_is(js, "/api/rr-rp-done", "b", "22") &&
                         param_value_is(js, "/api/rr-rp-done", "i", "1"),
             "NOT REACHED: no /api/rr-rp-done?b=22&i=1 record, so the member owing /api/rr-rp-owed did not report "
             "after its rebuild");
    fold_row(&ct, &cwhy, g_tf_sale.listed && g_tf_sale.floor == 1 && g_tf_sale.gave > 0,
             "NOT ARMED: no bill listed /api/rr-csp-owed with a member to sell at the floor");
    fold_row(&ct, &cwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`), so no replay re-made the script's fetch");
    fold_row(&ct, &cwhy, param_value_is(js, "/api/rr-csp-done", "b", "22"),
             "NOT REACHED: no /api/rr-csp-done?b=22 record, so the member owing /api/rr-csp-owed did not report "
             "after its rebuild");
    fold_row(&ct, &cwhy, param_value_is(js, "/api/rr-csp-done", "i", "1") &&
                         !param_value_is(js, "/api/rr-csp-done", "i", "none"),
             "a member reported without the head script's global, so a replay judged the script's fetch under a "
             "meta policy the parser had not yet reached on its path");
    const char *mwhy = NULL, *mrwhy;
    int mt = 1, mr;

    fold_row(&mt, &mwhy, g_tf_sale.listed && g_tf_sale.floor == 1 && g_tf_sale.gave > 0 && g_tf_rt.paid > 0,
             "NOT ARMED: the frontier waiting on /api/rr-tm-owed was not sold at the floor, or the reply was not "
             "answered after the sale");
    fold_row(&mt, &mwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`)");
    mr = mt;
    mrwhy = mwhy;
    fold_row(&mr, &mrwhy, param_value_is(js, "/api/rr-tm-done", "f", "1") &&
                          param_value_is(js, "/api/rr-tm-done", "f", "0"),
             "NOT REACHED: no /api/rr-tm-done record for each of f=1 and f=0, so an owing arm did not report the "
             "reply after its rebuild");
    const char *wwhy = NULL, *wrwhy;
    int wt = 1, wr;

    fold_row(&wt, &wwhy, g_tf_rw.s_before_x && g_tf_rw.paid > 0,
             "NOT ARMED: the synchronous send to /data/rwk.txt was not answered before /api/rr-wk-x, or /api/rr-wk-x "
             "was never written");
    fold_row(&wt, &wwhy, g_tf_sale.listed && g_tf_sale.floor == 1 && g_tf_sale.gave > 0 && g_tf_rt.paid > 0,
             "NOT ARMED: the frontier waiting on /api/rr-wk-owed was not sold at the floor, or the reply was not "
             "answered after the sale");
    fold_row(&wt, &wwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`)");
    wr = wt;
    wrwhy = wwhy;
    fold_row(&wr, &wrwhy, param_value_is(js, "/api/rr-wk-done", "s", "true") &&
                          param_value_is(js, "/api/rr-wk-done", "s", "false"),
             "NOT REACHED: no /api/rr-wk-done record for each of s=true and s=false, so an owing arm did not "
             "report the reply after its rebuild");
    /* route-timer-rebuilt: in routetimer the members waiting on /api/rr-tm-owed after the post's take were sold at
       the floor, and a sold member was rebuilt, so its replay held the post and asked the deadline race where its
       recording did. Every rebuilt member that reached its parked stand series did so on the same series and work
       series (flow_resume_stand's left count 0), the path events a replay that took other pass boundaries or
       other arms would change. route-timer-reports: both race arms reported, timer first (`f=1`) and post first
       (`f=0`). */
    const char *rwhy = NULL, *rrwhy;
    int rt = 1, rr;
    long st_armed = 0, st_met = 0, st_left = 0;

    flow_resume_stand(&st_armed, &st_met, &st_left);
    fold_row(&rt, &rwhy, g_rtm_routed, "NOT REACHED: the page never asked /api/rr-rtm-ready, so no post was routed");
    fold_row(&rt, &rwhy, g_tf_sale.listed && g_tf_sale.floor == 1 && g_tf_sale.gave > 0 && g_tf_rt.paid > 0,
             "NOT ARMED: the frontier waiting on /api/rr-tm-owed was not sold at the floor, or the reply was not "
             "answered after the sale");
    fold_row(&rt, &rwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`)");
    fold_row(&rt, &rwhy, st_met > 0, "NOT ARMED: no rebuilt member reached its parked stand series' move count");
    fold_row(&rt, &rwhy, st_left == 0,
             "a rebuilt member reached its parked stand series' move count on another series: its replay across "
             "the held post's deadline race took other pass boundaries or arms than its recording");
    rr = rt;
    rrwhy = rwhy;
    fold_row(&rr, &rrwhy, param_value_is(js, "/api/rr-rtm-done", "f", "1") &&
                          param_value_is(js, "/api/rr-rtm-done", "f", "0"),
             "NOT REACHED: no /api/rr-rtm-done record for each of f=1 and f=0, so a race arm did not report the "
             "reply after its rebuild");
    const Probe rows_[] = {
        { "route-timer-rebuilt", rt, "rtmFired", SESS_EXPLORE, rwhy },
        { "route-timer-reports", rr, "rtmFired", SESS_EXPLORE, rrwhy },
        { "reply-record-trailed", tt, "rrTrail", SESS_EXPLORE, twhy },
        { "reply-wake-rebuilt", wt, "rrWake", SESS_EXPLORE, wwhy },
        { "reply-wake-reports", wr, "rrWake", SESS_EXPLORE, wrwhy },
        { "reply-timer-rebuilt", mt, "rrTimer", SESS_EXPLORE, mwhy },
        { "reply-timer-reports", mr, "rrTimer", SESS_EXPLORE, mrwhy },
        { "reply-record-none", nt, "rrNone", SESS_EXPLORE, nwhy },
        { "reply-record-replay-referrer", pt, "rrReferrer", SESS_EXPLORE, pwhy },
        { "reply-record-replay-csp", ct, "rrCsp", SESS_EXPLORE, cwhy },
    };
    probes_append(tab, n, rows_, (int)COUNTOF(rows_));
}

TF_ROWS(probes_replyrecord);
