#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/spill_js.h"
#include "core/intl/intl_host.h"
#include "solver/engine.h"
#include "core/fetch/headers.h"
#include "core/fetch/fetch.h"

/* The zone's latency on one refusal and one reply, for the declinekey document (fixture/declinekey.h), as
   the trusted zone behaves: an answer is composed from the line that was in the bill
   when the request was first shown, a request whose answer is owed is not worked again when a later bill shows
   it, and the answer is written at a later read. `/api/dkey`'s first line states `forced` and is refused, the
   refusal written at the payment whose bill first shows the pair with an unforced vector; `/api/dkrev`'s first
   line is answered, the reply written once the members that waited on `/api/dkrev-pre` park on `/api/dkrev`
   (tf_dkrev_joined), whichever slices run them. */
#define TF_DK_URL "https://x.test/api/dkey"
#define TF_DKREV_URL "https://x.test/api/dkrev"
#define TF_DKREV_PRE_URL "https://x.test/api/dkrev-pre"
typedef struct {
    char *refused;      /* the judged line whose refusal is owed, or NULL */
    char *rework;       /* the refused line, kept from the refusal's write to the next bill, which works the pair
                           again as the zones do once the answer is written; or NULL */
    int refusal_due;    /* a bill showed the pair since with a vector other than `forced` */
    int refusals;       /* refusals written for the pair */
    int unforced_shown; /* bills that showed the pair with a vector other than `forced` */
    int answered;       /* replies written for a TF_DK_URL line not stating `forced` */
    char *replied;      /* the line whose reply is owed for TF_DKREV_URL, or NULL */
    int rev_pre_at;     /* the payment that answered TF_DKREV_PRE_URL, or -1 */
    int rev_answered;   /* replies written for TF_DKREV_URL */
} TfDkState;
static TfDkState g_tf_dk = { NULL, NULL, 0, 0, 0, 0, NULL, -1, 0 };

/* Whether the bill line `line` for `abs`, of provenance `provenance`, is owed rather than answered now. */
static int tf_dk_hold(const char *abs, const char *line, const char *provenance) {
    if (!strcmp(abs, TF_DK_URL)) {
        free(g_tf_dk.rework);
        g_tf_dk.rework = NULL;
        if (strcmp(provenance, PENDING_PROVENANCE_FORCED)) g_tf_dk.unforced_shown++;
        if (g_tf_dk.refused) {
            if (strcmp(provenance, PENDING_PROVENANCE_FORCED)) g_tf_dk.refusal_due = 1;
            return 1;
        }
        if (g_tf_dk.refusals || strcmp(provenance, PENDING_PROVENANCE_FORCED)) return 0;
        g_tf_dk.refused = strdup(line);
        CHECK(g_tf_dk.refused != NULL, "the fixture could not record the line it refuses");
        return 1;
    }
    if (!strcmp(abs, TF_DKREV_URL) && g_tf_dk.rev_answered == 0) {
        if (!g_tf_dk.replied) {
            g_tf_dk.replied = strdup(line);
            CHECK(g_tf_dk.replied != NULL, "the fixture could not record the line it owes a reply for");
        }
        return 1;
    }
    return 0;
}

static int declinekey_hold(const TfAsk *a) { return tf_dk_hold(a->abs, a->line, a->provenance); }

/* Whether the resident member `f`'s register holds a park on exactly `url`. */
static int tf_dk_parked_on(const Flow *f, const char *url) {
    int hit = 0;

    for (int i = 0, n = pending_count(f->pending); i < n && !hit; i++) {
        JSValue e = pending_entry(f->pending, i), u = pending_get(e, PEND_URL);
        const char *us = JS_IsString(u) ? JS_ToCString(pending_ctx(), u) : NULL;

        hit = us != NULL && !strcmp(us, url);
        if (us) JS_FreeCString(pending_ctx(), us);
        JS_FreeValue(pending_ctx(), u);
        JS_FreeValue(pending_ctx(), e);
    }
    return hit;
}

