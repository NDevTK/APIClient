#include "test_forced_rows.h"

/* The rows of the `srcmember` document (fixture/srcmember.h). */
static void probes_srcmember(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr3-hash-params", "/api/sr3-arm", "{location.hash}.slice(1)[src]", 1, "srRow('sr3'" },
        { "sr7-hash-json", "/api/sr7-arm", ".JSON.parse().srf", 0, "srRow('sr7'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
    /* sr7 fires only through a delivery whose fragment, sliced and decoded, is a JSON text holding the payload there. */
    {
        int f7 = src_fired(js, ".JSON.parse().srf", 0);
        const char *fj_why = NULL; int fj_tt = 1;

        fold_row(&fj_tt, &fj_why, f7 >= 0, "NOT REACHED: no markup @S record's source holds `.JSON.parse().srf`");
        fold_row(&fj_tt, &fj_why, f7 != 0, "the JSON member's own write (sr7) has no fire-verified record");
        const Probe rows[] = {
            { "sr7-fire-json", fj_tt, "srRow('sr7'", SESS_EXPLORE, fj_why },
        };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_srcmember);
