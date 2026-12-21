#include "test_forced_rows.h"
#include "solver/engine.h"

/* Whether a /api/oc-visit record's concrete `n` query parameter holds the value `v` among its valid values: the
   count one load read from the local shed another load stored. */
static int oc_visit_read(const char *js, const char *v) {
    static const char param[] = "\"name\":\"n\",\"location\":\"query\",\"valueClass\":\"concrete\",\"validValues\":[";
    char quoted[16];

    snprintf(quoted, sizeof quoted, "\"%s\"", v);
    for (const char *p = strstr(js, param); p; p = strstr(p + 1, param)) {
        const char *list = p + strlen(param), *end = strchr(list, ']');

        CHECK(end != NULL, "a record's validValues list is not closed");
        if (memmem(list, (size_t)(end - list), quoted, strlen(quoted))) return 1;
    }
    return 0;
}

/* The row of the `opencount` document (fixture/opencount.h): a load that changed the user agent's local shed is
   opened again, so the third load reads the count the second stored. */
static void probes_opencount(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    EngineStepUnitRuns runs;

    engine_step_unit_runs(&runs);
    fold_row(&tt, &why, oc_visit_read(js, "1"),
             "NOT REACHED: no /api/oc-visit record reads n=1, so no second load read the count the first stored");
    fold_row(&tt, &why, oc_visit_read(js, "2"),
             "NOT REACHED: no /api/oc-visit record reads n=2, so the second load's changed count offered no further "
             "open");
    fold_row(&tt, &why, runs.arms[STEP_UNIT_OPEN_AGAIN] >= 2,
             "the page was opened again fewer than twice — each load changes the local shed, which is the act's "
             "precondition after every load");
    const Probe rows[] = { { "opencount", tt, "ocN", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_opencount);
