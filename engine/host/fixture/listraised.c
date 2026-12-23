#include "test_forced_rows.h"

/* The rows of the `listraised` document (fixture/listraised.h). */
static void probes_listraised(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "lr-raised", param_value_is(js, "/api/lr-long", "n", "3"), "lrList", SESS_EXPLORE,
          "the length after a write past the end is not one past it" },
        { "lr-cut", param_value_is(js, "/api/lr-cut", "n", "2") && param_value_is(js, "/api/lr-cut", "cut", "true"), "lrList", SESS_EXPLORE,
          "a length the page wrote does not cut the element past it off" },
        { "lr-reversed", s_rooted_source(js, "innerHTML", "location.hash", (char[1024]){ 0 }, 1024), "lrOut", SESS_EXPLORE,
          "NOT REACHED: the reversed list was not joined into the write" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listraised);
