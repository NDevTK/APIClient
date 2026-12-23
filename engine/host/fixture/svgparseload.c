#include "test_forced_rows.h"

/* The rows of the `svgparseload` document (fixture/svgparseload.h): the nested svg elements' parse-end `load`
   reached the listeners Chrome reaches, in pop order, and a markup write on an element in no document fired. */
static void probes_svgparseload(const char *js, Probe *tab, int *n) {
    int st = s_stage(js, "innerHTML", "{state}.spldh");
    const char *lg_why = NULL, *fd_why = NULL; int lg_tt = 1, fd_tt = 1;

    fold_row(&lg_tt, &lg_why, param_value_is(js, "/api/spl", "log",
                                             "c.b.d.r.x.s.T.U.v.V.p.q.Q.N.true-false-false.E"),
             "the /api/spl log is not Chrome's (c.b.d.r.x.s.T.U.v.V.p.q.Q.N.true-false-false.E): a nested svg's "
             "parse-end load was sent out of pop order, after its member returned, where Chrome sends none, or "
             "not at all");
    fold_row(&fd_tt, &fd_why, st != S_UNSEEN,
             "NOT REACHED: no innerHTML @S record carries {state}.spldh, so the state never reached the markup "
             "write tainted");
    fold_row(&fd_tt, &fd_why, s_forced(js, "innerHTML", "{state}.spldh", NULL, "[{\"kind\":\"state\",\"name\":\"{state}.spldh\"}]"),
             "the innerHTML <- {state}.spldh search did not fire on an element in no document: only a nested "
             "svg's parse-end load fires there, so its candidate was not derived or the load was not sent");
    const Probe rows[] = {
        { "spl-order", lg_tt, "'splOut'", SESS_EXPLORE, lg_why },
        { "spl-detached-fired", fd_tt, "'splOut'", SESS_EXPLORE, fd_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgparseload);
