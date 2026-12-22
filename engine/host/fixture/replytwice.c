#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/spill_js.h"
#include "core/intl/intl_host.h"
#include "solver/engine.h"
#include "core/fetch/headers.h"
#include "core/fetch/fetch.h"

/* The zone's latency, modelled for one address. The trusted zone owes an answer from the bill that showed it
   and writes it at a later read, a request it was shown being its to answer whatever the engine's flows do
   since; this fixture answers every other address at the payment that shows it. `/api/replytwice`'s first park is answered at once and a later one is
   owed until the payment that answers the growing arm's last request (`/api/replytwice-other-done`), after
   which nothing runs; so the owed answer is for a fresh park of a pair already answered, owed across the
   growth. */
#define TF_REPLYTWICE_URL "https://x.test/api/replytwice"
#define TF_REPLYTWICE_DUE "https://x.test/api/replytwice-other-done"
typedef struct {
    int answered;     /* answers written for the pair */
    int held;         /* parks whose answer was owed rather than written at once */
    int owed_at;      /* the payment that showed the owed park, or -1 */
    int due;          /* the payment that answered TF_REPLYTWICE_DUE, or -1 */
    int owed_filled;  /* records the owed answer filled when it was written */
    char *pair[8];    /* the identity the owed answer is written under, in PendRequestKey's order */
} TfR2State;
static TfR2State g_tf_r2 = { 0, 0, -1, -1, 0, { NULL } };

/* Whether the bill's line for `abs` is held as an owed answer rather than answered now. */
static int tf_replytwice_hold(const char *abs, const char *const pair[8]) {
    if (strcmp(abs, TF_REPLYTWICE_URL) || g_tf_r2.answered == 0) return 0;
    if (g_tf_r2.owed_at >= 0) return 1;
    g_tf_r2.owed_at = tf_payments();
    g_tf_r2.held++;
    for (int k = 0; k < 8; k++) {
        g_tf_r2.pair[k] = strdup(pair[k]);
        CHECK(g_tf_r2.pair[k] != NULL, "the fixture could not record the request it owes an answer for");
    }
    return 1;
}

static int replytwice_hold(const TfAsk *a) { return tf_replytwice_hold(a->abs, a->key); }

/* The provider's statement of what it holds (engine_set_provider): a bill line naming the owed pair. */
static int tf_replytwice_holds(const char *line) {
    const char *method, *destination, *initiator, *provenance, *pinned, *driven, *credentials, *mode, *url;
    const char *referrer_policy, *referrer, *headers_key, *body_key, *occurrence, *address, *keepalive, *asked, *askers;
    char *one = strdup(line);
    int held;

    CHECK(one != NULL, "the fixture could not read a bill line it was asked about");
    engine_pending_split(one, &method, &destination, &initiator, &provenance, &pinned, &driven, &credentials,
                         &mode, &referrer_policy, &referrer, &headers_key, &body_key, &occurrence, &address, &keepalive, &asked, &askers, &url);
    held = g_tf_r2.owed_at >= 0 && !strcmp(method, g_tf_r2.pair[0]) && !strcmp(mode, g_tf_r2.pair[1]) &&
           !strcmp(referrer_policy, g_tf_r2.pair[2]) && !strcmp(referrer, g_tf_r2.pair[3]) &&
           !strcmp(headers_key, g_tf_r2.pair[4]) && !strcmp(body_key, g_tf_r2.pair[5]) &&
           !strcmp(occurrence, g_tf_r2.pair[6]) && !strcmp(url, g_tf_r2.pair[7]);
    free(one);
    return held;
}

/* Writes the owed answer once it is due, whether or not the pair is on this payment's bill: a zone writes
   what it owes. */
static int tf_replytwice_pay(JSContext *ctx) {
    int filled = 0;

    if (g_tf_r2.owed_at < 0) return 0;
    if (g_tf_r2.due >= 0) {
        static const char rbody[] = "{\"region\":\"us-west-2\"}";
        const char *const list[1] = { TF_REPLYTWICE_URL };
        HeaderList eh = { 0 };
        JSValue reply;

        header_list_append(&eh, "x-echo-method", g_tf_r2.pair[0]);
        reply = fetch_reply_new(ctx, 200, "OK", &eh, rbody, strlen(rbody), list, 1, "application/json", "basic");
        header_list_free(&eh);
        {
            PendRequestKey key = { g_tf_r2.pair[0], g_tf_r2.pair[1], g_tf_r2.pair[2], g_tf_r2.pair[3],
                                   g_tf_r2.pair[4], g_tf_r2.pair[5], g_tf_r2.pair[6], g_tf_r2.pair[7] };

            filled = engine_provide(ctx, &key, TF_REPLY_HOW, TF_REPLY_GRANTS, TF_REPLY_REACH, reply);
        }
        JS_FreeValue(ctx, reply);
        g_tf_r2.answered++;
        g_tf_r2.owed_filled += filled;
    } else {
        return 0;
    }
    for (int k = 0; k < 8; k++) { free(g_tf_r2.pair[k]); g_tf_r2.pair[k] = NULL; }
    g_tf_r2.owed_at = -1;
    return filled;
}

static void replytwice_answered(const TfAsk *a) {
    if (!strcmp(a->abs, TF_REPLYTWICE_URL)) g_tf_r2.answered++;
    if (!strncmp(a->abs, TF_REPLYTWICE_DUE, strlen(TF_REPLYTWICE_DUE))) g_tf_r2.due = tf_payments();
}

/* The rows of the `replytwice` document. RAM pressure sells the one arm parked on a fresh park of a pair the
   zone answered once, while the zone still owes that park's answer: the request was handed to the zone at the
   park, so the sale does not take it back, and the owed answer is written onto the records still keyed under
   the pair. Ladder: the answer was owed, pressure sold a flow, and the owed answer filled a record. */
static void probes_replytwice(const char *js, Probe *tab, int *n) {
    const char *r2_why = NULL;
    int r2_tt = 1;
    fold_row(&r2_tt, &r2_why, g_tf_r2.held >= 1,
             "NOT REACHED: no second park of /api/replytwice was shown while the first had been answered, so "
             "the holder arm never parked again on the pair and nothing was owed");
    fold_row(&r2_tt, &r2_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "the answer was owed and RAM pressure sold no flow, so the holder's park was never dropped");
    fold_row(&r2_tt, &r2_why, g_tf_r2.owed_filled >= 1,
             "pressure sold a flow and the owed answer filled no record: the sale took back a request the zone "
             "was handed, or the answer never fell due");
    const Probe rows[] = {
        { "reply-twice", r2_tt, "/api/replytwice", SESS_EXPLORE, r2_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replytwice);
TF_HOST(replytwice, .docs = TF_HOST_DOCS("replytwice"), .hold = replytwice_hold, .answered = replytwice_answered,
        .pay = tf_replytwice_pay, .holds = tf_replytwice_holds);
