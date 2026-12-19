#include "test_forced_rows.h"

/* The rows of the `toboolask` document. */
static void probes_toboolask(const char *js, Probe *tab, int *n) {
    /* §7.4.7 IteratorComplete is ToBoolean of `done`; over an unknown each sequence forks, so one world takes the
       first value (c=1) and the other takes none (c=0). The spread is the consume machine's, the others are the
       for-of tail, the async-from-sync unpack and the Promise combinators' walk. /api/dndesc is §6.2.6.5
       ToPropertyDescriptor's ToBoolean of an unknown `enumerable`: Object.keys sees the key (c=1) or not (c=0).
       /api/dnhasdesc is its step 4 over step 3's unknown HasProperty answer, read off an unknown prototype. */
    const char *dndone_why = NULL; int dndone_tt = 1;
    static const char *const dn_urls[] = { "/api/dnspread", "/api/dnfor", "/api/dnawait", "/api/dnall",
                                           "/api/dndesc", "/api/dnhasdesc" };

    for (size_t k = 0; k < COUNTOF(dn_urls); k++) {
        fold_row(&dndone_tt, &dndone_why, param_value_count(js, dn_urls[k], "c") > 0,
                 "NOT REACHED: a sequence over an iterator with an unknown `done` sent no record");
        fold_row(&dndone_tt, &dndone_why,
                 param_value_is(js, dn_urls[k], "c", "0") && param_value_is(js, dn_urls[k], "c", "1"),
                 "a sequence over an iterator with an unknown `done` did not count both 0 and 1 values, so its "
                 "ToBoolean of `done` did not fork");
    }
    static const char *const dn_traps[] = { "/api/dnhas", "/api/dnset", "/api/dngopd" };

    for (size_t k = 0; k < COUNTOF(dn_traps); k++)
        fold_row(&dndone_tt, &dndone_why,
                 param_value_is(js, dn_traps[k], "c", "true") && param_value_is(js, dn_traps[k], "c", "false"),
                 "a Proxy trap or a descriptor's field returning an unknown did not answer both true and false, "
                 "so the ToBoolean of it did not fork");
    fold_row(&dndone_tt, &dndone_why,
             param_value_is(js, "/api/dnwith", "c", "inner") && param_value_is(js, "/api/dnwith", "c", "outer"),
             "a `with` over an unknown object did not resolve its name both on the object and past it, so "
             "HasBinding's ToBoolean of the unknown HasProperty answer did not fork");
    const Probe rows[] = {
        { "tobool-ask", dndone_tt, "__tfDnFor", SESS_EXPLORE, dndone_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_toboolask);
