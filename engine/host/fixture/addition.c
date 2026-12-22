#include "test_forced_rows.h"

/* Whether one record whose address begins with `prefix` holds `needle`. */
static int emitted_record_prefix_has(const char *js, const char *prefix, const char *needle) {
    EmittedRec r[EMITTED_REC_MAX];
    size_t m = strlen(needle);
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;
    const char *p;

    for (i = 0; i < n; i++)
        for (p = r[i].b; p + m <= r[i].b + r[i].n; p++)
            if (memcmp(p, needle, m) == 0) return 1;
    return 0;
}

/* The rows of the `addition` document (fixture/addition.h). */
static void probes_addition(const char *js, Probe *tab, int *n) {
    /* `addpos` and `addneg`: the sum forks. `v1000000`: the numeric arm added. `r1920`: the string arm did not. */
    const char *addfork_why = NULL;
    int addfork_tt = 1;

    FORK_ROW(js, &addfork_tt, &addfork_why, "/api/addfork", "v",
             "§13.15.3 step 1.c keeping the SUM unknown — an arm that answered with a bare number would "
             "decide the branch and lose one of the two endpoints",
             "addpos", "addneg");
    const char *addnum_why = NULL;
    int addnum_tt = 1;

    fold_row(&addnum_tt, &addnum_why, emitted_record_prefix_has(js, "/api/addnum/", "\"v1000000\""),
             "§6.1.6.1.7 Number::add ( x, y ) did not leave `v1000000` on the /api/addnum/ record: either "
             "there is no such record at all (the statement never ran) or the segment came back "
             "`v19200998080`, which is what a STRING concatenation leaves when `num` did not cancel");
    const char *addstr_why = NULL;
    int addstr_tt = 1;

    fold_row(&addstr_tt, &addstr_why, emitted_record_prefix_has(js, "/api/addstr/", "\"r1920\""),
             "§13.15.3 step 1.c's STRING arm did not leave `r1920` on the /api/addstr/ record — a String on "
             "either side takes step 1.c whatever the other side's example is, so this must not move");
    const Probe rows[] = {
        { "add-fork", addfork_tt, "/api/addfork", SESS_EXPLORE, addfork_why },
        { "add-number", addnum_tt, "/api/addnum", SESS_EXPLORE, addnum_why },
        { "add-string", addstr_tt, "/api/addstr", SESS_EXPLORE, addstr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_addition);
