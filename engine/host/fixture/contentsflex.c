#include "test_forced_rows.h"

/* The rows of the `contentsflex` document. */
static void probes_contentsflex(const char *js, Probe *tab, int *n) {
    /* css-display-3 §2.5's `contents` splice makes `cf` an item of the flex container, and css-flexbox-1 §9.2
       sizes it to its 120px max-content (fixture/contentsflex.h). */
    const char *cflexw_why = NULL; int cflexw_tt = 1;
    fold_row(&cflexw_tt, &cflexw_why, !!strstr(js, "\"/api/cflexw\""),
             "NOT REACHED: there is no /api/cflexw record at all — a document that aborted at "
             "core/layout/used_value.c's contents-splice DFAIL emits nothing, and that DFAIL names what to build");
    fold_row(&cflexw_tt, &cflexw_why, param_value_is(js, "/api/cflexw", "w", "120px"),
             "css-flexbox-1 §9.2: the spliced flex item's used width is not its 120px max-content size");
    const Probe rows[] = {
        { "contents-flex-item-width", cflexw_tt, "/api/cflexw", SESS_EXPLORE, cflexw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_contentsflex);
