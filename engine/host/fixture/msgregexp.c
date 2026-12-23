#include "test_forced_rows.h"
#include "solver/concolic.h"

/* The rows of the `msgregexp` document (fixture/msgregexp.h). */
static void probes_msgregexp(const char *js, Probe *tab, int *n) {
    char own[192];
    const char *const OPEN[] = { "\"handler\":\"mrOpen\"", own, "\"originOwned\":\"attacker-site\"" };
    static const char *const DOT[] = { "\"handler\":\"mrDot\"", "dot.example\"", "\"originOwned\":\"registered-domain\"" };
    static const char *const EXACT[] = { "\"handler\":\"mrExact\"" };
    const char *op_why = NULL, *dt_why = NULL, *ex_why = NULL;
    int op_tt = 1, dt_tt = 1, ex_tt = 1;

    snprintf(own, sizeof own, "open.example.%s\"", concolic_attacker_site());
    fold_row(&op_tt, &op_why, !!strstr(js, "\"/api/mr-open\""), "NOT REACHED: mrOpen's check never passed");
    fold_row(&op_tt, &op_why, s_fired_with(js, "eval", OPEN, 3),
             "no fired eval record states an mrOpen message posted from a host under the attacker's site that the "
             "unanchored expression matches");
    fold_row(&dt_tt, &dt_why, !!strstr(js, "\"/api/mr-dot\""), "NOT REACHED: mrDot's check never passed");
    fold_row(&dt_tt, &dt_why, s_fired_with(js, "eval", DOT, 3),
             "no fired eval record states an mrDot message posted from a domain with a letter in place of a dot the "
             "expression left unescaped");
    fold_row(&ex_tt, &ex_why, !!strstr(js, "\"/api/mr-exact\""), "NOT REACHED: mrExact's check never passed");
    fold_row(&ex_tt, &ex_why, !s_fired_with(js, "eval", EXACT, 1),
             "a fired eval record states an mrExact message, whose check admits only another site's origin");
    const Probe rows[] = {
        { "mr-open-fired", op_tt, "mrOpen", SESS_EXPLORE, op_why },
        { "mr-dot-fired", dt_tt, "mrDot", SESS_EXPLORE, dt_why },
        { "mr-exact-silent", ex_tt, "mrExact", SESS_EXPLORE, ex_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgregexp);
