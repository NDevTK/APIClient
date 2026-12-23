#include "test_forced_rows.h"

/* The rows of the `storednamed` document (fixture/storednamed.h). */
static void probes_storednamed(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *sink, *src, *key, *missing; } FIRE[] = {
        { "sn-member-fired", "innerHTML", "localStorage[\\\"snItem\\\"]", "snItem",
          "[{\"kind\":\"state\",\"name\":\"localStorage[\\\"snItem\\\"]\"}]" },
        { "sn-computed-fired", "eval", "localStorage[\\\"snRun\\\"]", "snKey",
          "[{\"kind\":\"state\",\"name\":\"localStorage[\\\"snRun\\\"]\"}]" },
    };
    const char *none_why = NULL, *in_why = NULL, *own_why = NULL, *why[COUNTOF(FIRE)] = { NULL };
    int none = 1, in = 1, own = 1, ok[COUNTOF(FIRE)];
    Probe rows[COUNTOF(FIRE) + 3];
    char src[256];

    for (size_t i = 0; i < COUNTOF(FIRE); i++) {
        ok[i] = 1;
        fold_row(&ok[i], &why[i], s_rooted_source(js, FIRE[i].sink, FIRE[i].src, src, sizeof src) &&
                                      s_forced(js, FIRE[i].sink, src, NULL, FIRE[i].missing),
                 "NOT REACHED, or the item's payload did not run, or its search does not state the state it is missing");
        rows[i] = (Probe){ FIRE[i].row, ok[i], FIRE[i].key, SESS_EXPLORE, why[i] };
    }
    fold_row(&none, &none_why, param_value_count_of(js, "/api/sn-none", "t", "undefined") > 0,
             "NOT REACHED, or an item nobody stored does not read as undefined");
    fold_row(&in, &in_why, param_value_count_of(js, "/api/sn-in", "has", "true") > 0 &&
                               param_value_count_of(js, "/api/sn-in", "has", "false") > 0,
             "NOT REACHED, or `in` does not ask whether an earlier visit stored the item");
    fold_row(&own, &own_why, param_value_only_all(js, "/api/sn-own", "g", "function") &&
                                 param_value_only_all(js, "/api/sn-own", "s", "undefined") &&
                                 param_value_only_all(js, "/api/sn-mine", "v", "own"),
             "NOT REACHED, or a name of Storage's own, a session item or an item the page wrote is unknown");
    rows[COUNTOF(FIRE)] = (Probe){ "sn-absent", none, "/api/sn-none", SESS_EXPLORE, none_why };
    rows[COUNTOF(FIRE) + 1] = (Probe){ "sn-in", in, "/api/sn-in", SESS_EXPLORE, in_why };
    rows[COUNTOF(FIRE) + 2] = (Probe){ "sn-own", own, "/api/sn-own", SESS_EXPLORE, own_why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storednamed);
