#include "test_forced_rows.h"

/* The rows of the `races` document (fixture/races.h). */
static void probes_races(const char *js, Probe *tab, int *n) {
    /* A deadline raced against a reply in flight: both orders, and nothing else. */
    const char *xrace_why = NULL;
    int xrace_tt = 1;
    const int xr_rt = param_undriven_count(js, "/api/xraceorder", "v", "reply-timer");
    const int xr_tr = param_undriven_count(js, "/api/xraceorder", "v", "timer-reply");
    fold_row(&xrace_tt, &xrace_why,
             xr_rt > 0 && xr_tr > 0 && xr_rt + xr_tr == param_undriven_count(js, "/api/xraceorder", "v", NULL),
             "NOT REACHED or wrong: a 50 ms timer set beside a fetch() still in flight did not run in both orders "
             "against the reply (`reply-timer` and `timer-reply`), or an arm recorded another order");
    /* The race at each arrival of a chain: three orders, and nothing else. */
    const char *xchain_why = NULL;
    int xchain_tt = 1;
    const int xc_tab = param_undriven_count(js, "/api/xchainorder", "v", "timer-a-b");
    const int xc_atb = param_undriven_count(js, "/api/xchainorder", "v", "a-timer-b");
    const int xc_abt = param_undriven_count(js, "/api/xchainorder", "v", "a-b-timer");
    fold_row(&xchain_tt, &xchain_why,
             xc_tab > 0 && xc_atb > 0 && xc_abt > 0 &&
             xc_tab + xc_atb + xc_abt == param_undriven_count(js, "/api/xchainorder", "v", NULL),
             "NOT REACHED or wrong: a 50 ms timer beside a fetch() whose reaction issues a second one did not run "
             "in each of the three orders against the two arrivals, or an arm recorded another order");
    /* The race before each arrival of two requests issued together: the timer before, between and after the
       two reactions. Which reply the host answers first is the host's order, so both are admitted. */
    const char *xpair_why = NULL;
    int xpair_tt = 1;
    const int xp_first = param_undriven_count(js, "/api/xpairorder", "v", "timer-a-b") +
                         param_undriven_count(js, "/api/xpairorder", "v", "timer-b-a");
    const int xp_mid = param_undriven_count(js, "/api/xpairorder", "v", "a-timer-b") +
                       param_undriven_count(js, "/api/xpairorder", "v", "b-timer-a");
    const int xp_last = param_undriven_count(js, "/api/xpairorder", "v", "a-b-timer") +
                        param_undriven_count(js, "/api/xpairorder", "v", "b-a-timer");
    fold_row(&xpair_tt, &xpair_why,
             xp_first > 0 && xp_mid > 0 && xp_last > 0 &&
             xp_first + xp_mid + xp_last == param_undriven_count(js, "/api/xpairorder", "v", NULL),
             "NOT REACHED or wrong: a 50 ms timer beside two fetch() calls issued together did not run before, "
             "between and after their two reactions, or an arm recorded an order that is not those three");
    const Probe rows[] = {
        { "deadline-race", xrace_tt, "/api/xraceorder", SESS_EXPLORE, xrace_why },
        { "deadline-race-pair", xpair_tt, "/api/xpairorder", SESS_EXPLORE, xpair_why },
        { "deadline-race-chain", xchain_tt, "/api/xchainorder", SESS_EXPLORE, xchain_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_races);
