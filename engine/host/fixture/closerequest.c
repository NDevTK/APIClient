#include "test_forced_rows.h"

/* The rows of the `closerequest` document (fixture/closerequest.h): the witness exists, and no sighting of it
   reads as the page's own act. A modelled close request is this tool's act, so every record of the witness is
   driven, which is what the trusted zone's `actor` row reads as `tool`. */
static void probes_closerequest(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/cr-closed", rec, (int)COUNTOF(rec)), page = 0, tool = 0;

    for (int i = 0; i < nrec; i++) {
        size_t gn;
        const char *g = emitted_rec_grade(&rec[i], &gn);
        int derived = gn == 7 && !memcmp(g, "derived", 7), forced = gn == 6 && !memcmp(g, "forced", 6);

        page |= (derived || forced) && !emitted_rec_driven(&rec[i]);
        tool |= derived && emitted_rec_driven(&rec[i]);
    }
    const char *cc_why = NULL; int cc_tt = 1;
    fold_row(&cc_tt, &cc_why, nrec > 0,
             "NOT REACHED: there is no /api/cr-closed record, so no modelled close request closed the dialog");
    const char *ct_why = NULL; int ct_tt = 1;
    fold_row(&ct_tt, &ct_why, nrec > 0, "NOT REACHED: there is no /api/cr-closed record to grade");
    fold_row(&ct_tt, &ct_why, !page,
             "a record of the close request's request reads driven:false, so the trusted zone would fire it as the "
             "page's own act although this tool sent the Escape");
    fold_row(&ct_tt, &ct_why, tool,
             "no record of the close request's request reads derived and driven — the close request is graded as "
             "neither the tool's act nor an unforced path");
    const Probe rows[] = {
        { "cr-closed", cc_tt, "/api/cr-closed", SESS_EXPLORE, cc_why },
        { "cr-actor-tool", ct_tt, "function crOnClose", SESS_EXPLORE, ct_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_closerequest);
