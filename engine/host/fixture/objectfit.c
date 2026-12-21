#include "test_forced_rows.h"
#include "fixture/objectfit.h"

/* The rows of the `objectfit` document (fixture/objectfit.h). object-fit-property: the grammar, specified and
   computed values and the UA rule, as Chrome 155 reads them. object-fit-paint: the painted frame at the page's
   points, Chrome 155's screenshot pixels. object-fit-fork: after a fork, each world reads its own arm's value. */
static void probes_objectfit(const char *js, Probe *tab, int *n) {
    /* p0-p3 fill's four stripes; p4-p7 contain's bars and stripes; p8-p10 cover's two stripes and the canvas left
       of its box; p11-p17 none's four stripes, the bar above and the canvas each side; p18-p19 scale-down as
       contain; p20-p23 the 2x scale-down at 40x20; p24-p27 the canvases. A 2x image under `none` is not sampled:
       its density-corrected size waits on core/html/html_image.c's named residual (the current pixel density). */
    static const char *const PX[] = { "ff0000", "ff00ff", "0000ff", "ffff00", "000000", "ff0000", "ffff00", "000000",
                                      "ff00ff", "0000ff", "00ff00", "ff0000", "ff00ff", "0000ff", "ffff00", "000000",
                                      "00ff00", "00ff00", "000000", "ff0000", "ff0000", "000000", "ffff00", "000000",
                                      "000000", "ff0000", "ff00ff", "0000ff" };
    const char *pt_why = NULL, *fk_why = NULL;
    int pt_tt = 1, fk_tt = 1;
    char key[4];

    fold_row(&pt_tt, &pt_why, strstr(js, "\"/api/objectfitpaint") != NULL,
             "NOT REACHED: no /api/objectfitpaint record, so the images did not all load or no frame was sampled");
    for (int i = 0; i < (int)COUNTOF(PX); i++) {
        snprintf(key, sizeof key, "p%d", i);
        fold_row(&pt_tt, &pt_why, param_value_is(js, "/api/objectfitpaint", key, PX[i]),
                 "a sampled pixel is not Chrome 155's: an object sized or placed other than object-fit's concrete "
                 "object rectangle, or painted outside its content box (the points are named above)");
    }
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/objectfitfork", "r", "W"),
             "no world where the storage read pinned `w` read its own `cover`");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/objectfitfork", "r", "A"),
             "no world on the other arm read its own `contain`");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/objectfitfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "object-fit-property", page_verdict(js, "/api/objectfit", "OBJECTFIT"), "/api/objectfit", SESS_EXPLORE },
        { "object-fit-paint", pt_tt, "/api/objectfitpaint", SESS_EXPLORE, pt_why },
        { "object-fit-fork", fk_tt, "/api/objectfitfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_objectfit);
