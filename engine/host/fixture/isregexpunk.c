#include "test_forced_rows.h"

/* The rows of the `isregexpunk` document (fixture/isregexpunk.h): each built-in that calls ECMAScript §7.2.6
   IsRegExp runs both completions of step 3's ToBoolean over an unknown matcher, and over a RegExp the
   undefined matcher completes as step 4's slot says. Each row names the two witnesses it needs and the one
   a spec-true run never writes. */
static void probes_isregexpunk(const char *js, Probe *tab, int *n) {
    static const char *const ROWS[6][7] = {
        /* row, path, one arm, the other arm, a witness no world writes, what that witness means, and the
           statement the row is about (its key) */
        { "ir-includes", "/api/ir-inc", "irTYPE", "irDONE", "irOTHER",
          "String.prototype.includes threw something other than step 5's TypeError",
          "irCall('inc'" },
        { "ir-startswith", "/api/ir-sw", "irTYPE", "irDONE", "irOTHER",
          "String.prototype.startsWith threw something other than step 5's TypeError",
          "irCall('sw'" },
        { "ir-endswith", "/api/ir-ew", "irTYPE", "irDONE", "irOTHER",
          "String.prototype.endsWith threw something other than step 5's TypeError",
          "irCall('ew'" },
        { "ir-matchall", "/api/ir-ma", "irMAF", "irMA", "irTYPE",
          "String.prototype.matchAll threw though `flags` holds \"g\" and %Symbol.matchAll% is callable",
          "irCall('ma'" },
        { "ir-replaceall", "/api/ir-ra", "irTYPE", "irRA", "irRAF",
          "String.prototype.replaceAll reached %Symbol.replace% after reading `flags` \"i\", which step 3.b.iii "
          "refuses",
          "irCall('ra'" },
        { "ir-slot", "/api/ir-slot", "irTYPEU", "irDONED", "irDONEU",
          "String.prototype.includes completed over a RegExp whose matcher is undefined, though IsRegExp "
          "step 4 answers true for its [[RegExpMatcher]] slot",
          "irCall('slot'" },
    };
    const char *why[6] = { NULL, NULL, NULL, NULL, NULL, NULL };
    int tt[6] = { 1, 1, 1, 1, 1, 1 };
    Probe rows[6];
    for (int i = 0; i < 6; i++) {
        fold_row(&tt[i], &why[i], param_value_is(js, ROWS[i][1], "w", ROWS[i][2]) &&
                                  param_value_is(js, ROWS[i][1], "w", ROWS[i][3]),
                 "NOT BOTH ARMS: one of IsRegExp's two completions over the unknown matcher left no witness "
                 "fetch, so step 3's ToBoolean was not asked as a fork");
        fold_row(&tt[i], &why[i], param_value_count_of(js, ROWS[i][1], "w", ROWS[i][4]) == 0, ROWS[i][5]);
        rows[i] = (Probe){ ROWS[i][0], tt[i], ROWS[i][6], SESS_EXPLORE, why[i] };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_isregexpunk);
