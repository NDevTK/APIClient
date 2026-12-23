#include "test_forced_rows.h"

/* The rows of the `svgtext` document (fixture/svgtext.h), one a statement of the page's. */
static void probes_svgtext(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "plain", "10-34%7C31-55" },
        { "middle", "88-112%7C31-55" },
        { "end", "76-100%7C31-55" },
        { "origin", "20-44%7C31-55" },
        { "list", "10-22%2C40-52%2C80-104%7C31-65" },
        { "shift", "11-23%2C102-114%2C117-129%7C31-65" },
        { "percent", "120-132%7C31-55" },
        { "error", "5-29%7C31-55" },
        { "tspan", "10-22%2C27-52%7C31-65" },
        { "nearest", "10-22%2C70-82%2C100-112%2C150-162%7C31-55" },
        { "chunks", "36-60%2C138-162%7C31-55" },
        { "turn", "45-69%7C50-62" },
        { "turns", "20-32%2C55-79%2C97-122%2C137-162%7C31-62" },
        { "space", "10-22%2C34-47%2C58-71%7C31-55" },
        { "kept", "22-34%2C58-71%7C31-55" },
        { "break", "10-22%2C34-47%7C31-55" },
        { "db-auto", "10-22%7C31-55" },
        { "db-middle", "10-22%7C36-60" },
        { "db-central", "10-22%7C38-62" },
        { "db-hanging", "10-22%7C46-70" },
        { "db-mathematical", "10-22%7C41-65" },
        { "db-ideographic", "10-22%7C26-50" },
        { "db-text-before-edge", "10-22%7C50-74" },
        { "db-text-after-edge", "10-22%7C26-50" },
        { "ab", "10-34%7C31-70" },
        { "ab-tspan", "10-28%7C38-62" },
        { "sub", "10-47%7C31-67" },
        { "super", "10-34%7C19-62" },
        { "spacing", "10-22%2C44-57%7C31-55" },
        { "size", "10-34%7C22-57" },
        { "scale", "10-59%7C12-60" },
        { "hidden", "10-22%2C34-47%7C31-55" },
        { "rtl", "76-100%7C31-55" },
        { "rtl-end", "100-124%7C31-55" },
        { "stroke", "28-44%7C29-57" },
        { "use", "40-52%2C55-67%7C41-65" },
        { "move", "40-65%7C73-100" },
        { "fade", "10-23%2C46-70%7C31-55" },
        { "a", "10-22%7C31-55" },
        { "display", "%7C" },
        { "grey", "%7C" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "svgtext-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/svgtext/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/svgtext/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgtext);
