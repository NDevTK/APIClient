#include "test_forced_rows.h"

/* The rows of the `inlineflex` document (fixture/inlineflex.h). */
static void probes_inlineflex(const char *js, Probe *tab, int *n) {
    /* css-flexbox-1 §8.5 "Flex Container Baselines": an `inline-flex` on a line beside text. */
    const char *iflexb_why = NULL; int iflexb_tt = 1;
    fold_row(&iflexb_tt, &iflexb_why, !!strstr(js, "\"/api/iflex\""),
             "NOT REACHED: there is no /api/iflex record at all, so the document aborted before its fetch");
    fold_row(&iflexb_tt, &iflexb_why, param_value_is(js, "/api/iflex", "t1", "5"),
             "css-flexbox-1 §8.5: the `inline-flex` is not aligned by its startmost item's first line");
    fold_row(&iflexb_tt, &iflexb_why, param_value_is(js, "/api/iflex", "t2", "9"),
             "css-flexbox-1 §8.5: the `inline-flex` is not aligned by its baseline-aligned items' shared baseline");
    fold_row(&iflexb_tt, &iflexb_why, param_value_is(js, "/api/iflex", "t3", "20"),
             "css-align-3 §9.1: the `inline-flex` with no item is not aligned by its margin box's bottom");
    fold_row(&iflexb_tt, &iflexb_why, param_value_is(js, "/api/iflex", "l3", "38"),
             "CSS 2.2 §10.8: the line holding the empty `inline-flex` is not its height");
    fold_row(&iflexb_tt, &iflexb_why, param_value_is(js, "/api/iflex", "t4", "9"),
             "css-flexbox-1 §8.5: the baseline is not synthesized from the startmost item, as Chrome 155 does");
    /* css-flexbox-1 §9.9.2 "Flex Container Intrinsic Cross Sizes" under an inline-block's shrink-to-fit. */
    const char *iflexw_why = NULL; int iflexw_tt = 1;
    fold_row(&iflexw_tt, &iflexw_why, param_value_is(js, "/api/iflex", "c5", "60"),
             "css-flexbox-1 §9.9.2: a `column` container's inline size is not its widest item's 60px contribution");
    fold_row(&iflexw_tt, &iflexw_why, param_value_is(js, "/api/iflex", "c6", "60"),
             "css-flexbox-1 §9.9.2: a multi-line `column` container with an automatic block size is not one line "
             "60px wide");
    fold_row(&iflexw_tt, &iflexw_why, param_value_is(js, "/api/iflex", "c7", "60"),
             "css-flexbox-1 §9.9.2: a multi-line `column` container with only a `min-height` is not one line "
             "60px wide");
    /* css-flexbox-1 §8.3's baseline-aligned items placed, read by an offset query under the resting job. */
    const char *iflexp_why = NULL; int iflexp_tt = !!strstr(js, "\"/api/iflex\"");
    fold_row(&iflexp_tt, &iflexp_why, iflexp_tt,
             "NOT REACHED: there is no /api/iflex record at all, so the document aborted before its fetch");
    fold_row(&iflexp_tt, &iflexp_why, param_value_is(js, "/api/iflex", "b2", "0"),
             "css-flexbox-1 §8.3: the one baseline-aligned item is not flush with its line's cross-start");
    fold_row(&iflexp_tt, &iflexp_why, param_value_is(js, "/api/iflex", "c8", "0"),
             "css-flexbox-1 §8.3: a multi-line container's first baseline-aligned item is not at its first line's "
             "cross-start");
    fold_row(&iflexp_tt, &iflexp_why, param_value_is(js, "/api/iflex", "b8", "29"),
             "css-flexbox-1 §9.4 step 8.1: the second line does not start below a first line sized by its "
             "baseline-sharing group (9px padding over one 20px line box)");
    const Probe rows[] = {
        { "inline-flex-baseline", iflexb_tt, "/api/iflex", SESS_EXPLORE, iflexb_why },
        { "inline-flex-baseline-place", iflexp_tt, "/api/iflex", SESS_EXPLORE, iflexp_why },
        { "flex-column-intrinsic-width", iflexw_tt, "/api/iflex", SESS_EXPLORE, iflexw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inlineflex);
