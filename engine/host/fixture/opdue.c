#include "test_forced_rows.h"

/* The rows of the `opdue` document (fixture/opdue.h): a timeline takes a peer's question once its reply clock has
   reached the question's due point. The question due at 0 is the control: it reads the count before the timer
   ran. The order of a peer's question and the timer is the deadline race (core/timing/event_loop.h's
   event_loop_deadline_first): the due point is the example, so the example-consistent arm answers the count on
   its side of the timer and the other arm the count on the other side, and both answering shows the race is
   explored rather than collapsed. opdue-past is design (b)'s witness: the state at a past due point receives the
   question, so its example-consistent arm answers 0. */
/* A failed opdue row's reason with the answers it was folded from: how many timelines answered, and how many read
   each count. `which` picks the row's buffer, since the three rows' reasons stand together in the table. */
static const char *od_counted(int tt, const char *why, int n, int zero, int one, int which) {
    static char buf[3][640];

    if (tt) return why;
    snprintf(buf[which], sizeof buf[which], "%s (answers %d: %d read 0, %d read 1, %d another count)", why, n, zero,
             one, n - zero - one);
    return buf[which];
}

static void probes_opdue(const char *js, Probe *tab, int *n) {
    (void)js;
    tf_notices_drain();
    const char *now_why = NULL, *late_why = NULL; int now_tt = 1, late_tt = 1;
    fold_row(&now_tt, &now_why, g_od_asked, "NOT REACHED: the page never asked /api/od-ready, so no peer asked");
    fold_row(&now_tt, &now_why, g_od_now_n > 0, "no timeline answered the question due at 0");
    fold_row(&now_tt, &now_why, g_od_now_zero == g_od_now_n,
             "a timeline answered the question due at 0 with a count other than 0: the timer had grown the "
             "child navigable before a question every clock had reached was taken, as when it waits behind the "
             "later-due question asked before it");
    fold_row(&late_tt, &late_why, g_od_asked, "NOT REACHED: the page never asked /api/od-ready, so no peer asked");
    fold_row(&late_tt, &late_why, g_od_late_n > 0,
             "no timeline answered the question due ahead of its clock: no flow moved its clock to the due point");
    fold_row(&late_tt, &late_why, g_od_late_one > 0,
             "no timeline answered the question due past the timer's deadline with 1: the example-consistent arm, "
             "timer first, did not take it at its due point");
    fold_row(&late_tt, &late_why, g_od_late_zero > 0,
             "no timeline answered the question due past the timer's deadline with 0: the race's arrival-first arm "
             "was not explored, so a queued question did not stop the clock's jump to the timer");
    fold_row(&late_tt, &late_why, g_od_late_one + g_od_late_zero == g_od_late_n,
             "a timeline answered the question due past the timer's deadline with a count other than 0 or 1");
    const char *past_why = NULL; int past_tt = 1;
    fold_row(&past_tt, &past_why, g_od_past_asked,
             "NOT REACHED: the page never asked /api/od-grown, so the timer never ran and no peer asked past due");
    fold_row(&past_tt, &past_why, g_od_past_n > 0, "no timeline answered the question due behind its clock");
    fold_row(&past_tt, &past_why, g_od_past_zero > 0,
             "no timeline answered the question due before the timer's deadline with 0: every timeline whose clock "
             "had passed the due point took it late, after the timer, where the state at the due point "
             "(re-executed to it) receives it on the example-consistent arm");
    fold_row(&past_tt, &past_why, g_od_past_one > 0,
             "no timeline answered the question due before the timer's deadline with 1: the race's timer-first "
             "arm was not explored");
    fold_row(&past_tt, &past_why, g_od_past_zero + g_od_past_one == g_od_past_n,
             "a timeline answered the question due before the timer's deadline with a count other than 0 or 1");
    now_why = od_counted(now_tt, now_why, g_od_now_n, g_od_now_zero, g_od_now_one, 0);
    late_why = od_counted(late_tt, late_why, g_od_late_n, g_od_late_zero, g_od_late_one, 1);
    past_why = od_counted(past_tt, past_why, g_od_past_n, g_od_past_zero, g_od_past_one, 2);
    const Probe rows[] = {
        { "opdue-now", now_tt, "function odGrow", SESS_EXPLORE, now_why },
        { "opdue-late", late_tt, "function odGrow", SESS_EXPLORE, late_why },
        { "opdue-past", past_tt, "function odGrow", SESS_EXPLORE, past_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_opdue);
