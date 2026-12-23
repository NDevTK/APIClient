#include "test_forced_rows.h"

/* The rows of the `escapedname` document (fixture/escapedname.h), one a statement of the page's. */
static void probes_escapedname(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "1px%7C2px%7C3px%7C5px" },
        { "1", "%3Aroot%20%7B%20--a%5C%2Fb%3A%201px%3B%20--1x%3A%202px%3B%20--w-1%5C.5%3A%203px%3B%20%7D" },
        { "2", "--q%5C%2Fr%3A%205px%3B%20top%3A%20var(--q%5C%2Fr)%3B%20position%3A%20absolute%3B%7C--q%2Fr%7C5px"
          "%7C1px" },
        { "3", "--q%5C%2Fr%3A%205px%3B%20top%3A%20var(--q%5C%2Fr)%3B%20position%3A%20absolute%3B%20--z%5C%2Fy%3A"
          "%207px%3B%7C--q%5C%2Fr%3A%205px%3B%20top%3A%20var(--q%5C%2Fr)%3B%20position%3A%20absolute%3B%20-"
          "-z%5C%2Fy%3A%207px%3B" },
        { "4", "7px" },
        { "5", "--1x" },
        { "6", "33px%7C44px%7C33px%7C44px%7C55px" },
        { "7", ".md%5C%3Aw-1%5C%2F2%20%7B%20--tw-1%5C%2F2%3A%2033px%3B%20--md%5C%3Ax%3A%2044px%3B%20width%3A%20v"
          "ar(--tw-1%5C%2F2)%3B%20height%3A%20var(--md%5C%3Ax)%3B%20%7D%7C.%5C32%20xl%7C--2xl%3A%2055px%3B%"
          "20width%3A%20var(--%5C32%20xl)%3B" },
        { "8", "--a%5C%3Ab%5C.c%5C%20d%3A%201px%3B%7C--a%3Ab.c%20d" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "escapedname-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/esn/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the row's value is Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/esn/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_escapedname);
