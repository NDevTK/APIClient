#include "test_forced_rows.h"

/* The rows of the `innertext` document (fixture/innertext.h). Chrome for Testing 159.0.8154.112 sends every known
   value here, with the two arms of the fork under the two fragments that take them. */
static void probes_innertext(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "inner-text-getter", "/api/itA",
          "one%0A%0Atwo%20three%0A%0Aa%09b%0Ac%09d%0Ap%20%20q%0Ar%0As%20t%0Au",
          "HTML §3.2.7: innerText over paragraphs, a table, hidden elements, a `pre` and a `select`" },
        { "inner-text-generated", "/api/itB", "before%20after",
          "HTML §3.2.7: innerText after a ::before box whose content ends in a space" },
        { "inner-text-not-rendered", "/api/itC", "raw%20%20text",
          "HTML §3.2.7 step 1: innerText of a `display: none` element is not its descendant text content" },
        { "inner-text-setter", "/api/itD", "1%3Cbr%3E2%3Cbr%3E%3Cbr%3E3",
          "HTML §3.2.7: the rendered text fragment's `br` elements" },
        { "outer-text-setter", "/api/itF", "1l-n",
          "HTML §3.2.7: outerText's fragment was not merged with the texts beside it" },
        { "inner-text-fork-long", "/api/itG/4", "long",
          "the fork's first arm read an innerText it did not set" },
        { "inner-text-fork-short", "/api/itG/5", "short",
          "the fork's second arm read an innerText it did not set" },
    };
    Probe rows[COUNTOF(R) + 1];
    const char *why = NULL;
    int tt = 1;
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;
        char quoted[64];

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row of the fork is an arm's own. */
        fold_row(&t, &w, strstr(R[i].addr, "/api/itG/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        /* The key is a literal of the document, which computes the last segment of the fork's two addresses. */
        rows[i] = (Probe){ R[i].row, t, strncmp(R[i].addr, "/api/itG/", 9) ? R[i].addr : "/api/itG/",
                           SESS_EXPLORE, w };
    }
    fold_row(&tt, &why, !!strstr(js, "/api/itH/{location.hash}"),
             "an unknown assigned as innerText was read back without its provenance");
    rows[COUNTOF(R)] = (Probe){ "inner-text-unknown", tt, "/api/itH/", SESS_EXPLORE, why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_innertext);
