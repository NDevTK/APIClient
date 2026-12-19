#include "test_forced_rows.h"

/* The rows of the `shapewidth` document (fixture/shapewidth.h): each run's width against Chrome for Testing
   155.0.8059.84's over the same face files (the document's header). */
static void probes_shapewidth(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *chrome, *what; } W[] = {
        { "w0", "274.375", "DejaVu Sans `office`, its ffi ligature" },
        { "w1", "402.109375", "DejaVu Sans `AVAWAY`, GPOS kerned" },
        { "w2", "61.53125", "DejaVu Sans e with a combining acute" },
        { "w3", "61.28125", "DejaVu Sans a with two combining marks" },
        { "w4", "231.203125", "DejaVu Sans Arabic marhaba, joined" },
        { "w5", "221.296875", "DejaVu Sans Hebrew shalom" },
        { "w6", "683.59375", "Liberation Sans `AVAWAY Tokyo`" },
        { "w7", "418.75", "Liberation Sans `office fi ffl`" },
        { "w8", "646.046875", "Liberation Serif `AVAWAY Wave`" },
        { "w9", "361.234375", "DejaVu Sans Mono `office`" },
        { "w10", "372.5625", "Liberation Sans `To. Ta Y.`" },
        { "w11", "329.84375", "DejaVu Sans a, two unpaired surrogates, b" },
        { "n", "2", "the wrapped run's line count" },
        { "l0", "179.75", "the wrapped run's first line, cut after a space before a kerned pair" },
        { "l1", "238.921875", "the wrapped run's second line" },
    };
    static char why[sizeof W / sizeof W[0]][200], name[sizeof W / sizeof W[0]][24];
    Probe rows[sizeof W / sizeof W[0]];
    size_t i;
    bool reached = !!strstr(js, "\"/api/shapewidth\"");

    for (i = 0; i < COUNTOF(W); i++) {
        int ok = reached && param_value_is(js, "/api/shapewidth", W[i].param, W[i].chrome);

        snprintf(why[i], sizeof why[i], reached ? "%s is not Chrome 155's %s" : "NOT REACHED: no /api/shapewidth "
                 "record, so the document aborted before its fetch (%s, Chrome %s)", W[i].what, W[i].chrome);
        snprintf(name[i], sizeof name[i], "shape-width-%s", W[i].param);
        rows[i] = (Probe){ name[i], ok, "/api/shapewidth", SESS_EXPLORE, ok ? NULL : why[i] };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shapewidth);
