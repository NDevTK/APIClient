#include "test_forced_rows.h"

/* The rows of the `shadowcascade` document (fixture/shadowcascade.h), one a statement of the page's. */
static void probes_shadowcascade(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "host", "10_-auto_-auto_13.14.14-16_-18_-auto_-23_-auto_25.auto.26-29_27.30-31_33.33-auto_-auto_-38_38-42"
          "_auto-auto_45.44" },
        { "slotted", "50.51.52.54.55.50.auto.60._58.58..58.57" },
        { "context", "3.71.5.73.7.75.3.4_3.86.80.83_82.auto.87" },
        { "pseudo", "94.auto.91.92.92.auto.93.auto.92..93." },
        { "text", "%3Ahost%7C%3A%3Aslotted(.b)%7C%3Ahost-context(.c)%20%3E%20i%7C%3A%3Aslotted(q)%3A%3Abefore%7C0%7"
          "C0%7C1%7C1%7C0%7Cfalse%7Ctrue%7Ctrue%7Ctrue%7Ctrue%7Cfalse" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "shcas-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/shcas/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the trees' winning declarations are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/shcas/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shadowcascade);
