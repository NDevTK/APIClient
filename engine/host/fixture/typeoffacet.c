#include "test_forced_rows.h"

/* The rows of the `typeoffacet` document (fixture/typeoffacet.h): the string arm is reached, and the number arm
   inside it is not, because the first test fixed the member's type facet in that world; each loose-equality arm
   is reached and the typeof arm its outcome rules out is not, as is each ordering and call arm. */
static void probes_typeoffacet(const char *js, Probe *tab, int *n) {
    const char *ts_why = NULL; int ts_tt = 1;
    fold_row(&ts_tt, &ts_why, !!strstr(js, "\"/api/tf-string\""),
             "NOT REACHED: there is no /api/tf-string record, so no world took the member's string arm");
    const char *ti_why = NULL; int ti_tt = 1;
    fold_row(&ti_tt, &ti_why, !!strstr(js, "\"/api/tf-string\""),
             "NOT REACHED: the string arm never ran, so the inner test was never asked");
    fold_row(&ti_tt, &ti_why, !strstr(js, "\"/api/tf-impossible\""),
             "a world that proved the member a string took its `typeof … === 'number'` arm — the typeof outcome was "
             "not filed as the member's type facet");
    static const char *const LOOSE[7][4] = {
        { "tf-loose-null", "\"/api/tf-loose-null\"", "\"/api/tf-loose-impossible-null\"",
          "a world where `lfCfg.v == null` held took `typeof … === 'string'`: the loose equality left String open" },
        { "tf-loose-other", "\"/api/tf-loose-other\"", "\"/api/tf-loose-impossible-other\"",
          "a world where `lfCfg.v == null` failed took `typeof … === 'undefined'`: its failure did not exclude undefined" },
        { "tf-loose-five", "\"/api/tf-loose-five\"", "\"/api/tf-loose-impossible-five\"",
          "a world where `lfCfg.n == '5'` held took `typeof … === 'boolean'`: ToNumber of the token was not consulted" },
        { "tf-ord", "\"/api/tf-ord\"", "\"/api/tf-ord-impossible\"",
          "a world where `ocCfg.n > 5` held took `typeof … === 'undefined'`: the ordering did not narrow the type facet" },
        { "tf-call", "\"/api/tf-call\"", "\"/api/tf-call-impossible\"",
          "a world where `ocCfg.s.startsWith('a')` completed took `typeof … === 'number'`: the call did not narrow" },
        { "tf-concat", "\"/api/tf-concat\"", "\"/api/tf-concat-impossible\"",
          "a world took `void 0 !== 'jq' + x` false: the concatenation's String type did not decide the equality" },
        { "tf-prefix", "\"/api/tf-prefix\"", "\"/api/tf-prefix-impossible\"",
          "a world read a truthy `'abc'['jq' + x]`: the key's prefix did not decide the primitive's chain miss" },
    };
    const char *lw[7] = { NULL, NULL, NULL, NULL, NULL, NULL, NULL }; int lt[7] = { 1, 1, 1, 1, 1, 1, 1 };
    for (int i = 0; i < 7; i++) {
        fold_row(&lt[i], &lw[i], !!strstr(js, LOOSE[i][1]), "NOT REACHED: the arm's witness fetch has no record");
        fold_row(&lt[i], &lw[i], !strstr(js, LOOSE[i][2]), LOOSE[i][3]);
    }
    const Probe rows[] = {
        { "tf-string", ts_tt, "/api/tf-string", SESS_EXPLORE, ts_why },
        { "tf-no-impossible", ti_tt, "/api/tf-impossible", SESS_EXPLORE, ti_why },
        { LOOSE[0][0], lt[0], "/api/tf-loose-null", SESS_EXPLORE, lw[0] },
        { LOOSE[1][0], lt[1], "/api/tf-loose-other", SESS_EXPLORE, lw[1] },
        { LOOSE[2][0], lt[2], "/api/tf-loose-five", SESS_EXPLORE, lw[2] },
        { LOOSE[3][0], lt[3], "/api/tf-ord", SESS_EXPLORE, lw[3] },
        { LOOSE[4][0], lt[4], "/api/tf-call", SESS_EXPLORE, lw[4] },
        { LOOSE[5][0], lt[5], "/api/tf-concat", SESS_EXPLORE, lw[5] },
        { LOOSE[6][0], lt[6], "/api/tf-prefix", SESS_EXPLORE, lw[6] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_typeoffacet);
