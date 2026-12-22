#include "test_forced_rows.h"

/* The rows of the `srcstring` document (fixture/srcstring.h). */
static void probes_srcstring(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr9-replace-fn", "/api/sr9-arm", "{location.search}[srh]", 1, "srRow('sr9'" },
        { "sr13-split", "/api/sr13-arm", "{location.search}.substring(1).split(", 0, "srRow('sr13'" },
        { "sr17-template", "/api/sr17-arm", "{location.search}[srp]", 1, "srRow('sr17'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
}

TF_ROWS(probes_srcstring);
