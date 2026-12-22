#include "test_forced_rows.h"

/* The rows of the `selectionmodify` document (fixture/selectionmodify.h), one a statement of the page's. */
static void probes_selectionmodify(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "sentenceboundary-backward", "%23a9.%23a0.%23a0_%23b0.%23b0.%23b0!%23a12-%23a9b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23b0b."
          "%23b3-%23b0b.%23b3-%23b0b" },
        { "paragraphboundary-forward", "%23a46.%23a46.%23a46_%23b24.%23b24.%23b24!%23a12-%23a46f.%23a12-%23a46f."
          "%23a12-%23a46f_%23b3-%23b24f.%23b3-%23b24f.%23b3-%23b24f" },
        { "paragraphboundary-backward", "%23a0.%23a0.%23a0_%23b0.%23b0.%23b0!%23a12-%23a0b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23b0b."
          "%23b3-%23b0b.%23b3-%23b0b" },
        { "documentboundary-forward", "%23c4.%23c4.%23c4_%23c4.%23c4.%23c4!%23a12-%23c4f.%23a12-%23c4f.%23a12-%23c4f_%23b3-%23c4f."
          "%23b3-%23c4f.%23b3-%23c4f" },
        { "documentboundary-backward", "%23a0.%23a0.%23a0_%23a0.%23a0.%23a0!%23a12-%23a0b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23a0b."
          "%23b3-%23a0b.%23b3-%23a0b" },
        { "other", "%23a9_%23a9-%23a4b_%23a7_%23a4_%23a5_null0_%23a2.0" },
        { "character-forward", "%23a13.%23a14.%23a15_%23b4.%23b5.%23b6!%23a12-%23a13f.%23a12-%23a14f."
          "%23a12-%23a15f_%23b3-%23b4f.%23b3-%23b5f.%23b3-%23b6f" },
        { "character-backward", "%23a11.%23a10.%23a9_%23b2.%23b1.%23b0!%23a12-%23a11b.%23a12-%23a10b.%23a12-%23a9b_%23b3-%23b2b."
          "%23b3-%23b1b.%23b3-%23b0b" },
        { "word-forward", "%23a14.%23a19.%23a24_%23b6.%23b10.%23b15!%23a12-%23a14f.%23a12-%23a19f."
          "%23a12-%23a24f_%23b3-%23b6f.%23b3-%23b10f.%23b3-%23b15f" },
        { "word-backward", "%23a9.%23a7.%23a4_%23b0.%23a46.%23a42!%23a12-%23a9b.%23a12-%23a7b.%23a12-%23a4b_%23b3-%23b0b."
          "%23b3-%23a46b.%23b3-%23a42b" },
        { "sentence-forward", "%23a36.%23a46.%23b0_%23b17.%23b24.%23c0!%23a12-%23a36f.%23a12-%23a46f.%23a12-b0f_%23b3-%23b17f."
          "%23b3-%23b24f.%23b3-c0f" },
        { "sentence-backward", "%23a9.%23a0.%23a0_%23b0.%23a36.%23a9!%23a12-%23a9b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23b0b."
          "%23b3-%23a36b.%23b3-%23a9b" },
        { "line-forward", "%23a34.%23a46.%23b11_%23b20.%23c4.%23c4!%23a12-%23a34f.%23a12-%23a46f."
          "%23a12-%23b11f_%23b3-%23b20f.%23b3-%23c4f.%23b3-%23c4f" },
        { "line-backward", "%23a0.%23a0.%23a0_%23a46.%23a24.%23a3!%23a12-%23a0b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23a46b."
          "%23b3-%23a24b.%23b3-%23a3b" },
        { "paragraph-forward", "%23b11.%23c4.%23c4_%23c4.%23c4.%23c4!%23a12-%23b11f.%23a12-%23c4f.%23a12-%23c4f_%23b3-%23c4f."
          "%23b3-%23c4f.%23b3-%23c4f" },
        { "paragraph-backward", "%23a0.%23a0.%23a0_%23a46.%23a0.%23a0!%23a12-%23a0b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23a46b."
          "%23b3-%23a0b.%23b3-%23a0b" },
        { "lineboundary-forward", "%23a19.%23a19.%23a19_%23b16.%23b16.%23b16!%23a12-%23a19f.%23a12-%23a19f."
          "%23a12-%23a19f_%23b3-%23b16f.%23b3-%23b16f.%23b3-%23b16f" },
        { "lineboundary-backward", "%23a0.%23a0.%23a0_%23b0.%23b0.%23b0!%23a12-%23a0b.%23a12-%23a0b.%23a12-%23a0b_%23b3-%23b0b."
          "%23b3-%23b0b.%23b3-%23b0b" },
        { "sentenceboundary-forward", "%23a36.%23a46.%23a46_%23b17.%23b24.%23b24!%23a12-%23a36f.%23a12-%23a46f."
          "%23a12-%23a46f_%23b3-%23b17f.%23b3-%23b24f.%23b3-%23b24f" },
    };
    static char name[COUNTOF(R)][40], addr[COUNTOF(R)][48];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "smod-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/smod/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the places are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/smod/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_selectionmodify);
