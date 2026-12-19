#include "test_forced_rows.h"

/* The rows of the `floatintrinsic` document (fixture/floatintrinsic.h). */
static void probes_floatintrinsic(const char *js, Probe *tab, int *n) {
    const char *fi_why = NULL; int fi_reached = !!strstr(js, "\"/api/floatintrinsic\"");
    const char *fi_w_why = NULL; int fi_w_tt = 1;

    fold_row(&fi_reached, &fi_why, fi_reached,
             "NOT REACHED: there is no /api/floatintrinsic record at all, so the document aborted before its fetch");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "a", "50"),
             "css-sizing-3 §5.1: inline-block a (a float then two ordinary blocks) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "b", "50"),
             "css-sizing-3 §5.1: inline-block b (a float, a block, a second float, a block) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "c", "70"),
             "css-sizing-3 §5.1: inline-block c (a left and a right float side by side) is not 70px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "d", "50"),
             "css-sizing-3 §5.1: inline-block d (a block clearing the other side) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "e", "50"),
             "css-sizing-3 §5.1: inline-block e (a right float clearing the left one) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "f", "50"),
             "css-sizing-3 §5.1: inline-block f (a left float clearing the left one) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "g", "55"),
             "css-sizing-3 §5.1: inline-block g (a float with a right margin beside a block with a left margin)"
             " is not 55px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "i", "50"),
             "css-sizing-3 §5.1: inline-block i (a float nested in a child block) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "j", "50"),
             "css-sizing-3 §5.1: inline-block j (a float after an ordinary block) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "k", "50"),
             "css-sizing-3 §5.1: inline-block k (a float and an ordinary block) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "l", "50"),
             "css-sizing-3 §5.1: inline-block l (a float and two ordinary blocks) is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "n", "80"),
             "css-sizing-3 §5.1: inline-block n (a float beside two boxes that avoid it) is not 80px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "o", "50"),
             "css-sizing-3 §5.1: inline-block o (an empty block between a float and a box that avoids it)"
             " is not 50px wide");
    fold_row(&fi_w_tt, &fi_w_why, param_value_is(js, "/api/floatintrinsic", "q", "80"),
             "css-sizing-3 §5.1: inline-block q (a float beside a flex container) is not 80px wide");
    const char *fi_r_why = NULL; int fi_r_tt = 1;
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "m", "80"),
             "css-sizing-3 §5.1: inline-block m (a block-level float, then an atomic inline beside it) is not 80px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t1", "80"),
             "css-sizing-3 §5.1: inline-block t1 (a right float clearing a left one goes below the line) is not 80px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t2", "80"),
             "css-sizing-3 §5.1: inline-block t2 (a left float clearing a left one goes below the line) is not 80px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t3", "80"),
             "css-sizing-3 §5.1: inline-block t3 (a left float clearing a right one goes below the line) is not 80px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t4", "90"),
             "css-sizing-3 §5.1: inline-block t4 (content, a float, a float below the line, content) is not 90px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t5", "110"),
             "css-sizing-3 §5.1: inline-block t5 (two floats on the line with content between) is not 110px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t6", "80"),
             "css-sizing-3 §5.1: inline-block t6 (a float clearing both sides goes below the line) is not 80px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t7", "50"),
             "css-sizing-3 §5.1: inline-block t7 (a float alone) is not 50px wide");
    fold_row(&fi_r_tt, &fi_r_why, param_value_is(js, "/api/floatintrinsic", "t8", "70"),
             "css-sizing-3 §5.1: inline-block t8 (a left and a right float on the line) is not 70px wide");
    const Probe rows[] = {
        { "float-intrinsic-width", fi_reached && fi_w_tt, "/api/floatintrinsic", SESS_EXPLORE,
          fi_reached ? fi_w_why : fi_why },
        { "float-intrinsic-run-width", fi_reached && fi_r_tt, "/api/floatintrinsic", SESS_EXPLORE,
          fi_reached ? fi_r_why : fi_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatintrinsic);
