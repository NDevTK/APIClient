#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `leanacts` document: the finding states the one click its fire needs, and its witness is a run's of
   the first proof with an act left out, which fires under a marker of its own. */
static void probes_leanacts(const char *js, Probe *tab, int *n) {
    char src[192];
    int st = s_stage_prefix(js, "innerHTML", "{" LOCATION_HASH_SRC, src, sizeof src);
    const char *fired_why = NULL, *lean_why = NULL;
    int fired = 1, lean = 1;

    if (st == S_UNSEEN)
        st = s_stage_prefix(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    fold_row(&fired, &fired_why, st == S_FIRED, "the markup sink's search over location.hash did not fire a PoC");
    fold_row(&lean, &lean_why,
             st == S_FIRED && s_field(js, "innerHTML", src,
                                      "\"acts\":[{\"kind\":\"click\",\"target\":\"#laGo\",\"type\":\"click\"}]"),
             "the PoC states another list of acts than the one click on #laGo its fire needs");
    fold_row(&lean, &lean_why, st == S_FIRED && !s_field(js, "innerHTML", src, "postMessage(" TF_WITNESS_MARKER ","),
             "NOT REACHED: the finding is the first proof's, so no proof with an act left out took its place");
    const Probe rows[] = {
        { "la-fired", fired, "getElementById('laOut').innerHTML", SESS_EXPLORE, fired_why },
        { "la-needed-acts", lean, "getElementById('laOut').innerHTML", SESS_EXPLORE, lean_why, .gate = "la-fired" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_leanacts);
