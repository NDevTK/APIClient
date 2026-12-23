#include "test_forced_rows.h"

/* The rows of the `observerrest` document (fixture/observerrest.h). */
static void probes_observerrest(const char *js, Probe *tab, int *n) {
    static const TfNestWant RESIZE[] = {
        { "/api/orresize", "n", "8", "Resize Observer §3.4.5: the first delivery does not hold every observed block once" },
        { "/api/orresize", "w", "800", "Resize Observer §3.4.4: the blocks' content rects are not 100px wide each" }
    };
    static const TfNestWant INTERSECT[] = {
        { "/api/orintersect", "n", "40", "Intersection Observer §3.2.10: the first delivery does not hold every target once" },
        { "/api/orintersect", "in", "10", "Intersection Observer §3.2.7: not the ten boxes the 190px root shows intersect it" }
    };
    const char *rwhy = NULL, *iwhy = NULL;
    int rt = 1, it = 1;

    tf_nest_fold(js, RESIZE, COUNTOF(RESIZE), &rt, &rwhy);
    fold_row(&rt, &rwhy, tf_result_long(js, "_layoutResizeObserverRests") >= 1,
             "update the rendering step 16 measured eight blocks of 128 words in one activation, without a rest");
    tf_nest_fold(js, INTERSECT, COUNTOF(INTERSECT), &it, &iwhy);
    fold_row(&it, &iwhy, tf_result_long(js, "_layoutIntersectionObserverRests") >= 1,
             "update the rendering step 19 placed its targets below eight blocks of 128 words in one activation, "
             "without a rest");
    const Probe rows[] = {
        { "resize-observer-rests", rt, RESIZE[0].addr, SESS_EXPLORE, rwhy },
        { "intersection-observer-rests", it, INTERSECT[0].addr, SESS_EXPLORE, iwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_observerrest);
