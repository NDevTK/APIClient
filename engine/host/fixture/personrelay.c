#include "test_forced_rows.h"

/* The rows of the `personrelay` document (fixture/personrelay.h): the relayed click reached the forking session as
   the person's act, so a record of its request reads undriven and carries the recorded point. */
static void probes_personrelay(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/pr-clicked", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_pr_relayed, "the person's click was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0, "NOT REACHED: there is no /api/pr-clicked record, so no click reached the button");
    fold_row(&tt, &why, page,
             "every /api/pr-clicked record reads driven, so only the tool's listener act clicked: the relayed "
             "person's click was never performed by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/pr-clicked", "x", "7"),
             "no /api/pr-clicked record carries x=7, the relayed click's clientX");
    const Probe rows[] = {
        { "pr-person-click", tt, "/api/pr-clicked", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personrelay);
