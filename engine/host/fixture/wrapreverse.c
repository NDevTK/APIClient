#include "test_forced_rows.h"

/* The rows of the `wrapreverse` document (fixture/wrapreverse.h): each box's border box and offset, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_wrapreverse(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a1", "40x20@0_80", "css-flexbox-1 §5.2: wrap-reverse does not stack stretched lines from the bottom" },
        { "a2", "40x20@40_80", "css-flexbox-1 §5.2: wrap-reverse does not stack stretched lines from the bottom" },
        { "a3", "40x20@0_30", "css-flexbox-1 §5.2: wrap-reverse does not stack stretched lines from the bottom" },
        { "b1", "40x20@0_80", "css-flexbox-1 §5.2: align-content flex-start does not pack at the bottom" },
        { "b2", "40x20@40_80", "css-flexbox-1 §5.2: align-content flex-start does not pack at the bottom" },
        { "b3", "40x20@0_60", "css-flexbox-1 §5.2: align-content flex-start does not pack at the bottom" },
        { "c1", "40x20@0_20", "css-align-3 §4.1: align-content start does not pack at the top" },
        { "c2", "40x20@40_20", "css-align-3 §4.1: align-content start does not pack at the top" },
        { "c3", "40x20@0_0", "css-align-3 §4.1: align-content start does not pack at the top" },
        { "d1", "40x20@0_80", "css-align-3 §4.1: align-content end does not pack at the bottom" },
        { "d2", "40x20@40_80", "css-align-3 §4.1: align-content end does not pack at the bottom" },
        { "d3", "40x20@0_60", "css-align-3 §4.1: align-content end does not pack at the bottom" },
        { "e1", "40x20@0_20", "css-flexbox-1 §5.2: align-content flex-end does not pack at the top" },
        { "e2", "40x20@40_20", "css-flexbox-1 §5.2: align-content flex-end does not pack at the top" },
        { "e3", "40x20@0_0", "css-flexbox-1 §5.2: align-content flex-end does not pack at the top" },
        { "f1", "40x20@0_80", "css-align-3 §4.3: space-between does not put the first line at the bottom" },
        { "f2", "40x20@40_80", "css-align-3 §4.3: space-between does not put the first line at the bottom" },
        { "f3", "40x20@0_0", "css-align-3 §4.3: space-between does not put the first line at the bottom" },
        { "g1", "40x20@0_50", "css-flexbox-1 §5.2: centred wrap-reverse lines are not in reverse order" },
        { "g2", "40x20@40_50", "css-flexbox-1 §5.2: centred wrap-reverse lines are not in reverse order" },
        { "g3", "40x20@0_30", "css-flexbox-1 §5.2: centred wrap-reverse lines are not in reverse order" },
        { "h1", "40x20@0_50", "css-align-3 §4.1: align-items start does not align to a line's top" },
        { "h2", "40x20@40_50", "css-align-3 §4.1: align-items start does not align to a line's top" },
        { "h3", "40x20@0_0", "css-align-3 §4.1: align-items start does not align to a line's top" },
        { "i1", "40x20@0_80", "css-align-3 §4.1: align-items end does not align to a line's bottom" },
        { "i2", "40x20@40_80", "css-align-3 §4.1: align-items end does not align to a line's bottom" },
        { "i3", "40x20@0_30", "css-align-3 §4.1: align-items end does not align to a line's bottom" },
        { "j1", "40x20@0_50", "css-flexbox-1 §5.2: align-items flex-end does not align to a line's top" },
        { "j2", "40x20@40_50", "css-flexbox-1 §5.2: align-items flex-end does not align to a line's top" },
        { "j3", "40x20@0_0", "css-flexbox-1 §5.2: align-items flex-end does not align to a line's top" },
        { "k1", "40x20@0_65", "css-flexbox-1 §5.2: a centred item is not in its reversed line" },
        { "k2", "40x20@40_65", "css-flexbox-1 §5.2: a centred item is not in its reversed line" },
        { "k3", "40x20@0_15", "css-flexbox-1 §5.2: a centred item is not in its reversed line" },
        { "n1", "20x20@80_0", "css-flexbox-1 §5.2: column wrap-reverse does not stack lines from the right" },
        { "n2", "20x20@80_20", "css-flexbox-1 §5.2: column wrap-reverse does not stack lines from the right" },
        { "n3", "20x20@30_0", "css-flexbox-1 §5.2: column wrap-reverse does not stack lines from the right" },
        { "o1", "20x20@80_0", "css-flexbox-1 §5.2: column flex-start does not pack at the right" },
        { "o2", "20x20@80_20", "css-flexbox-1 §5.2: column flex-start does not pack at the right" },
        { "o3", "20x20@60_0", "css-flexbox-1 §5.2: column flex-start does not pack at the right" },
        { "p1", "20x20@30_0", "css-align-3 §4.1: column start and end do not name left and right" },
        { "p2", "30x20@20_20", "css-align-3 §4.1: column start and end do not name left and right" },
        { "p3", "20x20@0_0", "css-align-3 §4.1: column start and end do not name left and right" },
        { "q1", "40x20@0_20", "css-align-3 §4.4: a safe centred overflow is not packed at the start side" },
        { "q2", "40x20@40_20", "css-align-3 §4.4: a safe centred overflow is not packed at the start side" },
        { "q3", "40x20@0_0", "css-align-3 §4.4: a safe centred overflow is not packed at the start side" },
        { "r1", "40x20@0_15", "css-align-3 §4.1: an unsafe centred overflow is not centred" },
        { "r2", "40x20@40_15", "css-align-3 §4.1: an unsafe centred overflow is not centred" },
        { "r3", "40x20@0_-5", "css-align-3 §4.1: an unsafe centred overflow is not centred" },
        { "v1", "40x20@0_10", "css-align-3 §4.3: space-between's overflow is not packed at flex-start" },
        { "v2", "40x20@40_10", "css-align-3 §4.3: space-between's overflow is not packed at flex-start" },
        { "v3", "40x20@0_-10", "css-align-3 §4.3: space-between's overflow is not packed at flex-start" },
        { "w1", "40x20@0_20", "css-align-3 §4.3: space-around's overflow is not packed at the start side" },
        { "w2", "40x20@40_20", "css-align-3 §4.3: space-around's overflow is not packed at the start side" },
        { "w3", "40x20@0_0", "css-align-3 §4.3: space-around's overflow is not packed at the start side" },
        { "x1", "40x20@0_20", "css-align-3 §4.4: a safe end overflow is not packed at the start side" },
        { "x2", "40x20@40_20", "css-align-3 §4.4: a safe end overflow is not packed at the start side" },
        { "x3", "40x20@0_0", "css-align-3 §4.4: a safe end overflow is not packed at the start side" },
        { "y1", "40x20@0_20", "css-align-3 §4.4: a safe flex-end overflow is not packed at the start side" },
        { "y2", "40x20@40_20", "css-align-3 §4.4: a safe flex-end overflow is not packed at the start side" },
        { "y3", "40x20@0_0", "css-align-3 §4.4: a safe flex-end overflow is not packed at the start side" },
        { "z1", "40x20@0_20", "css-align-3 §4.4: a safe flex-start overflow is not packed at the start side" },
        { "z2", "40x20@40_20", "css-align-3 §4.4: a safe flex-start overflow is not packed at the start side" },
        { "z3", "40x20@0_0", "css-align-3 §4.4: a safe flex-start overflow is not packed at the start side" },
        { "A1", "20x30@0_70", "css-flexbox-1 §8.3: baselines are not flush with the bottom cross-start" },
        { "A2", "20x20@20_80", "css-flexbox-1 §8.3: baselines are not flush with the bottom cross-start" },
        { "A3", "20x50@40_50", "css-flexbox-1 §8.3: baselines are not flush with the bottom cross-start" },
        { "B1", "20x30@0_50", "css-flexbox-1 §8.3: last baselines are not flush with the top cross-end" },
        { "B2", "20x20@20_60", "css-flexbox-1 §8.3: last baselines are not flush with the top cross-end" },
        { "B3", "20x50@40_50", "css-flexbox-1 §8.3: last baselines are not flush with the top cross-end" },
        { "C1", "30x20@70_0", "css-flexbox-1 §8.3: column baselines are not flush with the right cross-start" },
        { "C2", "20x20@70_20", "css-flexbox-1 §8.3: column baselines are not flush with the right cross-start" },
        { "C3", "50x20@50_40", "css-flexbox-1 §8.3: column baselines are not flush with the right cross-start" },
        { "D1", "20x20@0_0", "css-flexbox-1 §9.4: a declared item width does not size a column line" },
        { "D2", "30x20@0_20", "css-flexbox-1 §9.4: a declared item width does not size a column line" },
        { "D3", "50x20@30_0", "css-flexbox-1 §9.4: a declared item width does not size a column line" },
    };
    const char *fl_why = NULL; int fl_tt = !!strstr(js, "\"/api/wrapreverse\"");
    unsigned i;

    fold_row(&fl_tt, &fl_why, fl_tt,
             "NOT REACHED: there is no /api/wrapreverse record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fl_tt, &fl_why, param_value_is(js, "/api/wrapreverse", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-wrap-reverse", fl_tt, "/api/wrapreverse", SESS_EXPLORE, fl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_wrapreverse);
