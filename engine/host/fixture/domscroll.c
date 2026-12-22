#include "test_forced_rows.h"

/* The rows of the `domscroll` document (fixture/domscroll.h). */
static void probes_domscroll(const char *js, Probe *tab, int *n) {
    int tt = 1;
    const char *why = NULL;

    fold_row(&tt, &why, !strstr(js, "wrong"), "a statement of the document recorded its `wrong` token");
    /* The options are read as declared: four spellings are taken, and a bogus enumeration rejects. */
    fold_row(&tt, &why, emitted_record_has(js, "/api/scrollarm", "isscrollarm"), "/api/scrollarm");
    fold_row(&tt, &why, emitted_record_has(js, "/api/scrolllong", "islongscroll"), "/api/scrolllong");
    const Probe rows[] = {
        { "scroll-algo", tt, "/api/scrollarm", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_domscroll);
