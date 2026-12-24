#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The row of the `planepatch` document (fixture/planepatch.h). */
static void probes_planepatch(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/planepatch", "v", "2688_56_8019_4155_10360_8640_116320_5086"),
             "NOT REACHED, or a place, a hit test or a scrolled size that reads a transform is not Chrome's");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/planepatch", "io", "10101010"),
             "an IntersectionObserver was not told each time a transform moved its target out of the root and back");
    fold_row(&tt, &why, tf_result_long(js, "_paintFramesPatched") >= 30,
             "update the rendering step 22 painted a document whole of which one box's transform had changed");
    const Probe rows[] = {
        { "plane-patch", tt, "/api/planepatch", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_planepatch);
TF_HOST(planepatch, .docs = TF_HOST_DOCS("planepatch"), .person_world = true, .begin = rendering_shows_frames);
