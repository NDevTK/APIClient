#include "test_forced_rows.h"

/* The rows of the `poisonset` document (fixture/poisonset.h), one per report: on the undriven run no setter the
   page put on %Array.prototype% or %Object.prototype% ran, and every probe answered its value. A row's reason
   carries the values the run reported. */
static void probes_poisonset(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *probes; } R[] = {
        { "poisonset-sync", "/api/poisonset-sync",
          "json-1.split-1.exec-1.map-1.from-1.entries-1.spread-1.dom-1.rect-1.encode-1.headers-1.push-1.frame-1." },
        { "poisonset-async", "/api/poisonset-async",
          "json-1.split-1.exec-1.map-1.from-1.entries-1.spread-1.dom-1.rect-1.encode-1.headers-1.push-1.frame-1."
          "timer-1.all-1.body-1.hash-1." },
    };
    static char why[COUNTOF(R)][768];
    size_t i;

    for (i = 0; i < COUNTOF(R); i++) {
        char got_s[256], got_p[512];
        int tt = 1;

        why[i][0] = '\0';
        param_undriven_values(js, R[i].at, "setters", got_s, sizeof got_s);
        param_undriven_values(js, R[i].at, "probes", got_p, sizeof got_p);
        if (!param_undriven_count(js, R[i].at, "setters", NULL)) {
            tt = 0;
            snprintf(why[i], sizeof why[i], "NOT REACHED: no undriven %s record, so the document aborted first", R[i].at);
        } else if (!param_value_only_undriven(js, R[i].at, "setters", "none")) {
            tt = 0;
            snprintf(why[i], sizeof why[i], "a setter the page put on a prototype ran inside the browser's own "
                     "bookkeeping or a CreateDataPropertyOrThrow step (ECMA-262 §7.3.6); setters=%s", got_s);
        } else if (!param_value_only_undriven(js, R[i].at, "probes", R[i].probes)) {
            tt = 0;
            snprintf(why[i], sizeof why[i], "a probe answered wrong (0) or threw (E): probes=%s", got_p);
        }
        const Probe rows[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, tt ? NULL : why[i] } };
        probes_append(tab, n, rows, 1);
    }
}

TF_ROWS(probes_poisonset);
