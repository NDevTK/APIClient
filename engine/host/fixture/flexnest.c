#include "test_forced_rows.h"

/* The rows of the nested flex documents (fixture/flexnest.h), one per document. */
static void probes_flexnest(const char *js, Probe *tab, int *n) {
    static const TfNestWant N3[] = {
        { "/api/flexnest3", "h", "10",
          "css-flexbox-1 §9.6: three nested rows of 10px lines are not 10px tall" },
        { "/api/flexnest3", "l", "15",
          "css-flexbox-1 §9.7: the innermost 10px item does not start 15px in" },
        { "/api/flexnest3", "t", "0",
          "css-flexbox-1 §9.6: the innermost 10px item is not at its line's top" }
    };
    static const TfNestWant N6[] = {
        { "/api/flexnest6", "h", "10",
          "css-flexbox-1 §9.6: six nested rows of 10px lines are not 10px tall" },
        { "/api/flexnest6", "l", "30",
          "css-flexbox-1 §9.7: the innermost 10px item does not start 30px in" },
        { "/api/flexnest6", "t", "0",
          "css-flexbox-1 §9.6: the innermost 10px item is not at its line's top" }
    };
    static const TfNestWant N10[] = {
        { "/api/flexnest10", "h", "10",
          "css-flexbox-1 §9.6: ten nested rows of 10px lines are not 10px tall" },
        { "/api/flexnest10", "l", "50",
          "css-flexbox-1 §9.7: the innermost 10px item does not start 50px in" },
        { "/api/flexnest10", "t", "0",
          "css-flexbox-1 §9.6: the innermost 10px item is not at its line's top" }
    };
    static const TfNestWant LCR[] = {
        { "/api/linecrossrest", "t", "9",
          "css-flexbox-1 §9.4 step 8: three 3px lines do not put the fourth 9px down" },
        { "/api/linecrossrest", "l", "3",
          "css-flexbox-1 §9.3 step 5: the fourth line does not hold #fz second" },
        { "/api/linecrossrest", "h", "11",
          "css-flexbox-1 §9.4 step 8: four lines of 3, 3, 3 and 2px are not 11px tall" }
    };
    const char *why3 = NULL, *why6 = NULL, *why10 = NULL, *why = NULL;
    int tt3 = 1, tt6 = 1, tt10 = 1, tt = 1;

    tf_nest_fold(js, N3, COUNTOF(N3), &tt3, &why3);
    tf_nest_fold(js, N6, COUNTOF(N6), &tt6, &why6);
    tf_nest_fold(js, N10, COUNTOF(N10), &tt10, &why10);
    tf_nest_fold(js, LCR, COUNTOF(LCR), &tt, &why);
    {
        const char *a = strstr(js, "\"_layoutServedAcrossRest\":"), *b = strstr(js, "\"_layoutBfServed\":");

        fold_row(&tt, &why, a && b && strtol(a + strlen("\"_layoutServedAcrossRest\":"), NULL, 10) >
                                          strtol(b + strlen("\"_layoutBfServed\":"), NULL, 10),
                 "the layout census does not show more memo answers served across a rest than §9.4.1 "
                 "answers served, so the document no longer serves a cross size after its job rests");
    }
    const Probe rows[] = {
        { "flex-nest-3", tt3, N3[0].addr, SESS_EXPLORE, why3 },
        { "flex-nest-6", tt6, N6[0].addr, SESS_EXPLORE, why6 },
        { "flex-nest-10", tt10, N10[0].addr, SESS_EXPLORE, why10 },
        { "line-cross-rest", tt, LCR[0].addr, SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexnest);
