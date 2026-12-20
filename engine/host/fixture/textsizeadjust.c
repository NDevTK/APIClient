#include "test_forced_rows.h"
#include "fixture/textsizeadjust.h"

/* The rows of the `textsizeadjust` document (fixture/textsizeadjust.h). text-size-adjust-property: the grammar,
   the alias, the computed value and the absent desktop effect, as Chrome 155 reads them. text-size-adjust-fork:
   after a fork, each world reads its own arm. */
static void probes_textsizeadjust(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/textsizeadjustfork", "r", "W"),
             "no world where the storage read pinned `w` read its own `150%` with its font size unchanged");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/textsizeadjustfork", "r", "A"),
             "no world on the other arm read its own `none` computed as `100%` with its font size unchanged");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/textsizeadjustfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "text-size-adjust-property", strstr(js, "TEXTSIZEADJUSTOK") != NULL, "/api/textsizeadjust", SESS_EXPLORE },
        { "text-size-adjust-fork", fk_tt, "/api/textsizeadjustfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_textsizeadjust);
