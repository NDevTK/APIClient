#include "test_forced_rows.h"

/* The rows of the `parsecheckpoint` document (fixture/parsecheckpoint.h): what the second script of each page
   logged on the page's own run, every value Chrome 153.0.8010.12's. */
static void probes_parsecheckpoint(const char *js, Probe *tab, int *n) {
    /* `key` is in the root document: the XML page is its iframe's, served at `/xmlcheckpoint`. */
    static const struct { const char *row, *at, *quoted, *key, *why; } R[] = {
        { "parsecheckpoint-html", "/api/parsecheckpoint", "\"/api/parsecheckpoint\"", "/api/parsecheckpoint",
          "HTML §13.2.6.4.8 'The \"text\" insertion mode', an end tag whose tag name is \"script\", step 1: the "
          "microtask checkpoint before the second script's preparation runs the observer the parser's inserts "
          "queued (p1.mo2, as Chrome 153.0.8010.12 logs)" },
        { "parsecheckpoint-xml", "/api/xmlcheckpoint", "\"/api/xmlcheckpoint\"", "/xmlcheckpoint",
          "HTML §14.2 \"Parsing XML documents\": the XML parser performs a microtask checkpoint, and then prepares "
          "the script element, so the observer the parser's inserts queued runs first (p1.mo2, as Chrome "
          "153.0.8010.12 logs)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, R[i].quoted),
                 "NOT REACHED: the page's second script made no request, so it never ran");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, "log", "p1.mo2"), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_parsecheckpoint);
