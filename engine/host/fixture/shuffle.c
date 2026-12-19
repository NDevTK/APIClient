#include "test_forced_rows.h"

/* The rows of the `shuffle` document (fixture/shuffle.h): element accesses at an index that is an environment
   unknown holding an example run on the example's index. */
static void probes_shuffle(const char *js, Probe *tab, int *n) {
    const char *node_why = NULL; int node_tt = 1;
    const char *pick_why = NULL; int pick_tt = 1;

    fold_row(&node_tt, &node_why, !!strstr(js, "\"/api/shuffled\""),
             "NOT REACHED: there is no /api/shuffled record, so the script threw before its fetch — an element read "
             "at an index computed from Math.random() did not answer the Node the Array holds there, and "
             "appendChild refused it");
    fold_row(&node_tt, &node_why, param_value_is(js, "/api/shuffled", "n", "4"),
             "the rail does not hold four children after its tiles were shuffled and appended");
    fold_row(&node_tt, &node_why, param_value_is(js, "/api/shuffled", "set", "abcd"),
             "the shuffled rail is not a permutation of its four tiles: a swap through the unknown index read or "
             "wrote a slot other than the example's");
    fold_row(&pick_tt, &pick_why,
             emitted_record_has(js, "/api/shpick", "shTookFirst") && emitted_record_has(js, "/api/shpick", "shTookSecond"),
             "/api/shpick does not stand at both arms of the comparison over a String picked at a Math.random() "
             "index: the pick is still an unknown, whose example is the element at the example's index");
    const Probe rows[] = {
        { "shuffle-nodes-kept", node_tt, "/api/shuffled", SESS_EXPLORE, node_why },
        { "shuffle-pick-forks", pick_tt, "/api/shpick", SESS_EXPLORE, pick_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shuffle);
