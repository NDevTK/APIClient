#include "test_forced_rows.h"

/* The rows of the `fpakey` document (fixture/fpakey.h): an unknown `accept` key runs step 2.1's refusal world
   and its valid world, each with the record holding that one key. */
static void probes_fpakey(const char *js, Probe *tab, int *n) {
    const char *i_why = NULL; int i_tt = 1;
    fold_row(&i_tt, &i_why, param_value_is(js, "/api/fpk-pick", "got", "TypeError-key-1"),
             "no /api/fpk-pick?got=TypeError-key-1 record: no arm refused the record's one unknown key as a MIME "
             "type");
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, param_value_is(js, "/api/fpk-pick", "got", "SecurityError-1"),
             "no /api/fpk-pick?got=SecurityError-1 record: no arm took the record's one unknown key as a valid "
             "MIME type and reached §3.1 step 4");
    const Probe rows[] = {
        { "fpk-invalid", i_tt, "/api/fpk-pick", SESS_EXPLORE, i_why },
        { "fpk-valid", v_tt, "/api/fpk-pick", SESS_EXPLORE, v_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fpakey);
