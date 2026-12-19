#include "test_forced_rows.h"

/* The rows of the `declines` document. */
static void probes_declines(const char *js, Probe *tab, int *n) {
    /* A frontier left parked on refusals: HTML_DECLINES's zone declines its XMLHttpRequest and every fetch()
       but one GET, and the session parks the waiting arms, one of them suspended inside the XHR's send task
       with a later task queued, rather than aborting. */
    const char *declines_why = NULL;
 int declines_tt = 1;
    fold_row(&declines_tt, &declines_why,
             !!strstr(js, "\"/api/decl/redir\"") && !!strstr(js, "/api/decl/sub/rel-xhr"),
             "NOT REACHED: there is no /api/decl/redir record or no record of the XMLHttpRequest to "
             "/api/decl/sub/rel-xhr, so the document's program did not run to its XHR and its served GET");
    /* The declined POST's failure arm (flow_decline_fork) takes Fetch §5.6's network error on a path marked
       forced, and the page attaches no handler, so HTML §8.1.4.7 reports the rejection there and nowhere else.
       It is this engine's exploration and solver/result.c files it so. The invented message is the control that
       the explored array is not every message. */
    const char *declerr_why = NULL; int declerr_tt = 1;
    fold_row(&declerr_tt, &declerr_why, tf_err_listed(js, "pageErrors", "TypeError: Failed to fetch"),
             "NOT REACHED: `pageErrors` names no `TypeError: Failed to fetch`, so no failure arm of the declined "
             "POST reached a microtask checkpoint with its rejection unhandled");
    fold_row(&declerr_tt, &declerr_why, tf_err_listed(js, "pageErrorsExplored", "TypeError: Failed to fetch"),
             "the declined POST's rejection, raised only on flow_decline_fork's forced failure arm, is not in "
             "`pageErrorsExplored` — result_page_error did not read the arm's forced provenance, or an "
             "occurrence of the same pair stood on a path nothing forced");
    fold_row(&declerr_tt, &declerr_why, !tf_err_listed(js, "pageErrorsExplored", "declINVENTED"),
             "`pageErrorsExplored` names a message no program of this document raises");
    /* The unaddressed XMLHttpRequest's refusal forks like a fetch()'s, asking Fetch §4.1 step 12's same-origin
       test over its unknown address first, and its failure arm fires `error`. */
    const char *uxerr_why = NULL; int uxerr_tt = 1;
    fold_row(&uxerr_tt, &uxerr_why, !!strstr(js, "\"/api/decl/uxerr\""),
             "NOT REACHED: no /api/decl/uxerr record, so no failure arm of the unaddressed XMLHttpRequest's "
             "refusal fired its error event");
    const Probe rows[] = {
        { "declines-xhr-unaddressed", uxerr_tt, "/api/decl/uxerr", SESS_EXPLORE, uxerr_why },
        { "declines-park", declines_tt, "/api/decl/redir", SESS_EXPLORE, declines_why },
        { "declines-forced-pageerr", declerr_tt, "/api/decl/redir", SESS_EXPLORE, declerr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_declines);
