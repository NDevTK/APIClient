#include "test_forced_rows.h"

/* The rows of the `personresize` document (fixture/personresize.h): the relayed resize reached the forking session
   as the person's act, so the resize event it leads to fetches undriven with the second reading's width. */
static void probes_personresize(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/prz-resized", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_prz_relayed, "the person's resize was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0, "NOT REACHED: there is no /api/prz-resized record, so no resize event reached the "
                                  "listener");
    fold_row(&tt, &why, page,
             "every /api/prz-resized record reads driven, so only the tool's listener act called the listener: the "
             "relayed resize was never performed by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/prz-resized", "w", "777"),
             "no /api/prz-resized record carries w=777, the width of the reading the relayed resize shows");
    fold_row(&tt, &why, param_value_is(js, "/api/prz-loaded", "m", "false") &&
                            param_value_is(js, "/api/prz-resized", "m", "true"),
             "`(max-width: 800px)` did not answer false at the first reading and true at the second: one identity "
             "named both, or the query read no display reading");
    const Probe rows[] = {
        { "prz-person-resize", tt, "/api/prz-resized", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personresize);