/* The members parked on /api/dkrev-pre when it was answered: the assumed arm's timelines, which park on /api/dkrev
   next (the /api/dkey listener's fork makes several). */
static struct { const Flow **f; int n; } g_tf_dkrev_pre;

static void tf_dkrev_pre_note(void) {
    for (int i = 0; flow_at(i); i++)
        if (!flow_cold(flow_at(i)) && tf_dk_parked_on(flow_at(i), TF_DKREV_PRE_URL)) {
            g_tf_dkrev_pre.f = realloc(g_tf_dkrev_pre.f, sizeof *g_tf_dkrev_pre.f * (size_t)(g_tf_dkrev_pre.n + 1));
            CHECK(g_tf_dkrev_pre.f != NULL, "the fixture could not record its /api/dkrev-pre waiters");
            g_tf_dkrev_pre.f[g_tf_dkrev_pre.n++] = flow_at(i);
        }
}

/* Whether every member that waited on /api/dkrev-pre and is still a member now parks on /api/dkrev beside the own
   run's park in flight, so the one reply fills them all. A member out of residence is not yet known to. */
static int tf_dkrev_joined(void) {
    int joined = 0;

    for (int i = 0; flow_at(i); i++)
        for (int k = 0; k < g_tf_dkrev_pre.n; k++) {
            if (flow_at(i) != g_tf_dkrev_pre.f[k]) continue;
            if (flow_cold(flow_at(i)) || !tf_dk_parked_on(flow_at(i), TF_DKREV_URL)) return 0;
            joined = 1;
        }
    return joined;
}

/* The provider's statement of what it holds (engine_set_provider). */
static int tf_dk_holds(const char *line) {
    return (g_tf_dk.refused && tf_line_same_request(line, g_tf_dk.refused)) ||
           (g_tf_dk.rework && tf_line_same_request(line, g_tf_dk.rework)) ||
           (g_tf_dk.replied && tf_line_same_request(line, g_tf_dk.replied));
}

/* Writes the owed refusal and the owed reply once each is due. */
static int tf_dk_pay(JSContext *ctx) {
    int filled = 0;

    if (g_tf_dk.refused && g_tf_dk.refusal_due) {
        filled += engine_decline(ctx, g_tf_dk.refused, "blocked-signal:provenance=forced");
        g_tf_dk.refusals++;
        g_tf_dk.rework = g_tf_dk.refused;
        g_tf_dk.refused = NULL;
        g_tf_dk.refusal_due = 0;
    }
    if (g_tf_dk.replied && g_tf_dk.rev_pre_at >= 0 && tf_dkrev_joined()) {
        static const char rbody[] = "{\"region\":\"us-west-2\"}";
        const char *const list[1] = { TF_DKREV_URL };
        const char *f[18];
        char *one = g_tf_dk.replied;
        HeaderList eh = { 0 };
        JSValue reply;

        engine_pending_split(one, &f[0], &f[1], &f[2], &f[3], &f[4], &f[5], &f[6], &f[7], &f[8], &f[9], &f[10],
                             &f[11], &f[12], &f[13], &f[14], &f[15], &f[16], &f[17]);
        header_list_append(&eh, "x-echo-method", f[0]);
        reply = fetch_reply_new(ctx, 200, "OK", &eh, rbody, strlen(rbody), list, 1, "application/json", "basic");
        header_list_free(&eh);
        {
            PendRequestKey key = { f[0], f[7], f[8], f[9], f[10], f[11], f[12], f[17] };

            filled += engine_provide(ctx, &key, TF_REPLY_HOW, TF_REPLY_GRANTS, TF_REPLY_REACH, reply);
        }
        JS_FreeValue(ctx, reply);
        g_tf_dk.rev_answered++;
        free(one);
        g_tf_dk.replied = NULL;
    }
    return filled;
}

/* The members parked on /api/dkrev-pre are recorded as its line is shown, before its reply fills them. */
static void declinekey_asked(const TfAsk *a) {
    if (!strcmp(a->abs, TF_DKREV_PRE_URL)) tf_dkrev_pre_note();
}

