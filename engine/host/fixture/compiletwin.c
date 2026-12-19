#include "test_forced_rows.h"

/* The rows of the compile twin documents (fixture/compiletwin.h), one pair per document. -armed: a flow was charged
   compile work another flow's stints ran (`compilePaidWork`). -equal: each arm reported on a record of its own
   and the two durations (in tenths of a millisecond) are within one grid step of
   each other, so the arm that found the parse held was charged what the arm that ran it was. */
static void probes_compiletwin(const char *js, Probe *tab, int *n) {
    static const struct { const char *armed, *equal, *path, *key; } D[] = {
        { "compile-twin-armed", "compile-twin-equal", "/api/ctw-cls", "ctw-cls" },
        { "compile-twin-module-armed", "compile-twin-module-equal", "/api/ctw-mod", "ctw-mod" },
    };
    const char *ra = strstr(js, "\"compilePaidWork\":");
    long paid = ra ? strtol(ra + strlen("\"compilePaidWork\":"), NULL, 10) : -1;

    for (int k = 0; k < (int)COUNTOF(D); k++) {
        const char *awhy = NULL, *ewhy = NULL;
        EmittedRec r[EMITTED_REC_MAX];
        int cnt = emitted_records(js, D[k].path, r, EMITTED_REC_MAX), i, a = 1, e = 1;
        long da = -1, db = -1;

        for (i = 0; i < cnt; i++) {
            char arm[8], d[24];

            if (!tf_cpt_value(&r[i], "arm", arm, sizeof arm) || !tf_cpt_value(&r[i], "d", d, sizeof d)) continue;
            if (strcmp(arm, "a") == 0) da = strtol(d, NULL, 10);
            if (strcmp(arm, "b") == 0) db = strtol(d, NULL, 10);
        }
        fold_row(&a, &awhy, paid > 0,
                 "NOT ARMED: no flow was charged compile work another flow's stints ran (`compilePaidWork` 0 or "
                 "absent)");
        fold_row(&e, &ewhy, da >= 0 && db >= 0,
                 "NOT REACHED: no record carrying one arm and one duration for each arm");
        fold_row(&e, &ewhy, da >= 0 && db >= 0 && labs(da - db) <= 1,
                 "the two arms' spans across the program's compile moved their clocks by more than one grid step "
                 "apart, so one arm's path was charged a compile the other's was not");
        const Probe rows[] = {
            { D[k].armed, a, D[k].key, SESS_EXPLORE, awhy },
            { D[k].equal, e, D[k].key, SESS_EXPLORE, ewhy },
        };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_compiletwin);
