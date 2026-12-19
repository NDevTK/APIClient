#include "test_forced_rows.h"

/* The rows of the `poisonro` document (fixture/poisonro.h), one per report: on the undriven run every probe
   created its own member over the non-writable ones the page put on %Array.prototype% and %Object.prototype%.
   The expected strings are Chrome for Testing 155.0.8059.84's report of the same script. */
static void probes_poisonro(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *probes; } R[] = {
        { "poisonro-sync", "/api/poisonro-sync",
          "json-1.split-1.exec-1.map-1.from-1.entries-1.spread-1.dom-1.rect-1.encode-1.headers-1.push-1.req-1." },
        { "poisonro-async", "/api/poisonro-async",
          "json-1.split-1.exec-1.map-1.from-1.entries-1.spread-1.dom-1.rect-1.encode-1.headers-1.push-1.req-1."
          "timer-1.all-1.body-1.hash-1.est-1.dbs-1." },
    };
    static char why[COUNTOF(R)][768];
    size_t i;

    for (i = 0; i < COUNTOF(R); i++) {
        char got_p[512];
        int tt = 1;

        why[i][0] = '\0';
        param_undriven_values(js, R[i].at, "probes", got_p, sizeof got_p);
        if (!param_undriven_count(js, R[i].at, "probes", NULL)) {
            tt = 0;
            snprintf(why[i], sizeof why[i], "NOT REACHED: no undriven %s record, so the document aborted first", R[i].at);
        } else if (!param_value_only_undriven(js, R[i].at, "probes", R[i].probes)) {
            tt = 0;
            snprintf(why[i], sizeof why[i], "a member a define creates was lost to an inherited non-writable "
                     "property, or a probe threw: probes=%s", got_p);
        }
        const Probe rows[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, tt ? NULL : why[i] } };
        probes_append(tab, n, rows, 1);
    }
}

TF_ROWS(probes_poisonro);
