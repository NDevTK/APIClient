#include "test_forced_rows.h"

/* The row of the `inslotrec` document (fixture/inslotrec.h): a member the page wrote on a reply record is held in
   every world, by `in` and by Reflect.has, while an unwritten member's `in` still forks, which is the row's own
   evidence that it sees both arms where there are two. */
static void probes_inslotrec(const char *js, Probe *tab, int *n) {
    const char *s_why = NULL; int s_tt = 1;
    fold_row(&s_tt, &s_why, !!strstr(js, "\"/api/inslot-set"),
             "NOT REACHED: there is no /api/inslot-set record, so `in` over the reply record aborted");
    fold_row(&s_tt, &s_why, param_env_arm_is(js, "/api/inslot-set", "v", "0") &&
                            param_env_arm_is(js, "/api/inslot-set", "v", "1"),
             "`'v' in rec` over a member nobody wrote did not fork to both answers, so the row cannot see an arm");
    fold_row(&s_tt, &s_why, param_value_is(js, "/api/inslot-set", "w", "1") &&
                            param_value_count_of(js, "/api/inslot-set", "w", "0") == 0 &&
                            param_value_is(js, "/api/inslot-set", "r", "1") &&
                            param_value_count_of(js, "/api/inslot-set", "r", "0") == 0,
             "a member the page wrote on the record was answered absent in some world, by `in` or Reflect.has");
    const Probe rows[] = {
        { "inslotrec", s_tt, "/api/inslot-set", SESS_EXPLORE, s_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inslotrec);
