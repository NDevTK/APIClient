#include "test_forced_rows.h"

/* The rows of the `adoptedsheets` document (fixture/adoptedsheets.h), one a statement of the page's. */
static void probes_adoptedsheets(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "cascade", "1_10_auto_auto.20_10_auto_auto.20_21_auto_auto.20_21_20_22.20_21_21_22.20_23_23_22.20_21_21_22.2"
          "0_20_20_auto.20_21_21_22.20_24_24_auto.20_20_20_auto.20_24_24_auto.20_25_25_auto.20_20_25_auto.2"
          "0_10_25_auto.20_10_25_auto.1_10_25_auto.1_10_25_auto.1_10_25_auto.28_10_25_auto.28_10_25_auto" },
        { "array", "true%7Ctrue%7C2%7C12%7C1%7C2%7C1%7Ctrue%7C0%2C1%7Ctrue%7Cfalse%7Ctrue%7Ctrue%7Cfalse%7Ctrue%7C1%"
          "7CTypeError%7Cu%7C1%7CTypeError%7Cu%7C12%7Cu%7CTypeError%7CRangeError%7Cu%7C1%7Cu%7C%7Cu%7C21%7C"
          "TypeError%7Cfalse%7Ctrue%7C5%7C0%2C1%2Cfoo%7Ctrue%7C%7B%22value%22%3A2%2C%22writable%22%3Atrue%2"
          "C%22enumerable%22%3Afalse%2C%22configurable%22%3Afalse%7D%7C%7B%22value%22%3A%7B%7D%2C%22writabl"
          "e%22%3Atrue%2C%22enumerable%22%3Atrue%2C%22configurable%22%3Atrue%7D%7C%7C0%2C1%2Clength%7Cfalse"
          "%7Cfalse%7Ctrue%7C11%7Cfalse%7CRangeError%7CTypeError%7Ctrue%7C1%7C%5Bobject%20Array%5D%7Ctrue%7"
          "C1%7C1%7Cu%7C1%7Cu%7C21%7C0%7C1%7Ctrue%7C21%7C21%7Cset%20adoptedStyleSheets%7Ctrue" },
        { "errors", "NotAllowedError%7C1%7CTypeError%7C12%7CNotAllowedError%7C12%7CTypeError%7C12%7CTypeError%7CTypeE"
          "rror%7CTypeError%7C12%7CNotAllowedError%7Cu%7C1%7CRangeError%7CRangeError%7C12%7CNotAllowedError"
          "%7C12%7CNotAllowedError%7CTypeError" },
        { "adopt", "40.0.auto.0.auto.u.40.1.40" },
        { "replace", "30.true.2.31.u.u.32.true.2.32.NotAllowedError.TypeError.TypeError.1.RangeError" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "adopt-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/adopt/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the adopted style sheets are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/adopt/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_adoptedsheets);

/* The rows of the `adoptedfork` document: each arm reads its own list and its own sheet. */
static void probes_adoptedfork(const char *js, Probe *tab, int *n) {
    static const char *const ARM[][3] = {
        { "adfork-kept", "/api/adfork0", "1.1" },
        { "adfork-list", "/api/adfork1", "2.2" },
        { "adfork-sheet", "/api/adfork2", "3.1" },
    };
    Probe rows[COUNTOF(ARM)];

    for (size_t i = 0; i < COUNTOF(ARM); i++) {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, param_value_only_undriven(js, ARM[i][1], "v", ARM[i][2]),
                 "an arm of the fork does not see its own adopted style sheets alone");
        rows[i] = (Probe){ ARM[i][0], t, "/api/adfork", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_adoptedfork);
