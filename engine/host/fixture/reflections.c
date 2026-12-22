#include "test_forced_rows.h"

/* The rows of the `reflections` document (fixture/reflections.h): each member's default, then the attribute and the
   member after an assignment of 7, -3, 0, null and "x" to a fresh element, as Chrome for Testing 159.0.8154.112 sends
   them. */
static void probes_reflections(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "reflect-non-negative-long", "/api/rfMaxLength",
          "-1%2Cmaxlength%3A7%3A7%2CIndexSizeError%2Cmaxlength%3A0%3A0%2Cmaxlength%3A0%3A0%2Cmaxlength%3A0%3A0",
          "HTML §2.6.1: a `long` limited to only non-negative numbers" },
        { "reflect-positive", "/api/rfSize",
          "20%2Csize%3A7%3A7%2Csize%3A20%3A20%2CIndexSizeError%2CIndexSizeError%2CIndexSizeError",
          "HTML §2.6.1: an `unsigned long` limited to only positive numbers" },
        { "reflect-positive-fallback", "/api/rfRows",
          "2%2Crows%3A7%3A7%2Crows%3A2%3A2%2Crows%3A2%3A2%2Crows%3A2%3A2%2Crows%3A2%3A2",
          "HTML §2.6.1: an `unsigned long` limited to only positive numbers with fallback" },
        { "reflect-null-empty", "/api/rfNull",
          "%2Ccellpadding%3A7%3A7%2Ccellpadding%3A-3%3A-3%2Ccellpadding%3A0%3A0%2Ccellpadding%3A%3A%2Ccellpaddi"
          "ng%3Ax%3Ax",
          "HTML §2.6.1: a `[LegacyNullToEmptyString] DOMString`" },
        { "reflect-fetch-priority", "/api/rfPriority",
          "auto%2Cfetchpriority%3A7%3Aauto%2Cfetchpriority%3A-3%3Aauto%2Cfetchpriority%3A0%3Aauto%2Cfetchpriori"
          "ty%3Anull%3Aauto%2Cfetchpriority%3Ax%3Aauto",
          "HTML §2.6.1: HTML §2.5.9's fetchPriority" },
        { "reflect-scope", "/api/rfScope",
          "%2Cscope%3A7%3A%2Cscope%3A-3%3A%2Cscope%3A0%3A%2Cscope%3Anull%3A%2Cscope%3Ax%3A",
          "HTML §2.6.1: HTML §4.9.10's scope, limited to only known values with no default" },
        { "reflect-iframe-width", "/api/rfWidth",
          "%2Cwidth%3A7%3A7%2Cwidth%3A-3%3A-3%2Cwidth%3A0%3A0%2Cwidth%3Anull%3Anull%2Cwidth%3Ax%3Ax",
          "HTML §2.6.1: a `DOMString` width" },
        { "reflect-form-enctype", "/api/rfEnctype",
          "%2Cformenctype%3A7%3Aapplication%2Fx-www-form-urlencoded%2Cformenctype%3A-3%3Aapplication%2Fx-www-fo"
          "rm-urlencoded%2Cformenctype%3A0%3Aapplication%2Fx-www-form-urlencoded%2Cformenctype%3Anull%3Aapplica"
          "tion%2Fx-www-form-urlencoded%2Cformenctype%3Ax%3Aapplication%2Fx-www-form-urlencoded",
          "HTML §2.6.1: HTML §4.10.19.6's formEnctype on a button" },
        { "reflect-default", "/api/rfScroll",
          "6%2Cscrollamount%3A7%3A7%2Cscrollamount%3A6%3A6%2Cscrollamount%3A0%3A0%2Cscrollamount%3A0%3A0%2Cscro"
          "llamount%3A0%3A0",
          "HTML §2.6.1: an `unsigned long` with a default" },
    };
    Probe rows[COUNTOF(R)];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;
        char quoted[64];

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, R[i].addr, SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_reflections);
