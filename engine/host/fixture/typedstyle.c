#include "test_forced_rows.h"

/* The rows of the `typedstyle` document (fixture/typedstyle.h): typed computed values of two worlds that parted after
   the values were held. */
static void probes_typedstyle(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *iwhy = NULL; int tt = 1, it = 1;
#define TS_THREE(k, v) param_value_is(js, "/api/typedstyle/three", k, v)
#define TS_TWO(k, v)   param_value_is(js, "/api/typedstyle/two", k, v)
    fold_row(&tt, &why, !!strstr(js, "\"/api/typedstyle/three\"") && !!strstr(js, "\"/api/typedstyle/two\""),
             "NOT REACHED: one of the two worlds made no /api/typedstyle request, so its layout read did not return");
    fold_row(&tt, &why, TS_THREE("before", "0,0") && TS_TWO("before", "0,0"),
             "the boxes read before the fork are not at their first places");
    fold_row(&tt, &why, TS_THREE("mid", "200,40") && TS_TWO("mid", "100,7"),
             "a world's boxes are not where its own grid line and transform put them (200,40 and 100,7): a typed value "
             "held before the fork, or the other world's, was read");
    fold_row(&tt, &why, TS_THREE("text", "3%2C40px%2Cnone") && TS_TWO("text", "2%2Cnone%2Cmatrix(1"),
             "getComputedStyle's text is not the serialization of the world's typed value");
    fold_row(&tt, &why, TS_THREE("after", "0,5") && TS_TWO("after", "0,5"),
             "a second write did not replace the typed value the first one gave");
    fold_row(&it, &iwhy, TS_TWO("inherit", "100px%2Cpreserve-3d%2C2%20named%2Cnone"),
             "css-cascade-5 §7.2: an explicit `inherit` of perspective, transform-style or grid-row-start is not the "
             "parent's value, or a rotate that is invalid at computed-value time is not `none`");
#undef TS_THREE
#undef TS_TWO
    const Probe rows[] = {
        { "typed-style-worlds", tt, "/api/typedstyle", SESS_EXPLORE, why },
        { "typed-style-inherit", it, "/api/typedstyle", SESS_EXPLORE, iwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_typedstyle);
