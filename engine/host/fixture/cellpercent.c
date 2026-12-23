#include "test_forced_rows.h"

/* The rows of the `cellpercent` document (fixture/cellpercent.h), one a statement of the page's. */
static void probes_cellpercent(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "px", "0%2B50%200%2B50%200%2B50%2012.5%2B25" },
        { "px-stretched", "0%2B100%200%2B100%200%2B100%2025%2B50%200%2B100%200%2B100" },
        { "px-over", "0%2B50%200%2B50%200%2B50%200%2B25%2025%2B40" },
        { "auto-td-tab200", "0%2B200%200%2B200%200%2B200%2050%2B100" },
        { "auto-td-tab200-tall-child", "0%2B300%200%2B300%200%2B300%200%2B300%200%2B300" },
        { "tr-px", "0%2B60%200%2B60%200%2B60%2025%2B10" },
        { "pct-tab200", "0%2B200%200%2B100%200%2B100%2025%2B50%20100%2B100%20100%2B100" },
        { "pct-auto", "0%2B10%200%2B10%200%2B10%200%2B10" },
        { "pct-auto-stretched", "0%2B80%200%2B80%200%2B80%2035%2B10%200%2B80" },
        { "pct-tab-min", "0%2B200%200%2B100%200%2B100%2045%2B10%20100%2B100%20100%2B100" },
        { "auto-tab-min", "0%2B200%200%2B200%200%2B200%2095%2B10" },
        { "pct-over", "0%2B200%200%2B50%200%2B50%200%2B10%2010%2B40%2050%2B150%2050%2B150" },
        { "px-padded", "0%2B60%200%2B60%200%2B60%2017.5%2B25" },
        { "px-borderbox", "0%2B50%200%2B50%200%2B50%2015%2B20" },
        { "scroller", "0%2B50%200%2B50%200%2B50%200%2B50%200%2B90" },
        { "scroller-auto", "0%2B100%200%2B100%200%2B100%200%2B100%200%2B190" },
        { "nested", "0%2B200%200%2B200%200%2B200%200%2B200%200%2B100" },
        { "img", "0%2B200%200%2B200%200%2B200%2049%2B100" },
        { "tab-in-td", "0%2B200%200%2B200%200%2B200%2050%2B100%2050%2B100%2050%2B100" },
        { "tab-pct-of-auto", "0%2B10%200%2B10%200%2B10%200%2B10%200%2B10" },
        { "rowspan", "0%2B200%200%2B100%200%2B200%2050%2B100%200%2B100%20100%2B100%20100%2B100" },
        { "min-pct-in-td", "0%2B200%200%2B200%200%2B200%2050%2B100" },
        { "anon-cell", "0%2B200%200%2B200%200%2B100" },
        { "pct-cell-css", "0%2B100%200%2B100%200%2B100" },
        { "scr-auto-auto", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "scr-tr-px", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "scr-hidden-px", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "scr-nested-px", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "scr-minh-px", "0%2B70%200%2B70%200%2B70%200%2B70%200%2B90" },
        { "scr-pad-px", "0%2B32%200%2B32%200%2B32%200%2B64%2016%2B90" },
        { "scr-calc-px", "0%2B50%200%2B50%200%2B50%2011%2B28%2011%2B90" },
        { "scr-autoheight", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "canvas-px", "0%2B50%200%2B50%200%2B50%200%2B50" },
        { "canvas-px-inline", "0%2B52%200%2B52%200%2B52%200%2B50" },
        { "canvas-auto", "0%2B90%200%2B90%200%2B90%200%2B90" },
        { "canvas-tab", "0%2B90%200%2B90%200%2B90%200%2B90" },
        { "canvas-maxh", "0%2B90%200%2B90%200%2B90%200%2B90" },
        { "table-in-px", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "flex-in-px", "0%2B90%200%2B90%200%2B90%200%2B90%200%2B90" },
        { "grid-auto-in-tab", "0%2B200%200%2B200%200%2B200%200%2B200%2095%2B10" },
        { "inline-block", "0%2B200%200%2B200%200%2B200%2050%2B100" },
        { "textarea", "0%2B100%200%2B100%200%2B100%200%2B100" },
        { "two-cells", "0%2B120%200%2B120%200%2B120%200%2B120%200%2B120%200%2B120" },
        { "maxh-child", "0%2B100%200%2B100%200%2B100%2025%2B50%2025%2B80" },
        { "div-tab-flex", "0%2B100%200%2B100%200%2B100%200%2B100%2045%2B10" },
        { "collapse", "0%2B100%201%2B98%201%2B98%202%2B96" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cellpercent-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cellpct/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/cellpct/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cellpercent);
