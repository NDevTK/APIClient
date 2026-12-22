#include "test_forced_rows.h"

/* The rows of the `quotes` document (fixture/quotes.h): css-content-3 §4's quote depth and marks, HTML's UA `q`
   rules and css-contain-2 §3.4's scope of quotes and counters, measured against Chrome 159. */
static void probes_quotes(const char *js, Probe *tab, int *n) {
    const char *depth_why = NULL, *auto_why = NULL, *ua_why = NULL, *contain_why = NULL;
    int depth_tt = 1, auto_tt = 1, ua_tt = 1, contain_tt = 1;
    fold_row(&depth_tt, &depth_why, !!strstr(js, "\"/api/qtdepth"),
             "NOT REACHED: there is no /api/qtdepth record, so the page's script did not run to its readings");
    fold_row(&depth_tt, &depth_why, param_unforced_is(js, "/api/qtdepth", "v", "QTDEPTHOK"),
             "a quote item did not insert the mark of its depth, or did not move the depth, as Chrome 159 does (the "
             "record carries QTDEPTHBAD: with the widths that answered)");
    fold_row(&auto_tt, &auto_why, !!strstr(js, "\"/api/qtauto"),
             "NOT REACHED: there is no /api/qtauto record, so the page's script did not run to its readings");
    fold_row(&auto_tt, &auto_why, param_unforced_is(js, "/api/qtauto", "v", "QTAUTOOK"),
             "`quotes: auto` did not choose a content language's marks, or their font, as Chrome 159 does (the "
             "record carries QTAUTOBAD: with the widths that answered)");
    fold_row(&contain_tt, &contain_why, !!strstr(js, "\"/api/qtcontain"),
             "NOT REACHED: there is no /api/qtcontain record, so the page's script did not run to its readings");
    fold_row(&contain_tt, &contain_why, param_unforced_is(js, "/api/qtcontain", "v", "QTCONTAINOK"),
             "a `contain: style` element did not scope the quote depth or the counters below it as Chrome 159 "
             "does (the record carries QTCONTAINBAD: with the widths that answered)");
    fold_row(&ua_tt, &ua_why, !!strstr(js, "\"/api/qtua"),
             "NOT REACHED: there is no /api/qtua record, so the page's script did not run to its readings");
    fold_row(&ua_tt, &ua_why, param_unforced_is(js, "/api/qtua", "v", "QTUAOK"),
             "a `q` element's UA ::before or ::after rule, or `quotes`, did not compute as Chrome 159's does (the "
             "record carries QTUABAD: with the values that answered)");
    const Probe rows[] = {
        { "quote-depth", depth_tt, "/api/qtdepth", SESS_EXPLORE, depth_why },
        { "quote-auto", auto_tt, "/api/qtauto", SESS_EXPLORE, auto_why },
        { "quote-ua", ua_tt, "/api/qtua", SESS_EXPLORE, ua_why },
        { "style-containment-scope", contain_tt, "/api/qtcontain", SESS_EXPLORE, contain_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_quotes);
