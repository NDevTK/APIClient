#include "test_forced_rows.h"

/* The rows of the `isarraytype` document: IsArray over an unknown whose type set holds no Object answers false
   (solver/concolic.c's concolic_isarray_hook), and over one that may be an Object keeps both arms. */
static void probes_isarraytype(const char *js, Probe *tab, int *n) {
    const char *str_why = NULL, *obj_why = NULL;
    int str_tt = 1, obj_tt = 1;

    fold_row(&str_tt, &str_why, emitted_record_has(js, "/api/ia-b1", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/ia-b1 record, so no flow tested IsArray over get()'s found arm");
    fold_row(&str_tt, &str_why, !strstr(js, "\"/api/ia-a1\""),
             "a /api/ia-a1 record exists: IsArray over a String-typed unknown took an arm where it is an Array");
    fold_row(&obj_tt, &obj_why,
             emitted_record_has(js, "/api/ia-a2", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/ia-b2", "\"door\":\"fetch\""),
             "IsArray over a JSON.parse result, which may be an Array, lost one of its arms");
    const char *fac_why = NULL;
    int fac_tt = 1;

    fold_row(&fac_tt, &fac_why, emitted_record_has(js, "/api/ia-b3", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/ia-b3 record, so no flow took the arm where `typeof iaRec.f` is \"boolean\"");
    fold_row(&fac_tt, &fac_why, !strstr(js, "\"/api/ia-a3\""),
             "a /api/ia-a3 record exists: IsArray over a member its type facet proved a Boolean took the Array arm");
    const char *mem_why = NULL;
    int mem_tt = 1;

    fold_row(&mem_tt, &mem_why, emitted_record_has(js, "/api/ia-m3", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/ia-m3 record, so no flow read a member of `iaRec.f` on its Boolean arm");
    fold_row(&mem_tt, &mem_why, param_value_count_of(js, "/api/ia-m3", "x", "1") == 0,
             "a /api/ia-m3 record carries x=1: a member read off a value whose example the flow's type facet "
             "contradicts took the contradicted Object's member as its example (concolic.c's record_example)");
    const char *key_why = NULL;
    int key_tt = 1;
    char key_other[64];

    fold_row(&key_tt, &key_why, param_env_arm_is(js, "/api/ia-k3", "n", "0"),
             "NOT REACHED: no /api/ia-k3 record with n=0, so no flow answered Object.keys over `iaRec.f` on its "
             "Boolean arm as a Boolean's empty list");
    fold_row(&key_tt, &key_why, param_values_other(js, "/api/ia-k3", "n", "0", key_other, sizeof key_other) == 0,
             "a /api/ia-k3 record carries an n other than 0: Object.keys over a value its type facet proved a "
             "Boolean forked its own-key set (concolic.c's own_keys_pred) instead of answering from the type");
    const Probe rows[] = {
        { "isarraytype-string", str_tt, "iaV", SESS_EXPLORE, str_why },
        { "isarraytype-json", obj_tt, "iaJ", SESS_EXPLORE, obj_why },
        { "isarraytype-facet", fac_tt, "iaRec", SESS_EXPLORE, fac_why },
        { "isarraytype-facet-member", mem_tt, "iaRec", SESS_EXPLORE, mem_why },
        { "isarraytype-facet-keys", key_tt, "iaRec", SESS_EXPLORE, key_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_isarraytype);
