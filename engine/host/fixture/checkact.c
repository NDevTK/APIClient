#include "test_forced_rows.h"

/* The rows of the `checkact` document (fixture/checkact.h): each record states the click that reaches it, and the
   state its listener reads is the one that click left. */
static void probes_checkact(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *key, *at, *param, *want, *act; bool only; } R[] = {
        { "checkact-box", "function caBoxChange", "/api/ca/box", "on", "true",
          "\"kind\":\"click\",\"target\":\"#caBox\"", false },
        { "checkact-trusted", "function caBoxChange", "/api/ca/box", "t", "true",
          "\"kind\":\"click\",\"target\":\"#caBox\"", true },
        { "checkact-radio", "function caRadChange", "/api/ca/radio", "s", "falsetrue",
          "\"kind\":\"click\",\"target\":\"#caRad2\"", true },
        { "checkact-label", "function caTermsChange", "/api/ca/terms", "on", "true",
          "\"kind\":\"click\",\"target\":\"#caLab\"", false },
    };

    static char said[COUNTOF(R)][1200];

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL,
                 "NOT REACHED: no click fired the change listener that makes this request");
        fold_row(&tt, &why, sq_witness_has(js, R[i].at, R[i].act, NULL),
                 rr_why(js, R[i].at, "no witness of the request states the click that reaches it", said[i],
                        sizeof said[i]));
        /* A second click in one world leaves a checkbox unchecked, so its records hold both values. */
        fold_row(&tt, &why, param_value_is(js, R[i].at, R[i].param, R[i].want),
                 "the listener read another state than the click left");
        if (R[i].only)
            fold_value_only(&tt, &why, js, R[i].at, R[i].param, R[i].want,
                            "the listener read another state than the click left");
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }

    const char *why = NULL; int tt = 1;
    FORK_ROW(js, &tt, &why, "/api/ca/world", "h", "the handler property a click runs", "kept_first", "set_second");
    fold_row(&tt, &why, sq_witness_has(js, "/api/ca/world", "\"kind\":\"click\",\"target\":\"#caWorld\"", NULL),
             "no witness of the request states the click that runs the handler");
    fold_row(&tt, &why, param_value_count_of(js, "/api/ca/world", "h", "kept_second") == 0 &&
                        param_value_count_of(js, "/api/ca/world", "h", "set_first") == 0,
             "a click ran the handler the other world set");
    const Probe world[] = { { "checkact-world", tt, "function caWorldSecond", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_checkact);