static void declinekey_answered(const TfAsk *a) {
    if (!strcmp(a->abs, TF_DK_URL) && strcmp(a->provenance, PENDING_PROVENANCE_FORCED)) g_tf_dk.answered++;
    if (!strcmp(a->abs, TF_DKREV_URL)) g_tf_dk.rev_answered++;
    if (!strcmp(a->abs, TF_DKREV_PRE_URL)) g_tf_dk.rev_pre_at = tf_payments();
}

/* The rows of the `declinekey` document (fixture/declinekey.h). decline-key-own-sent: a refusal judged on the
   assumed arm's `forced` line, written after the page's own run parked on the same request, leaves the own
   run's park outstanding, so it is sent and the own run resumes on the reply unforced.
   decline-key-forced-fork: the assumed arm's park is refused and its failure arm runs, marked forced.
   decline-key-reverse-joins: an assumed arm parking on a request whose own-run send is in flight is answered
   by that one reply. */
static void probes_declinekey(const char *js, Probe *tab, int *n) {
    const char *own_why = NULL, *forced_why = NULL, *rev_why = NULL;
    int own_tt = 1, forced_tt = 1, rev_tt = 1;

    fold_row(&own_tt, &own_why, g_tf_dk.refusals == 1 && g_tf_dk.unforced_shown >= 1,
             "NOT REACHED: the refusal of /api/dkey's forced line was not written after a bill showed the pair "
             "with an unforced vector, so the own run's park did not join before the refusal landed");
    fold_row(&own_tt, &own_why,
             emitted_record_graded_has(js, "/api/dkey-own-got", "derived", "") ||
                 emitted_record_graded_has(js, "/api/dkey-own-got", "observed", ""),
             "no unforced /api/dkey-own-got: the refusal judged on the forced line was written onto the own "
             "run's park, whose vector that line never stated, so the own run became a forced failure arm and "
             "a waiting arm");
    fold_row(&own_tt, &own_why, g_tf_dk.answered == 1,
             "the own run's /api/dkey park was not listed again on an unforced line of its own and sent exactly "
             "once after the refusal");
    fold_row(&forced_tt, &forced_why, emitted_record_graded_has(js, "/api/dkey-forced-fail", "forced", ""),
             "no forced /api/dkey-forced-fail: the assumed arm's refused park forked no failure arm");
    fold_row(&forced_tt, &forced_why,
             !emitted_record_graded_has(js, "/api/dkey-own-fail", "derived", "") &&
                 !emitted_record_graded_has(js, "/api/dkey-own-fail", "observed", ""),
             "an unforced /api/dkey-own-fail: the own run's fetch rejected on a path nothing forced");
    fold_row(&rev_tt, &rev_why, g_tf_dk.rev_answered == 1 && g_tf_dk.rev_pre_at >= 0,
             "NOT REACHED: /api/dkrev was not answered exactly once with /api/dkrev-pre answered before, so the "
             "assumed arm's park did not join the own run's send while it was in flight");
    fold_row(&rev_tt, &rev_why,
             emitted_record_graded_has(js, "/api/dkrev-forced-got", "forced", "") &&
                 (emitted_record_graded_has(js, "/api/dkrev-own-got", "derived", "") ||
                  emitted_record_graded_has(js, "/api/dkrev-own-got", "observed", "")),
             "the one reply to /api/dkrev did not resume both the own run (unforced) and the assumed arm "
             "(forced)");
    const Probe rows[] = {
        { "decline-key-own-sent", own_tt, "/api/dkey", SESS_EXPLORE, own_why },
        { "decline-key-forced-fork", forced_tt, "/api/dkey", SESS_EXPLORE, forced_why },
        { "decline-key-reverse-joins", rev_tt, "/api/dkrev", SESS_EXPLORE, rev_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_declinekey);
TF_HOST(declinekey, .docs = TF_HOST_DOCS("declinekey"), .asked = declinekey_asked, .hold = declinekey_hold,
        .answered = declinekey_answered, .pay = tf_dk_pay, .holds = tf_dk_holds);
