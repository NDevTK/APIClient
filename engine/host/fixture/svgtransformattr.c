#include "test_forced_rows.h"

/* The rows of the `svgtransformattr` document (fixture/svgtransformattr.h): css-transforms-1 §6's SVG
   transform attribute as a presentation attribute, read through §3.2's resolved value of transform. */
static void probes_svgtransformattr(const char *js, Probe *tab, int *n) {
    const char *sa_why = NULL; int sa_tt = 1;
#define SA_IS(k, v) param_value_is(js, "/api/svgtransformattr", k, v)
    fold_row(&sa_tt, &sa_why, !!strstr(js, "\"/api/svgtransformattr\""),
             "NOT REACHED: no /api/svgtransformattr record, so the document aborted before its fetch");
    fold_row(&sa_tt, &sa_why, SA_IS("a", "matrix(1_0_0_1_10_20)") && SA_IS("c", "matrix(2_0_0_2_0_0)") &&
                              SA_IS("d", "matrix(1_2_3_4_5_6)") && SA_IS("j", "matrix(1_0_0_1_10_-5)"),
             "css-transforms-1 §6.2: an SVG transform attribute's functions, separators or numbers are not "
             "§6.3's CSS functions in px");
    fold_row(&sa_tt, &sa_why, SA_IS("b", "matrix(0_1_-1_0_20_0)"),
             "css-transforms-1 §6.3: rotate(90 10 10) is not translate(10, 10) rotate(90) translate(-10, -10)");
    fold_row(&sa_tt, &sa_why, SA_IS("e", "none") && SA_IS("f", "none"),
             "css-transforms-1 §6.2: an attribute outside the grammar does not compute to `none`");
    fold_row(&sa_tt, &sa_why, SA_IS("g", "matrix(1_0_0_1_5_0)"),
             "css-transforms-1 §6.1: a style declaration does not override the transform presentation attribute");
    fold_row(&sa_tt, &sa_why, SA_IS("h", "matrix(3_0_0_3_0_0)") && SA_IS("i", "none"),
             "SVG 2 §6.6: a gradient's `gradientTransform` is not its transform presentation attribute, or its "
             "`transform` is");
    fold_row(&sa_tt, &sa_why, SA_IS("k", "matrix(0_1_-1_0_10_0)"),
             "css-transforms-1 §3.2: translate(10px) rotate(90deg) does not resolve to one matrix()");
#undef SA_IS
    const Probe rows[] = {
        { "svg-transform-attribute", sa_tt, "/api/svgtransformattr", SESS_EXPLORE, sa_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgtransformattr);
