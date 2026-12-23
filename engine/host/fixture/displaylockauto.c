#include "test_forced_rows.h"

/* The rows of the `displaylockauto` document (fixture/displaylockauto.h), one a statement of the page's. */
static void probes_displaylockauto(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "n1%201265x00%20n3%200x00%20f1%207x70%20f2%2011x110%20g1%200x00%20g2%200x00%20i1%2039x19" },
        { "b", "n1%201265x301%20n3%20100x501%20f1%207x70%20f2%2011x110%20g1%2010x201%20g2%200x00%20i1%2039x19" },
        { "be", "f1-%20f2-%20g1%2B%20g2-%20i1%2B%20n1%2B%20n3%2B" },
        { "c0", "n1%201265x301%20n3%20100x501%20f1%207x70%20f2%2011x110%20g1%2010x201%20g2%200x00%20i1%2039x19" },
        { "c", "n1%201265x300%20n3%20100x500%20f1%20185x511%20f2%20100x601%20g1%2010x200%20g2%200x00%20i1%2039x1"
          "9" },
        { "ce", "r%3Ac1100%2C30%20n1-%20n3-%20f1%2B%20f2%2B%20g1-%20f3%2B" },
        { "d", "n1%201265x301%20n3%20100x501%20f1%20185x510%20f2%20100x600%20g1%2010x201%20g2%200x00%20i1%2039x1"
          "9" },
        { "de", "n1%2B%20n3%2B%20f1-%20f2-%20g1%2B" },
        { "e0", "n1%201265x301%20n3%20100x501%20f1%20185x511%20f2%20100x600%20g1%2010x201%20g2%200x00%20i1%2039x1"
          "9" },
        { "ee", "f1%2B" },
        { "e", "n1%201265x301%20n3%20100x501%20f1%20185x510%20f2%20100x600%20g1%2010x201%20g2%200x00%20i1%2039x1"
          "9" },
        { "ef", "f1-" },
        { "g", "n1%201265x301%20n3%20100x501%20f1%20185x510%20f2%20100x601%20g1%2010x201%20g2%200x00%20i1%2039x1"
          "9" },
        { "ge", "f2%2B%20f3-" },
        { "h", "n1%201265x301%20n3%20100x501%20f1%20185x510%20f2%20100x600%20g1%2010x201%20g2%200x00%20i1%2039x1"
          "9" },
        { "he", "f2-" },
        { "i", "n1%201265x301%20n3%20100x501%20f1%20185x510%20f2%20100x600%20g1%2010x201%20g2%2010x201%20i1%2039"
          "x19" },
        { "ie", "g2%2B" },
        { "j0", "0x00" },
        { "j", "0x00%20nw-" },
        { "k", "100x301%20nw%2B" },
        { "k1", "0x00" },
        { "k2", "100x301%20nw-%20nw%2B" },
        { "m0", "0x00" },
        { "m", "100x301%20" },
        { "o", "185x510%20auto%209px%20auto%20none" },
        { "p0", "5340" },
        { "p", "n1%201265x300%20n3%20100x500%20f1%20185x511%20f2%20100x601%20g1%2010x200%20g2%2010x200%20i1%2039"
          "x19%20660" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "displaylockauto-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/dlockauto/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/dlockauto/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_displaylockauto);
