#include "test_forced_rows.h"

/* The rows of the `counters` document (fixture/counters.h): css-lists-3 §4's counters and css-counter-styles-3's
   representations in ::before text, measured against Chrome 155. */
static void probes_counters(const char *js, Probe *tab, int *n) {
    const char *style_why = NULL, *scope_why = NULL, *custom_why = NULL, *cjk_why = NULL;
    int style_tt = 1, scope_tt = 1, custom_tt = 1, cjk_tt = 1;
    fold_row(&style_tt, &style_why, !!strstr(js, "\"/api/ctrstyle"),
             "NOT REACHED: there is no /api/ctrstyle record, so the page's script did not run to its readings");
    fold_row(&style_tt, &style_why, param_value_is(js, "/api/ctrstyle", "v", "CTRSTYLEOK"),
             "a counter() did not represent its value in its counter style as Chrome 155 does (the record carries "
             "CTRSTYLEBAD: with the widths that answered)");
    fold_row(&scope_tt, &scope_why, !!strstr(js, "\"/api/ctrscope"),
             "NOT REACHED: there is no /api/ctrscope record, so the page's script did not run to its readings");
    fold_row(&scope_tt, &scope_why, param_value_is(js, "/api/ctrscope", "v", "CTRSCOPEOK"),
             "a counter was not instantiated, set, incremented or scoped as Chrome 155 does (the record carries "
             "CTRSCOPEBAD: with the widths that answered)");
    fold_row(&custom_tt, &custom_why, !!strstr(js, "\"/api/ctrcustom"),
             "NOT REACHED: there is no /api/ctrcustom record, so the page's script did not run to its readings");
    fold_row(&custom_tt, &custom_why, param_value_is(js, "/api/ctrcustom", "v", "CTRCUSTOMOK"),
             "a counter() in an author @counter-style did not represent its value as Chrome 155 does (the record "
             "carries CTRCUSTOMBAD: with the widths that answered)");
    fold_row(&cjk_tt, &cjk_why, !!strstr(js, "\"/api/ctrcjk"),
             "NOT REACHED: there is no /api/ctrcjk record, so the page's script did not run to its readings");
    fold_row(&cjk_tt, &cjk_why, param_value_is(js, "/api/ctrcjk", "v", "CTRCJKOK"),
             "a longhand East Asian or ethiopic-numeric counter did not represent its value as Chrome 155 does (the "
             "record carries CTRCJKBAD: with the widths that answered)");
    const Probe rows[] = {
        { "counter-style-representation", style_tt, "/api/ctrstyle", SESS_EXPLORE, style_why },
        { "counter-scope", scope_tt, "/api/ctrscope", SESS_EXPLORE, scope_why },
        { "counter-style-author", custom_tt, "/api/ctrcustom", SESS_EXPLORE, custom_why },
        { "counter-style-cjk", cjk_tt, "/api/ctrcjk", SESS_EXPLORE, cjk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_counters);
