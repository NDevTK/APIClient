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

static void probes_pathrequest(const char *js, Probe *tab, int *n) {
    static const char *const ATTACK[] = { "\"address\":\"https://x.test/apiclientverify\"", "\"notAsked\":[{\"what\":\"path\"}]", NULL };
    const Probe rows[] = {
        { "path-request", rr_has(js, "/api/navpath", ATTACK), "/api/navpath", SESS_EXPLORE,
          "NOT REACHED, or a request shaped by the path alone states no attack through it, or not that the server was not asked" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pathrequest);
