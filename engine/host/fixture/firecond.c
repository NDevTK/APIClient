#include "test_forced_rows.h"

/* The rows of the `firecond` document (fixture/firecond.h). */
static void probes_firecond(const char *js, Probe *tab, int *n) {
    static const struct { const char *src, *row, *want; } ROW[] = {
        { "[plain]", "fc-none", "\"assumes\":[]," },
        { "[absent]", "fc-absent", "\"assumes\":[{\"kind\":\"absent-arm\",\"name\":\"FC_STAFF\"}]," },
        { "[screen]", "fc-environment", "\"assumes\":[{\"kind\":\"environment-arm\",\"name\":\"screen.width\"}]," },
        { "[held]", "fc-held", "\"assumes\":[{\"kind\":\"held-arm\",\"name\":\"RegExp.test({cookieStore[rootc; Path=/p]}, \\\"^9\\\", \\\"\\\") is true\"}]," },
        { "[failed]", "fc-failed",
          "\"assumes\":[{\"kind\":\"request-failed\",\"name\":\"PUT https://x.test/api/decl-failed\"}]," },
        { "[sent]", "fc-answered",
          "\"assumes\":[{\"kind\":\"request-answered\",\"name\":\"PUT https://x.test/api/decl-sent\"}]," },
        { "[unread]", "fc-unread", "\"assumes\":[{\"kind\":\"unread-arm\",\"name\":\"{state}.fcMode is true\"}]," },
        { "[input]", "fc-input", "\"why\":\"input-not-stated\"" },
    };
    char src[256];
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL;
        int ok = 1, last = i == COUNTOF(ROW) - 1;

        fold_row(&ok, &why, s_rooted_source(js, "eval", ROW[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the parameter the sink takes");
        fold_row(&ok, &why, src[0] && (s_stage(js, "eval", src) == S_FIRED) == !last,
                 last ? "a fire that needs an input its attack does not set is stated as proven" : "the sink did not fire");
        fold_row(&ok, &why, src[0] && s_field(js, "eval", src, ROW[i].want),
                 "the entry does not state exactly the condition its fire rests on");
        rows[i] = (Probe){ ROW[i].row, ok, "fcRun", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_firecond);
