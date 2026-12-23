#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The held line stands among the sends this zone keeps past a park (test_forced_host.h's g_tf_late), whose reply a resume by
   the same build is then given. */
static int pagerun_holds(const char *line) {
    for (int i = 0; i < g_tf_late.n; i++)
        if (tf_line_same_request(line, g_tf_late.line[i])) return 1;
    return 0;
}

static int pagerun_hold(const TfAsk *a) {
    if (strstr(a->abs, "/api/pgrun-held") == NULL) return 0;
    if (pagerun_holds(a->line)) return 1;
    CHECK(g_tf_late.n < TF_COLD_LATE_CAP, "the fixture holds more in-flight lines than its page can ask");
    g_tf_late.line[g_tf_late.n] = strdup(a->line);
    g_tf_late.abs[g_tf_late.n] = strdup(a->abs);
    CHECK(g_tf_late.line[g_tf_late.n] && g_tf_late.abs[g_tf_late.n], "the fixture could not hold an in-flight line");
    g_tf_late.n++;
    return 1;
}

/* The rows of the `pagerun` document (fixture/pagerun.h). */
static void probes_pagerun(const char *js, Probe *tab, int *n) {
    const char *run = strstr(js, "\"pageRun\":{"), *end = run ? strchr(run + 11, '}') : NULL, *why = NULL;
    const char *held = run ? strstr(run, "\"waits\":\"GET ") : NULL, *work = run ? strstr(run, "\"work\":") : NULL;
    int tt = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/pgrun-held\"") != NULL, "NOT REACHED: the page did not make its second request");
    fold_row(&tt, &why, run != NULL, "the result does not state where the page's own run stands");
    if (!tf_resuming()) {   /* a resume by the same build is given the held reply, and the run ends */
        fold_row(&tt, &why, run != NULL && strstr(run, "\"pageRun\":{\"paths\":1,\"served\":") == run &&
                                strstr(run, "\"left\":null,") != NULL,
                 "the result does not state one path of the page's own run");
        fold_row(&tt, &why, work != NULL && work < end && strncmp(work, "\"work\":0,", 9) != 0,
                 "the result does not state the work the page's own run reached");
        fold_row(&tt, &why, held != NULL && held < end && strstr(held, "/api/pgrun-held\"") != NULL,
                 "the result does not name the request the page's own run waits for");
    }
    const Probe rows[] = { { "page-run", tt, "/api/pgrun-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pagerun);
TF_HOST(pagerun, .docs = TF_HOST_DOCS("pagerun"), .hold = pagerun_hold, .holds = pagerun_holds);
