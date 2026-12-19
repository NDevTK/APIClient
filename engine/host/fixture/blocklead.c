#include "test_forced_rows.h"

/* The rows of the `blocklead` document (fixture/blocklead.h): the stack walk's style ask over a child sequence
   led by a block-level box, under getBoundingClientRect's resting drive. */
static void probes_blocklead(const char *js, Probe *tab, int *n) {
    const char *bl_why = NULL; int bl_tt = 1;
    fold_row(&bl_tt, &bl_why, !!strstr(js, "\"/api/blocklead\""),
             "NOT REACHED: no /api/blocklead record, so the document aborted before its fetch");
    fold_row(&bl_tt, &bl_why, param_value_is(js, "/api/blocklead", "x", "20") &&
                              param_value_is(js, "/api/blocklead", "y", "37") &&
                              param_value_is(js, "/api/blocklead", "h", "37"),
             "CSS 2.2 §9.2.1.1: the last empty inline box after the block is not the point (20, 37) on the 30px "
             "image's baseline, in a 37px container");
    const Probe rows[] = {
        { "block-lead", bl_tt, "/api/blocklead", SESS_EXPLORE, bl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_blocklead);
