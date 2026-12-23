#include "test_forced_rows.h"

/* The rows of the `controlstate` document (fixture/controlstate.h), one a statement of the page's. */
static void probes_controlstate(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "controls", "82.1241.1142.1141.1280.1242.1241.1242.124a.1245.1245.1241.1241.1285.1285.1261.1261.1241.1182.529"
          "1.1181.5291.1180.2180.1142.1261.1280.1182.5080.1281.1080.5090.1182.1280.1291.1281.1182.1281.124a"
          ".1082.1142.1081.1241.2081.2180.80.80.81.1241.81.81.2290.1280.40.40.1280.8080.10080.50080.10080.8"
          "1.1261" },
        { "edits", "3_8.2_8.3_8.3_7.2_8.1_7.2_8.1_7.2_8.3_7.4_7.2_8.6_8.6_8.4_7.6_8.4_7._8.4_7.2_8.3_7" },
        { "known", "1011111111111101111111111101000011111111111111111001" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ctlst-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/ctlst/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the control's pseudo-classes are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ctlst/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_controlstate);
