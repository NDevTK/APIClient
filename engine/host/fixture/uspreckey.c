#include "test_forced_rows.h"

/* The rows of the `uspreckey` document (fixture/uspreckey.h): the record's unknown key reached URL §6.2's list as
   the unknown, so the serialization's comparison takes the world where it holds as well as the one where not. */
static void probes_uspreckey(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, param_value_is(js, "/api/usk", "eq", "true"),
             "no /api/usk?eq=true record: the record's key reached the list as concrete bytes, so the "
             "serialization could never equal \"admin=v\"");
    const char *o_why = NULL; int o_tt = 1;
    fold_row(&o_tt, &o_why, param_value_is(js, "/api/usk", "eq", "false"),
             "NOT REACHED: no /api/usk?eq=false record, so the message listener never built the list");
    const Probe rows[] = {
        { "usk-other", o_tt, "/api/usk", SESS_EXPLORE, o_why },
        { "usk-pin", p_tt, "/api/usk", SESS_EXPLORE, p_why, .gate = "usk-other" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspreckey);
