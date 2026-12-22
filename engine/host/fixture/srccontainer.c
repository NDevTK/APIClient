#include "test_forced_rows.h"

/* The rows of the `srccontainer` document (fixture/srccontainer.h). */
static void probes_srccontainer(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr8-array-join", "/api/sr8-arm", "{location.search}[srg]", 1, "srRow('sr8'" },
        { "sr10-map", "/api/sr10-arm", "{location.search}[sri]", 1, "srRow('sr10'" },
        { "sr11-set", "/api/sr11-arm", "{location.search}[srj]", 1, "srRow('sr11'" },
        { "sr14-object", "/api/sr14-arm", "{location.search}[srm]", 1, "srRow('sr14'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
}

TF_ROWS(probes_srccontainer);
