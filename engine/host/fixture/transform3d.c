#include "test_forced_rows.h"

/* The rows of the `transform3d` document (fixture/transform3d.h): css-transforms-2 §6's 4x4 matrix, flattened
   into each parent's plane, and §2.1's matrix3d() resolved value. */
static void probes_transform3d(const char *js, Probe *tab, int *n) {
    const char *t3_why = NULL; int t3_tt = 1;
#define T3_IS(k, v) param_value_is(js, "/api/transform3d", k, v)
    fold_row(&t3_tt, &t3_why, !!strstr(js, "\"/api/transform3d\""),
             "NOT REACHED: no /api/transform3d record, so the document aborted before its fetch");
    fold_row(&t3_tt, &t3_why, T3_IS("z", "10") && T3_IS("zt", "20"),
             "css-transforms-2 §16: translate3d(10px, 20px, 30px) does not place a flat box at (10, 20)");
    fold_row(&t3_tt, &t3_why, T3_IS("x", "10") && T3_IS("xh", "20") && T3_IS("xw", "40") &&
                              T3_IS("y", "305") && T3_IS("yw", "10"),
             "css-transforms-2 §16: rotateX(60deg) or rotateY(60deg) about the centre does not halve that extent");
    fold_row(&t3_tt, &t3_why, T3_IS("p", "190") && T3_IS("pt", "-10") && T3_IS("pw", "40"),
             "css-transforms-2 §16: perspective(100px) translateZ(50px) does not divide by w = 0.5");
    fold_row(&t3_tt, &t3_why, T3_IS("fc", "110") && T3_IS("fch", "20"),
             "css-transforms-2 §7: a flat parent's rotateX(60deg) does not map its translateZ(100px) child after "
             "flattening it into the parent's plane");
    fold_row(&t3_tt, &t3_why, T3_IS("zr", "matrix3d(1_0_0_0_0_1_0_0_0_0_1_0_10_20_30_1)"),
             "css-transforms-2 §2.1: a 3D list does not resolve to one matrix3d() in column-major order");
#undef T3_IS
    const Probe rows[] = {
        { "transform-3d-matrix", t3_tt, "/api/transform3d", SESS_EXPLORE, t3_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_transform3d);
