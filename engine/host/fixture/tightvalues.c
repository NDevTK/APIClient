#include "test_forced_rows.h"

/* The rows of the `tightvalues` document (fixture/tightvalues.h), one a statement of the page's. */
static void probes_tightvalues(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "transform%20ok" },
        { "1", "filter%20ok" },
        { "2", "backdrop-filter%20ok" },
        { "3", "background%20ok" },
        { "4", "background%20ok" },
        { "5", "background%20ok" },
        { "6", "background-position%20ok" },
        { "7", "background-size%20ok" },
        { "8", "background-image%20ok" },
        { "9", "background-image%20ok" },
        { "10", "background-image%20ok" },
        { "11", "background-image%20ok" },
        { "12", "box-shadow%20ok" },
        { "13", "box-shadow%20ok" },
        { "14", "box-shadow%20ok" },
        { "15", "text-shadow%20ok" },
        { "16", "border%20ok" },
        { "17", "border-top%20ok" },
        { "18", "outline%20ok" },
        { "19", "margin%20ok" },
        { "20", "padding%20ok" },
        { "21", "border-radius%20ok" },
        { "22", "border-top-left-radius%20ok" },
        { "23", "border-radius%20ok" },
        { "24", "border%20ok" },
        { "25", "border%20ok" },
        { "26", "font%20ok" },
        { "27", "font%20ok" },
        { "28", "transition%20ok" },
        { "29", "transition%20ok" },
        { "30", "animation%20ok" },
        { "31", "animation%20ok" },
        { "32", "clip-path%20ok" },
        { "33", "clip-path%20ok" },
        { "34", "clip-path%20ok" },
        { "35", "flex%20ok" },
        { "36", "transform-origin%20ok" },
        { "37", "perspective-origin%20ok" },
        { "38", "grid-template-areas%20ok" },
        { "39", "grid-template-rows%20ok" },
        { "40", "grid-auto-rows%20ok" },
        { "41", "gap%20ok" },
        { "42", "quotes%20ok" },
        { "43", "list-style%20ok" },
        { "44", "cursor%20ok" },
        { "45", "translate%20ok" },
        { "46", "aspect-ratio%20ok" },
        { "47", "mask-image%20ok" },
        { "48", "mask%20ok" },
        { "49", "border-spacing%20ok" },
        { "50", "columns%20ok" },
        { "51", "text-decoration%20ok" },
        { "52", "text-indent%20ok" },
        { "53", "font-variation-settings%20ok" },
        { "54", "font-feature-settings%20ok" },
        { "55", "will-change%20ok" },
        { "56", "stroke-dasharray%20ok" },
        { "57", "color%20ok" },
        { "58", "counter-reset%20ok" },
        { "59", "inset%20ok" },
        { "60", "fill%20ok" },
        { "61", "animation-name%20ok" },
        { "62", "grid-area%20ok" },
        { "63", "clip%20ok" },
        { "64", "font-family%20ok" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "tightvalues-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/tgv/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a list written without its optional spaces resolves otherwise");
        rows[i] = (Probe){ name[i], t, "/api/tgv/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tightvalues);
