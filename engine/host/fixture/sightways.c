#include "test_forced_rows.h"

/* The rows of the `sightways` document (fixture/sightways.h). */
static void probes_sightways(const char *js, Probe *tab, int *n) {
    static const char one[] = "\"acts\":[{\"kind\":\"click\",\"target\":\"#swGo\"";
    const Sightings s = emitted_sightings(js, "/api/sw-go", "forced");
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, s.kept > 0, "NOT REACHED: no world sent /api/sw-go");
    fold_row(&tt, &why, cl_witness_without(js, "/api/sw-go", one, "#swArm"),
             "no kept sighting is the one click, which needs the fewest acts");
    fold_row(&tt, &why, cl_witness_without(js, "/api/sw-go", "#swArm", "{swFlags}.p"),
             "no kept sighting is the two clicks, which need the fewest members of the injected state");
    fold_row(&tt, &why, s.kept == 2, "the record keeps a sighting that needs no less of anything than another it keeps");
    const Probe rows[] = { { "sw-ways", tt, "/api/sw-go", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sightways);
