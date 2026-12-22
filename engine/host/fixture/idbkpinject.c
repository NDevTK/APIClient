#include "test_forced_rows.h"

/* The rows of the `idbkpinject` document (fixture/idbkpinject.h): §7.2 over an unknown key path injects the
   generated key where the page's own walk of the path finds it, and refuses a path through a String member. */
static void probes_idbkpinject(const char *js, Probe *tab, int *n) {
    const char *i_why = NULL; int i_tt = 1;
    fold_row(&i_tt, &i_why, param_value_is(js, "/api/idbki-put", "got", "found-1"),
             "no /api/idbki-put?got=found-1 record: no arm injected the generated key 1 where the page's walk of "
             "the key path over the stored record finds it");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/idbki-put", "got", "DataError"),
             "no /api/idbki-put?got=DataError record: no arm took the key path through the String member `s`, "
             "where §7.2's check answers false");
    const char *d_why = NULL; int d_tt = 1;
    fold_row(&d_tt, &d_why, param_value_is(js, "/api/idbki-deep", "got", "found-a-under"),
             "no /api/idbki-deep?got=found-a-under record: no arm injected the generated key under the member `a` "
             "where the page's walk finds it with `path.split('.')[0]` reading \"a\"");
    fold_row(&d_tt, &d_why, param_undriven_count(js, "/api/idbki-deep", "got", "found-other-under") == 0 &&
                            param_undriven_count(js, "/api/idbki-deep", "got", "miss-other-under") == 0,
             "a call the page made to /api/idbki-deep has the key injected under `a` while its `path.split('.')[0]` is "
             "not \"a\": the injection's decided \"begins with a.\" left the split's first element unpinned");
    const Probe rows[] = {
        { "idbki-inject", i_tt, "/api/idbki-put", SESS_EXPLORE, i_why },
        { "idbki-false", f_tt, "/api/idbki-put", SESS_EXPLORE, f_why },
        { "idbki-deep", d_tt, "/api/idbki-deep", SESS_EXPLORE, d_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbkpinject);
