#include "test_forced_rows.h"

/* The rows of the `gencontent` document (fixture/gencontent.h): css-pseudo-4 §4.1's ::before and ::after boxes
   and their `content` text, laid out as Chrome 159 lays them out. */
static void probes_gencontent(const char *js, Probe *tab, int *n) {
    const char *box_why = NULL, *text_why = NULL;
    int box_tt = 1, text_tt = 1;
    fold_row(&box_tt, &box_why, !!strstr(js, "\"/api/gcbox"),
             "NOT REACHED: there is no /api/gcbox record, so the page's script did not run to its readings");
    fold_row(&box_tt, &box_why, param_unforced_is(js, "/api/gcbox", "v", "GCBOXOK"),
             "a ::before or ::after box was not generated, placed or sized as Chrome 159 does (the record carries "
             "GCBOXBAD: with the readings that answered)");
    fold_row(&text_tt, &text_why, !!strstr(js, "\"/api/gctext"),
             "NOT REACHED: there is no /api/gctext record, so the page's script did not run to its readings");
    fold_row(&text_tt, &text_why, param_unforced_is(js, "/api/gctext", "v", "GCTEXTOK"),
             "a ::before or ::after box's `content` text did not measure as Chrome 159's does (the record carries "
             "GCTEXTBAD: with the readings that answered)");
    const Probe rows[] = {
        { "generated-content-box", box_tt, "/api/gcbox", SESS_EXPLORE, box_why },
        { "generated-content-text", text_tt, "/api/gctext", SESS_EXPLORE, text_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gencontent);
