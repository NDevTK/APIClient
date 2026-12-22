#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "check.h"
#include "fixture/repost.h"

/* The posts the page's engine sent the peer, each notice's whole text (its sending world and clock included), and how
   many were sent twice. */
static char **g_rp_sent;
static int g_rp_sent_n, g_rp_again;

static void repost_notice(const char *nz, size_t len) {
    static const char OP[] = "windowproxy.post\t";

    if (len < sizeof OP - 1 || strncmp(nz, OP, sizeof OP - 1)) return;
    for (int i = 0; i < g_rp_sent_n; i++)
        if (strlen(g_rp_sent[i]) == len && !memcmp(g_rp_sent[i], nz, len)) { g_rp_again++; return; }
    g_rp_sent = realloc(g_rp_sent, (size_t)(g_rp_sent_n + 1) * sizeof *g_rp_sent);
    CHECK(g_rp_sent != NULL && (g_rp_sent[g_rp_sent_n] = strndup(nz, len)) != NULL,
          "the fixture could not record a post it was handed");
    g_rp_sent_n++;
}

/* The rows of the `repost` document (fixture/repost.h). */
static void probes_repost(const char *js, Probe *tab, int *n) {
    const char *why[2] = { NULL };
    int tt[2] = { 1, 1 };

    fold_row(&tt[0], &why[0], g_rp_sent_n >= 3,
             "fewer than three posts reached the host: one before the branch and one in each of its worlds");
    fold_row(&tt[0], &why[0], param_value_is(js, "/api/rp-done", "arm", "long") &&
                                  param_value_is(js, "/api/rp-done", "arm", "short"),
             "a world of the branch did not finish its work");
    fold_row(&tt[1], &why[1], tt[0], "NOT REACHED: the page's posts did not all reach the host");
    fold_row(&tt[1], &why[1], g_rp_again == 0, "a post reached the host twice, from one world at one clock");
    const Probe rows[] = {
        { "rp-sent", tt[0], "/api/rp-done", SESS_EXPLORE, why[0] },
        { "rp-once", tt[1], "/api/rp-done", SESS_EXPLORE, why[1] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_repost);
TF_HOST(repost, .docs = TF_HOST_DOCS("repost"), .notice = repost_notice);
