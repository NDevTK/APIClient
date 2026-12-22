#include "test_forced_rows.h"

/* The rows of the `slotunk` document (fixture/slotunk.h): a built-in's receiver check over an unknown carrier
   answers by the carrier's types, and forks where an Object may or may not hold the slot. */
static void probes_slotunk(const char *js, Probe *tab, int *n) {
    const char *sy_why = NULL; int sy_tt = 1;
    fold_row(&sy_tt, &sy_why, param_value_is(js, "/api/su-sym", "w", "suSTRING"),
             "no /api/su-sym?w=suSTRING record: Symbol.prototype.toString over a carrier `typeof` narrowed to a "
             "Symbol did not return a String on any flow");
    fold_row(&sy_tt, &sy_why, param_value_count_of(js, "/api/su-sym", "w", "suTHREW") == 0 &&
                              param_value_count_of(js, "/api/su-sym", "w", "suOTHER") == 0,
             "Symbol.prototype.toString over a carrier `typeof` narrowed to a Symbol threw or answered no String "
             "on some flow, though ThisSymbolValue's step 1 returns a Symbol carrier itself");
    const char *dt_why = NULL; int dt_tt = 1;
    fold_row(&dt_tt, &dt_why, param_value_is(js, "/api/su-date", "w", "suSTRING") &&
                              param_value_is(js, "/api/su-date", "w", "suTYPE"),
             "toISOString over an unknown that `instanceof Date` held for did not run both completions of "
             "RequireInternalSlot ( dateObj, [[DateValue]] ): the String arm and the TypeError arm");
    fold_row(&dt_tt, &dt_why, param_value_count_of(js, "/api/su-date", "w", "suOTHER") == 0,
             "a /api/su-date?w=suOTHER record: toISOString over an unknown carrier threw something that is neither "
             "RequireInternalSlot's TypeError nor step 4's RangeError");
    const char *nm_why = NULL; int nm_tt = 1;
    fold_row(&nm_tt, &nm_why, param_value_is(js, "/api/su-num", "w", "suTYPE") &&
                              param_value_count_of(js, "/api/su-num", "w", "suVALUE") == 0,
             "Number.prototype.valueOf over a carrier `typeof` narrowed to a String returned on some flow, or threw "
             "on none: ThisNumberValue holds no Number for a String");
    const char *ob_why = NULL; int ob_tt = 1;
    fold_row(&ob_tt, &ob_why, param_value_is(js, "/api/su-obj", "w", "suSTRING") &&
                              param_value_is(js, "/api/su-obj", "w", "suTYPE"),
             "Symbol.prototype.toString over a carrier `typeof` narrowed to an Object did not run both "
             "completions of ThisSymbolValue: the String arm (a Symbol wrapper) and the TypeError arm");
    fold_row(&ob_tt, &ob_why, param_value_count_of(js, "/api/su-obj", "w", "suOTHER") == 0,
             "a /api/su-obj?w=suOTHER record: Symbol.prototype.toString over an Object carrier threw something "
             "other than ThisSymbolValue's TypeError, or returned no String");
    const Probe rows[] = {
        { "su-symbol", sy_tt, "/api/su-sym", SESS_EXPLORE, sy_why },
        { "su-date", dt_tt, "/api/su-date", SESS_EXPLORE, dt_why },
        { "su-number", nm_tt, "/api/su-num", SESS_EXPLORE, nm_why },
        { "su-object", ob_tt, "/api/su-obj", SESS_EXPLORE, ob_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_slotunk);
