#include "test_forced_rows.h"

/* The rows of the `hitreach` document (fixture/hitreach.h). */
static void probes_hitreach(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][3] = {
        { "over", "hra", "a box that overflows a parent of no height is not hit" },
        { "placed", "hrb.hrf", "an absolutely positioned or a fixed box is not hit outside the boxes it is in" },
        { "transform", "hrq", "a box is not hit where its parent's transform puts it" },
        { "contain", "hro", "a box that overflows layout containment is not hit" },
        { "up", "hrg", "a box above its parent's top edge is not hit" },
        { "inline", "hrh", "a moved inline box is not hit" },
        { "cell", "hri", "a box that overflows a table's cell is not hit" },
        { "scrolled", "hr2.hre", "a scrolled box is not hit where it is shown, or one no scroll moves is not hit at its place" },
        { "sticky", "hry.hr4", "a sticky box is not hit where it sticks, or a box beside it is not" },
        { "float", "hrl", "a float outside a parent of no height is not hit" },
        { "three", "hrt", "a box in the 3D context of its parent is not hit where both transforms put it" },
        { "clip", "hrn.k", "a clipped box is not hit where it shows, or is hit where it is cut away" },
        { "flex", "hru", "an item that overflows its flex container is not hit" },
        { "grid", "hrv", "an item in a contents element that overflows its grid container is not hit" },
        { "none", "body", "a point beside every box is not the body's" },
        { "kept", "hrf.body.hrf.body.hrf.hr2.hr1", "a hit test at the last one's point answers what was there before a style, a place or a scroll position was written" },
        { "work", "true", "a hit test reads the boxes of a subtree that does not reach its point" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/hitreach", WANT[i][0], WANT[i][1]), WANT[i][2]);
    const Probe rows[] = { { "hitreach", tt, "/api/hitreach", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hitreach);
