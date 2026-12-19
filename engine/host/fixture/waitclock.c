#include "test_forced_rows.h"

/* The page's own forks under rows whose key ends with `a`: an operand spelled last, such as an arrival's entry,
   which a longer ordinal would otherwise match; a driven orphan's row ends with DECIDE_FORK_ORPHAN_FIELD. */
static long tf_fork_rows_ending(const char *js, const char *a) { return tf_fork_walk(js, a, NULL, 1); }

/* The rows of the `waitclock` document (fixture/waitclock.h). The page pushes the POST, the two ticks, the
   waiting report and the request beside the refusal as register entries 1 to 5, so a race in the waiting arm,
   where only the refused POST is on the register, would be keyed on entry 1's arrival, and the race beside the
   refusal is keyed on entry 5's. Each row reads the page's own forks (tf_fork_rows_ending). */
static void probes_waitclock(const char *js, Probe *tab, int *n) {
    static const char WAITING_ARRIVAL[] = "the arrival of the replies in flight, entry 1";
    static const char MIXED_ARRIVAL[] = "the arrival of the replies in flight, entry 5";
    const char *ran_why = NULL; int ran_tt = 1;
    const char *fork_why = NULL; int fork_tt = 1;
    const char *mixed_why = NULL; int mixed_tt = 1;
    const int ran = param_undriven_count(js, "/api/wclkwaiting", "v", "frame-timer-wcWaiting") +
                    param_undriven_count(js, "/api/wclkwaiting", "v", "timer-frame-wcWaiting");
    const int m_rt = param_undriven_count(js, "/api/wclkmixed", "v", "reply-timer-wcWaiting");
    const int m_tr = param_undriven_count(js, "/api/wclkmixed", "v", "timer-reply-wcWaiting");

    fold_row(&ran_tt, &ran_why,
             param_undriven_count(js, "/api/wclksettled", "v", "wcFailed") > 0 &&
                 param_undriven_count(js, "/api/wclksettled", "v", "wcAnswered") > 0,
             "NOT REACHED: /api/wclksettled does not record both `wcFailed` and `wcAnswered`, so the POST's "
             "refusal did not fork its failure and success arms and no arm is the waiting one");
    fold_row(&ran_tt, &ran_why, ran > 0,
             "the waiting arm of a refused request did not run both its timer and its animation frame: HTML §8.7 "
             "Timers and HTML §8.1.7.3 Processing model make neither wait on the network, and no reply is coming");
    fold_row(&ran_tt, &ran_why, ran == param_undriven_count(js, "/api/wclkwaiting", "v", NULL),
             "/api/wclkwaiting recorded a value from an arm whose POST had settled, or an order of other parts");
    fold_row(&fork_tt, &fork_why, tf_fork_rows_ending(js, WAITING_ARRIVAL) >= 0,
             "the result document carries no `_forkAt` census");
    fold_row(&fork_tt, &fork_why, tf_fork_rows_ending(js, WAITING_ARRIVAL) == 0,
             "a deadline in the waiting arm of a refused request forked against the arrival of a reply while "
             "nothing was in flight: the refused record is not a reply in flight, so the arm where the arrival "
             "comes first parks for good on an event that cannot happen");
    fold_row(&mixed_tt, &mixed_why, m_rt > 0 && m_tr > 0,
             "NOT REACHED or wrong: a 50 ms timer beside a fetch() in flight did not run in both orders against "
             "the reply in a register that also holds a refused record (`reply-timer` and `timer-reply`)");
    fold_row(&mixed_tt, &mixed_why, m_rt + m_tr == param_undriven_count(js, "/api/wclkmixed", "v", NULL),
             "/api/wclkmixed recorded an order that is neither, or a POST that had settled");
    fold_row(&mixed_tt, &mixed_why, tf_fork_rows_ending(js, MIXED_ARRIVAL) > 0,
             "the fork census holds no row over entry 5's arrival: the race beside the refusal was not asked of "
             "the reply's unknown arrival");
    const Probe rows[] = {
        { "waiting-arm-deadlines-run", ran_tt, "/api/wclkwaiting", SESS_EXPLORE, ran_why },
        { "waiting-arm-no-arrival-fork", fork_tt, "/api/wclkwaiting", SESS_EXPLORE, fork_why,
          .reach = "waiting-arm-deadlines-run" },
        { "waiting-arm-in-flight-races", mixed_tt, "/api/wclkmixed", SESS_EXPLORE, mixed_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_waitclock);
