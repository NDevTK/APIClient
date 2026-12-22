#include "test_forced_rows.h"

/* The rows of the `checkclick` document (fixture/checkclick.h). */
static void probes_checkclick(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *key, *at, *want, *why; } R[] = {
        { "checkclick-box", "kSay('box')", "/api/kk-box", "01.cl_kc10101.in_kc.ch_kc.1false",
          "HTML §4.10.5: a click on a checkbox did not toggle it before its listeners, clear its indeterminateness and "
          "fire input and change" },
        { "checkclick-canceled", "kSay('stop')", "/api/kk-stop", "cl_kc00101.1true",
          "DOM §2.9 step 12.2: a canceled click did not restore the checkbox's checkedness and indeterminateness" },
        { "checkclick-radio", "kSay('radio')", "/api/kk-radio", "cl_kr111001.in_kr1.ch_kr1.cl_kr111001.cl_kr210101.10",
          "HTML §4.10.5.1.16: the radio button group, its events, or a canceled click's restoration" },
        { "checkclick-label", "kSay('label')", "/api/kk-label", "cl_kb11001.cl_kc211011.in_kc2.ch_kc2.cl_kn11011.cl_kl11011",
          "HTML §4.10.4: the label's click on its labeled control, or its silence for an interactive descendant and "
          "a canceled click" },
        { "checkclick-reset", "kSay('reset')", "/api/kk-reset", "cl_kz11010.re_kf.a1x01o",
          "HTML §4.10.22.6: a reset button did not fire `reset` and restore each control's default" },
        { "checkclick-nested", "kSay('nest')", "/api/kk-nest", "cl_11011.in.outother",
          "a form's `reset` reached the listeners of a form that holds it, where Chrome stops it" },
        { "checkclick-toggle", "kSay('toggle')", "/api/kk-toggle", "cl_ks11011.truefalse.kdco.kd2oc",
          "HTML §4.11.2: a click on a summary did not open its details, close the other of its name group and fire a "
          "toggle event at each" },
    };
    static char said[COUNTOF(R)][700];
    const char *world_why = NULL; int world_tt = 1;

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this log was not made");
        if (tt && !param_value_only_undriven(js, R[i].at, "l", R[i].want)) {
            char got[256];

            param_undriven_values(js, R[i].at, "l", got, sizeof got);
            snprintf(said[i], sizeof said[i], "%s: the page logged `%s`", R[i].why, got);
            fold_row(&tt, &why, 0, said[i]);
        }
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    FORK_ROW(js, &world_tt, &world_why, "/api/kk-world", "s",
             "the checkbox, the two radio buttons and the details in a world that clicked them and one that did not",
             "101true", "010false");
    const Probe world[] = { { "checkclick-world", world_tt, "/api/kk-world", SESS_EXPLORE, world_why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_checkclick);
