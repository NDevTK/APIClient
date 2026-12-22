#include "test_forced_rows.h"
#include "fixture/overflowclip.h"

/* The rows of the `overflowclip` document (fixture/overflowclip.h). */
static void probes_overflowclip(const char *js, Probe *tab, int *n) {
    static const char *const PX[] = {
        "ff0000", "00ff00", "0000ff", "00ff00", "ff0000", "00ff00", "00ff00", "00ff00",
        "ff00ff", "ffff00", "00ff00", "00ff00", "00ffff", "00ff00", "ff8000", "00ff00",
        "ff8000", "008000", "00ff00", "800080", "800080", "808000", "008080", "00ff00",
        "000000", "000000",
    };
    const char *pt_why = NULL, *fk_why = NULL;
    int pt_tt = 1, fk_tt = 1;
    char key[4];
    bool ink;

    fold_row(&pt_tt, &pt_why, strstr(js, "\"/api/oclippaint") != NULL,
             "NOT REACHED: no /api/oclippaint record, so no frame was painted and sampled");
    for (int i = 0; i < (int)COUNTOF(PX); i++) {
        snprintf(key, sizeof key, "p%d", i);
        ink = false;
        for (int k = 0; k < (int)COUNTOF(PX) && !strcmp(PX[i], "00ff00"); k++)
            ink = ink || (strcmp(PX[k], "00ff00") && param_value_is(js, "/api/oclippaint", key, PX[k]));
        /* A point of the canvas shows no box's ink in any world. */
        fold_row(&pt_tt, &pt_why, param_value_is(js, "/api/oclippaint", key, PX[i]) && !ink,
                 "a sampled pixel is not Chrome's: ink outside a box's overflow clip, or none inside it (p0 to p25 are "
                 "the page's points in order)");
    }
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/oclipfork", "r", "hidden.cut"),
             "the world that hides the overflow still hits what it cuts");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/oclipfork", "r", "v.over"),
             "the world that shows the overflow does not hit it");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/oclipfork", "r") == 2,
             "a world read the other's clip, or a stale one");
    const Probe rows[] = {
        { "overflow-clip-hit", param_value_is(js, "/api/ocliphit", "h", "OK"), "/api/ocliphit", SESS_EXPLORE },
        { "overflow-clip-paint", pt_tt, "/api/oclippaint", SESS_EXPLORE, pt_why },
        { "overflow-clip-fork", fk_tt, "/api/oclipfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_overflowclip);
