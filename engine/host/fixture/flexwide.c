#include "test_forced_rows.h"

/* The rows of the `flexwide` document (fixture/flexwide.h), read from the specs. */
static void probes_flexwide(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "sw", "2000", "css-overflow-3 §3.3: two hundred 10px flex items do not reach 2000px of overflow" },
        { "l", "1990", "css-flexbox-1 §9.5: the two hundredth 10px item does not start 1990px along its line" },
    };
    const char *fw_why = NULL; int fw_tt = !!strstr(js, "\"/api/flexwide\"");
    unsigned i;

    fold_row(&fw_tt, &fw_why, fw_tt,
             "NOT REACHED: there is no /api/flexwide record at all, so the document stopped before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwide", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-wide-scroll", fw_tt, "/api/flexwide", SESS_EXPLORE, fw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexwide);
