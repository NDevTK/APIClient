#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/spill_js.h"
#include "core/intl/intl_host.h"
#include "solver/engine.h"
#include "core/fetch/headers.h"
#include "core/fetch/fetch.h"
#include "fixture/replyrecord.h"

/* The zone's lag for the replytimer, replywake and routetimer documents (fixture/replyrecord.h): /api/rr-tm-owed and
   /api/rr-wk-owed are owed from the bill that shows them until no member can run without them, and are written
   after that payment's sale (tf_sale_act), so the members waiting on one are sold with it in flight and answered
   while cold. Every distinct request for the URL a bill shows is owed: in routetimer the bill lists two, at
   occurrences 0 and 1. A run explores one document, so one record serves all three. */
#define TF_RTOWED_URL "https://x.test/api/rr-tm-owed"
#define TF_RWOWED_URL "https://x.test/api/rr-wk-owed"
#define TF_RT_PAIRS_MAX 16
typedef struct {
    char *pair[TF_RT_PAIRS_MAX][8];  /* each owed request's identity, in PendRequestKey's order */
    int n;                           /* how many are recorded */
    const char *abs;  /* which of the two URLs it is */
    int fired;        /* tf_sale_act sold the frontier waiting on it */
    int held, paid;   /* bills that showed an owed pair, and answers written */
} TfRtState;
static TfRtState g_tf_rt = { { { NULL } }, 0, NULL, 0, 0, 0 };

/* Whether `pair` names recorded request `i`: its method, occurrence and URL. */
static int tf_rt_same(int i, const char *method, const char *occurrence, const char *url) {
    return !strcmp(method, g_tf_rt.pair[i][0]) && !strcmp(occurrence, g_tf_rt.pair[i][6]) &&
           !strcmp(url, g_tf_rt.pair[i][7]);
}

static int tf_rt_hold(const char *abs, const char *const pair[8]) {
    if ((strcmp(abs, TF_RTOWED_URL) && strcmp(abs, TF_RWOWED_URL)) || g_tf_rt.paid) return 0;
    g_tf_rt.held++;
    g_tf_rt.abs = !strcmp(abs, TF_RTOWED_URL) ? TF_RTOWED_URL : TF_RWOWED_URL;
    for (int i = 0; i < g_tf_rt.n; i++)
        if (tf_rt_same(i, pair[0], pair[6], pair[7])) return 1;
    CHECK(g_tf_rt.n < TF_RT_PAIRS_MAX, "the fixture owes more distinct requests for one URL than it can record");
    for (int k = 0; k < 8; k++) {
        g_tf_rt.pair[g_tf_rt.n][k] = strdup(pair[k]);
        CHECK(g_tf_rt.pair[g_tf_rt.n][k] != NULL, "the fixture could not record the request it owes an answer for");
    }
    g_tf_rt.n++;
    return 1;
}

static int tf_rt_holds(const char *line) {
    const char *method, *destination, *initiator, *provenance, *pinned, *driven, *credentials, *mode, *url;
    const char *referrer_policy, *referrer, *headers_key, *body_key, *occurrence, *address, *keepalive, *askers;
    char *one = strdup(line);
    int held = 0;

    CHECK(one != NULL, "the fixture could not read a bill line it was asked about");
    engine_pending_split(one, &method, &destination, &initiator, &provenance, &pinned, &driven, &credentials,
                         &mode, &referrer_policy, &referrer, &headers_key, &body_key, &occurrence, &address, &keepalive, &askers, &url);
    for (int i = 0; i < g_tf_rt.n && !held; i++) held = tf_rt_same(i, method, occurrence, url);
    free(one);
    return held;
}

/* Writes the owed answers once the frontier waiting on them has been sold. */
static int tf_rt_pay(JSContext *ctx) {
    static const char rbody[] = "{\"region\":\"us-west-2\"}";
    const char *const list[1] = { g_tf_rt.abs };
    int filled = 0;

    if (g_tf_rt.n == 0 || !g_tf_rt.fired) return 0;
    for (int i = 0; i < g_tf_rt.n; i++) {
        char **pr = g_tf_rt.pair[i];
        PendRequestKey key = { pr[0], pr[1], pr[2], pr[3], pr[4], pr[5], pr[6], pr[7] };
        HeaderList eh = { 0 };
        JSValue reply;

        header_list_append(&eh, "x-echo-method", pr[0]);
        reply = fetch_reply_new(ctx, 200, "OK", &eh, rbody, strlen(rbody), list, 1, "application/json", "basic");
        header_list_free(&eh);
        filled += engine_provide(ctx, &key, TF_REPLY_HOW, TF_REPLY_GRANTS, TF_REPLY_REACH, reply);
        JS_FreeValue(ctx, reply);
        for (int k = 0; k < 8; k++) { free(pr[k]); pr[k] = NULL; }
    }
    g_tf_rt.n = 0;
    g_tf_rt.paid++;
    return filled;
}

