#include "test_forced_rows.h"

/* The rows of the `actsdispatch` document (fixture/actsdispatch.h): a person's click on `adBtn` reaches its
   listener after the document's capture listener (the armed control), and no click reaches the requests only a
   call of one listener alone reaches. */
static void probes_actsdispatch(const char *js, Probe *tab, int *n) {
    static const char go[] = "\"kind\":\"click\",\"target\":\"#adBtn\"";
    const char *or_why = NULL, *al_why = NULL, *st_why = NULL;
    int or_tt = 1, al_tt = 1, st_tt = 1;

    fold_row(&or_tt, &or_why, sq_witness_has(js, "/api/ad/ordered", go, NULL),
             "NOT REACHED: no witness of an /api/ad/ordered record states a click on #adBtn");
    fold_row(&al_tt, &al_why, !strstr(js, "\"/api/ad/alone\""),
             "an /api/ad/alone record: #adBtn's listener ran without the document's capture listener before it, so "
             "the act called one listener instead of dispatching the click along its path (DOM §2.9)");
    fold_row(&st_tt, &st_why, !strstr(js, "\"/api/ad/stopped\""),
             "an /api/ad/stopped record: #adStop's listener ran although the capture listener stops the click's "
             "propagation, so the act called one listener instead of dispatching the click (DOM §2.9)");
    const Probe rows[] = {
        { "acts-dispatch-ordered", or_tt, "function adClick", SESS_EXPLORE, or_why },
        { "acts-dispatch-alone", al_tt, "function adClick", SESS_EXPLORE, al_why },
        { "acts-dispatch-stopped", st_tt, "function adStopped", SESS_EXPLORE, st_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actsdispatch);
