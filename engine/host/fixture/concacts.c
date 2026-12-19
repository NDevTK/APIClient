#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"

/* The concacts document's request (fixture/concacts.h): the highest occurrence a bill listed it at, and the
   replies written for it. */
#define TF_CONC_URL "https://x.test/api/concacts"
typedef struct { int occurrence_max, answered; } TfCcState;
static TfCcState g_tf_cc = { -1, 0 };

static void concacts_answered(const TfAsk *a) {
    if (!strcmp(a->abs, TF_CONC_URL)) {
        if (atoi(a->occurrence) > g_tf_cc.occurrence_max) g_tf_cc.occurrence_max = atoi(a->occurrence);
        g_tf_cc.answered++;
    }
}

/* The rows of the `concacts` document (fixture/concacts.h). concurrent-acts: two outstanding fetch() calls of
   one path are listed at two occurrences and each is answered, and the page's Promise.all settles. */
static void probes_concacts(const char *js, Probe *tab, int *n) {
    const char *cc_why = NULL;
    int cc_tt = 1;
    (void)js;
    fold_row(&cc_tt, &cc_why, g_tf_cc.answered >= 1,
             "NOT REACHED: no line for /api/concacts was answered, so the page's two calls never parked");
    fold_row(&cc_tt, &cc_why, g_tf_cc.occurrence_max >= 1 && g_tf_cc.answered >= 2,
             "the two outstanding calls were listed as one request: no line stated a second occurrence, so one "
             "reply answered both acts");
    fold_row(&cc_tt, &cc_why, tf_seen_line("https://x.test/api/concacts-done", PENDING_PINNED_NO, NULL),
             "both occurrences were answered and the page's Promise.all never settled");
    const Probe rows[] = {
        { "concurrent-acts", cc_tt, "/api/concacts", SESS_EXPLORE, cc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_concacts);
TF_HOST(concacts, .docs = TF_HOST_DOCS("concacts"), .answered = concacts_answered);
