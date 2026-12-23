#include "test_forced_rows.h"

/* The rows of the `commitstyles` document (fixture/commitstyles.h), one a statement of the page's. */
static void probes_commitstyles(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "ok%7C%3Bcolor%3A%20rgb(128%2C%200%2C%20128)%3Bmargin%3A%204px%3Btransform%3A%20translateX(50px)" },
        { "1", "NoModificationAllowedError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20A"
          "nimation%20not%20associated%20with%20a%20styled%20element" },
        { "2", "InvalidStateError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20Target%20e"
          "lement%20is%20not%20rendered." },
        { "3", "InvalidStateError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20Target%20e"
          "lement%20is%20not%20rendered." },
        { "4", "InvalidStateError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20Target%20e"
          "lement%20is%20not%20rendered." },
        { "5", "NoModificationAllowedError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20A"
          "nimation%20not%20associated%20with%20a%20styled%20element" },
        { "6", "NoModificationAllowedError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20A"
          "nimation%20not%20associated%20with%20a%20styled%20element" },
        { "7", "NoModificationAllowedError%3A%20Failed%20to%20execute%20'commitStyles'%20on%20'Animation'%3A%20A"
          "nimation%20not%20associated%20with%20a%20styled%20element" },
        { "8", "ok%7C%3Bopacity%3A%200.5" },
        { "9", "%3Bfont-size%3A%2030px%3Bwidth%3A%20115px" },
        { "10", "ok%7C%3Bopacity%3A%200.95" },
        { "11", "%3B--x%3A%203%3Bcolor%3A%20rgb(0%2C%200%2C%20128)%3Bfont-size%3A%2015px%3Bline-height%3A%2022.5p"
          "x%3Bopacity%3A%200.95" },
        { "12", "remove%7Cremove%7C1%7Cnumber%7Cremoved%7Cactive%7C4" },
        { "13", "%3B--x%3A%203%3Bcolor%3A%20rgb(0%2C%200%2C%20128)%3Bfont-size%3A%2015px%3Bline-height%3A%2022.5p"
          "x%3Bopacity%3A%200.2" },
        { "14", "persisted%7C5" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "commitstyles-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cms/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "commitStyles() or a replaced animation is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cms/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_commitstyles);
