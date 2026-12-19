#include "test_forced_rows.h"

/* The rows of the `fragfork` document. */
static void probes_fragfork(const char *js, Probe *tab, int *n) {
    /* HTML §7.2.2.1's close() over a same-origin popup this document opened: `closed` reads true on the next
       line, since the incumbent is familiar with the popup by §7.3.2.2's first step. */
    /* A flow forked while §13.4's parse is feeding bytes: both arms finish the parse, so the record carries the
       whole text's length and the tail element's text. */
    const char *fragfork_why = NULL;
 int fragfork_tt = 1;
    fold_row(&fragfork_tt, &fragfork_why, !!strstr(js, "\"/api/fragfork\""),
             "NOT REACHED: there is no /api/fragfork record at all, so no arm finished the fragment parse");
    fold_row(&fragfork_tt, &fragfork_why,
             param_value_is(js, "/api/fragfork", "v", "200004") && param_value_is(js, "/api/fragfork", "t", "tail"),
             "the /api/fragfork record does not carry the whole parse — an arm finished it with bytes missing");
    const Probe rows[] = {
        { "frag-fork", fragfork_tt, "/api/fragfork", SESS_EXPLORE, fragfork_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragfork);
