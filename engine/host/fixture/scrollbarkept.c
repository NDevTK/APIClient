#include "test_forced_rows.h"

/* The rows of the `scrollbarkept` document (fixture/scrollbarkept.h), one a statement of the page's. */
static void probes_scrollbarkept(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "w", "empty%3A1280%2C720%2C720%7Cband%3A1280%2C720%2C720%7Ctall%3A1265%2C720%2C1640%7Cband%20after%20t"
          "all%3A1265%2C720%2C730%7Cone%3A1280%2C720%2C720%7Cband%20after%20one%3A1280%2C720%2C720" },
        { "e", "band%3A100%2C50%2C100%2C50%7Ctall%3A85%2C50%2C85%2C160%7Cband%20after%20tall%3A85%2C50%2C85%2C60"
          "%7Cover%3A85%2C49%2C85%2C60%7Cband%20after%20over%3A85%2C50%2C85%2C60%7Cfits%20beside%3A100%2C61"
          "%2C100%2C61%7Cband%20again%3A100%2C50%2C100%2C50" },
        { "x", "exact%3A100%2C50%2C100%2C50%7Chigh%3A85%2C35%2C100%2C60%7Cexact%20after%20high%3A100%2C50%2C100%"
          "2C50%7Cwide%3A85%2C35%2C110%2C50%7Cexact%20after%20wide%3A100%2C50%2C100%2C50%7Cboth%3A85%2C35%2"
          "C110%2C60%7Cexact%20after%20both%3A100%2C50%2C100%2C50%7Cnarrow%20after%20both%3A100%2C50%2C100%"
          "2C50%7Chigh%20after%20both%3A85%2C35%2C90%2C60%7Cbeside%3A100%2C50%2C100%2C50" },
        { "s", "scroll%3A85%2C35%2C85%2C40%7Cscroll%20fits%3A100%2C35%2C100%2C35%7Cscroll%20over%3A85%2C35%2C85%"
          "2C36%7Cscroll%20fits%20after%3A100%2C35%2C100%2C35" },
        { "f", "85%2C50%2C60" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "scrollbarkept-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/kept/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/kept/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollbarkept);
