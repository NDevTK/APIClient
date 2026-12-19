#include "test_forced_rows.h"

/* A lifetime census count at its last occurrence in the result document (its terminal table), or -1 where the
   document states none. */
static long abs_census_last(const char *js, const char *key) {
    char pat[64];
    const char *p, *last = NULL;
    int k = snprintf(pat, sizeof pat, "\"%s\":", key);

    CHECK(k > 0 && (size_t)k < sizeof pat, "a census key did not fit its pattern buffer");
    for (p = strstr(js, pat); p; p = strstr(p + k, pat)) last = p;
    return last ? strtol(last + k, NULL, 10) : -1;
}

/* The rows of the `declwake` document (fixture/declwake.h), read off the terminal step-unit census. */
static void probes_declwake(const char *js, Probe *tab, int *n) {
    static char why[320];
    long forks = tf_step_unit_runs(js, "fork-over-a-declined-request");
    long rests = tf_step_unit_runs(js, "await-a-refused-request");
    long replies = tf_step_unit_runs(js, "deliver-one-reply");
    long owed = abs_census_last(js, "owed");
    const char *w_why = NULL; int w_tt = 1;

    fold_row(&w_tt, &w_why, forks > 0 && replies >= 12 && owed > 0,
             "NOT REACHED: no refusal was forked, fewer than the chain's twelve replies were delivered, or no "
             "survivor rests on the refusal, so no member rested on it while replies it does not hold arrived");
    snprintf(why, sizeof why, "members were stepped onto a refusal %ld time(s) and %ld survivor(s) rest on it — "
             "every member here rests on it once, after its chain, so a second rest is a reply waking a member "
             "whose register does not hold its record", rests, owed);
    fold_row(&w_tt, &w_why, rests == owed, why);
    const Probe rows[] = {
        { "declined-wake-exact", w_tt, "dwpost", SESS_EXPLORE, w_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_declwake);
