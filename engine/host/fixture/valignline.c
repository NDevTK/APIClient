#include "test_forced_rows.h"

/* The rows of the `valignline` document (fixture/valignline.h): a line's height, or a box's border box height and
   offset from its reference box, H_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_valignline(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "d1", "40", "css-inline-3 §4.2.3: a taller `top` span did not grow the line under" },
        { "a1", "36_2", "css-inline-3 §4.2.3: a taller `top` span is not at the line's top" },
        { "d2", "40", "css-inline-3 §4.2.3: a taller `bottom` span did not grow the line over" },
        { "a2", "36_2", "css-inline-3 §4.2.3: a taller `bottom` span is not at the line's bottom" },
        { "d3", "60", "CSS 2.2 §10.8: a `bottom` then a `top` inline-block did not minimize the line" },
        { "a3", "30_30", "css-inline-3 §4.2.3: a `bottom` inline-block before a taller `top` one is not at the bottom" },
        { "b3", "60_0", "css-inline-3 §4.2.3: a `top` inline-block after a `bottom` one is not at the top" },
        { "d4", "60", "CSS 2.2 §10.8: a `top` then a `bottom` inline-block did not minimize the line" },
        { "a4", "60_0", "css-inline-3 §4.2.3: a `top` inline-block before a `bottom` one is not at the top" },
        { "b4", "30_30", "css-inline-3 §4.2.3: a `bottom` inline-block after a taller `top` one is not at the bottom" },
        { "d5", "55", "css-inline-3 §4.2.3: a `top` span's aligned subtree did not include its inline-block" },
        { "a5", "17_36", "css-inline-3 §4.2.3: a `top` span holding a taller inline-block is misplaced" },
        { "d6", "60", "Chrome: a `top` child did not grow its `bottom` parent's subtree" },
        { "a6", "17_1", "Chrome: a `bottom` span holding a taller `top` child is misplaced" },
        { "b6", "36_12", "Chrome: a `top` child is not at its `bottom` parent's top" },
        { "d7", "50", "Chrome: a `bottom` inline-block did not grow its `top` parent's subtree" },
        { "a7", "17_31", "Chrome: a `top` span holding a `bottom` inline-block is misplaced" },
        { "b7", "50_0", "Chrome: a `bottom` inline-block is not at its `top` parent's bottom" },
        { "d8", "50", "CSS 2.2 §10.8: a `top` and a `bottom` span did not minimize the line" },
        { "a8", "17_6", "css-inline-3 §4.2.3: a `top` span beside a taller `bottom` one is misplaced" },
        { "b8", "17_16", "css-inline-3 §4.2.3: a `bottom` span beside a `top` one is misplaced" },
        { "d9", "50", "css-inline-3 §4.2.3: a `top` child of a `middle` span did not align against the line" },
        { "d10", "95", "css-inline-3 §4.2.3: a `top` span's subtree is not measured per line" },
        { "a10", "92_1", "css-inline-3 §4.2.3: a `top` span on three lines is misplaced" },
        { "d11", "40", "css-inline-3 §4.2.3: a `top` inline-block in a raised span did not grow the line" },
        { "a11", "17_1", "css-inline-3 §4.2.3: a 5px raised span holding a `top` inline-block is misplaced" },
        { "b11", "40_-5", "Chrome: a `top` inline-block is not moved by the raised span enclosing it" },
    };
    const char *vl_why = NULL; int vl_tt = !!strstr(js, "\"/api/valignline\"");
    unsigned i;

    fold_row(&vl_tt, &vl_why, vl_tt,
             "NOT REACHED: there is no /api/valignline record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&vl_tt, &vl_why, param_value_is(js, "/api/valignline", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "vertical-align-line-relative", vl_tt, "/api/valignline", SESS_EXPLORE, vl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_valignline);
