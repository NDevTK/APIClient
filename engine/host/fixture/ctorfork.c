#include "test_forced_rows.h"

/* The rows of the `ctorfork` document (fixture/ctorfork.h). */
static void probes_ctorfork(const char *js, Probe *tab, int *n) {
    const char *ctorfork_why = NULL;
    int ctorfork_tt = 1;
    FORK_ROW(js, &ctorfork_tt, &ctorfork_why, "/api/ctorsuper", "w",
             "a fork inside a new.target `prototype` trap under super(a, b)", "A", "B");
    fold_value_only(&ctorfork_tt, &ctorfork_why, js, "/api/ctorsuper", "v", "xy",
                    "a world of the super() construct forked in its new.target's `prototype` trap did not receive the "
                    "arguments `x`, `y`: /api/ctorsuper's `v` is not exactly `xy`, so the sibling read its borrowed "
                    "argument window somewhere other than its own copy of the derived constructor's operand stack");
    FORK_ROW(js, &ctorfork_tt, &ctorfork_why, "/api/ctorrefl", "w",
             "a fork inside a new.target `prototype` trap under Reflect.construct", "C", "D");
    fold_value_only(&ctorfork_tt, &ctorfork_why, js, "/api/ctorrefl", "v", "xy",
                    "a world of the Reflect.construct forked in its new.target's `prototype` trap did not receive the "
                    "arguments `x`, `y`: /api/ctorrefl's `v` is not exactly `xy`, so the sibling's owned argument "
                    "block is not its own copy");
    const Probe rows[] = {
        { "ctor-fork", ctorfork_tt, "/api/ctorsuper", SESS_EXPLORE, ctorfork_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ctorfork);
