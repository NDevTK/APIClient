#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/spill_js.h"
#include "core/frame/remote_object.h"
#include "solver/engine.h"
#include "core/css/css_computed_value.h"
#include "fixture/opdue.h"

/* One answer notice of the operation-due document's two questions (`remoteop.answer<TAB><token><TAB><world><TAB>
   <marks><TAB><clock><TAB><completion>`, engine.c's perform_answer_notify), counted against the count its question
   expects. */
#define TF_OPDUE_NOW "tf-opdue-now"

#define TF_OPDUE_LATE "tf-opdue-late"

#define TF_OPDUE_PAST "tf-opdue-past"

/* The operation-due document (fixture/opdue.h): whether the page asked `/api/od-ready`, whether its two peers have
   asked, and per question the answers that came back and how many read each count (0 before the timer, 1 after). */
static int g_od_ready, g_od_asked, g_od_now_n, g_od_now_zero, g_od_now_one, g_od_late_n, g_od_late_one, g_od_late_zero;
/* …and the third question, asked once the timer has run (`/api/od-grown`), due at `g_od_asked_at`, the furthest
   reply clock when the first two were asked. */
static int g_od_grown, g_od_past_asked, g_od_past_n, g_od_past_zero, g_od_past_one;
static int64_t g_od_asked_at;

/* The operation-due document's two questions (fixture/opdue.h), asked once the page has armed its timer, each by
   its own peer so their records differ: `length` due TF_OPDUE_LEAD_WORK past the furthest timeline's reply clock,
   which the timer's deadline precedes, then `length` due at 0. The second is asked last and due first, so a
   timeline takes it ahead of the first only because its queue is ordered by due point (flow_queue_insert_due).
   `length` is answered from §7.2.3's record when a timeline takes the question (flow_perform), so the count each
   answer reads is the count at its take. Once the timer has run, a third peer asks `length` due at the furthest
   clock the first two were asked at, which the timer's deadline follows. */
static void fixture_ask_opdue(JSContext *ctx) {
    char marks[64], rec[512];
    EngineArrival clear = { PROV_DERIVED, 0, 0 };
    int64_t furthest = 0;
    Flow *f;

    if (!tf_exploring()) return;
    engine_arrival_token(clear, marks, sizeof marks);
    if (g_od_grown && g_od_asked && !g_od_past_asked) {
        g_od_past_asked = 1;
        snprintf(rec, sizeof rec, "windowproxy.get\t%s\t%s\t%s\t%s\tlength", world_doc_name(world_local_doc()),
                 tf_peer_vector(ctx, "odpeerpast"), marks, ENGINE_ADDRESSEE_NONE);
        engine_perform(ctx, TF_OPDUE_PAST, rec, g_od_asked_at, 0);
        return;
    }
    if (!g_od_ready || g_od_asked) return;
    g_od_asked = 1;
    for (int i = 0; (f = flow_at(i)) != NULL; i++)
        if (engine_reply_clock(f) > furthest) furthest = engine_reply_clock(f);
    g_od_asked_at = furthest;
    snprintf(rec, sizeof rec, "windowproxy.get\t%s\t%s\t%s\t%s\tlength", world_doc_name(world_local_doc()),
             tf_peer_vector(ctx, "odpeerlate"), marks, ENGINE_ADDRESSEE_NONE);
    engine_perform(ctx, TF_OPDUE_LATE, rec, furthest + TF_OPDUE_LEAD_WORK, 0);
    snprintf(rec, sizeof rec, "windowproxy.get\t%s\t%s\t%s\t%s\tlength", world_doc_name(world_local_doc()),
             tf_peer_vector(ctx, "odpeernow"), marks, ENGINE_ADDRESSEE_NONE);
    engine_perform(ctx, TF_OPDUE_NOW, rec, 0, 0);
}

/* Each answer notice of the questions, counted against the count its question expects. */
static void tf_opdue_answer(const char *nz, size_t len)
{
    static const char head[] = "remoteop.answer\t";
    const char *tok = nz + sizeof head - 1, *f[4];
    char *completion;
    size_t tlen;
    int c = -1, now, late, past;
    int32_t count = -1;
    JSValue v;

    if (len < sizeof head || memcmp(nz, head, sizeof head - 1)) return;
    f[0] = memchr(tok, '\t', len - (size_t)(tok - nz));
    f[1] = f[0] ? memchr(f[0] + 1, '\t', len - (size_t)(f[0] + 1 - nz)) : NULL;
    f[2] = f[1] ? memchr(f[1] + 1, '\t', len - (size_t)(f[1] + 1 - nz)) : NULL;
    f[3] = f[2] ? memchr(f[2] + 1, '\t', len - (size_t)(f[2] + 1 - nz)) : NULL;
    DCHECK(f[3] != NULL, "an operation's answer notice is not `remoteop.answer<TAB><token><TAB><world><TAB><marks>"
                         "<TAB><clock><TAB><completion>` — engine.c's perform_answer_notify writes all six with one "
                         "snprintf");
    if (f[3] == NULL) return;
    tlen = (size_t)(f[0] - tok);
    now = tlen == strlen(TF_OPDUE_NOW) && !memcmp(tok, TF_OPDUE_NOW, tlen);
    late = tlen == strlen(TF_OPDUE_LATE) && !memcmp(tok, TF_OPDUE_LATE, tlen);
    past = tlen == strlen(TF_OPDUE_PAST) && !memcmp(tok, TF_OPDUE_PAST, tlen);
    if (!now && !late && !past) return;
    completion = strndup(f[3] + 1, len - (size_t)(f[3] + 1 - nz));
    CHECK(completion != NULL, "test_forced: OOM reading an operation's answer");
    v = remote_completion_decode(g_probe_ctx, completion, &c);
    free(completion);
    DCHECK(c == ENGINE_COMPLETION_NORMAL && JS_IsNumber(v),
           "the read of `length` answered a throw or a value that is not a number — window.c's getter returns "
           "the count of child navigables");
    if (JS_IsNumber(v)) JS_ToInt32(g_probe_ctx, &count, v);
    JS_FreeValue(g_probe_ctx, v);
    if (now) { g_od_now_n++; g_od_now_zero += count == 0; g_od_now_one += count == 1; }
    else if (late) { g_od_late_n++; g_od_late_one += count == 1; g_od_late_zero += count == 0; }
    else { g_od_past_n++; g_od_past_zero += count == 0; g_od_past_one += count == 1; }
}

