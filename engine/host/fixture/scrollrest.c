#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `scrollrest` document (fixture/scrollrest.h): CSSOM View §6.1's scroll a target into view for
   a target in a scroll container below 20,000 block boxes. scroll-into-view-rests: every turn offers a suspend
   point within one quantum of work, read from `sliceOverrunGapWork`, and the box and the window land where
   Chrome puts them. scroll-events-element: §13.2's events across the boxes and frames, in Chrome's order.
   scroll-position-unobservable: a scrolled element, frozen or not, shows the page nothing of its position. */
static void probes_scrollrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1;
    const char *ev_why = NULL;
    int ev_tt = 1;
    const char *lk_why = NULL;
    int lk_tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/scrollintorest\""),
             "NOT REACHED: no /api/scrollintorest record, so the document aborted before its fetch");
    fold_row(&tt, &why, param_value_is(js, "/api/scrollintorest", "t", "160"),
             "CSSOM View §6.1: scrollIntoView did not scroll the overflow:auto box to 160");
    fold_row(&tt, &why, param_value_is(js, "/api/scrollintorest", "y", "19330"),
             "CSSOM View §6.1: scrollIntoView did not scroll the window to 19,330");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: scroll a target into view read a "
             "scrolling box's layout or the target's border box on a drive that does not rest");
    fold_row(&ev_tt, &ev_why, !!strstr(js, "\"/api/srscrolled\""),
             "NOT REACHED: no /api/srscrolled record, so the listener-scrolled box's `scrollend` never fired");
    fold_row(&ev_tt, &ev_why, param_value_is(js, "/api/srscrolled", "o", "bs00.be00.ds10.w.de10.f.4s00.4e00."),
             "CSSOM View §13.2, as Chrome 153.0.8010.12 fires it: the box's `scroll` then `scrollend` (neither "
             "bubbling nor cancelable), then the document's bubbling `scroll` (seen by window) and `scrollend`, "
             "all before the frame's animation callback; then, a frame later, the two events of the box the "
             "first `scroll` listener scrolled");
    fold_row(&ev_tt, &ev_why, param_value_is(js, "/api/srscrolled", "t4", "5"),
             "CSSOM View §6: a scrollTop set from a `scroll` listener did not scroll its box to 5");
    fold_row(&lk_tt, &lk_why, !!strstr(js, "\"/api/srleak\""),
             "NOT REACHED: no /api/srleak record, so the document aborted before its reads");
    fold_row(&lk_tt, &lk_why, param_value_is(js, "/api/srleak", "k", "0.0.0.0.0.DataCloneError.DataCloneError"),
             "a scrolled element shows the page an own key, an own symbol (directly or through a Proxy), an own "
             "for-in key, or clones: its scroll position is not held where the page cannot reach");
    fold_row(&lk_tt, &lk_why, param_value_is(js, "/api/srleak", "f", "0.0.0.0.0.DataCloneError.DataCloneError"),
             "a frozen scrolled element shows the page an own key, symbol or clone");
    fold_row(&lk_tt, &lk_why, param_value_is(js, "/api/srleak", "p", "30"),
             "CSSOM View §6: the scrollTop setter did not scroll the unfrozen box to 30, so its reads above saw "
             "an element that holds no scroll position");
    fold_row(&lk_tt, &lk_why, param_value_is(js, "/api/srleak", "s", "10"),
             "CSSOM View §6: a frozen element's scrollTop setter did not scroll it to 10 — freezing the wrapper "
             "is the page's act on its own object and does not reach the element's scroll position");
    const Probe rows[] = {
        { "scroll-into-view-rests", tt, "/api/scrollintorest", SESS_EXPLORE, why },
        { "scroll-events-element", ev_tt, "/api/srscrolled", SESS_EXPLORE, ev_why },
        { "scroll-position-unobservable", lk_tt, "/api/srleak", SESS_EXPLORE, lk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollrest);
