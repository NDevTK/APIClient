#include "test_forced_rows.h"

/* The rows of the `insetpct` document (fixture/insetpct.h). */
static void probes_insetpct(const char *js, Probe *tab, int *n) {
    const char *ip_why = NULL; int ip_tt = 1;

    fold_row(&ip_tt, &ip_why, !!strstr(js, "\"/api/insetpct\""),
             "NOT REACHED: there is no /api/insetpct record at all, so the document aborted before its fetch");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t1", "100"),
             "WPT position-relative-015 case 1: `top: 50%` under a 200px containing block does not shift the box "
             "100px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t2", "0"),
             "WPT position-relative-015 case 2: `top: 50%` under an auto-height containing block shifts the box");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t3", "50"),
             "WPT position-relative-015 case 3: `top: 50%` under a resolvable 50% height does not shift the box "
             "50px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t4", "100"),
             "WPT position-relative-015 case 4: `top: 50%` under an abspos box with both insets does not shift "
             "the box 100px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t11", "0"),
             "WPT position-relative-015 case 11: `top: 50%` under an unresolvable percentage height shifts the box");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t16", "100"),
             "WPT position-relative-015 case 16: `top: 50%` under a `calc()` length height does not shift the box "
             "100px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t18", "0"),
             "WPT position-relative-015 case 18: `top: 50%` under an unresolvable `calc()` height shifts the box");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t21", "40"),
             "css-position-3 §3.1: `bottom: 50%` under an auto-height containing block shifts the box");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t2cs", "10px"),
             "CSSOM §9: the unshifted box's resolved `top` is not 50% of its containing block's laid-out 20px, "
             "as Chrome and Firefox report it");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t2cb", "-10px"),
             "CSSOM §9: the unshifted box's resolved `bottom` is not the negation of its resolved `top`");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "t1cs", "100px"),
             "CSSOM §9: a definite containing block's `top: 50%` does not resolve to `100px`");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "jtx", "0"),
             "CSS 2.1 §10.3.7: the absolutely positioned table is not at `left: 0`");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "jty", "0"),
             "CSS 2.1 §10.6.4: the absolutely positioned table is not at `top: 0`");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "jtd", "0"),
             "CSSOM VIEW §7: the cell's offsetTop from its table is not 0");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "jtl", "0"),
             "CSSOM VIEW §7: the cell's offsetLeft from its table is not 0");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "j2r", "3"),
             "CSS 2.1 §10.3.7: the table placed by `right: 3px` is not 3px from its containing block's right edge");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "j2w", "30"),
             "CSS 2.1 §17.5.2: the absolutely positioned table's width is not its declared 30px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "j2y", "28"),
             "CSS 2.1 §10.6.4: the table placed by `bottom: 2px` is not at 28px");
    fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/insetpct", "acx", "3") &&
                              param_value_is(js, "/api/insetpct", "acy", "3") &&
                              param_value_is(js, "/api/insetpct", "acw", "54") &&
                              param_value_is(js, "/api/insetpct", "ach", "46"),
             "css-tables-3 §4.2: an absolutely positioned box in a positioned cell is not at the cell's padding box "
             "(3px in, 54x46)");
    const Probe rows[] = {
        { "percentage-inset-and-abspos-table", ip_tt, "/api/insetpct", SESS_EXPLORE, ip_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_insetpct);
