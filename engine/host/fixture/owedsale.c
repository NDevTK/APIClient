#include "test_forced_rows.h"
#include "test_forced_host.h"

/* Whether `/api/osdue` was asked: until then hostreq_answer_all holds every `held.` host read. */
static int g_tf_held_due;

/* Whether a host request's operation is one this host holds: the page's `held.` reads, until `/api/osdue` was
   asked. */
static int tf_host_holds_op(const char *op) { return !strncmp(op, "held.", 5) && !g_tf_held_due; }

static void owedsale_asked(const TfAsk *a) {
    if (!strncmp(a->abs, "https://x.test/api/osdue", strlen("https://x.test/api/osdue"))) g_tf_held_due = 1;
}

/* The rows of the `owedsale` document (fixture/owedsale.h): a flow sold while the host owes it an answer
   leaves the scheduler's owed set. */
static void probes_owedsale(const char *js, Probe *tab, int *n) {
    const char *os_why = NULL; int os_tt = 1;
    fold_row(&os_tt, &os_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "NOT REACHED: RAM pressure sold no flow, so the arm blocked on the held host read was never freed");
    fold_row(&os_tt, &os_why, param_value_is(js, "/api/osdone", "a", "free"),
             "the growing arm did not finish after the blocked arm was sold");
    const Probe rows[] = {
        { "owed-sale", os_tt, "/api/osdone", SESS_EXPLORE, os_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_owedsale);
TF_HOST(owedsale, .docs = TF_HOST_DOCS("owedsale"), .asked = owedsale_asked, .holds_host_request = tf_host_holds_op);
