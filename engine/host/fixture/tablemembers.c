#include "test_forced_rows.h"

/* The rows of the `tablemembers` document (fixture/tablemembers.h): what Chrome for Testing 159.0.8154.112 sends, with
   the two arms of the fork under the fragments that take them. */
static void probes_tablemembers(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *key, *want, *why; } R[] = {
        { "table-rows", "/api/tmRows", NULL, "h1.d1.b1.b2.f1_2211",
          "HTML §4.9.1's rows collection's order, tBodies, rowIndex, sectionRowIndex and cellIndex" },
        { "table-insert-row", "/api/tmInsert", NULL, "h1.d1.b1.b2.f1.n_TFOOT",
          "HTML §4.9.1's insertRow with no index appends to the last row's parent" },
        { "table-edit-rows", "/api/tmEdit", NULL, "d1.n.b1.b2", "HTML §4.9.1's insertRow and deleteRow by index" },
        { "table-insert-empty", "/api/tmEmpty", NULL, "tbody_1", "HTML §4.9.1's insertRow into a table with no body" },
        { "table-create", "/api/tmCreate", NULL, "caption.tbody.thead.tbody.tbody.tfoot_true1truetrue",
          "HTML §4.9.1's createCaption, createTHead, createTFoot and createTBody" },
        { "table-set", "/api/tmSet", NULL, "thead.tbody.tbody_null", "HTML §4.9.1's tHead and tFoot setters" },
        { "table-cells", "/api/tmCell", NULL, "n.th.td", "HTML §4.9.8's insertCell and deleteCell" },
        { "table-throws", "/api/tmThrow", NULL, "IndexSizeError.IndexSizeError.HierarchyRequestError.TypeError",
          "HTML §4.9.1's exceptions" },
        { "table-fork-long", "/api/tmFork/long", "/api/tmFork/", "long.h1.d1.b1.b2.f1",
          "the fork's first arm read rows it did not insert" },
        { "table-fork-short", "/api/tmFork/h1", "/api/tmFork/", "h1.d1.b1.b2.f1.short",
          "the fork's second arm read rows it did not insert" },
    };
    static const char *const LEFT[] = { "d1.b1.b2.f1", "h1.b1.b2.f1", "h1.d1.b2.f1", "h1.d1.b1.f1", "h1.d1.b1.b2" };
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
        /* A row of the fork is an arm's own. */
        fold_row(&t, &w, R[i].key ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, R[i].key ? R[i].key : R[i].addr, SESS_EXPLORE, w };
    }
    for (i = 0; i < COUNTOF(LEFT); i++) {
        snprintf(quoted, sizeof quoted, "\"/api/tmUnknown/%s\"", LEFT[i]);
        fold_row(&tt, &why, !!strstr(js, quoted), "an unknown index of deleteRow did not fork over each row it can name");
    }
    rows[COUNTOF(R)] = (Probe){ "table-index-unknown", tt, "/api/tmUnknown/", SESS_EXPLORE, why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tablemembers);
