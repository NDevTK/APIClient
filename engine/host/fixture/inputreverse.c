#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The row of the `inputreverse` document (fixture/inputreverse.h): the proof opens the page with the text written backwards. */
static void probes_inputreverse(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, has, "NOT REACHED: no record of the write behind the test");
    fold_row(&tt, &why, has && s_stage(js, "innerHTML", src) == S_FIRED && strstr(js, "?abcd#") != NULL,
             "the write is not proven by an address whose query is the tested text backwards");
    const Probe rows[] = { { "irv-fired", tt, "irvOut", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inputreverse);
