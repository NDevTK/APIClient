#include "test_forced_rows.h"

/* The rows of the `cqpercent` document (fixture/cqpercent.h), one a statement of the page's. */
static void probes_cqpercent(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a1", "div0%2C300%2C45%20div0%2C200%2C45%20i0%2C30%2C45%20div0%2C100%2C45" },
        { "a2", "div0%2C300%2C45%20div0%2C200%2C45%20div0%2C200%2C45%20i0%2C30%2C45%20div0%2C100%2C45" },
        { "a3", "div0%2C300%2C60%20div0%2C150%2C60%20i0%2C30%2C60%20div0%2C150%2C60%20div0%2C150%2C30" },
        { "a4", "div0%2C300%2C90%20div0%2C300%2C20%20div20%2C300%2C70%20i20%2C30%2C70" },
        { "a5", "div0%2C300%2C40%20div0%2C300%2C20%20div20%2C300%2C20%20i20%2C30%2C20" },
        { "a6", "div0%2C300%2C60%20div0%2C260%2C60%20b0%2C40%2C30%20i30%2C30%2C60%20div0%2C40%2C60" },
        { "a7", "div0%2C300%2C60%20div0%2C300%2C50%20b0%2C40%2C25%20i25%2C30%2C50%20div50%2C300%2C10" },
        { "a8", "div0%2C300%2C45%20div0%2C200%2C45%20i0%2C30%2C45%20div0%2C100%2C45%20div0%2C0%2C45%20i0%2C20%2C1"
          "0" },
        { "a9", "div0%2C300%2C80%20div0%2C300%2C80%20div0%2C240%2C80%20div0%2C240%2C80%20i0%2C30%2C80%20div0%2C60"
          "%2C80%20b0%2C40%2C40" },
        { "b1", "div0%2C300%2C45%20div0%2C300%2C45%20div0%2C300%2C45%20i0%2C30%2C45%20div0%2C0%2C45" },
        { "b2", "div0%2C300%2C30%20div0%2C150%2C30%20i0%2C30%2C30%20div0%2C150%2C30" },
        { "b3", "div0%2C300%2C70%20div0%2C150%2C70%20i0%2C30%2C70" },
        { "b4", "div0%2C100%2C40%20div0%2C80%2C40%20i0%2C30%2C40%20div0%2C20%2C40" },
        { "b5", "div0%2C300%2C45%20div0%2C300%2C45%20img0%2C10%2C45%20div0%2C0%2C45" },
        { "b6", "div0%2C300%2C50%20div30%2C200%2C20%20i30%2C30%2C20%20div0%2C100%2C50%20i0%2C30%2C50" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cqpercent-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cqp/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the boxes are Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cqp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cqpercent);
