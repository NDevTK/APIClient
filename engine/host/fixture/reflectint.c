#include "test_forced_rows.h"

/* The rows of the `reflectint` document (fixture/reflectint.h): §2.6.1's integer setters over unknown reply fields
   write the attribute the served value makes, and the getter reads it back. */
static void probes_reflectint(const char *js, Probe *tab, int *n) {
    const char *ri_why = NULL;
    int ri_tt = 1;
    fold_row(&ri_tt, &ri_why, !!strstr(js, "\"/api/rintback\""),
             "NOT REACHED: there is no /api/rintback record, so a reflected integer setter over a reply field "
             "aborted or the reply was never read");
    fold_row(&ri_tt, &ri_why, param_value_is(js, "/api/rintback", "n", "300") &&
                              param_value_is(js, "/api/rintback", "na", "300"),
             "`canvas.width = 300` from the reply did not read back 300 through the getter and the attribute");
    fold_row(&ri_tt, &ri_why, param_value_is(js, "/api/rintback", "s", "0") &&
                              param_value_is(js, "/api/rintback", "sa", "0"),
             "`canvas.width = 'wide'` from the reply did not write 0: ConvertToInt of NaN is 0, inside the range");
    fold_row(&ri_tt, &ri_why, param_value_is(js, "/api/rintback", "m", "-3"),
             "`li.value = -3` from the reply did not read back -3: the `long` setter writes the value itself");
    const Probe rows[] = {
        { "reflect-int-unknown", ri_tt, "/api/rintback", SESS_EXPLORE, ri_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_reflectint);
