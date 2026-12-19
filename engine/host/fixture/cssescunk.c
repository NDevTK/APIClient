#include "test_forced_rows.h"

/* The rows of the `cssescunk` document (fixture/cssescunk.h): CSSOM §8.1 escape() and CSS Conditional 3 §7.5
   supports() over a fragment's unknown are derived over it, so a gate on each result forks. */
static void probes_cssescunk(const char *js, Probe *tab, int *n) {
    int hit = !!strstr(js, "\"/api/ce-escape/hit\""), miss = !!strstr(js, "\"/api/ce-escape/miss\"");
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, hit || miss, "NOT REACHED: neither arm of the escape() gate emitted");
    fold_row(&tt, &why, hit && miss, "only one arm of the escape() gate ran: §8.1 over the unknown answered a "
                                     "concrete string");
    int vh = !!strstr(js, "\"/api/cs-supports-value/hit\""), vm = !!strstr(js, "\"/api/cs-supports-value/miss\"");
    int th = !!strstr(js, "\"/api/cs-supports-text/hit\""), tm = !!strstr(js, "\"/api/cs-supports-text/miss\"");
    const char *vwhy = NULL, *twhy = NULL; int vt = 1, ttx = 1;
    fold_row(&vt, &vwhy, vh || vm, "NOT REACHED: neither arm of the two-argument supports() gate emitted");
    fold_row(&vt, &vwhy, vh && vm, "only one arm of the two-argument supports() gate ran: §7.5 over the unknown "
                                   "value answered a concrete boolean");
    fold_row(&ttx, &twhy, th || tm, "NOT REACHED: neither arm of the one-argument supports() gate emitted");
    fold_row(&ttx, &twhy, th && tm, "only one arm of the one-argument supports() gate ran: §7.5 over the unknown "
                                    "condition text answered a concrete boolean");
    const Probe rows[] = {
        { "ce-escape", tt, "/api/ce-escape/hit", SESS_EXPLORE, why },
        { "cs-supports-value", vt, "/api/cs-supports-value/hit", SESS_EXPLORE, vwhy },
        { "cs-supports-text", ttx, "/api/cs-supports-text/hit", SESS_EXPLORE, twhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssescunk);
