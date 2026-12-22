#include "test_forced_rows.h"

/* The rows of the `texttransform` document (fixture/texttransform.h): each group states how many values agreed with
   Chrome for Testing 159.0.8154.112, and the two arms of the fork the text and the width each measured. */
static void probes_texttransform(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "text-transform", "/api/tt/transform", "OK15", "css-text-4 §2.1's text-transform in innerText and layout" },
        { "text-spacing", "/api/tt/spacing", "OK51", "css-text-4 §8.1's and §8.2's spacing in a text's width" },
        { "text-spacing-values", "/api/tt/value", "OK12", "the specified and computed values of the three properties" },
        { "text-spacing-controls", "/api/tt/inherit", "OK3", "the form controls' resets of the three properties" },
        { "text-transform-range", "/api/tt/range", "OK5", "the rectangle of a mapped character's source" },
        { "text-transform-lines", "/api/tt/lines", "OK4", "a transformed or spaced text's line breaks" },
        { "text-transform-fork", "/api/ttFork/STRASSE%20X", "10.671875", "the fork's first arm: the upper case" },
        { "letter-spacing-fork", "/api/ttFork/stra%C3%9Fe%20x", "12.90625", "the fork's second arm: the tracking" },
    };
    Probe rows[COUNTOF(R) + 1];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row of the fork is an arm's own. */
        fold_row(&t, &w, strstr(R[i].addr, "/api/ttFork/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        if (i < 6) fold_row(&t, &w, !strstr(js, "\"BAD:"), "a group disagreed with Chrome in some world; its `BAD:` value names where");
        rows[i] = (Probe){ R[i].row, t, i < 6 ? "/api/tt/" : "/api/ttFork/", SESS_EXPLORE, w };
    }
    rows[COUNTOF(R)] = (Probe){ "text-transform-unknown", !!strstr(js, "\"/api/ttUnknown/yes\""), "/api/ttUnknown/yes",
                                SESS_EXPLORE, "a test over an unknown's transformed innerText did not fork" };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_texttransform);
