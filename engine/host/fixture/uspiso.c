#include "test_forced_rows.h"

/* The rows of the `uspiso` document (fixture/uspiso.h): an arm's set() on a URLSearchParams and on a URL's
   searchParams is seen by that arm only. */
static void probes_uspiso(const char *js, Probe *tab, int *n) {
    const char *st_why = NULL; int st_tt = 1;
    fold_row(&st_tt, &st_why, !!strstr(js, "\"/api/usiso-set\""),
             "NOT REACHED: there is no /api/usiso-set record, so the mutating arm never read its objects");
    fold_value_only(&st_tt, &st_why, js, "/api/usiso-set", "p", "changed",
                    "URL §6.2 set(): the mutating arm's URLSearchParams does not read back its own `changed`");
    fold_value_only(&st_tt, &st_why, js, "/api/usiso-set", "u", "%3Fmode%3Dchanged",
                    "URL §6.2's update steps: the mutating arm's URL query is not `?mode=changed`");
    const char *kp_why = NULL; int kp_tt = 1;
    fold_row(&kp_tt, &kp_why, !!strstr(js, "\"/api/usiso-kept\""),
             "NOT REACHED: there is no /api/usiso-kept record, so the arm that keeps its objects never read them");
    fold_value_only(&kp_tt, &kp_why, js, "/api/usiso-kept", "p", "base",
                    "the arm that never called set() reads a URLSearchParams value its sibling wrote: the list is not "
                    "per-flow state");
    fold_value_only(&kp_tt, &kp_why, js, "/api/usiso-kept", "u", "%3Fmode%3Dbase",
             "the arm that never called set() reads a URL query its sibling's searchParams wrote: the URL record "
                    "is not per-flow state");
    const Probe rows[] = {
        { "usiso-set", st_tt, "/api/usiso-set", SESS_EXPLORE, st_why },
        { "usiso-kept", kp_tt, "/api/usiso-kept", SESS_EXPLORE, kp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspiso);
