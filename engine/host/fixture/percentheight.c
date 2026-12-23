#include "test_forced_rows.h"

/* The rows of the `percentheight` document (fixture/percentheight.h), one a statement of the page's. */
static void probes_percentheight(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a1", "div0%2C300%2C40%20div0%2C20%2C40%20i0%2C20%2C40%20div0%2C8%2C40" },
        { "a2", "div0%2C300%2C60%20div0%2C20%2C60%20i0%2C20%2C60%20div0%2C0%2C60%20b0%2C0%2C30" },
        { "a3", "div0%2C300%2C60%20div0%2C300%2C20%20div20%2C300%2C40%20i20%2C20%2C40" },
        { "a4", "div0%2C300%2C40%20div0%2C300%2C20%20div20%2C300%2C20%20i20%2C20%2C20" },
        { "a5", "div0%2C300%2C60%20div0%2C300%2C20%20div20%2C300%2C40%20i20%2C20%2C20" },
        { "a6", "div0%2C300%2C80%20div0%2C300%2C20%20div20%2C300%2C60%20div20%2C300%2C60%20i20%2C20%2C60" },
        { "a7", "div0%2C300%2C80%20div0%2C300%2C20%20div20%2C300%2C60%20div20%2C20%2C60%20i20%2C20%2C60" },
        { "a8", "div0%2C300%2C50%20div0%2C300%2C20%20i0%2C20%2C20%20div20%2C300%2C30" },
        { "a9", "div0%2C300%2C30%20div0%2C150%2C30%20i0%2C20%2C30%20div0%2C150%2C30" },
        { "b1", "div0%2C300%2C40%20div0%2C200%2C0%20i0%2C20%2C0%20div0%2C200%2C40%20div0%2C20%2C40%20i0%2C20%2C40"
          "%20div0%2C0%2C30" },
        { "b2", "div0%2C300%2C50%20div15%2C20%2C20%20i15%2C20%2C20" },
        { "b3", "div0%2C300%2C45%20div0%2C12.5%2C45%20div0%2C12.5%2C45%20div0%2C0%2C45" },
        { "b4", "div0%2C300%2C45%20div0%2C20%2C20%20i0%2C20%2C20%20div0%2C0%2C45" },
        { "b5", "div0%2C300%2C45%20div0%2C20%2C45%20div0%2C20%2C45%20i0%2C20%2C45%20div0%2C0%2C45" },
        { "b6", "div0%2C300%2C45%20div0%2C20%2C45%20div0%2C20%2C20%20div20%2C20%2C25%20i20%2C20%2C25%20div0%2C0%2"
          "C45" },
        { "b7", "div0%2C300%2C45%20div0%2C20%2C45%20i0%2C20%2C45%20u0%2C20%2C22.5%20div0%2C0%2C45" },
        { "b8", "div0%2C300%2C60%20div0%2C300%2C30%20i0%2C20%2C30%20div30%2C300%2C20%20i30%2C20%2C20" },
        { "b9", "div0%2C300%2C20%20div0%2C300%2C20%20i0%2C20%2C20" },
        { "c1", "div0%2C300%2C45%20div0%2C10%2C45%20img0%2C10%2C45%20div0%2C0%2C45" },
        { "c2", "div0%2C300%2C45%20div0%2C20%2C45%20span0%2C20%2C45%20i0%2C20%2C45%20div0%2C0%2C45" },
        { "c3", "div0%2C300%2C70%20div0%2C300%2C20%20i0%2C20%2C20%20div20%2C300%2C50%20div20%2C20%2C50%20i20%2C20"
          "%2C50" },
        { "c4", "div0%2C300%2C45%20div0%2C32%2C45%20i6%2C20%2C33%20div0%2C0%2C45" },
        { "c5", "div0%2C300%2C50%20div-1210%2C0%2C0%20div0%2C20%2C50%20i0%2C20%2C50" },
        { "c6", "div0%2C300%2C30%20div0%2C300%2C30%20i0%2C20%2C30" },
        { "c7", "div0%2C300%2C45%20div0%2C20%2C45%20i0%2C20%2C22.5%20br1%2C0%2C17%20div0%2C0%2C45" },
        { "c8", "div0%2C300%2C45%20div0%2C5.3%2C45%20div0%2C5.3%2C45%20div0%2C0%2C45" },
        { "c9", "div0%2C300%2C40%20div0%2C20%2C40%20div0%2C20%2C40%20i0%2C20%2C40" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "percentage-height-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/pch/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a percentage height's box is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/pch/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_percentheight);
