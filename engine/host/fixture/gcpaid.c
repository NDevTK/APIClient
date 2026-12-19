#include "test_forced_rows.h"

/* The rows of the `gcpaid` document (fixture/gcpaid.h). A whole-heap collection owed by births is begun once the
   births since the last one reach half its survivors (JS_GC_OBJ_THRESHOLD_MIN's floor aside), so its input, the
   survivors and those births, is at most three times them, and the collections' input summed is at most three
   times every birth counted. The run sells nothing, so no collector work is residency's. */
static void probes_gcpaid(const char *js, Probe *tab, int *n) {
    const long births = tf_census_row(js, "_heap", "gcBirths"), input = tf_census_row(js, "_heap", "gcInput");
    const int reached = param_value_is(js, "/api/gcpaid", "kept", "60000");
    const char *in_why = NULL, *res_why = NULL; int in_tt = 1, res_tt = 1;
    fold_row(&in_tt, &in_why, reached,
             "NOT REACHED: there is no /api/gcpaid record with a member's 60000 kept objects");
    fold_row(&in_tt, &in_why, tf_census_row(js, "_heap", "gcCollections") >= 1 && births >= 1 && input >= 1,
             "NOT REACHED: the census counts no whole-heap collection answering the births, or no birth");
    fold_row(&in_tt, &in_why, input <= 3 * births,
             "`_heap.gcInput` is more than three times `_heap.gcBirths`: a collection was owed by fewer births than "
             "half the population it visits, so the collector's input is not what the program's births owed it");
    fold_row(&res_tt, &res_why, reached && tf_census_row(js, "_cold", "sold") == 0 &&
                                    tf_census_row(js, "_heap", "gcSaleBatches") == 0,
             "NOT REACHED: the run sold a member, so residency may owe collector work");
    fold_row(&res_tt, &res_why, tf_census_row(js, "_cold", "residencyWork") == 0,
             "`_cold.residencyWork` is above zero in a run that sold nothing: collector work was banked as "
             "residency's, so no path paid it");
    const Probe rows[] = {
        { "collector-input-owed-by-births", in_tt, "/api/gcpaid", SESS_EXPLORE, in_why },
        { "collector-work-not-residency", res_tt, "/api/gcpaid", SESS_EXPLORE, res_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gcpaid);
