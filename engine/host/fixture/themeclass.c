#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `themeclass` document (fixture/themeclass.h). Its worlds are the two answers of the stored string and what
   the drives make of its one function; a world for each class rule would be forty more at the least. */
static void probes_themeclass(const char *js, Probe *tab, int *n) {
    const long flows = tf_result_long(js, "_flows");
    const char *why = NULL, *fwhy = NULL;
    int tt = 1, ft = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/thc-none\"") != NULL, "NOT REACHED: the page's own run made no request");
    fold_row(&tt, &why, strstr(js, "\"/api/thc-stored\"") != NULL,
             "the world in which the theme is stored did not get past its frames");
    fold_row(&ft, &fwhy, flows > 0 && flows < 30,
             "the page made a world for each class a rule names, though no code of it read a style");
    const Probe rows[] = { { "theme-worlds", tt, "/api/thc-", SESS_EXPLORE, why },
                           { "theme-asks-nothing", ft, "tc-theme", SESS_EXPLORE, fwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

/* The rows of the `themeread` document. */
static void probes_themeread(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/thr-none\"") != NULL, "NOT REACHED: the page's own run made no request");
    fold_row(&tt, &why, strstr(js, "\"/api/thr-other\"") != NULL,
             "no world stores a theme the rule does not name, where the read finds another colour");
    fold_row(&tt, &why, strstr(js, "\"/api/thr-dark\"") != NULL,
             "no world stores the theme the rule names, whose colour the page's code reads");
    const Probe rows[] = { { "theme-read-asks", tt, "/api/thr-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_themeclass);
TF_ROWS(probes_themeread);
