#include "test_forced_rows.h"

/* The rows of the `cqunits` document (fixture/cqunits.h). */
static void probes_cqunits(const char *js, Probe *tab, int *n) {
    const char *cq_sz_why = NULL; int cq_sz_tt = 1;
    const char *cq_fb_why = NULL; int cq_fb_tt = 1;
    const char *cq_ax_why = NULL; int cq_ax_tt = 1;
    const char *cq_ct_why = NULL; int cq_ct_tt = 1;
    const char *cq_cv_why = NULL; int cq_cv_tt = 1;
    const char *cq_rule_why = NULL; int cq_rule_tt = 1;
    int reached = !!strstr(js, "\"/api/cqunits\"");
    const char *nr = "NOT REACHED: there is no /api/cqunits record at all, so the document aborted before its fetch";

    fold_row(&cq_sz_tt, &cq_sz_why, reached, nr);
    fold_row(&cq_fb_tt, &cq_fb_why, reached, nr);
    fold_row(&cq_ax_tt, &cq_ax_why, reached, nr);
    fold_row(&cq_ct_tt, &cq_ct_why, reached, nr);
    fold_row(&cq_cv_tt, &cq_cv_why, reached, nr);
    fold_row(&cq_rule_tt, &cq_rule_why, reached, nr);
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qa", "11"),
             "CSS Conditional 5 §5.4: `@container (width > 200px)` under a 300px container did not apply");
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qb", "5"),
             "CSS Conditional 5 §5.4: `@container (width > 400px)` under a 300px container applied");
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qn", "13"),
             "CSS Conditional 5 §5.4: `@container card (inline-size >= 300px)` did not select the container named "
             "`card` or did not read its inline size");
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qh", "5"),
             "CSS Conditional 5 §5.4: `@container (height > 0px)` applied under an `inline-size` container, which "
             "accepts no block-axis query, so no container is selected and the query is unknown");
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qe", "5"),
             "CSS Conditional 5 §6.1: `16em` in a container query is not the container's 16 x 20px = 320px");
    fold_row(&cq_rule_tt, &cq_rule_why, param_value_is(js, "/api/cqunits", "qo", "5"),
             "CSS Conditional 5 §5.4: an `@container` rule applied to an element with no query container");
    fold_row(&cq_sz_tt, &cq_sz_why, param_value_is(js, "/api/cqunits", "stw", "30"),
             "CSS Conditional 5 §7: `10cqw` under a 300px `size` container is not 30px");
    fold_row(&cq_sz_tt, &cq_sz_why, param_value_is(js, "/api/cqunits", "sth", "20"),
             "CSS Conditional 5 §7: `10cqh` under a 200px-tall `size` container is not 20px");
    fold_row(&cq_sz_tt, &cq_sz_why, param_value_is(js, "/api/cqunits", "stml", "20px"),
             "CSS Conditional 5 §7: `10cqmin` is not the smaller of `10cqi` (30px) and `10cqb` (20px)");
    fold_row(&cq_sz_tt, &cq_sz_why, param_value_is(js, "/api/cqunits", "stmt", "30px"),
             "CSS Conditional 5 §7: `10cqmax` is not the larger of `10cqi` (30px) and `10cqb` (20px)");
    fold_row(&cq_fb_tt, &cq_fb_why, param_value_is(js, "/api/cqunits", "ncw", "128"),
             "CSS Conditional 5 §7: `10cqw` with no query container is not 10% of the 1280px small viewport");
    fold_row(&cq_fb_tt, &cq_fb_why, param_value_is(js, "/api/cqunits", "nch", "72"),
             "CSS Conditional 5 §7: `10cqh` with no query container is not 10% of the 720px small viewport");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "itw", "40"),
             "CSS Conditional 5 §7: `10cqi` under a 400px `inline-size` container is not 40px");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "ith", "72"),
             "CSS Conditional 5 §7: `10cqb` under an `inline-size` container, which accepts no block-axis query, "
             "did not fall back to the small viewport's height");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "ich", "72"),
             "css-contain-2 §3.2: the `inline-size` container's block size does not follow its content");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "ntw", "10"),
             "CSS Conditional 5 §7: `10cqw` did not select the nearest container accepting the horizontal axis "
             "(the 100px `inline-size` one)");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "nth", "40"),
             "CSS Conditional 5 §7: `10cqh` did not pass the `inline-size` container to the 400px-tall `size` one");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "iew", "30"),
             "CSS Conditional 5 §7: a `size` container on a non-atomic inline, which size containment cannot "
             "apply to, was not passed (width)");
    fold_row(&cq_ax_tt, &cq_ax_why, param_value_is(js, "/api/cqunits", "ieh", "25"),
             "CSS Conditional 5 §7: a `size` container on a non-atomic inline was not passed (height)");
    fold_row(&cq_ct_tt, &cq_ct_why, param_value_is(js, "/api/cqunits", "szh", "0"),
             "CSS Conditional 5 §5.1: `container-type: size` did not apply size containment, so the box's auto "
             "height is not that of an empty box");
    fold_row(&cq_cv_tt, &cq_cv_why, param_value_is(js, "/api/cqunits", "cnn", "card_main"),
             "CSS Conditional 5 §5.3: `container: card main / inline-size` does not set `container-name`");
    fold_row(&cq_cv_tt, &cq_cv_why, param_value_is(js, "/api/cqunits", "cnt", "inline-size"),
             "CSS Conditional 5 §5.3: `container: card main / inline-size` does not set `container-type`");
    fold_row(&cq_cv_tt, &cq_cv_why, param_value_is(js, "/api/cqunits", "cst", "size_scroll-state"),
             "CSS Conditional 5 §5.1: `scroll-state size` does not compute to the grammar's order");
    fold_row(&cq_cv_tt, &cq_cv_why, param_value_is(js, "/api/cqunits", "sct", "size"),
             "CSS Conditional 5 §5.1: `container-type: size` does not compute to itself");
    fold_row(&cq_cv_tt, &cq_cv_why, param_value_is(js, "/api/cqunits", "scn", "none"),
             "CSS Conditional 5 §5.2: an undeclared `container-name` is not its initial `none`");
    const Probe rows[] = {
        { "cq-size-container", cq_sz_tt, "/api/cqunits", SESS_EXPLORE, cq_sz_why },
        { "cq-no-container-fallback", cq_fb_tt, "/api/cqunits", SESS_EXPLORE, cq_fb_why },
        { "cq-axis-selection", cq_ax_tt, "/api/cqunits", SESS_EXPLORE, cq_ax_why },
        { "cq-container-type-containment", cq_ct_tt, "/api/cqunits", SESS_EXPLORE, cq_ct_why },
        { "cq-computed-value", cq_cv_tt, "/api/cqunits", SESS_EXPLORE, cq_cv_why },
        { "cq-container-rule", cq_rule_tt, "/api/cqunits", SESS_EXPLORE, cq_rule_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cqunits);
