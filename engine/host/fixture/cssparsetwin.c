#include "test_forced_rows.h"

static void probes_cssparsetwin(const char *js, Probe *tab, int *n) {
    const char *awhy = NULL, *ewhy = NULL, *ra = strstr(js, "\"_cssParseUnitsReplayed\":");
    long replayed = ra ? strtol(ra + strlen("\"_cssParseUnitsReplayed\":"), NULL, 10) : -1;
    EmittedRec r[EMITTED_REC_MAX];
    int cnt = emitted_records(js, "/api/cpt-now", r, EMITTED_REC_MAX), i, a = 1, e = 1;
    long da = -1, db = -1;

    for (i = 0; i < cnt; i++) {
        char arm[8], d[24];

        if (!tf_cpt_value(&r[i], "arm", arm, sizeof arm) || !tf_cpt_value(&r[i], "d", d, sizeof d)) continue;
        if (strcmp(arm, "a") == 0) da = strtol(d, NULL, 10);
        if (strcmp(arm, "b") == 0) db = strtol(d, NULL, 10);
    }
    fold_row(&a, &awhy, replayed > 0,
             "NOT ARMED: no flow was charged a parse unit another flow ran (`_cssParseUnitsReplayed` 0 or absent)");
    fold_row(&e, &ewhy, da >= 0 && db >= 0 && param_value_is(js, "/api/cpt-now", "c", "y"),
             "NOT REACHED: no /api/cpt-now record carrying one arm and one duration for each arm, or the sheet's "
             "color did not resolve");
    fold_row(&e, &ewhy, da >= 0 && db >= 0 && labs(da - db) <= 1,
             "the two arms' resolutions moved their clocks by more than one grid step apart, so one arm's path was "
             "charged a parse the other's was not");
    const Probe rows[] = {
        { "css-parse-twin-armed", a, "cptEl", SESS_EXPLORE, awhy },
        { "css-parse-twin-equal", e, "cptEl", SESS_EXPLORE, ewhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssparsetwin);
