#include "test_forced_rows.h"

/* The row of the `framepaint` document (fixture/framepaint.h): a same-origin child that navigated after its
   embedder's last paint shows its new document in the embedder's frame. It reads the undriven records, the calls
   /framepaint-b's own task made: an orphan drive of fpSample runs in worlds where the child still presents its
   first document or nothing, and samples that world's picture. */
static void probes_framepaint(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_undriven_count(js, "/api/framepaint", "c", NULL) > 0,
             "NOT REACHED: no undriven /api/framepaint record, so the child never reached its second document's "
             "sample (the child's navigation or its paint)");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/framepaint", "o", "00ff00"),
             "the embedder's own ink outside its iframe is not TF_CANVAS_INK's #00ff00: its last frame did not "
             "raster as painted");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/framepaint", "c", "0000ff"),
             "in some world where /framepaint-b called fpSample, the embedder's frame does not show the child's "
             "active document (#0000ff) inside the iframe: ff0000 is the replaced document's picture and 00ff00 "
             "none (box_paint.c's iframe mark names the navigable; display_list_raster.c resolves its active "
             "document at the composite)");
    const Probe rows[] = {
        { "frame-child-navigated-paint", tt, "/api/framepaint", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framepaint);
