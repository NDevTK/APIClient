#include "test_forced_rows.h"

/* The rows of the `histframe` document (fixture/histframe.h). */
static void probes_histframe(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *fwhy = NULL; int tt = 1, ft = 1;

    fold_value_only(&tt, &why, js, "/api/hf-pushed", "n", "4.4", "a push does not count in the other's length");
    fold_value_only(&tt, &why, js, "/api/hf-pushed", "s", "c.b.k1", "a push changed the other's state or address");
    fold_value_only(&tt, &why, js, "/api/hf-pushed", "e", "3.2.1", "a Navigation does not list its own entries alone");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/hf-back", "s", "a.null.h.tf"), "going back two from the page is wrong");
    fold_row(&ft, &fwhy, param_env_arm_is(js, "/api/hf-back", "s", "null.null.h.tf"),
             "going back three from the frame is wrong");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/hf-after", "n", "3.3.a.d.k9"),
             "a push two steps back did not clear what was ahead");
    fold_row(&ft, &fwhy, param_env_arm_is(js, "/api/hf-after", "n", "2.2.null.d.k9"),
             "a push three steps back did not clear what was ahead");
    const Probe rows[] = { { "histframe-push", tt, "/api/hf-pushed", SESS_EXPLORE, why },
                           { "histframe-back", ft, "/api/hf-back", SESS_EXPLORE, fwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_histframe);

/* The row of the `histsandbox` document. */
static void probes_histsandbox(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_value_only(&tt, &why, js, "/api/hs-none", "s", "a.null.a.null",
                    "a sandboxed frame's own entry was refused it, or its traversal moved the page");
    fold_value_only(&tt, &why, js, "/api/hs-top", "s", "a.null.null.null",
                    "a frame allowed to navigate its top could not traverse the page");
    const Probe rows[] = { { "histsandbox", tt, "/api/hs-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_histsandbox);
