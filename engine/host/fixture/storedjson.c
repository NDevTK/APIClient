#include "test_forced_rows.h"

/* The rows of the `storedjson` document (fixture/storedjson.h). */
static void probes_storedjson(const char *js, Probe *tab, int *n) {
    static const struct { const char *name, *value; } KEPT[] = {
        { "n", "4" }, { "len", "5" }, { "t", "string" }, { "last", "2" }, { "same", "true" }
    };
    const char *kept_why = NULL, *hand_why = NULL;
    int kept_tt = 1, hand_tt = 1;
    char other[64];

    for (size_t i = 0; i < COUNTOF(KEPT); i++) {
        fold_row(&kept_tt, &kept_why, param_value_count_of(js, "/api/sjs-kept", KEPT[i].name, KEPT[i].value) > 0,
                 "a text the page stringified and parsed again lost what the page put into it");
        fold_row(&kept_tt, &kept_why,
                 param_values_other(js, "/api/sjs-kept", KEPT[i].name, KEPT[i].value, other, sizeof other) == 0,
                 "a text the page stringified was parsed into a structure the page did not write");
    }
    fold_row(&kept_tt, &kept_why, param_value_count_of(js, "/api/sjs-one", "n", "2") > 0 &&
                                      param_values_other(js, "/api/sjs-one", "n", "2", other, sizeof other) == 0,
             "an object with a member no example gives was parsed again with another number of keys");
    fold_row(&hand_tt, &hand_why, emitted_record_has(js, "/api/sjs-injected", "\"door\":\"fetch\""),
             "an unknown joined into a JSON text by hand added no key to it");
    fold_row(&hand_tt, &hand_why, emitted_record_has(js, "/api/sjs-threw", "\"door\":\"fetch\""),
             "an unknown joined into a JSON text by hand never broke it");
    const Probe rows[] = {
        { "stored-json-kept", kept_tt, "/api/sjs-kept", SESS_EXPLORE, kept_why },
        { "stored-json-by-hand", hand_tt, "/api/sjs-injected", SESS_EXPLORE, hand_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storedjson);
