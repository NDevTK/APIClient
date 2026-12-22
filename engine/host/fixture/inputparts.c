#include "test_forced_rows.h"

/* The rows of the `inputparts` document (fixture/inputparts.h): each group's values, as Chrome for Testing
   159.0.8154.112 answers them. */
static void probes_inputparts(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "inputparts-plain", "/api/ipart/plain",
          "129,16,16_50,27,21_284,23,17_131,26,18_104.75,26,18_208,26,18_156,26,18_146,26,18",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-tall", "/api/ipart/tall",
          "129,60,60_50,60,54_284,60,17_131,64,37_104.75,64,37_208,64,37_156,64,37_146,64,37",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-big", "/api/ipart/big",
          "129,16,16_50,27,21_568,40,30_246,38,29_183.5,41.5,30.75_394,38,29_299,38,29_278,38,29",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-line", "/api/ipart/line",
          "129,16,16_50,27,21_284,40,25_131,46,28_104.75,46,28_208,46,28_156,46,28_146,46,28",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-own", "/api/ipart/own",
          "129,16,16_50,27,21_273,21,15_125.328125,21.328125,15.15625_103.984375,23.984375,16.484375_211.328125,21.328125,15.15625_155.328125,21.328125,15.15625_147.328125,21.328125,15.15625",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-width", "/api/ipart/width",
          "80,16,16_80,27,21_80,23,17_12,14,8",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-step", "/api/ipart/step",
          "126.75,26,18_126.75,26,18_104.75,26,18_158.75,26,18_104.75,26,18_126.75,26,18_126.75,26,18_158.75,26,18_104.75,26,18_231,26,18",
          "a control's size or baseline is not Chrome's" },
        { "inputparts-year", "/api/ipart/year",
          "114,26,18_139,26,18_131,26,18",
          "a control's size or baseline is not Chrome's" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[384];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* The unforced run's request, whose address holds each environment fact's example. */
        snprintf(quoted, sizeof quoted, "https://x.test%s?v=%s", R[i].addr, R[i].want);
        fold_row(&t, &w, tf_seen_unforced(quoted), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/ipart/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inputparts);
