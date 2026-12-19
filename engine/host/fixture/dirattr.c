#include "test_forced_rows.h"

/* The rows of the `dirattr` document (fixture/dirattr.h): an inline-block's left edge, and `direction_unicodeBidi`
   from getComputedStyle; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_dirattr(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "r1", "200", "HTML §15.3.5: `[dir]:dir(rtl) { direction: rtl }` does not start a line at the right" },
        { "l1", "0", "HTML §15.3.5: a `dir=ltr` block does not start its line at the left" },
        { "i1", "200", "CSS Writing Modes 4: `direction` is not inherited by a block with no `dir`" },
        { "n1", "0", "a block with no `dir` in a left-to-right document does not start at the left" },
        { "r", "rtl_isolate", "HTML §15.3.5: `[dir=rtl i]` is not `direction: rtl; unicode-bidi: isolate`" },
        { "l", "ltr_isolate", "HTML §15.3.5: `[dir=ltr i]` is not `direction: ltr; unicode-bidi: isolate`" },
        { "i2", "rtl_isolate", "HTML §15.3.5: a `div` is not `unicode-bidi: isolate`, or did not inherit rtl" },
        { "n", "ltr_isolate", "HTML §15.3.5: a `div` with no `dir` is not ltr and `unicode-bidi: isolate`" },
        { "b", "ltr_isolate", "HTML §15.3.5: a `p` is not `unicode-bidi: isolate`" },
        { "b1", "rtl_isolate", "HTML §15.3.5: `bdi:dir(rtl)` over Arabic text is not rtl" },
    };
    const char *da_why = NULL; int da_tt = !!strstr(js, "\"/api/dirattr\"");
    unsigned i;

    fold_row(&da_tt, &da_why, da_tt,
             "NOT REACHED: there is no /api/dirattr record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&da_tt, &da_why, param_value_is(js, "/api/dirattr", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "dir-attribute", da_tt, "/api/dirattr", SESS_EXPLORE, da_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dirattr);
