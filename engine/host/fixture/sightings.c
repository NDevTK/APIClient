#include "test_forced_rows.h"

#define SG_LINKS 16
#define SG_WORLDS 64

/* The rows of the `sightings` document (fixture/sightings.h). */
static void probes_sightings(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *sets = strstr(js, "\"sets\":["), *calls = strstr(js, "\"fetchCallSites\":[");
    int tt = 1, kept = 0;

    for (int i = 0; i < SG_LINKS; i++) {
        char at[64];
        Sightings s;

        snprintf(at, sizeof at, "https://x.test/sheet/sg%d.css", i);
        s = emitted_sightings(js, at, "forced");
        fold_row(&tt, &why, s.asked >= SG_WORLDS, "NOT REACHED: fewer worlds asked for a stylesheet than took the "
                                                  "head script's decisions");
        fold_row(&tt, &why, s.kept == 1, "a record keeps more than one sighting of worlds that assumed equally many "
                                         "things, so it grows with the worlds that ask for it");
        kept += s.kept;
    }
    /* A set is stated for a sighting that is kept, with the sets it extends: the flags object and its six members. */
    fold_row(&tt, &why, sets && calls && rows_count(sets, calls, "{\"set\":") <= 2 * (SG_LINKS + kept),
             "the document states sets of assumptions that no row names");
    const Probe rows[] = { { "sg-least", tt, "/sheet/sg0.css", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sightings);
