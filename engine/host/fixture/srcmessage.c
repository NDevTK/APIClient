#include "test_forced_rows.h"

/* The rows of the `srcmessage` document (fixture/srcmessage.h). */
static void probes_srcmessage(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr12-message", "/api/sr12-arm", "}.srk", 0, "/api/sr12-arm" },
        { "sr18-window-name", "/api/sr18-arm", "window.name", 1, "srRow('sr18'" },
        { "sr19-referrer", "/api/sr19-arm", "document.referrer", 1, "srRow('sr19'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
}

TF_ROWS(probes_srcmessage);
