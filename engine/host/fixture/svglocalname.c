#include "test_forced_rows.h"

/* The rows of the `svglocalname` document (fixture/svglocalname.h): HTML §13.2.6.5's adjusted SVG tag name is
   the parsed element's local name, and what reads it compares what the spec compares. */
static void probes_svglocalname(const char *js, Probe *tab, int *n) {
    const char *ln_why = NULL; int ln_tt = 1;
    fold_row(&ln_tt, &ln_why, !!strstr(js, "\"/api/svglocalname\""),
             "NOT REACHED: no /api/svglocalname record, so the script threw before its fetch");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/svglocalname", "names",
                                             "linearGradient.foreignObject.clipPath.feGaussianBlur"),
             "HTML §13.2.6.5 The rules for parsing tokens in foreign content: a parsed SVG element's localName is "
             "not the adjusted tag name (names lists them)");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/svglocalname", "et", "svg"),
             "HTML §13.2.6.5: the end tag `</lineargradient>` did not close the `linearGradient` element, so the "
             "rect after it was parsed into it");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/svglocalname", "qs", "10"),
             "HTML §4.16.2 Case-sensitivity of selectors: a type selector did not match the SVG "
             "`linearGradient` in its original case only (qs is `linearGradient` then `lineargradient`)");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/svglocalname", "fo", "1"),
             "HTML §13.2.6.5: a parsed `foreignObject` is not an HTML integration point, so its `div` child is "
             "not in the HTML namespace");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/svglocalname", "same", "2"),
             "DOM §4.5 createElementNS and the parser did not make one local name of `linearGradient`: the "
             "selector matched one of the two");
    const Probe rows[] = {
        { "svglocalname-adjusted", ln_tt, "/api/svglocalname", SESS_EXPLORE, ln_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svglocalname);
