#include "test_forced_rows.h"

/* The rows of the `focusbox` document (fixture/focusbox.h). */
static void probes_focusbox(const char *js, Probe *tab, int *n) {
    /* HTML §6.6.7's autofocus flush, §4.11.4's dialog focusing steps and §6.12's popover focusing steps, each
       deciding "being rendered" of its candidates on a layout job its machine enters. */
    const char *fb_why = NULL; int fb_tt = 1;
    fold_row(&fb_tt, &fb_why, !!strstr(js, "\"/api/focusbox\""),
             "NOT REACHED: there is no /api/focusbox record, so the animation frame callback never ran or the "
             "document aborted before it");
    fold_row(&fb_tt, &fb_why, param_value_is(js, "/api/focusbox", "a", "af"),
             "HTML §6.6.7: the autofocus flush did not skip the unrendered candidate and focus the `input`");
    fold_row(&fb_tt, &fb_why, param_value_is(js, "/api/focusbox", "d", "db"),
             "HTML §4.11.4: the dialog's focus delegate is not the first rendered button");
    fold_row(&fb_tt, &fb_why, param_value_is(js, "/api/focusbox", "q", "q2"),
             "HTML §6.6.4: a parsed `<button autofocus>` is not its dialog's autofocus delegate");
    /* §6.12's popover focusing steps step 2 runs the same dialog focusing steps over a `dialog popover`. */
    const char *fp_why = NULL; int fp_tt = 1;
    fold_row(&fp_tt, &fp_why, !!strstr(js, "\"/api/focusbox\""),
             "NOT REACHED: there is no /api/focusbox record, so showPopover() never returned");
    fold_row(&fp_tt, &fp_why, param_value_is(js, "/api/focusbox", "p", "dpb"),
             "HTML §6.12: a `dialog popover`'s focusing steps did not focus its button through the dialog "
             "focusing steps");
    const Probe rows[] = {
        { "focus-box", fb_tt, "/api/focusbox", SESS_EXPLORE, fb_why },
        { "popover-focus", fp_tt, "/api/focusbox", SESS_EXPLORE, fp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_focusbox);
