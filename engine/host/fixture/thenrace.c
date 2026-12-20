#include "test_forced_rows.h"

/* The rows of the `thenrace` document (fixture/thenrace.h): a reply whose settle reads a page-owned `then` runs
   page code, so the frame is raced against its arrival and both orders run. */
static void probes_thenrace(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    const int rf = param_undriven_count(js, "/api/trorder", "v", "reply-frame");
    const int fr = param_undriven_count(js, "/api/trorder", "v", "frame-reply");

    fold_row(&tt, &why, rf > 0 && fr > 0,
             "a fetch() reply whose settle reads a `then` getter on Object.prototype was not raced against the "
             "frame in both orders: the arrival was taken as running no page code (fetch_delivery_runs_page_code "
             "missed the page-owned `then`), so the race commuted");
    fold_row(&tt, &why, rf + fr == param_undriven_count(js, "/api/trorder", "v", NULL),
             "/api/trorder recorded an order that is neither the reply before the frame nor after it");
    const Probe rows[] = {
        { "then-race", tt, "/api/trorder", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_thenrace);