/* The zone's lag for the replywake document's /api/rr-wk-x (fixture/replyrecord.h): owed until a bill has shown
   /api/rr-wk-a-done, which the page asks after its synchronous send returns, so the member blocked on the send
   with /api/rr-wk-x due is woken by the send's record and takes /api/rr-wk-x at a later boundary of its path.
   `s_before_x` records that the send was answered while /api/rr-wk-x was not. */
#define TF_RWX_URL "https://x.test/api/rr-wk-x"
#define TF_RWA_DONE_URL "https://x.test/api/rr-wk-a-done"
typedef struct { char *pair[8]; int paid, a_done, s_before_x; } TfRwState;
static TfRwState g_tf_rw;

static int tf_rw_hold(const char *abs, const char *const pair[8]) {
    if (strcmp(abs, TF_RWX_URL) || g_tf_rw.paid) return 0;
    if (g_tf_rw.pair[0] != NULL) return 1;
    for (int k = 0; k < 8; k++) {
        g_tf_rw.pair[k] = strdup(pair[k]);
        CHECK(g_tf_rw.pair[k] != NULL, "the fixture could not record the request it owes an answer for");
    }
    return 1;
}

static int tf_rw_holds(const char *line) {
    const char *method, *destination, *initiator, *provenance, *pinned, *driven, *credentials, *mode, *url;
    const char *referrer_policy, *referrer, *headers_key, *body_key, *occurrence, *address, *keepalive, *askers;
    char *one = strdup(line);
    int held;

    CHECK(one != NULL, "the fixture could not read a bill line it was asked about");
    engine_pending_split(one, &method, &destination, &initiator, &provenance, &pinned, &driven, &credentials,
                         &mode, &referrer_policy, &referrer, &headers_key, &body_key, &occurrence, &address, &keepalive, &askers, &url);
    held = g_tf_rw.pair[0] != NULL && !strcmp(method, g_tf_rw.pair[0]) && !strcmp(occurrence, g_tf_rw.pair[6]) &&
           !strcmp(url, g_tf_rw.pair[7]);
    free(one);
    return held;
}

/* Writes /api/rr-wk-x once a bill has shown /api/rr-wk-a-done. */
static int tf_rw_pay(JSContext *ctx) {
    static const char rbody[] = "{\"region\":\"us-west-2\"}";
    const char *const list[1] = { TF_RWX_URL };
    HeaderList eh = { 0 };
    JSValue reply;
    int filled;

    if (g_tf_rw.pair[0] == NULL || !g_tf_rw.a_done) return 0;
    header_list_append(&eh, "x-echo-method", g_tf_rw.pair[0]);
    reply = fetch_reply_new(ctx, 200, "OK", &eh, rbody, strlen(rbody), list, 1, "application/json", "basic");
    header_list_free(&eh);
    {
        PendRequestKey key = { g_tf_rw.pair[0], g_tf_rw.pair[1], g_tf_rw.pair[2], g_tf_rw.pair[3],
                               g_tf_rw.pair[4], g_tf_rw.pair[5], g_tf_rw.pair[6], g_tf_rw.pair[7] };

        filled = engine_provide(ctx, &key, TF_REPLY_HOW, TF_REPLY_GRANTS, TF_REPLY_REACH, reply);
    }
    JS_FreeValue(ctx, reply);
    g_tf_rw.paid++;
    for (int k = 0; k < 8; k++) { free(g_tf_rw.pair[k]); g_tf_rw.pair[k] = NULL; }
    return filled;
}

/* The routetimer document (fixture/replyrecord.h): whether the page asked `/api/rr-rtm-ready`, and whether its
   peer's post has been routed. */
static int g_rtm_ready, g_rtm_routed;

/* The routetimer document's post (fixture/replyrecord.h), routed once the page has armed its timer and listens,
   due TF_ROUTETIMER_LEAD_WORK past the least timeline's reply clock: ahead of the timer on a timeline that has
   not run it, so the record is the arrival its idle step races the timer against. */
