#include "test_forced_rows.h"

/* The rows of the `symname` document (fixture/symname.h): the driven listener's comparison of its unknown
   argument with the page's Symbol forks, so both of its arms reach the fetch, each sighting stating its arm. */
static void probes_symname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/symname", "skip", "1"),
             "no /api/symname?skip=1 record: the arm where the unknown is the page's Symbol did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/symname", "skip", "0"),
             "no /api/symname?skip=0 record: the arm where the unknown is another value did not run");
    /* Each arm's sighting states the decision that separates it, as a decision over the drive's own input. */
    const char *aw = NULL; int at = 1;
    fold_row(&at, &aw, cl_witness_without(js, "/api/symname", "\"taken\":true,\"over\":[\"driven\"]", "\"over\":[]"),
             "no /api/symname sighting states the comparison's true arm as a decision over the drive's input");
    fold_row(&at, &aw, cl_witness_without(js, "/api/symname", "\"taken\":false,\"over\":[\"driven\"]", "\"over\":[]"),
             "no /api/symname sighting states the comparison's false arm as a decision over the drive's input");
    const Probe rows[] = {
        { "symname", tt, "/api/symname", SESS_EXPLORE, why },
        { "symname-assumed", at, "/api/symname", SESS_EXPLORE, aw },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_symname);
