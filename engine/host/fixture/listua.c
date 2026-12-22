#include "test_forced_rows.h"

/* The rows of the `listua` document (fixture/listua.h), one a statement of the page's. */
static void probes_listua(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "one", "16d40.16d0.16d40.16d40.16d40" },
        { "two", "0c40.0d0.0c40.0d40.0c40_0d40.0d0.0d40.0d40.0d40_0c40.0d0.0c40.0d40.0c40_0c40.0d0.0c40.0d40.0c40_"
          "0c40.0d0.0c40.0d40.0c40" },
        { "three", "0s.0c.0s.0d.0s-0c.0d.0c.0d.0c-0s.0c.0s.0d.0s-0s.0d.0s.0d.0s-0s.0c.0s.0d.0s_0c.0d.0c.0d.0c-0d.0d.0d."
          "0d.0d-0c.0d.0c.0d.0c-0c.0d.0c.0d.0c-0c.0d.0c.0d.0c_0s.0c.0s.0d.0s-0c.0d.0c.0d.0c-0s.0c.0s.0d.0s-0s."
          "0d.0s.0d.0s-0s.0c.0s.0d.0s_0s.0c.0s.0d.0s-0c.0d.0c.0d.0c-0s.0c.0s.0d.0s-0s.0d.0s.0d.0s-0s.0c.0s.0d."
          "0s_0s.0c.0s.0d.0s-0c.0d.0c.0d.0c-0s.0c.0s.0d.0s-0s.0d.0s.0d.0s-0s.0c.0s.0d.0s" },
        { "type", "decimal.lower-alpha.upper-alpha.lower-roman.upper-roman.decimal.decimal.decimal.decimal.decimal."
          "decimal_disc.disc.disc.disc.disc.none.disc.circle.square.disc.disc_decimal.lower-alpha.upper-alpha."
          "lower-roman.upper-roman.none.disc.circle.square.disc.disc" },
        { "other", "list-item.disc.baseline.0px.start_list-item.decimal.baseline.0px.start_block.disc.baseline.0px."
          "start_table-row.disc.middle.0px.start_table-row.disc.middle.0px.start" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "lua-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/lua/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the computed values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/lua/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listua);
