#include "test_forced_rows.h"

/* The rows of the `tablerows` document (fixture/tablerows.h): each box's height and top in the viewport, H@Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_tablerows(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "r1", "25@0",
          "Chrome: two auto rows do not share a declared height in proportion" },
        { "r2", "75@25",
          "Chrome: two auto rows do not share a declared height in proportion" },
        { "r3", "25@100",
          "css-tables-3 §3.10.5: a stretched table item's surplus is not given to its rows" },
        { "r4", "75@125",
          "css-tables-3 §3.10.5: a stretched table item's surplus is not given to its rows" },
        { "r5", "20@200",
          "Chrome: a fixed-height row does not keep its height beside an auto row" },
        { "r6", "80@220",
          "Chrome: an auto row does not take the surplus a fixed row leaves" },
        { "r7", "40@300",
          "Chrome: two fixed rows do not grow in proportion" },
        { "r8", "60@340",
          "Chrome: two fixed rows do not grow in proportion" },
        { "r9", "44@404",
          "Chrome: empty rows do not share the surplus equally" },
        { "r10", "44@452",
          "Chrome: empty rows do not share the surplus equally" },
        { "r11", "10@500",
          "Chrome: a header group grows while a body group exists" },
        { "r12", "90@510",
          "Chrome: a body group does not take the surplus before a header" },
        { "r13", "50@600",
          "Chrome: a percentage row does not grow to its percentage first" },
        { "r14", "50@650",
          "Chrome: an auto row does not take what a percentage row leaves" },
        { "r15", "25@700",
          "Chrome: two body groups do not grow in proportion" },
        { "r16", "75@725",
          "Chrome: two body groups do not grow in proportion" },
        { "r17", "60@800",
          "Chrome: a percentage group does not grow to its percentage first" },
        { "r18", "40@860",
          "Chrome: an auto group does not take what a percentage group leaves" },
        { "r19", "15@900",
          "Chrome: a row constrained by its cell grows while an empty row exists" },
        { "r20", "85@915",
          "Chrome: an empty unconstrained row does not take the surplus" },
        { "c3", "25@100",
          "css-tables-3 §3.10.5: a stretched table item's cell does not fill its grown row" },
    };
    const char *tr_why = NULL; int tr_tt = !!strstr(js, "\"/api/tablerows\"");
    unsigned i;

    fold_row(&tr_tt, &tr_why, tr_tt,
             "NOT REACHED: there is no /api/tablerows record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&tr_tt, &tr_why, param_value_is(js, "/api/tablerows", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "table-row-heights", tr_tt, "/api/tablerows", SESS_EXPLORE, tr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tablerows);
