#include "test_forced_rows.h"

/* The rows of the `uspwalk` document (fixture/uspwalk.h): URL §6.2's four list walks over an unknown name, one
   row per method, each the world only that method's own comparison over the unknown can reach. */
static void probes_uspwalk(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *want, *why; } ROWS[] = {
        { "usp-delete-unknown", "/api/uspwd", "2",
          "URL §6.2 delete(name): no world removed both `a` tuples, so the name was not compared as a fork" },
        { "usp-set-unknown", "/api/uspws", "x-2",
          "URL §6.2 set(name, value): no world set the first `a` and removed the other" },
        { "usp-getall-unknown", "/api/uspwg", "1-3",
          "URL §6.2 getAll(name): no world answered both `a` values in list order" },
        { "usp-sort-unknown", "/api/uspwo", "1-2",
          "URL §6.2 sort(): no world ordered `m` before a name that is not code unit less than it" },
    };
    unsigned i;

    for (i = 0; i < COUNTOF(ROWS); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, !!strstr(js, ROWS[i].url),
                 "NOT REACHED: the method's witness sent no record, so the document stopped before it");
        fold_row(&tt, &why, param_value_is(js, ROWS[i].url, "v", ROWS[i].want), ROWS[i].why);
        if (strcmp(ROWS[i].row, "usp-sort-unknown") == 0)
            fold_row(&tt, &why, param_value_is(js, ROWS[i].url, "v", "2-1"),
                     "URL §6.2 sort(): no world ordered a name that is code unit less than `m` before it");
        const Probe rows[] = { { ROWS[i].row, tt, ROWS[i].url, SESS_EXPLORE, why } };
        probes_append(tab, n, rows, 1);
    }
}

TF_ROWS(probes_uspwalk);
