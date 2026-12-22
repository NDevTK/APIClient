#include "test_forced_rows.h"

/* The rows of the `uasticky` document (fixture/uasticky.h): a Window this engine activated answers HTML §6.4.1's
   has sticky activation true after the clock became unknown, and no world reads it false. */
static void probes_uasticky(const char *js, Probe *tab, int *n) {
    const char *s_why = NULL; int s_tt = 1;
    fold_row(&s_tt, &s_why, param_value_is(js, "/api/uas-read", "sticky", "true"),
             "NOT REACHED: no /api/uas-read?sticky=true record, so no arm read hasBeenActive after the picker "
             "settled and the clock became unknown");
    fold_row(&s_tt, &s_why, param_value_count_of(js, "/api/uas-read", "sticky", "false") == 0,
             "HTML §6.4.1: a /api/uas-read?sticky=false record: a world read has sticky activation false for a "
             "Window whose activation notification steps this engine performed");
    const char *t_why = NULL; int t_tt = 1;
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/uas-now", "active", "true"),
             "HTML §6.4.1: no /api/uas-now?active=true record: no world read transient activation inside its duration");
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/uas-now", "active", "false"),
             "HTML §6.4.1: no /api/uas-now?active=false record: no world read transient activation after its duration");
    const Probe rows[] = {
        { "ua-sticky-after-notify", s_tt, "/api/uas-read", SESS_EXPLORE, s_why },
        { "ua-transient-unknown-clock", t_tt, "/api/uas-now", SESS_EXPLORE, t_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uasticky);
