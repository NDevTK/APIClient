#include "test_forced_rows.h"

/* The rows of the `phrasingbreak` document (fixture/phrasingbreak.h): a rectangle as WxH@X_Y in the viewport, or a
   member's value; Chrome 159.0.8154.112 gives every value they expect. */
static void probes_phrasingbreak(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "0x0@40_5", "a br's rectangle is not at its line's end, or its own box properties reached it" },
        { "a2", "40x10@0_10", "a br's own line-height or font raised its line" },
        { "w", "0x0@0_0", "a wbr's bounding rectangle is not the empty one" },
        { "W", "100x10@0_20", "a wbr broke a line that fits" },
        { "N", "60x20@0_30", "a wbr does not wrap under white-space: nowrap" },
        { "M", "40x20@0_50", "a wbr is no opportunity in a min-content size" },
        { "X", "80x10@0_70", "a wbr is taken in a max-content size" },
        { "L", "200x20@0_90", "a wbr alone makes no line" },
        { "r", "0x0@160_155", "a br in a right-to-left line is not at its left end" },
        { "ca", "1", "a br reports other than one rectangle" },
        { "cw", "0", "a wbr reports a rectangle" },
        { "oa", "0_0_0_0", "a br's offset members are not zero" },
        { "sh", "30", "a scroller holding a br and two wbrs has another scrollHeight" },
        { "b", "true", "a br is not as tall as its parent's text, at its end" },
    };
    const char *why = NULL; int ok = !!strstr(js, "\"/api/phrasingbreak\"");
    unsigned i;

    fold_row(&ok, &why, ok,
             "NOT REACHED: there is no /api/phrasingbreak record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ok, &why, param_value_is(js, "/api/phrasingbreak", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "phrasing-break", ok, "/api/phrasingbreak", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_phrasingbreak);
