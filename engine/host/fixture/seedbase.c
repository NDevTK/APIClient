#include "test_forced_rows.h"

/* The rows of the `seedbase` document (fixture/seedbase.h): an @S candidate seeded from the baseline reads the
   markup nonce of the script its seed parks, not the rewritten nonce in the base chain of the member that was
   switched in at the pick. The fired PoC is the positive control; /api/sbmiss, which only a run that refused the
   script reaches, is the negative one. */
static void probes_seedbase(const char *js, Probe *tab, int *n) {
    static const char FINDING[] = "\"sink\":\"innerHTML\",\"source\":\"{location.hash}.slice(1)\"";
    static const char FIRED[] = "\"sink\":\"innerHTML\",\"source\":\"{location.hash}.slice(1)\",\"poc\":";
    const char *fd_why = NULL, *fr_why = NULL, *ms_why = NULL;
    int fd_tt = 1, fr_tt = 1, ms_tt = 1;
    int has = strstr(js, FINDING) != NULL;

    fold_row(&fd_tt, &fd_why, has,
             "NOT REACHED: no innerHTML record's source is the fragment's `slice(1)`, so the drive of sblate.js's "
             "sbRender never reached its write tainted");
    fold_row(&fr_tt, &fr_why, has && strstr(js, FIRED) != NULL,
             "the candidate for sbRender's markup write fired no PoC: its baseline seed refused sblate.js");
    fold_row(&ms_tt, &ms_why, has && !strstr(js, "\"/api/sbmiss\""),
             "a run reached /api/sbmiss, so a seed's park read the nonce another member's chain rewrote and CSP "
             "refused sblate.js");
    const Probe rows[] = {
        { "sb-found", fd_tt, "sbRender", SESS_EXPLORE, fd_why },
        { "sb-fired", fr_tt, "sbRender", SESS_EXPLORE, fr_why, .gate = "sb-found" },
        { "sb-seed-reads-baseline", ms_tt, "/api/sbmiss", SESS_EXPLORE, ms_why, .gate = "sb-found" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_seedbase);
