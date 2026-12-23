#include "test_forced_rows.h"

/* The row of the `fixedscroll` document (fixture/fixedscroll.h). */
static void probes_fixedscroll(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/fixedscroll", "v",
                                                  "start_0_20_20_760_fsI~down_700_20_20_60_fsI~more_20_275_3000~further_730_20_20_30_fsP~"
                                                  "absolute_730_-710_-710_30_fsP~top_0_20_20_760_fsI~800_400"),
             "NOT REACHED, or a fixed box, its child or its hit moved with the page");
    /* One layout of the page is under a thousand answers, and one walk of its scrolling area a thousand asks. */
    fold_row(&tt, &why, tf_result_long(js, "_layoutStackedDeferred") < 8000,
             "a scroll of the window ended the layout of a page that has a fixed box");
    fold_row(&tt, &why, tf_result_long(js, "_layoutStackedAsks") < 40000,
             "a scroll of the window measured the scrolling area again over a layout that stands");
    const Probe rows[] = { { "fixedscroll", tt, "/api/fixedscroll", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fixedscroll);
