#include "test_forced_rows.h"

/* How many worlds the document waits for: far more than any constant part of the statement could hide. */
#define AL_WORLDS 60

/* The rows of the `assumeloop` document (fixture/assumeloop.h). */
static void probes_assumeloop(const char *js, Probe *tab, int *n) {
    const Sightings s = emitted_sightings(js, "/api/al-walk", NULL);
    const char *sets = strstr(js, "\"sets\":["), *calls = strstr(js, "\"fetchCallSites\":["), *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, s.asked >= AL_WORLDS, "NOT REACHED: fewer worlds than the row waits for left the walk");
    /* The world that leaves at the first turn relies on least, whichever reached the request first. */
    fold_row(&tt, &why, s.kept == 1, "the record keeps a world that took more turns than another it keeps");
    fold_row(&tt, &why, sets && calls && rows_count(sets, calls, "{\"set\":") < AL_WORLDS,
             "the document states the sets of worlds no row names");
    const Probe rows[] = { { "al-linear", tt, "/api/al-walk", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_assumeloop);
