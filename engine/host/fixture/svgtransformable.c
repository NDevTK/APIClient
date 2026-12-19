#include "test_forced_rows.h"

/* The rows of the `svgtransformable` document (fixture/svgtransformable.h): css-transforms-1 §2 Terminology's
   second category of transformable element and §4's used transform-origin. */
static void probes_svgtransformable(const char *js, Probe *tab, int *n) {
    const char *st_why = NULL; int st_tt = 1;
#define ST_IS(k, v) param_value_is(js, "/api/svgtransformable", k, v)
    fold_row(&st_tt, &st_why, !!strstr(js, "\"/api/svgtransformable\""),
             "NOT REACHED: no /api/svgtransformable record, so the document aborted before its fetch");
    fold_row(&st_tt, &st_why, ST_IS("r", "0px_0px") && ST_IS("g", "0px_0px") && ST_IS("lg", "0px_0px"),
             "css-transforms-1 §4: an SVG renderable element or paint server's used transform-origin is not its UA "
             "rule's `0 0`");
    fold_row(&st_tt, &st_why, ST_IS("ts", "0px_0px") && ST_IS("d", "0px_0px"),
             "css-transforms-1 §4: an SVG element outside both transformable categories does not report its "
             "computed `0 0`");
    fold_row(&st_tt, &st_why, ST_IS("s", "50px_50px") && ST_IS("b", "10px_5px"),
             "css-transforms-1 §4: a CSS box's used transform-origin is not resolved against its border box");
    fold_row(&st_tt, &st_why, ST_IS("c1", "10px_10px") && ST_IS("r2", "5px_10px") && ST_IS("r6", "10px_5px") &&
             ST_IS("g1", "20px_10px"),
             "css-transforms-1 §5: an SVG element's percentage transform-origin is not resolved against its object "
             "bounding box");
    fold_row(&st_tt, &st_why, ST_IS("r1", "50px_50px") && ST_IS("r4", "50px_40px"),
             "css-transforms-1 §5: an SVG element's percentage transform-origin is not resolved against its "
             "nearest viewport");
#undef ST_IS
    const Probe rows[] = {
        { "svg-transformable-origin", st_tt, "/api/svgtransformable", SESS_EXPLORE, st_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgtransformable);
