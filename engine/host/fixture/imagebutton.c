#include "test_forced_rows.h"

/* The rows of the `imagebutton` document (fixture/imagebutton.h); Chrome 153.0.8010.12 gives the event and
   rule 1 values, and 57x16 for the two rule 2 boxes (see the fixture). */
static void probes_imagebutton(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "image-button-parsed-load", "/api/ibA", "load:2x3",
          "HTML §4.10.5.1.19: a parsed Image Button's loaded image is not its 2x3 box at `load`" },
        { "image-button-script-load", "/api/ibE", "load:2x3",
          "HTML §4.10.5.1.19: a script-made Image Button whose type was set before its src did not load as 2x3" },
        { "image-button-error", "/api/ibB", "error:300x150",
          "HTML §15.4.2 rule 2: a corrupt image with no alt did not fire `error` as a 300x150 replaced box" },
        { "image-button-no-src", "/api/ibC", "300x150",
          "HTML §15.4.2 rule 2: an Image Button with no src and no alt is not a 300x150 box" },
    };
    Probe rows[COUNTOF(R) + 1];
    const char *src_why = NULL; int src_tt = 1;
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *why = NULL;
        int tt = 1;
        char quoted[64];

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&tt, &why, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&tt, &why, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, tt, R[i].addr, SESS_EXPLORE, why };
    }
    fold_row(&src_tt, &src_why, emitted_record_has(js, "https://x.test/api/ibsrc.png", "\"door\":\"image-input\""),
             "HTML §4.10.5.1.19: a parsed Image Button's src did not reach the surface under the image-input door");
    rows[COUNTOF(R)] = (Probe){ "image-button-endpoint", src_tt, "/api/ibsrc.png", SESS_EXPLORE, src_why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_imagebutton);
