#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"

static char *g_pagerun_line;   /* the line left unanswered: owned, kept for the process */

static int pagerun_hold(const TfAsk *a) {
    if (strstr(a->abs, "/api/pgrun-held") == NULL) return 0;
    if (!g_pagerun_line) g_pagerun_line = strdup(a->line);
    CHECK(g_pagerun_line != NULL, "the fixture could not keep the line it leaves unanswered");
    return 1;
}

static int pagerun_holds(const char *line) { return g_pagerun_line != NULL && tf_line_same_request(line, g_pagerun_line); }

/* The rows of the `pagerun` document (fixture/pagerun.h). */
static void probes_pagerun(const char *js, Probe *tab, int *n) {
    const char *run = strstr(js, "\"pageRun\":{\"paths\":1,\"served\":"), *why = NULL;
    const char *end = run ? strchr(run + 11, '}') : NULL;
    const char *held = run ? strstr(run, "\"waits\":\"GET ") : NULL, *work = run ? strstr(run, "\"work\":") : NULL;
    int tt = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/pgrun-held\"") != NULL, "NOT REACHED: the page did not make its second request");
    fold_row(&tt, &why, run != NULL && strstr(run, "\"left\":null,") != NULL,
             "the result does not state one path of the page's own run");
    fold_row(&tt, &why, work != NULL && work < end && strncmp(work, "\"work\":0,", 9) != 0,
             "the result does not state the work the page's own run reached");
    fold_row(&tt, &why, held != NULL && held < end && strstr(held, "/api/pgrun-held\"") != NULL,
             "the result does not name the request the page's own run waits for");
    const Probe rows[] = { { "page-run", tt, "/api/pgrun-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pagerun);
TF_HOST(pagerun, .docs = TF_HOST_DOCS("pagerun"), .hold = pagerun_hold, .holds = pagerun_holds);
