#include "test_forced_rows.h"

/* The rows of the `replysrc` document (fixture/replysrc.h). A reply field reaching innerHTML from a fetch whose
   whole address the fragment supplies is an innerHTML finding rooted in the attacker's answer to that request,
   which fires when the attacker's server writes the breakout, the armed positive control; one from a fixed host
   never fires, the invented negative control. */
static void probes_replysrc(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *fr_why = NULL, *fx_why = NULL;
    int fd_tt = 1, fr_tt = 1, fx_tt = 1;
    char to_src[1024] = "", fx_src[1024] = "";
    int has_to = s_rooted_source(js, "innerHTML", "attacker-server:", to_src, sizeof to_src);
    int has_fx = s_rooted_source(js, "innerHTML", "rs-fixed", fx_src, sizeof fx_src);

    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no innerHTML record is rooted in the attacker's answer to the fragment's fetch, so a "
             "reply the attacker's server writes was not read as attacker input");
    fold_row(&fr_tt, &fr_why, has_to && s_stage(js, "innerHTML", to_src) == S_FIRED,
             "the attacker's answer to the fragment's fetch did not fire at innerHTML");
    fold_row(&fx_tt, &fx_why, !(has_fx && s_stage(js, "innerHTML", fx_src) == S_FIRED),
             "a fixed host's reply fired at innerHTML, so a server the attacker cannot make answer was read as one "
             "it writes");
    const Probe rows[] = {
        { "rs-to-found", fd_tt, "rsTo", SESS_EXPLORE, fd_why },
        { "rs-to-fired", fr_tt, "rsTo", SESS_EXPLORE, fr_why, .gate = "rs-to-found" },
        { "rs-fixed-no-fire", fx_tt, "rs-fixed", SESS_EXPLORE, fx_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replysrc);

/* The rows of the `replysrcbare` document (fixture/replysrc.h): the ungated fetch of the fragment's decoded
   address, whose observed example is the document's own, still reaches innerHTML from the attacker's answer
   and fires. */
static void probes_replysrcbare(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *fr_why = NULL;
    int fd_tt = 1, fr_tt = 1;
    char to_src[1024] = "";
    int has_to = s_rooted_source(js, "innerHTML", "attacker-server:", to_src, sizeof to_src);

    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no innerHTML record is rooted in the attacker's answer to the ungated fetch, so the "
             "world where the fragment names another address was not run");
    fold_row(&fr_tt, &fr_why, has_to && s_stage(js, "innerHTML", to_src) == S_FIRED,
             "the attacker's answer to the ungated fetch did not fire at innerHTML");
    const Probe rows[] = {
        { "rb-to-found", fd_tt, "rbOut", SESS_EXPLORE, fd_why },
        { "rb-to-fired", fr_tt, "rbOut", SESS_EXPLORE, fr_why, .gate = "rb-to-found" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replysrcbare);
