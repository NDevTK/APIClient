#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `lazyimg` document (fixture/lazyimg.h). A request is read off the pending lines the fixture's
   zone was shown: an unforced one is the page's own act, which the egress default sends. */
static void probes_lazyimg(const char *js, Probe *tab, int *n) {
    const char *in_why = NULL, *mg_why = NULL, *sc_why = NULL, *ea_why = NULL;
    int in_tt = 1, mg_tt = 1, sc_tt = 1, ea_tt = 1;

    fold_row(&in_tt, &in_why, !!strstr(js, "\"/api/lz-done\""),
             "NOT REACHED: there is no /api/lz-done record, so the document's task never ran");
    fold_row(&in_tt, &in_why, tf_seen_unforced("https://x.test/img/lz-in.png"),
             "a lazy image inside the viewport was not requested on the unforced run");
    fold_row(&in_tt, &in_why, tf_seen_unforced("https://x.test/img/lz-plain.png"),
             "an eager image below the viewport was not requested on the unforced run");
    fold_row(&mg_tt, &mg_why, tf_seen_unforced("https://x.test/img/lz-near.png"),
             "a lazy image 1240px below the viewport, inside the 1250px margin, was not requested");
    fold_row(&mg_tt, &mg_why, !tf_seen_unforced("https://x.test/img/lz-far.png"),
             "a lazy image past the 1250px margin below the viewport was requested on the unforced run");
    fold_row(&mg_tt, &mg_why, tf_seen_unforced("https://x.test/img/lz-xin.png"),
             "a lazy image 610px right of the viewport, inside the 625px margin, was not requested");
    fold_row(&mg_tt, &mg_why, !tf_seen_unforced("https://x.test/img/lz-xout.png"),
             "a lazy image past the 625px margin right of the viewport was requested on the unforced run");
    fold_row(&sc_tt, &sc_why, !tf_seen_unforced("https://x.test/img/lz-below.png"),
             "a lazy image far below the viewport was requested on the unforced run");
    fold_row(&sc_tt, &sc_why, tf_seen_driven("https://x.test/img/lz-below.png", PENDING_DRIVEN_YES),
             "no world scrolled the lazy image below the viewport into view and requested it");
    fold_row(&sc_tt, &sc_why, !tf_seen_line("https://x.test/img/lz-none.png", PENDING_PINNED_NO, NULL) &&
                              !tf_seen_line("https://x.test/img/lz-none.png", PENDING_PINNED_YES, NULL),
             "a lazy image with no box was requested");
    fold_row(&ea_tt, &ea_why, tf_seen_unforced("https://x.test/img/lz-eager.png"),
             "a deferred lazy image whose loading became eager was not requested on the unforced run");
    const Probe rows[] = {
        { "lazy-img-in-view", in_tt, "/api/lz-done", SESS_EXPLORE, in_why },
        { "lazy-img-margin", mg_tt, "/api/lz-done", SESS_EXPLORE, mg_why },
        { "lazy-img-scroll", sc_tt, "/api/lz-done", SESS_EXPLORE, sc_why },
        { "lazy-img-eager-change", ea_tt, "/api/lz-done", SESS_EXPLORE, ea_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lazyimg);
