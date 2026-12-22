#include "test_forced_rows.h"

/* The rows of the `eventwhich` document (fixture/eventwhich.h). */
static void probes_eventwhich(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/wh/new", "l", "0_1_3_0_1_2_0_13_0_0"),
             "a constructed event's `which` is not Chrome's, or the init dictionary's `which` was read");
    const Probe made[] = { { "eventwhich-new", tt, "function whNew", SESS_EXPLORE, why } };
    probes_append(tab, n, made, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/wh/person", "l", "1_1_1_1_1"),
             "an event of a person's click does not state the primary button as 1");
    const Probe person[] = { { "eventwhich-person", tt, "function whClick", SESS_EXPLORE, why } };
    probes_append(tab, n, person, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/wh/world", "w", "an event's button and its `which`", "2_1_3", "3_2_0");
    const Probe world[] = { { "eventwhich-world", tt, "whEvent.initMouseEvent", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_eventwhich);
