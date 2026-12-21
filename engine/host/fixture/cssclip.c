#include "test_forced_rows.h"
#include "fixture/cssclip.h"

/* The rows of the `cssclip` document (fixture/cssclip.h). css-clip-property: css-masking-1 Appendix A's grammar,
   specified and computed values, as Chrome 155 reads them. css-clip-geometry: the geometry the clip leaves alone
   and the hit test it clips. css-clip-paint: the painted frame inside and outside the clip, Chrome 155's screenshot pixels.
   css-clip-fork: after a fork, each world reads its own arm's computed clip. */
static void probes_cssclip(const char *js, Probe *tab, int *n) {
    static const char *const PX[] = { "00ff00", "0000ff", "ffff00", "00ff00", "00ff00",
                                      "0000ff", "00ff00", "ffff00", "00ff00", "00ff00" };
    const char *pt_why = NULL, *fk_why = NULL;
    int pt_tt = 1, fk_tt = 1;
    char key[4];

    fold_row(&pt_tt, &pt_why, strstr(js, "\"/api/cssclippaint") != NULL,
             "NOT REACHED: no /api/cssclippaint record, so no frame was painted and sampled");
    for (int i = 0; i < (int)COUNTOF(PX); i++) {
        snprintf(key, sizeof key, "p%d", i);
        fold_row(&pt_tt, &pt_why, param_value_is(js, "/api/cssclippaint", key, PX[i]),
                 "a sampled pixel is not Chrome 155's: a clipped box, or a descendant of it, painted outside the "
                 "clip, or nothing painted inside it (p0..p9 are the page's points in order)");
    }
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssclipfork", "r", "W"),
             "no world where the storage read pinned `w` read its own clip rect");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssclipfork", "r", "A"),
             "no world on the other arm read its own `auto`");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/cssclipfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "css-clip-property", page_verdict(js, "/api/cssclip", "CSSCLIP"), "/api/cssclip", SESS_EXPLORE },
        { "css-clip-geometry", param_value_is(js, "/api/cssclipgeom", "g", "OK"), "/api/cssclipgeom",
          SESS_EXPLORE },
        { "css-clip-paint", pt_tt, "/api/cssclippaint", SESS_EXPLORE, pt_why },
        { "css-clip-fork", fk_tt, "/api/cssclipfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssclip);
