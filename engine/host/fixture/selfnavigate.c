#include "test_forced_rows.h"

/* The row of the `selfnavigate` document (fixture/selfnavigate.h). */
static void probes_selfnavigate(const char *js, Probe *tab, int *n) {
    const char *open = strstr(js, "?apiclientverify");
    const Probe rows[] = {
        { "sn-path", open != NULL && !strstr(js, "?apiclientverify#") && !strstr(js, "/apiclientverify"), "selfNavOut", SESS_EXPLORE,
          "the attack opens another path, where the server answers another page, or a fragment, which navigates in place" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_selfnavigate);
