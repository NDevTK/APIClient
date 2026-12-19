#include "test_forced_rows.h"

/* The rows of the `flatshadow` document (fixture/flatshadow.h): CSS Scoping's flat tree under layout, a shadow
   tree's box and a slotted light child read back through getBoundingClientRect. */
static void probes_flatshadow(const char *js, Probe *tab, int *n) {
    const char *fs_why = NULL; int fs_tt = 1;
    fold_row(&fs_tt, &fs_why, !!strstr(js, "\"/api/flatshadow\""),
             "NOT REACHED: no /api/flatshadow record, so the document aborted before its fetch");
    fold_row(&fs_tt, &fs_why, param_value_is(js, "/api/flatshadow", "px", "7") &&
                              param_value_is(js, "/api/flatshadow", "pw", "1273") &&
                              param_value_is(js, "/api/flatshadow", "py", "0"),
             "CSS Scoping's flat tree: the shadow tree's #fsPad is not the host's first block child, at (7, 0) and "
             "1273px wide");
    fold_row(&fs_tt, &fs_why, param_value_is(js, "/api/flatshadow", "sx", "12") &&
                              param_value_is(js, "/api/flatshadow", "sy", "13") &&
                              param_value_is(js, "/api/flatshadow", "sw", "17"),
             "CSS Scoping's flat tree: the slotted #fsSlotted is not laid out as its slot's child, at (12, 13) and "
             "17px wide");
    const char *fg_why = NULL; int fg_tt = 1;
    fold_row(&fg_tt, &fg_why, param_value_is(js, "/api/flatshadow", "g", "1"),
             "DOM §4.2.4: the shadow root's getElementById('fsPad') is not its first element child #fsPad");
    const Probe rows[] = {
        { "flat-shadow", fs_tt, "/api/flatshadow", SESS_EXPLORE, fs_why },
        { "shadow-root-by-id", fg_tt, "/api/flatshadow", SESS_EXPLORE, fg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flatshadow);
