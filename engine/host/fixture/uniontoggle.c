#include "test_forced_rows.h"

/* The rows of the `uniontoggle` document (fixture/uniontoggle.h): every world's sequence of togglePopover answers is
   the one §3.2.25's arms compute. Read positionally: an 'F' at position 1 or 6 is step 4 unimplemented, a
   '!TypeError' at position 3 or 5 is a non-Object sent to §3.2.17's walk, a '?' is a §6.12 step returning before
   step 8. */
static void probes_uniontoggle(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/uniontoggle\""),
             "NOT REACHED: there is no /api/uniontoggle record, so the sequence never finished or the document "
             "aborted");
    fold_row(&tt, &why, param_value_is(js, "/api/uniontoggle", "g", "TFFTFTF") &&
                            param_value_only_all(js, "/api/uniontoggle", "g", "TFFTFTF"),
             "Web IDL §3.2.25 over (TogglePopoverOptions or boolean): a world's togglePopover answers are not "
             "\"TFFTFTF\"");
    const Probe rows[] = {
        { "union-toggle-popover", tt, "/api/uniontoggle", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uniontoggle);
