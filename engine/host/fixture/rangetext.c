#include "test_forced_rows.h"

/* The rows of the `rangetext` document (fixture/rangetext.h): CSSOM View §9's Range text rectangles. */
static void probes_rangetext(const char *js, Probe *tab, int *n) {
    const char *rt_why = NULL; int rt_tt = 1;
    fold_row(&rt_tt, &rt_why, !!strstr(js, "\"/api/rangetext\""),
             "NOT REACHED: no /api/rangetext record, so the document aborted before its fetch");
    fold_row(&rt_tt, &rt_why, param_value_is(js, "/api/rangetext", "n", "1") &&
                              param_value_is(js, "/api/rangetext", "x", "0") &&
                              param_value_is(js, "/api/rangetext", "y", "0") &&
                              param_value_is(js, "/api/rangetext", "w", "0") &&
                              param_value_is(js, "/api/rangetext", "h", "0"),
             "CSSOM View §9: a range over a whole Text node does not answer one rectangle equal to the content "
             "area of a span around the same characters");
    fold_row(&rt_tt, &rt_why, param_value_is(js, "/api/rangetext", "mn", "1") &&
                              param_value_is(js, "/api/rangetext", "ml", "-2") &&
                              param_value_is(js, "/api/rangetext", "mr", "0") &&
                              param_value_is(js, "/api/rangetext", "bw", "0"),
             "CSSOM View §9: a range over code units [1, 3) is not one rectangle from the 1/64 px that [0, 1) ends in "
             "to where [2, 3) ends, or its bounding box is not that rectangle");
    fold_row(&rt_tt, &rt_why, param_value_is(js, "/api/rangetext", "cn", "1") &&
                              param_value_is(js, "/api/rangetext", "cw", "0") &&
                              param_value_is(js, "/api/rangetext", "cx", "0") &&
                              param_value_is(js, "/api/rangetext", "wn", "2"),
             "CSSOM View §9: a collapsed range is not one zero-width rectangle where the next character starts, "
             "or a range over text on two lines does not answer two rectangles");
    const Probe rows[] = {
        { "range-text-rects", rt_tt, "/api/rangetext", SESS_EXPLORE, rt_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rangetext);
