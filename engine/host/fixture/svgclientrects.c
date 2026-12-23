#include "test_forced_rows.h"

/* The rows of the `svgclientrects` document (fixture/svgclientrects.h), one a statement of the page's. */
static void probes_svgclientrects(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "rect", "10%2C20%2C30%2C40" },
        { "stroke", "10%2C20%2C30%2C40" },
        { "circle", "30%2C20%2C40%2C40%2030%2C30%2C40%2C20" },
        { "line", "10%2C20%2C50%2C5%201%2C2%2C29%2C48%201%2C2%2C29%2C48" },
        { "path", "10%2C1.6%2C70%2C40.8%2010%2C10%2C44%2C40%200%2C0%2C0%2C0%207%2C8%2C0%2C0" },
        { "zero", "10%2C20%2C0%2C40%2010%2C20%2C0%2C0%205%2C6%2C0%2C0%201%2C2%2C8%2C8" },
        { "turn", "0.3%2C15.3%2C49.5%2C49.5%2034.6%2C10%2C89.1%2C20" },
        { "css", "20%2C35%2C40%2C30" },
        { "group", "5%2C6%2C21.2%2C28.3%205%2C6%2C10%2C10%2012.1%2C20.1%2C14.1%2C14.1" },
        { "groupskip", "10%2C10%2C9%2C9" },
        { "groupempty", "0%2C0%2C0%2C0%209%2C8%2C0%2C0%206%2C6%2C6%2C6%206%2C6%2C6%2C6" },
        { "viewbox", "70%2C40%2C60%2C80%2060%2C10%2C50%2C50" },
        { "slice", "20%2C60%2C120%2C160" },
        { "none", "20%2C30%2C120%2C80" },
        { "nested", "40%2C15%2C150%2C20%2040%2C15%2C150%2C20%205%2C4%2C30%2C4%205%2C4%2C30%2C4%2012%2C8%2C0%2C0%209%2"
          "C0%2C3%2C3" },
        { "use", "0%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%2021%2C30%2C10%2C8%2020%2C30%2C20%2C20%200%2C0%2C0%2"
          "C0" },
        { "usegroup", "42%2C60%2C20%2C16%2042%2C60%2C20%2C16" },
        { "hidden", "0%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C"
          "0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C"
          "0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230" },
        { "clip", "0%2C0%2C90%2C50%200%2C0%2C90%2C50" },
        { "text", "10%2C31%2C83.7%2C29%2070%2C36%2C23.7%2C24%2091%2C21%2C18%2C11%200%2C0%2C0%2C0" },
        { "textg", "20%2C23%2C59.9%2C46" },
        { "image", "10%2C20%2C30%2C40%2010%2C20%2C30%2C40" },
        { "foreign", "10%2C20%2C30%2C40%2010%2C20%2C30%2C40" },
        { "switch", "0%2C0%2C20%2C20%200%2C0%2C0%2C0%20%230%200%2C0%2C20%2C20%200%2C0%2C0%2C0%20%230" },
        { "unknown", "0%2C0%2C0%2C0%20%230%200%2C0%2C0%2C0%20%230" },
        { "padded", "22%2C30%2C30%2C40" },
        { "outer", "40%2C10%2C40%2C30" },
        { "outerturn", "110%2C20%2C30%2C40" },
        { "scrolled", "10%2C20%2C30%2C40" },
        { "zoomed", "20%2C40%2C60%2C80%20-10%2C-10%2C20%2C20" },
        { "zoomview", "140%2C80%2C120%2C160" },
        { "none1", "10%2C20%2C30%2C40%200%2C0%2C0%2C0" },
        { "hiddenroot", "0%2C0%2C0%2C0%20%230" },
        { "off", "0%2C0%2C0%2C0%20%230" },
        { "html", "0%2C0%2C60%2C60" },
        { "new", "0%2C0%2C0%2C0%20%230" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "svgclientrects-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/svgb/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not where Chrome shows it: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/svgb/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgclientrects);
