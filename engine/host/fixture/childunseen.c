#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The layout questions eighty reads leave to a body where one layout answers them all: under twice what it leaves. */
#define CU_KEPT_BODIES 2800

/* The rows of the documents of fixture/childunseen.h. */
static void probes_childunseen(const char *js, Probe *tab, int *n) {
    static const TfNestWant WANT[] = {
        { "/api/childunseen", "r", "10.7.0,10.7.0,50.7.0,10.7.0,10.7.0,30.7.0,10.7.0,10.0.0,10.7.0,10.7.100,10.7.0",
          "a box is not where the rules put it after a child was put below an element with no box, or taken out" },
        { "/api/childunseen", "p", "ff0000.00ff00,ff0000.00ff00,00ff00.ff0000,ff0000.00ff00,ff0000.00ff00,00ff00.00ff00,"
                                   "ff0000.00ff00,ff0000.00ff00,ff0000.00ff00,ff0000.00ff00,ff0000.00ff00",
          "a frame does not show the box where the rules put it" },
        { "/api/childunseen", "s", "true", "a select shown does not have the width of an option's new text" },
        { "/api/childunseen", "t", "two", "document.title is not what was written" }
    };
    static const TfNestWant KEPT[] = {
        { "/api/childkept", "s", "8748", "CSSOM View §6: a box below twenty 5px boxes is not at 108px after each write in the head" }
    };
    const char *why = NULL, *kwhy = NULL;
    int tt = 1, kt = 1;

    tf_nest_fold(js, WANT, COUNTOF(WANT), &tt, &why);
    tf_nest_fold(js, KEPT, COUNTOF(KEPT), &kt, &kwhy);
    fold_row(&kt, &kwhy, tf_result_long(js, "_layoutStackedDeferred") < CU_KEPT_BODIES,
             "a script put into the head or taken out of it, or a title, laid the page out again");
    const Probe rows[] = {
        { "child-change-unseen", tt, WANT[0].addr, SESS_EXPLORE, why },
        { "child-change-kept", kt, KEPT[0].addr, SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_childunseen);
TF_HOST(childunseen, .docs = TF_HOST_DOCS("childunseen", "childkept"), .person_world = true, .begin = rendering_shows_frames);
