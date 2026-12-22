#include "test_forced_rows.h"

/* The rows of the `childsize` document (fixture/childsize.h). */
static void probes_childsize(const char *js, Probe *tab, int *n) {
    const char *f_why = NULL, *a_why = NULL;
    int f_tt = 1, a_tt = 1;

    fold_row(&f_tt, &f_why, param_unforced_is(js, "/api/childsize", "v",
                 "200x100_200x100_200x100_0x0_200x100_200x100_0x0_200x100_201x50_200x100_0x0_200x100"),
             "a frame's viewport is not its container's content box as Chrome sizes it");
    fold_row(&a_tt, &a_why, param_unforced_is(js, "/api/childsize-after", "v",
                 "77x100_200x100_200x100_0x0_200x100_200x100_0x0_200x100_201x50_200x100_0x0_200x100"),
             "a narrowed frame, or one no longer rendered, does not have the size Chrome leaves it");
    const Probe rows[] = {
        { "child-size", f_tt, "/api/childsize", SESS_EXPLORE, f_why },
        { "child-size-after", a_tt, "/api/childsize-after", SESS_EXPLORE, a_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_childsize);
