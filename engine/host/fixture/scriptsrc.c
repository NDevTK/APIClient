#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `scriptsrc` document (fixture/scriptsrc.h). A script whose whole address the fragment supplies
   loads the program the attacker's server writes for it, an eval finding rooted in the attacker's answer to that
   script request (its compile is the JS-context sink), which fires when that program runs the breakout, the
   armed positive control; a script on a fixed host's path is no answer the attacker writes, the invented
   negative control. */
static void probes_scriptsrc(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *fr_why = NULL, *fx_why = NULL;
    int fd_tt = 1, fr_tt = 1, fx_tt = 1;
    char to_src[1024] = "", fx_src[1024] = "";
    int has_to = s_rooted_source(js, "eval", "attacker-server:", to_src, sizeof to_src);

    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no eval record is rooted in the attacker's answer to the fragment's script request, so "
             "a program the attacker's server writes was not read as code execution");
    fold_row(&fr_tt, &fr_why, has_to && s_stage(js, "eval", to_src) == S_FIRED,
             "the attacker's answer to the fragment's script request did not fire: the program never posted the "
             "marker");
    fold_row(&fx_tt, &fx_why, !s_rooted_source(js, "eval", "ss-fixed", fx_src, sizeof fx_src),
             "an eval record is rooted in an answer to the fixed host's script request, so a server the attacker "
             "cannot make answer was read as one it writes");
    const Probe rows[] = {
        { "ss-to-found", fd_tt, "ssTo", SESS_EXPLORE, fd_why },
        { "ss-to-fired", fr_tt, "ssTo", SESS_EXPLORE, fr_why, .gate = "ss-to-found" },
        { "ss-fixed-no-finding", fx_tt, "ssFx", SESS_EXPLORE, fx_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scriptsrc);

/* The rows of the `scriptsrccsp` document: the search at the attacker's answer to the fragment's script request,
   under `script-src 'self'`, is found and never fires, since CSP §6.7.1.1 refuses the attacker's host before the
   request leaves, so no request class fire links it to the attacker's server. */
static void probes_scriptsrccsp(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *pk_why = NULL;
    int fd_tt = 1, pk_tt = 1;
    char to_src[1024] = "";
    int has_to = s_rooted_source(js, "eval", "attacker-server:", to_src, sizeof to_src);

    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no eval record is rooted in the attacker's answer to the fragment's script request");
    fold_row(&pk_tt, &pk_why, has_to && s_stage(js, "eval", to_src) != S_FIRED,
             "the fragment's script address fired under `script-src 'self'`, whose pre-request check refuses "
             "the attacker's host");
    const Probe rows[] = {
        { "ssc-to-found", fd_tt, "sscTo", SESS_EXPLORE, fd_why },
        { "ssc-to-blocked", pk_tt, "sscTo", SESS_EXPLORE, pk_why, .gate = "ssc-to-found" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scriptsrccsp);

/* The rows of the `scriptsrcmodule` document: an eval record rooted in the attacker's answer to the fragment's
   module script request, which fires when the module the attacker's server writes runs the breakout. */
static void probes_scriptsrcmodule(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *fr_why = NULL;
    int fd_tt = 1, fr_tt = 1;
    char to_src[1024] = "";
    int has_to = s_rooted_source(js, "eval", "attacker-server:", to_src, sizeof to_src);

    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no eval record is rooted in the attacker's answer to the fragment's module script "
             "request, so a module the attacker's server writes was not read as code execution");
    fold_row(&fr_tt, &fr_why, has_to && s_stage(js, "eval", to_src) == S_FIRED,
             "the attacker's answer to the fragment's module script request did not fire: the module never "
             "posted the marker");
    const Probe rows[] = {
        { "ssm-to-found", fd_tt, "ssmTo", SESS_EXPLORE, fd_why },
        { "ssm-to-fired", fr_tt, "ssmTo", SESS_EXPLORE, fr_why, .gate = "ssm-to-found" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scriptsrcmodule);

/* The rows of the `scriptsrcimport` document: the import() of the fragment's address is a request-class finding
   that fires when the request leaves for the attacker's host, and an eval record rooted in the attacker's answer
   to it fires when the module the attacker's server writes runs the breakout. */
static void probes_scriptsrcimport(const char *js, Probe *tab, int *n) {
    const char *rq_why = NULL, *fd_why = NULL, *fr_why = NULL;
    int rq_tt = 1, fd_tt = 1, fr_tt = 1;
    char rq_src[1024] = "", to_src[1024] = "";
    int has_rq = s_rooted_source(js, "request", LOCATION_HASH_SRC, rq_src, sizeof rq_src);
    int has_to = s_rooted_source(js, "eval", "attacker-server:", to_src, sizeof to_src);

    fold_row(&rq_tt, &rq_why, has_rq, "NOT REACHED: no request-class record is rooted in the fragment, so the "
                                      "import() of an address the fragment supplies was not read as a request "
                                      "whose host the attacker decides");
    fold_row(&rq_tt, &rq_why, has_rq && s_stage(js, "request", rq_src) == S_FIRED,
             "the import() request whose host the fragment decides was not seen leaving for the attacker's host");
    fold_row(&fd_tt, &fd_why, has_to,
             "NOT REACHED: no eval record is rooted in the attacker's answer to the fragment's import() request, so "
             "a module the attacker's server writes was not read as code execution");
    fold_row(&fr_tt, &fr_why, has_to && s_stage(js, "eval", to_src) == S_FIRED,
             "the attacker's answer to the fragment's import() request did not fire: the module never posted the "
             "marker");
    const Probe rows[] = {
        { "ssi-request-fired", rq_tt, "ssiTo", SESS_EXPLORE, rq_why },
        { "ssi-to-found", fd_tt, "ssiTo", SESS_EXPLORE, fd_why },
        { "ssi-to-fired", fr_tt, "ssiTo", SESS_EXPLORE, fr_why, .gate = "ssi-to-found" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scriptsrcimport);
