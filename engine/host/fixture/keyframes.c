#include "test_forced_rows.h"

/* The rows of the `keyframes` document (fixture/keyframes.h), one a statement of the page's. */
static void probes_keyframes(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a1", "opacity%3A0.25%201" },
        { "a2", "opacity%3A0.6%3Bmargin-left%3A20px%201" },
        { "a3", "color%3Argb(191%2C%200%2C%2064)%3Bwidth%3A130px%3Bborder-top-color%3Argb(191%2C%200%2C%2064)%201" },
        { "a4", "opacity%3A0.25%201" },
        { "a5", "opacity%3A0.657678%201" },
        { "a6", "left%3A60px%3Btop%3A0px%3Bright%3A-60px%201" },
        { "a7", "left%3A0px%3Btop%3A0px%3Bright%3A0px%201" },
        { "a8", "left%3A30px%3Btop%3A0px%3Bright%3A-30px%201" },
        { "a9", "left%3A40px%3Btop%3A2px%3Bright%3A-40px%201" },
        { "b1", "margin-top%3A10px%3Bmargin-left%3A5px%3Bmargin-right%3A5px%3Bbackground-color%3Argb(64%2C%2064%2"
          "C%2064)%3Bborder-top-color%3Argb(191%2C%200%2C%2064)%201%202px" },
        { "b2", "width%3A25px%3Bfont-size%3A20px%201" },
        { "b3", "width%3A25px%3Bheight%3A20px%3Bfont-size%3A20px%201" },
        { "b4", "left%3A40px%3Btop%3A4px%3Bright%3A-40px%3B--p%3A4px%3B--q%3A40px%201" },
        { "b5", "left%3A4px%3Btop%3A0px%3Bright%3A-4px%3B--p%3A4px%3B--q%3A4px%202" },
        { "b6", "float%3Aleft%3Btext-align%3Acenter%201" },
        { "b7", "float%3Aright%3Btext-align%3Aright%201" },
        { "b8", "%201" },
        { "b9", "display%3Anone%201" },
        { "c1", "color%3Argb(255%2C%200%2C%200)%3Bbackground-color%3Argb(191%2C%200%2C%2064)%3Bborder-top-color%3"
          "Argb(255%2C%200%2C%200)%201" },
        { "c2", "color%3Argb(64%2C%2064%2C%2064)%3Bwidth%3A300px%3Bbackground-color%3Argb(48%2C%2048%2C%20112)%3B"
          "border-top-color%3Argb(64%2C%2064%2C%2064)%202" },
        { "c3", "color%3Argb(64%2C%20166%2C%2064)%3Bwidth%3A300px%3Bborder-top-color%3Argb(64%2C%20166%2C%2064)%2"
          "01" },
        { "c4", "left%3A0px%3Btop%3A2px%3Bright%3A0px%201" },
        { "c5", "left%3A-2px%3Btop%3A0px%3Bright%3A2px%3Bmargin-left%3A10px%201" },
        { "c6", "left%3A2px%3Btop%3A0px%3Bright%3A-2px%3Bmargin-right%3A10px%3Bdirection%3Artl%201" },
        { "c7", "opacity%3A0.3%201" },
        { "c8", "%200" },
        { "c9", "%201" },
        { "d1", "opacity%3A0%201" },
        { "d2", "opacity%3A0.75%201" },
        { "d3", "opacity%3A0.75%201" },
        { "d4", "transform%3Amatrix(1%2C%200%2C%200%2C%201%2C%2025%2C%200)%201" },
        { "d5", "transform%3Amatrix(1.40954%2C%200.51303%2C%20-0.51303%2C%201.40954%2C%2020%2C%2025)%201" },
        { "d6", "transform%3Amatrix(1.25%2C%200%2C%200%2C%201.25%2C%200%2C%20-10)%201" },
        { "d7", "transform%3Amatrix(0.382683%2C%200.92388%2C%20-0.889058%2C%200.46675%2C%2010%2C%205)%201" },
        { "d8", "transform%3Amatrix(1%2C%200%2C%200%2C%201%2C%20-10%2C%205)%201" },
        { "d9", "transform%3Amatrix3d(0.984808%2C%200%2C%20-0.173648%2C%200%2C%200%2C%201%2C%200%2C%200%2C%200.17"
          "3648%2C%200%2C%200.984808%2C%200%2C%202%2C%204%2C%208%2C%201)%201" },
        { "e1", "transform%3Amatrix(1.23931%2C%200.163158%2C%20-0.163158%2C%201.23931%2C%2010%2C%200)%201" },
        { "e2", "translate%3A10px%205px%3Brotate%3A20deg%3Bscale%3A1.25%201.5%201" },
        { "e3", "opacity%3A0.8%3Bleft%3A95px%3Btop%3A0px%3Bright%3A-95px%201" },
        { "e4", "transform%3Amatrix(0%2C%201%2C%20-1%2C%200%2C%200%2C%2020)%201" },
        { "e5", "transform%3Amatrix(2%2C%200%2C%200%2C%202%2C%2028%2C%200)%201" },
        { "e6", "left%3A50px%3Btop%3A0px%3Bright%3A-50px%201" },
        { "e7", "left%3A3px%3Btop%3A0px%3Bright%3A-3px%201" },
        { "e8", "left%3A8px%3Btop%3A0px%3Bright%3A-8px%201" },
        { "e9", "%201" },
        { "f1", "left%3A75px%3Btop%3A0px%3Bright%3A-75px%202" },
        { "f2", "left%3A50px%3Btop%3A0px%3Bright%3A-50px%202" },
        { "f3", "width%3A25px%3Bheight%3A20px%3Bfont-size%3A20px%201" },
        { "f4", "height%3A20px%3Bfont-size%3A20px%3Banimation-duration%3A0s%200" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "keyframes-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/kfr/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a keyframe effect's computed style is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/kfr/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keyframes);
