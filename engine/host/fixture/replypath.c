#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/spill_js.h"
#include "core/intl/intl_host.h"
#include "solver/engine.h"
#include "core/fetch/headers.h"
#include "core/fetch/fetch.h"

/* The zone's lag for the replypath document (fixture/replypath.h): the `late` arm's answer is owed from the bill
   that shows it until /api/rpathbusy, the busy sibling's last request, has been answered. */
#define TF_RPLATE_URL "https://x.test/api/rpathlate"
#define TF_RPBUSY_URL "https://x.test/api/rpathbusy"
typedef struct {
    char *pair[8];    /* the identity the owed answer is written under, in PendRequestKey's order, or NULL */
    int busy;         /* /api/rpathbusy was answered */
    int held, paid;   /* bills that showed the owed pair, and answers written for it */
} TfRpState;
static TfRpState g_tf_rp = { { NULL }, 0, 0, 0 };

static int tf_rp_hold(const char *abs, const char *const pair[8]) {
    if (strcmp(abs, TF_RPLATE_URL)) return 0;
    g_tf_rp.held++;
    if (g_tf_rp.pair[0] != NULL) return 1;
    for (int k = 0; k < 8; k++) {
        g_tf_rp.pair[k] = strdup(pair[k]);
        CHECK(g_tf_rp.pair[k] != NULL, "the fixture could not record the request it owes an answer for");
    }
    return 1;
}

static int replypath_hold(const TfAsk *a) { return tf_rp_hold(a->abs, a->key); }

static int tf_rp_holds(const char *line) {
    const char *method, *destination, *initiator, *provenance, *pinned, *driven, *credentials, *mode, *url;
    const char *referrer_policy, *referrer, *headers_key, *body_key, *occurrence, *address, *keepalive, *asked, *askers;
    char *one = strdup(line);
    int held;

    CHECK(one != NULL, "the fixture could not read a bill line it was asked about");
    engine_pending_split(one, &method, &destination, &initiator, &provenance, &pinned, &driven, &credentials,
                         &mode, &referrer_policy, &referrer, &headers_key, &body_key, &occurrence, &address, &keepalive, &asked, &askers, &url);
    held = g_tf_rp.pair[0] != NULL && !strcmp(method, g_tf_rp.pair[0]) && !strcmp(occurrence, g_tf_rp.pair[6]) &&
           !strcmp(url, g_tf_rp.pair[7]);
    free(one);
    return held;
}

/* Writes the owed answer once the busy sibling's last request has been answered. */
static int tf_rp_pay(JSContext *ctx) {
    static const char rbody[] = "{\"region\":\"us-west-2\"}";
    const char *const list[1] = { TF_RPLATE_URL };
    HeaderList eh = { 0 };
    JSValue reply;
    int filled;

    if (g_tf_rp.pair[0] == NULL || !g_tf_rp.busy) return 0;
    header_list_append(&eh, "x-echo-method", g_tf_rp.pair[0]);
    reply = fetch_reply_new(ctx, 200, "OK", &eh, rbody, strlen(rbody), list, 1, "application/json", "basic");
    header_list_free(&eh);
    {
        PendRequestKey key = { g_tf_rp.pair[0], g_tf_rp.pair[1], g_tf_rp.pair[2], g_tf_rp.pair[3],
                               g_tf_rp.pair[4], g_tf_rp.pair[5], g_tf_rp.pair[6], g_tf_rp.pair[7] };

        filled = engine_provide(ctx, &key, TF_REPLY_HOW, TF_REPLY_GRANTS, TF_REPLY_REACH, reply);
    }
    JS_FreeValue(ctx, reply);
    g_tf_rp.paid++;
    for (int k = 0; k < 8; k++) { free(g_tf_rp.pair[k]); g_tf_rp.pair[k] = NULL; }
    return filled;
}

static void replypath_answered(const TfAsk *a) {
    if (!strcmp(a->abs, TF_RPBUSY_URL)) g_tf_rp.busy = 1;
}

/* The rows of the `replypath` document (fixture/replypath.h). reply-path-point: the `fast` arm, answered at
   once, and the `late` arm, answered only after its busy sibling ran, take their replies after the same number
   of their own message tasks, and that number is above one, so the reply waited on each flow's own path. */
static void probes_replypath(const char *js, Probe *tab, int *n) {
    const char *rp_why = NULL;
    int rp_tt = 1;
    char fast[64], late[64];
    const int nf = param_undriven_values(js, "/api/rpathnfast", "n", fast, sizeof fast);
    const int nl = param_undriven_values(js, "/api/rpathnlate", "n", late, sizeof late);

    fold_row(&rp_tt, &rp_why, g_tf_rp.held >= 1 && g_tf_rp.paid >= 1 && nf >= 1 && nl >= 1,
             "NOT REACHED: the `late` arm's request was not held and paid, or an arm recorded no count");
    fold_row(&rp_tt, &rp_why, !strchr(fast, ',') && !strchr(late, ',') && !strcmp(fast, late),
             "the `fast` and `late` arms took their replies after different numbers of their own tasks (or one "
             "arm recorded several), so where a reply lands depends on when the host paid it or what its "
             "sibling ran");
    fold_row(&rp_tt, &rp_why, atoi(fast) > 1,
             "the reply landed after at most one task of its flow, so it did not wait for its due point on the "
             "flow's path");
    const Probe rows[] = {
        { "reply-path-point", rp_tt, "/api/rpathnfast", SESS_EXPLORE, rp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replypath);
TF_HOST(replypath, .docs = TF_HOST_DOCS("replypath"), .hold = replypath_hold, .answered = replypath_answered, .pay = tf_rp_pay,
        .holds = tf_rp_holds);
