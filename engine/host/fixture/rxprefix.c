#include "test_forced_rows.h"

/* The rows of the `rxprefix` document (fixture/rxprefix.h): a replace keeps the receiver's units that no match
   can reach, so the host of each page-written path stays the document's and its comparison runs one arm. */
static void probes_rxprefix(const char *js, Probe *tab, int *n) {
    static const char *const one[][3] = {
        { "rp-anchored-one-arm", "\"/api/rp-same-a\"", "/api/rp-cross-a" },
        { "rp-later-one-arm", "\"/api/rp-same-b\"", "/api/rp-cross-b" },
        { "rp-inside-one-arm", "\"/api/rp-same-c\"", "/api/rp-cross-c" },
    };
    const char *why[3] = { NULL, NULL, NULL }, *o_why = NULL;
    int tt[3] = { 1, 1, 1 }, o_tt = 1, i;

    for (i = 0; i < 3; i++) {
        fold_row(&tt[i], &why[i], !!strstr(js, one[i][1]),
                 "the same-host arm of a replaced page-written path did not run: its record is absent");
        fold_row(&tt[i], &why[i], !strstr(js, one[i][2]),
                 "the cross-host arm of a replaced page-written path ran: the replace's result lost the page's "
                 "units no match can reach, so the host of a path-absolute address was answered as unknown");
    }
    fold_row(&o_tt, &o_why, !!strstr(js, "\"/api/rp-open-same\"") && !!strstr(js, "\"/api/rp-open-cross\""),
             "the replaced fragment did not run both arms: a host the attacker picks was answered as concrete");
    const Probe rows[] = {
        { one[0][0], tt[0], "/api/rp-same-a", SESS_EXPLORE, why[0] },
        { one[1][0], tt[1], "/api/rp-same-b", SESS_EXPLORE, why[1] },
        { one[2][0], tt[2], "/api/rp-same-c", SESS_EXPLORE, why[2] },
        { "rp-open-both-arms", o_tt, "/api/rp-open-same", SESS_EXPLORE, o_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxprefix);
