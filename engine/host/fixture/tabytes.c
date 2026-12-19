#include "test_forced_rows.h"

/* The rows of the `tabytes` document (fixture/tabytes.h): the for-in walk over a typed array, the read at an
   attacker-chosen key partitioning over its elements, every arm reading the baseline before its own writes, and
   each arm reading back exactly its own writes. */
static void probes_tabytes(const char *js, Probe *tab, int *n) {
    static const char *const lut[] = { "7", "8", "none" };
    const char *fi_why = NULL, *lu_why = NULL, *pr_why = NULL;
    int fi_tt = 1, lu_tt = 1, pr_tt = 1;

    fold_value_only(&fi_tt, &fi_why, js, "/api/tb-forin", "v", "01",
                    "the for-in walk over a two-element Uint8Array did not yield exactly its keys `0` and `1`");
    for (int i = 0; i < 3; i++)
        fold_row(&lu_tt, &lu_why, param_value_is(js, "/api/tb-lut", "v", lut[i]),
                 "the read of tbLut at location.hash's key did not reach an arm for each element (7, 8) and one "
                 "for none: the partition over a typed array's own keys lost an arm");
    fold_value_only(&pr_tt, &pr_why, js, "/api/tb-pre", "v", "10.20.30.40-5.0-3-z-0.0-0",
                    "an arm read something other than the baseline before its own writes: the sibling's write to a "
                    "shared buffer was left standing by a writer that did not raise the byte entry");
    const char *fk_why = NULL;
    int fk_tt = 1;
    FORK_ROW(js, &fk_tt, &fk_why, "/api/tb-fork", "v",
             "the buffer's byte entry, which isolates one arm's element writes, resize and detach from the other",
             "1.11.21.31-5.0.1-0-r-3.4-101", "2.12.22.32-5.0.0.2-0-r-5.6-102");
    const Probe rows[] = {
        { "tb-forin", fi_tt, "/api/tb-forin", SESS_EXPLORE, fi_why },
        { "tb-lut", lu_tt, "/api/tb-lut", SESS_EXPLORE, lu_why },
        { "tb-pre", pr_tt, "/api/tb-pre", SESS_EXPLORE, pr_why },
        { "tb-fork", fk_tt, "/api/tb-fork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tabytes);
