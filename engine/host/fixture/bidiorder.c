#include "test_forced_rows.h"

/* The rows of the `bidiorder` document (fixture/bidiorder.h): each span's and letter's left edge and width
   against Chrome for Testing 155.0.8059.84's over the same face file (the document's header). */
static void probes_bidiorder(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *chrome, *what; } W[] = {
        { "a1x", "47.90625", "a left-to-right line's first Hebrew span, placed after the second" },
        { "a1w", "62.34375", "that span's width" },
        { "a2x", "0", "the second Hebrew span, at the line's left" },
        { "a2w", "47.90625", "that span's width" },
        { "a3x", "110.25", "the Latin span after them" },
        { "a3w", "59.1875", "that span's width" },
        { "b1x", "878.375", "a right-to-left line's first Latin span, after the Hebrew" },
        { "b1w", "62.390625", "that span's width" },
        { "b2x", "940.765625", "its second Latin span, at the line's right" },
        { "b2w", "59.234375", "that span's width" },
        { "b3x", "816.03125", "its Hebrew span, left of the Latin" },
        { "b3w", "62.34375", "that span's width" },
        { "r0x", "76.8125", "the first Hebrew letter, at its span's right" },
        { "r0w", "33.4375", "that letter's width" },
        { "r1x", "47.90625", "the second Hebrew letter, at its span's left" },
        { "r1w", "28.90625", "that letter's width" },
    };
    static char why[sizeof W / sizeof W[0]][200], name[sizeof W / sizeof W[0]][24];
    Probe rows[sizeof W / sizeof W[0]];
    size_t i;
    bool reached = !!strstr(js, "\"/api/bidiorder\"");

    for (i = 0; i < COUNTOF(W); i++) {
        int ok = reached && param_value_is(js, "/api/bidiorder", W[i].param, W[i].chrome);

        snprintf(why[i], sizeof why[i], reached ? "%s is not Chrome 155's %s" : "NOT REACHED: no /api/bidiorder "
                 "record, so the document aborted before its fetch (%s, Chrome %s)", W[i].what, W[i].chrome);
        snprintf(name[i], sizeof name[i], "bidi-order-%s", W[i].param);
        rows[i] = (Probe){ name[i], ok, "/api/bidiorder", SESS_EXPLORE, ok ? NULL : why[i] };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bidiorder);
