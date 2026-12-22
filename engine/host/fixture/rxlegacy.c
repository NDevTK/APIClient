#include "test_forced_rows.h"

/* The rows of the `rxlegacy` document (fixture/rxlegacy.h): the first four are Chrome for Testing
   155.0.8059.84's answers to the same script (headless, fresh profile); the last holds in every world, since
   Chrome's one world answered t-t without a fragment and r-r with #rxq. */
static void probes_rxlegacy(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *want, *why; } want[] = {
        { "rx-initial", "/api/rx-initial", "e..", "RegExp.$1, lastMatch and input did not read \"\" before any match" },
        { "rx-exec", "/api/rx-exec", "b-ab-xab", "a match did not update RegExp.$1, lastMatch and input" },
        { "rx-input", "/api/rx-input", "set-set", "RegExp.input's setter did not write the slot $_ reads" },
        { "rx-subclass", "/api/rx-subclass", "d", "a RegExp subclass's match was not read back through RegExp.$1" },
        { "rx-setter", "/api/rx-setter", "function-set_$1-1-axaby",
          "RegExp.$1 has no setter named \"set $1\" of length 1, or a strict write to $1 or lastMatch threw or wrote" },
        { "rx-recv", "/api/rx-recv", "aaaO7",
          "a legacy static's getter or input's setter checked its receiver, which Chrome 155 does not" },
    };
    Probe rows[COUNTOF(want) + 1];
    const char *i_why = NULL; int i_tt = 1;

    for (size_t i = 0; i < COUNTOF(want); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, param_value_is(js, want[i].url, "v", want[i].want), want[i].why);
        rows[i] = (Probe){ want[i].row, tt, want[i].url, SESS_EXPLORE, why };
    }
    fold_row(&i_tt, &i_why, param_value_is(js, "/api/rx-iso", "v", "r-r") && param_value_is(js, "/api/rx-iso", "v", "t-t"),
             "NOT REACHED: the fork over the fragment did not report both arms' RegExp.$1");
    fold_row(&i_tt, &i_why, param_value_count_of(js, "/api/rx-iso", "v", "r-t") == 0 && param_value_count_of(js, "/api/rx-iso", "v", "t-r") == 0,
             "a world read another world's match through RegExp.$1: the realm's legacy statics are not per flow");
    rows[COUNTOF(want)] = (Probe){ "rx-iso", i_tt, "/api/rx-iso", SESS_EXPLORE, i_why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxlegacy);
