#include "test_forced_rows.h"

/* The rows of the `svgimage` document (fixture/svgimage.h), one a statement of the page's. */
static void probes_svgimage(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "sizes", "11x7%2011x7%7C300x91%20800x242%7C300x30%20300x30%7C300x150%20300x150%7C10x20%2010x20%7C0x20%200x"
          "20" },
        { "types", "true%200%7Ctrue%200%7Ctrue%20300" },
        { "canvas", "255%2C0%2C0%2C255%7C0%2C0%2C255%2C255%7C0%2C0%2C0%2C0%7C255%2C0%2C0%2C255%7C0%2C0%2C255%2C255%7C"
          "0%2C0%2C0%2C0" },
        { "boxes", "20x10%7C40x20%7C200x125%7C200x125%7C800x9%7C0x0" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "sgi-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/sgi/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an SVG image's size, type or canvas pixels are not Chrome\'s");
        rows[i] = (Probe){ name[i], t, "/api/sgi/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgimage);
