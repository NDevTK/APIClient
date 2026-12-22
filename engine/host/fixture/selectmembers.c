#include "test_forced_rows.h"

/* The rows of the `selectmembers` document (fixture/selectmembers.h): what Chrome for Testing 159.0.8154.112 sends,
   with the two arms of the fork under the fragments that take them. */
static void probes_selectmembers(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *key, *want, *why; } R[] = {
        { "select-value", "/api/smValue", NULL, "a.b.c_1_b_select-one1B",
          "HTML §4.10.7: `select.value = \"b\"` did not select the option whose value it is" },
        { "select-index", "/api/smIndex", NULL, "a.b.c_2_c_2", "HTML §4.10.7: `select.selectedIndex = 2`" },
        { "select-none", "/api/smNone", NULL, "a.b.c_-1__0",
          "HTML §4.10.7: a value no option has leaves no option selected, a select of display size 1 included" },
        { "select-none-ends", "/api/smReset", NULL, "a.b.c.n_0_a_nnull",
          "HTML §4.10.10's insertion steps select the first option again" },
        { "select-length-grows", "/api/smGrow", NULL, "a.b.c.._0_a_5", "HTML §2.6.4.3's length setter, growing" },
        { "select-length-zero", "/api/smClear", NULL, "_-1__0", "HTML §2.6.4.3's length setter, emptying" },
        { "options-append", "/api/smAppend", NULL, "a.b.c.d_3_d",
          "HTML §2.6.4.3's indexed setter at the list's length, with an option whose selectedness is true" },
        { "options-set-index", "/api/smSet", NULL, "r.c_0_r", "HTML §2.6.4.3's indexed setter, replacing and null" },
        { "options-add-remove", "/api/smAdd", NULL, "m.a.n.c_1_a", "HTML §2.6.4.3's add and remove" },
        { "select-multiple", "/api/smMultiple", NULL, "a.b.c_0_a_select-multiple30",
          "HTML §4.10.7: the default option stays selected when `multiple` is added" },
        { "option-selected-exclusive", "/api/smExclusive", NULL, "a.b.c_0_a",
          "HTML §4.10.7: selecting an option before the selected one did not unselect it" },
        { "option-text", "/api/smText", NULL, "x y.b.c_0_x y_10", "HTML §4.10.10's text and the named getter" },
        { "options-set-type", "/api/smType", NULL, "a.b.c_0_a_TypeError",
          "Web IDL §3.9.7: a value that is no option was accepted at an index" },
        { "select-fork-long", "/api/smFork/4a", "/api/smFork/", "a.b.c.long_0_a",
          "the fork's first arm read a list of options it did not build" },
        { "select-fork-short", "/api/smFork/4short", "/api/smFork/", "short.a.b.c_1_a",
          "the fork's second arm read a list of options it did not build" },
    };
    static const char *const MATCHES[] = { "-1", "0", "1", "2" };
    Probe rows[COUNTOF(R) + 1];
    char quoted[64];
    const char *why = NULL;
    int tt = 1;
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row with a key is an arm's own. */
        fold_row(&t, &w, R[i].key ? param_value_is(js, R[i].addr, "v", R[i].want)
                                  : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, R[i].key ? R[i].key : R[i].addr, SESS_EXPLORE, w };
    }
    for (i = 0; i < COUNTOF(MATCHES); i++) {
        snprintf(quoted, sizeof quoted, "\"/api/smUnknown/%s\"", MATCHES[i]);
        fold_row(&tt, &why, !!strstr(js, quoted),
                 "an unknown assigned as `value` did not fork over each option it can match and none");
    }
    rows[COUNTOF(R)] = (Probe){ "select-value-unknown", tt, "/api/smUnknown/", SESS_EXPLORE, why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_selectmembers);
