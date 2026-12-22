#include "test_forced_rows.h"

/* The rows of the `byobmin` document (fixture/byobmin.h). */
static void probes_byobmin(const char *js, Probe *tab, int *n) {
    const char *bs_reach_why = NULL;
    int bs_reach = 1;
    fold_value_only(&bs_reach, &bs_reach_why, js, "/api/bsreach", "d", "ok",
                    "the BYOB read statement did not begin. /api/bsreach's `d` is not exactly `ok`, and its TWO "
                    "readings are told apart by the record itself: NO /api/bsreach record at all means no flow "
                    "reached this statement in this run, so every `bs-min` clause below is about how far the run got "
                    "and not about Streams §4.5.3; a record whose `d` carries `no` means the try block threw before "
                    "the read, and its `n` param NAMES the constructor that is missing — that is this fixture asking "
                    "for a capability, not §4.5.3 answering wrongly");
    const char *bsmin_why = NULL;
    int bsmin_tt = 1;
    fold_row(&bsmin_tt, &bsmin_why, bs_reach, bs_reach_why);
    FORK_ROW(js, &bsmin_tt, &bsmin_why, "/api/bsmin", "w",
             "Streams §4.5.3's read over an unknown `min`: step 4's TypeError, steps 5.1/6.1's RangeError and "
             "the pull-into that survives both are three worlds of ONE read",
             "read", "TypeError", "RangeError");
    fold_row(&bsmin_tt, &bsmin_why, param_value_only_undriven(js, "/api/bsdone", "d", "false"),
                    "the pulling world settled without a chunk: /api/bsdone's `d` is not exactly `false`. Read it "
                    "against /api/bsmin's `w` — with `read` present this is §4.9.5's fill answering `done` true or "
                    "answering twice, and with `read` absent it is the clause above's lost world showing up a "
                    "second time");
    const Probe rows[] = {
        { "bs-reach", bs_reach, "bsMin", SESS_EXPLORE, bs_reach_why },
        { "bs-min", bsmin_tt, "bsMin", SESS_EXPLORE, bsmin_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_byobmin);
