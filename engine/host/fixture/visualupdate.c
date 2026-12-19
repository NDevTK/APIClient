#include "test_forced_rows.h"

/* The rows of the `visualupdate` document. */
static void probes_visualupdate(const char *js, Probe *tab, int *n) {
    /* HTML §8.1.7.3: a tree change after the first frame is a visible effect, so a rendering opportunity follows
       and step 16 delivers the ResizeObserver's initial observation (fixture/visualupdate.h). */
    const char *vupd_why = NULL; int vupd_tt = 1;
    fold_row(&vupd_tt, &vupd_why, !!strstr(js, "\"/api/vupd\""),
             "NOT REACHED: there is no /api/vupd record at all, not even the solver's drive of the callback");
    /* The solver drives an uncalled callback as an orphan, so a record alone proves nothing about the frame;
       the page's own timeline must have reached it. */
    fold_row(&vupd_tt, &vupd_why, emitted_record_has_both(js, "/api/vupd", "\"driven\":false", "\"ro\""),
             "only the solver's drive reached the callback: no rendering opportunity followed the append, so "
             "step 16 never delivered the observation — HTML §8.1.7.3's Unnecessary rendering step removed a "
             "document whose tree changed");
    fold_row(&vupd_tt, &vupd_why, param_value_is(js, "/api/vupd", "ro", "1"),
             "the ResizeObserver callback's request carries no ro=1");
    /* The attribute and the CSSOM change: each element's second delivery, reached by the page's own timeline. */
    const char *vupda_why = NULL; int vupda_tt = 1;
    fold_row(&vupda_tt, &vupda_why, emitted_record_has_both(js, "/api/vupda", "\"driven\":false", "\"attr\""),
             "no frame followed the style attribute write, so step 16 never reported `vb` at its new size — "
             "DOM §4.9's attribute change steps raised no visible effect");
    const char *vupdc_why = NULL; int vupdc_tt = 1;
    fold_row(&vupdc_tt, &vupdc_why, emitted_record_has_both(js, "/api/vupdc", "\"driven\":false", "\"cssom\""),
             "no frame followed the insertRule, so step 16 never reported `vc` at its new size — the CSSOM rule "
             "list write raised no visible effect");
    const Probe rows[] = {
        { "visual-update-after-mutation", vupd_tt, "/api/vupd", SESS_EXPLORE, vupd_why },
        { "visual-update-after-attribute", vupda_tt, "/api/vupda", SESS_EXPLORE, vupda_why },
        { "visual-update-after-cssom", vupdc_tt, "/api/vupdc", SESS_EXPLORE, vupdc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_visualupdate);