static void fixture_route_routetimer(JSContext *ctx) {
    int64_t least = INT64_MAX;
    Flow *f;

    if (!tf_doc_is("routetimer") || !tf_exploring() || !g_rtm_ready || g_rtm_routed) return;
    g_rtm_routed = 1;
    for (int i = 0; (f = flow_at(i)) != NULL; i++)
        if (engine_reply_clock(f) < least) least = engine_reply_clock(f);
    DCHECK(least != INT64_MAX, "the routetimer post was routed with no timeline to receive it");
    fixture_post_from_peer(ctx, "rtmpeer", "rtm", "https://peer.example", NULL, NULL, least + TF_ROUTETIMER_LEAD_WORK);
}

/* The replyrecord documents' sale (tf_sale_at), at the floor: /api/rr-tm-owed and /api/rr-wk-owed are sold once
   every member waits on the owed reply (in replytimer, the timer-first arm at its jumped clock). */
static TfSaleState g_rr_sale;

static void replyrecord_act(JSContext *ctx) {
    static const struct { const char *url; int timer; } OWED[] = {
        { "/api/rr-rp-owed", 0 }, { "/api/rr-csp-owed", 0 }, { "/api/rr-tm-owed", 1 }, { "/api/rr-wk-owed", 1 },
    };
    const char *urls = engine_pending_fetches();

    (void)ctx;
    if (g_tf_pressure_none) return;
    for (size_t i = 0; !g_rr_sale.listed && i < COUNTOF(OWED); i++) {
        if (!strstr(urls, OWED[i].url) || (OWED[i].timer && engine_runnable())) continue;
        g_tf_rt.fired |= OWED[i].timer;
        urls = tf_sale_at(&g_rr_sale, OWED[i].url, TF_SALE_FLOOR, NULL);
    }
}

static void replyrecord_asked(const TfAsk *a) {
    if (!strcmp(a->abs, "https://x.test/api/rr-rtm-ready")) g_rtm_ready = 1;
    if (!strncmp(a->abs, TF_RWA_DONE_URL, strlen(TF_RWA_DONE_URL))) g_tf_rw.a_done = 1;
}

static int replyrecord_hold(const TfAsk *a) { return tf_rt_hold(a->abs, a->key) || tf_rw_hold(a->abs, a->key); }

static int replyrecord_pay(JSContext *ctx) { return tf_rt_pay(ctx) + tf_rw_pay(ctx); }

static int replyrecord_holds(const char *line) { return tf_rt_holds(line) || tf_rw_holds(line); }

/* The synchronous send of /data/rwk.txt, answered while /api/rr-wk-x is still owed. */
static void replyrecord_host_request(const char *op, size_t len) {
    if (!strncmp(op, "xhr.send\t", 9) && memmem(op, len, "/data/rwk.txt", 13) != NULL)
        g_tf_rw.s_before_x |= g_tf_rw.paid == 0;
}

static void replyrecord_consult(JSContext *ctx) { fixture_route_routetimer(ctx); }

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
    fold_row(&pt, &pwhy, g_rr_sale.listed && g_rr_sale.floor == 1 && g_rr_sale.gave > 0,
             "NOT ARMED: no bill listed /api/rr-rp-owed with a member to sell at the floor");
    fold_row(&pt, &pwhy, tf_census_row(js, "_cold", "rebuilt") >= 1,
             "NOT ARMED: no sold member was rebuilt by replay (`rebuilt`), so no replay re-made the script's park");
    fold_row(&pt, &pwhy, param_value_is(js, "/api/rr-rp-done", "b", "22") &&
                         param_value_is(js, "/api/rr-rp-done", "i", "1"),
             "NOT REACHED: no /api/rr-rp-done?b=22&i=1 record, so the member owing /api/rr-rp-owed did not report "
             "after its rebuild");
    fold_row(&ct, &cwhy, g_rr_sale.listed && g_rr_sale.floor == 1 && g_rr_sale.gave > 0,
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

    fold_row(&mt, &mwhy, g_rr_sale.listed && g_rr_sale.floor == 1 && g_rr_sale.gave > 0 && g_tf_rt.paid > 0,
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
    fold_row(&wt, &wwhy, g_rr_sale.listed && g_rr_sale.floor == 1 && g_rr_sale.gave > 0 && g_tf_rt.paid > 0,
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
    fold_row(&rt, &rwhy, g_rr_sale.listed && g_rr_sale.floor == 1 && g_rr_sale.gave > 0 && g_tf_rt.paid > 0,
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
TF_HOST(replyrecord, .docs = TF_HOST_DOCS("replyrec", "replyreferrer", "replycsp", "replytimer", "routetimer",
                                         "replywake", "replynone"),
        .act = replyrecord_act, .asked = replyrecord_asked, .hold = replyrecord_hold, .pay = replyrecord_pay,
        .holds = replyrecord_holds, .host_request = replyrecord_host_request, .consult = replyrecord_consult);
