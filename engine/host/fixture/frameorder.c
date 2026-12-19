#include "test_forced_rows.h"

/* The rows of the `frameorder` document (fixture/frameorder.h): the framed Document's first script ran before the
   parser inserted the elements after it, and its last script after. */
static void probes_frameorder(const char *js, Probe *tab, int *n) {
    const char *e_why = NULL, *l_why = NULL, *f_why = NULL, *t_why = NULL, *g_why = NULL;
    int e_tt = 1, l_tt = 1, f_tt = 1, t_tt = 1, g_tt = 1;
    fold_row(&e_tt, &e_why, !!strstr(js, "/api/fo-early-later-"),
             "NOT REACHED: there is no /api/fo-early-later- record, so the framed Document's first script never ran");
    fold_row(&l_tt, &l_why, !!strstr(js, "/api/fo-early-later-false\""),
             "the framed Document's first script saw the element written after it — its scripts ran over the "
             "finished tree rather than where the parser stood");
    fold_row(&f_tt, &f_why, !!strstr(js, "/api/fo-early-fr-0\""),
             "the framed Document's first script counted the `<iframe>` written after it");
    fold_row(&t_tt, &t_why, !!strstr(js, "/api/fo-late-later-true\""),
             "the framed Document's last script did not see the element written before it");
    fold_row(&g_tt, &g_why, !!strstr(js, "/api/fo-late-fr-1\""),
             "the framed Document's last script did not count the `<iframe>` written before it");
    const Probe rows[] = {
        { "fo-early-ran", e_tt, "foEarly", SESS_EXPLORE, e_why },
        { "fo-early-later", l_tt, "foEarly", SESS_EXPLORE, l_why, .gate = "fo-early-ran" },
        { "fo-early-fr", f_tt, "foEarly", SESS_EXPLORE, f_why, .gate = "fo-early-ran" },
        { "fo-late-later", t_tt, "foEarly", SESS_EXPLORE, t_why },
        { "fo-late-fr", g_tt, "foEarly", SESS_EXPLORE, g_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_frameorder);
