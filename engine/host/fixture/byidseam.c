#include "test_forced_rows.h"

/* The rows of the `byidseam` document (fixture/byidseam.h). */
static void probes_byidseam(const char *js, Probe *tab, int *n) {
    /* `isnot` is the arm a run without the fork takes too, so its row says only that the statement ran. */
    int byid_seam_reach = param_value_is(js, "/api/byidseam", "arm", "isnot");
    int byid_seam       = param_value_is(js, "/api/byidseam", "arm", "is");
    const Probe rows[] = {
        { "byid-seam-reach", byid_seam_reach, "/api/byidseam?arm=", SESS_EXPLORE,
          "no `/api/byidseam?arm=isnot` record: the statement that writes a source into `#bidseed`'s `id` and "
          "then calls getElementById did not run, or ran and emitted nothing. That is a reading about the "
          "SCHEDULE and not about core/dom/node.c's value seam — `isnot` is outcome 0 and is also the answer "
          "every build gave before the seam existed, so its absence is the statement missing rather than the "
          "fork missing" },
        { "byid-seam", byid_seam, "/api/byidseam?arm=", SESS_EXPLORE,
          "`/api/byidseam?arm=is` is absent while `arm=isnot` is present: the walk met an element whose `id` "
          "THIS FLOW HAS NOT DETERMINED and DECIDED the comparison instead of forking it, so the world in "
          "which that source is `bidwant` was deleted along with every endpoint and sink behind "
          "`getElementById('bidwant').…`. core/dom/node.c's byid_id_is is the seam: check that "
          "attr_value_concolic answers a concolic for the `id` attribute (the `setAttribute('id', bidu)` "
          "stores it there), and that concolic_pin_bytes answers NULL "
          "— a non-NULL pin DECIDES the comparison correctly and legitimately, and would mean this flow's own "
          "predicate had already fixed the hash, which nothing in this statement does",
          .gate = "byid-seam-reach" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_byidseam);