static void opdue_asked(const TfAsk *a) {
    if (!strcmp(a->abs, "https://x.test/api/od-ready")) g_od_ready = 1;
    if (!strcmp(a->abs, "https://x.test/api/od-grown")) g_od_grown = 1;
}

/* The rows of the `opdue` document (fixture/opdue.h): a timeline takes a peer's question once its reply clock has
   reached the question's due point. The question due at 0 is the control: it reads the count before the timer
   ran. The order of a peer's question and the timer is the deadline race (core/timing/event_loop.h's
   event_loop_deadline_first): the due point is the example, so the example-consistent arm answers the count on
   its side of the timer and the other arm the count on the other side, and both answering shows the race is
   explored rather than collapsed. opdue-past is design (b)'s witness: the state at a past due point receives the
   question, so its example-consistent arm answers 0. */
/* A failed opdue row's reason with the answers it was folded from: how many timelines answered, and how many read
   each count. `which` picks the row's buffer, since the three rows' reasons stand together in the table. */
static const char *od_counted(int tt, const char *why, int n, int zero, int one, int which) {
    static char buf[3][640];

    if (tt) return why;
    snprintf(buf[which], sizeof buf[which], "%s (answers %d: %d read 0, %d read 1, %d another count)", why, n, zero,
             one, n - zero - one);
    return buf[which];
}

static void probes_opdue(const char *js, Probe *tab, int *n) {
    (void)js;
    tf_notices_drain();
    const char *now_why = NULL, *late_why = NULL; int now_tt = 1, late_tt = 1;
    fold_row(&now_tt, &now_why, g_od_asked, "NOT REACHED: the page never asked /api/od-ready, so no peer asked");
    fold_row(&now_tt, &now_why, g_od_now_n > 0, "no timeline answered the question due at 0");
    fold_row(&now_tt, &now_why, g_od_now_zero == g_od_now_n,
             "a timeline answered the question due at 0 with a count other than 0: the timer had grown the "
             "child navigable before a question every clock had reached was taken, as when it waits behind the "
             "later-due question asked before it");
    fold_row(&late_tt, &late_why, g_od_asked, "NOT REACHED: the page never asked /api/od-ready, so no peer asked");
    fold_row(&late_tt, &late_why, g_od_late_n > 0,
             "no timeline answered the question due ahead of its clock: no flow moved its clock to the due point");
    fold_row(&late_tt, &late_why, g_od_late_one > 0,
             "no timeline answered the question due past the timer's deadline with 1: the example-consistent arm, "
             "timer first, did not take it at its due point");
    fold_row(&late_tt, &late_why, g_od_late_zero > 0,
             "no timeline answered the question due past the timer's deadline with 0: the race's arrival-first arm "
             "was not explored, so a queued question did not stop the clock's jump to the timer");
    fold_row(&late_tt, &late_why, g_od_late_one + g_od_late_zero == g_od_late_n,
             "a timeline answered the question due past the timer's deadline with a count other than 0 or 1");
    const char *past_why = NULL; int past_tt = 1;
    fold_row(&past_tt, &past_why, g_od_past_asked,
             "NOT REACHED: the page never asked /api/od-grown, so the timer never ran and no peer asked past due");
    fold_row(&past_tt, &past_why, g_od_past_n > 0, "no timeline answered the question due behind its clock");
    fold_row(&past_tt, &past_why, g_od_past_zero > 0,
             "no timeline answered the question due before the timer's deadline with 0: every timeline whose clock "
             "had passed the due point took it late, after the timer, where the state at the due point "
             "(re-executed to it) receives it on the example-consistent arm");
    fold_row(&past_tt, &past_why, g_od_past_one > 0,
             "no timeline answered the question due before the timer's deadline with 1: the race's timer-first "
             "arm was not explored");
    fold_row(&past_tt, &past_why, g_od_past_zero + g_od_past_one == g_od_past_n,
             "a timeline answered the question due before the timer's deadline with a count other than 0 or 1");
    now_why = od_counted(now_tt, now_why, g_od_now_n, g_od_now_zero, g_od_now_one, 0);
    late_why = od_counted(late_tt, late_why, g_od_late_n, g_od_late_zero, g_od_late_one, 1);
    past_why = od_counted(past_tt, past_why, g_od_past_n, g_od_past_zero, g_od_past_one, 2);
    const Probe rows[] = {
        { "opdue-now", now_tt, "function odGrow", SESS_EXPLORE, now_why },
        { "opdue-late", late_tt, "function odGrow", SESS_EXPLORE, late_why },
        { "opdue-past", past_tt, "function odGrow", SESS_EXPLORE, past_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_opdue);
TF_HOST(opdue, .docs = TF_HOST_DOCS("opdue"), .asked = opdue_asked, .consult = fixture_ask_opdue, .notice = tf_opdue_answer);
