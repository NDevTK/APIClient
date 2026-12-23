#include "test_forced_rows.h"

/* The rows of the `firecond` document (fixture/firecond.h). */
static void probes_firecond(const char *js, Probe *tab, int *n) {
    static const struct { const char *src, *row, *missing; } ROW[] = {
        { "[plain]", "fc-none", NULL },
        { "[absent]", "fc-absent", "[{\"kind\":\"absent-arm\",\"name\":\"FC_STAFF\"}]" },
        { "[screen]", "fc-environment", "[{\"kind\":\"environment-arm\",\"name\":\"screen.width\"}]" },
        { "[held]", "fc-held", "[{\"kind\":\"held-arm\",\"name\":\"RegExp.test({cookieStore[rootc; Path=/p]}, \\\"^9\\\", \\\"\\\") is true\"}]" },
        { "[failed]", "fc-failed",
          "[{\"kind\":\"request-failed\",\"name\":\"PUT https://x.test/api/decl-failed\"}]" },
        { "[sent]", "fc-answered",
          "[{\"kind\":\"request-answered\",\"name\":\"PUT https://x.test/api/decl-sent\"}]" },
        { "[unread]", "fc-unread", "[{\"kind\":\"unread-arm\",\"name\":\"{state}.fcMode is true\"}]" },
        { "[input]", "fc-input", "[{\"kind\":\"input-arm\",\"name\":\"{location.hash}.slice(1).btoa()===\\\"YWJj\\\" is true\"}]" },
    };
    char src[256];
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, "eval", ROW[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the parameter the sink takes");
        if (ROW[i].missing)
            fold_row(&ok, &why, src[0] && s_forced(js, "eval", src, NULL, ROW[i].missing),
                     "the fire is stated as proven, or its search does not state exactly what it rests on");
        else fold_row(&ok, &why, src[0] && s_stage(js, "eval", src) == S_FIRED, "the sink did not fire");
        rows[i] = (Probe){ ROW[i].row, ok, "fcRun", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_firecond);
