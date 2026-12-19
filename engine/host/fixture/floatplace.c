#include "test_forced_rows.h"

/* The rows of the `floatplace` document (fixture/floatplace.h). */
static void probes_floatplace(const char *js, Probe *tab, int *n) {
    const char *fp_why = NULL; int fp_reached = !!strstr(js, "\"/api/floatplace\"");
    const char *fp_b_why = NULL; int fp_b_tt = 1;
    const char *fp_m_why = NULL; int fp_m_tt = 1;
    const char *fp_n_why = NULL; int fp_n_tt = 1;
    const char *fp_h_why = NULL; int fp_h_tt = 1;

    fold_row(&fp_reached, &fp_why, fp_reached,
             "NOT REACHED: there is no /api/floatplace record at all, so the document aborted before its fetch");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f1x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f1y", "0"),
             "f1 is not at (0, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "b1x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b1y", "0"),
             "b1 is not at (0, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f2x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f2y", "30"),
             "f2 is not at (0, 30) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "b2x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b2y", "40"),
             "b2 is not at (0, 40) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f9x", "150") &&
                                  param_value_is(js, "/api/floatplace", "f9y", "0"),
             "f9 is not at (150, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f10bx", "50") &&
                                  param_value_is(js, "/api/floatplace", "f10by", "0"),
             "f10b is not at (50, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f10cx", "50") &&
                                  param_value_is(js, "/api/floatplace", "f10cy", "20"),
             "f10c is not at (50, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f11bx", "0") &&
                                  param_value_is(js, "/api/floatplace", "f11by", "20"),
             "f11b is not at (0, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f11cx", "100") &&
                                  param_value_is(js, "/api/floatplace", "f11cy", "20"),
             "f11c is not at (100, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f17ax", "80") &&
                                  param_value_is(js, "/api/floatplace", "f17ay", "0"),
             "f17a is not at (80, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f17bx", "0") &&
                                  param_value_is(js, "/api/floatplace", "f17by", "20"),
             "f17b is not at (0, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f22bx", "100") &&
                                  param_value_is(js, "/api/floatplace", "f22by", "20"),
             "f22b is not at (100, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f22cx", "80") &&
                                  param_value_is(js, "/api/floatplace", "f22cy", "20"),
             "f22c is not at (80, 20) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f25x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f25y", "10"),
             "f25 is not at (0, 10) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f31x", "-50") &&
                                  param_value_is(js, "/api/floatplace", "f31y", "0"),
             "f31 is not at (-50, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f32x", "-50") &&
                                  param_value_is(js, "/api/floatplace", "f32y", "30"),
             "f32 is not at (-50, 30) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f33x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f33y", "30"),
             "f33 is not at (0, 30) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f34x", "30") &&
                                  param_value_is(js, "/api/floatplace", "f34y", "0"),
             "f34 is not at (30, 0) in its container");
    fold_row(&fp_b_tt, &fp_b_why, param_value_is(js, "/api/floatplace", "f34bx", "30") &&
                                  param_value_is(js, "/api/floatplace", "f34by", "0"),
             "f34b is not at (30, 0) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f13x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f13y", "10"),
             "f13 is not at (0, 10) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "b13x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b13y", "30"),
             "b13 is not at (0, 30) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f14x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f14y", "20"),
             "f14 is not at (0, 20) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "b14x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b14y", "20"),
             "b14 is not at (0, 20) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f15x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f15y", "30"),
             "f15 is not at (0, 30) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "b15x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b15y", "30"),
             "b15 is not at (0, 30) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f27x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f27y", "15"),
             "f27 is not at (0, 15) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f28x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f28y", "15"),
             "f28 is not at (0, 15) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f29x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f29y", "5"),
             "f29 is not at (0, 5) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "b29x", "0") &&
                                  param_value_is(js, "/api/floatplace", "b29y", "5"),
             "b29 is not at (0, 5) in its container");
    fold_row(&fp_m_tt, &fp_m_why, param_value_is(js, "/api/floatplace", "f30x", "0") &&
                                  param_value_is(js, "/api/floatplace", "f30y", "10"),
             "f30 is not at (0, 10) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f16ax", "20") &&
                                  param_value_is(js, "/api/floatplace", "f16ay", "5"),
             "f16a is not at (20, 5) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f16bx", "70") &&
                                  param_value_is(js, "/api/floatplace", "f16by", "5"),
             "f16b is not at (70, 5) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f18x", "10") &&
                                  param_value_is(js, "/api/floatplace", "f18y", "5"),
             "f18 is not at (10, 5) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f18bx", "70") &&
                                  param_value_is(js, "/api/floatplace", "f18by", "3"),
             "f18b is not at (70, 3) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f26x", "177") &&
                                  param_value_is(js, "/api/floatplace", "f26y", "21"),
             "f26 is not at (177, 21) in its container");
    fold_row(&fp_n_tt, &fp_n_why, param_value_is(js, "/api/floatplace", "f35x", "12") &&
                                  param_value_is(js, "/api/floatplace", "f35y", "3"),
             "f35 is not at (12, 3) in its container");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c1h", "30"),
             "CSS 2.2 §10.6.7: c1's auto height is not 30px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c8h", "30"),
             "CSS 2.2 §10.6.7: c8's auto height is not 30px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c13h", "40"),
             "CSS 2.2 §10.6.7: c13's auto height is not 40px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c14h", "40"),
             "CSS 2.2 §10.6.7: c14's auto height is not 40px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c16h", "35"),
             "CSS 2.2 §10.6.7: c16's auto height is not 35px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c18h", "20"),
             "CSS 2.2 §10.6.7: c18's auto height is not 20px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c22h", "30"),
             "CSS 2.2 §10.6.7: c22's auto height is not 30px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c25h", "20"),
             "CSS 2.2 §10.6.7: c25's auto height is not 20px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c26h", "61"),
             "CSS 2.2 §10.6.7: c26's auto height is not 61px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c27h", "40"),
             "CSS 2.2 §10.6.7: c27's auto height is not 40px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c30h", "30"),
             "CSS 2.2 §10.6.7: c30's auto height is not 30px, its lowest float's bottom margin edge or its content");
    fold_row(&fp_h_tt, &fp_h_why, param_value_is(js, "/api/floatplace", "c33h", "40"),
             "CSS 2.2 §10.6.7: c33's auto height is not 40px, its lowest float's bottom margin edge or its content");
    const Probe rows[] = {
        { "float-beside-and-below", fp_reached && fp_b_tt, "/api/floatplace", SESS_EXPLORE, fp_reached ? fp_b_why : fp_why },
        { "float-between-collapsing-margins", fp_reached && fp_m_tt, "/api/floatplace", SESS_EXPLORE, fp_reached ? fp_m_why : fp_why },
        { "float-nested-containing-blocks", fp_reached && fp_n_tt, "/api/floatplace", SESS_EXPLORE, fp_reached ? fp_n_why : fp_why },
        { "float-context-auto-height", fp_reached && fp_h_tt, "/api/floatplace", SESS_EXPLORE, fp_reached ? fp_h_why : fp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatplace);
