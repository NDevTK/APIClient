#include "test_forced_rows.h"

/* The rows of the `imgfallback` document (fixture/imgfallback.h): seven images' boxes each, as Chrome 159.0.8154.112 answers them. */
static void probes_imgfallback(const char *js, Probe *tab, int *n) {
    static const char *const BOXES[] = {
        "16x16@8/20,86.64x18@8/18,16x16@8/20,40x40@8/44,86.64x18@8/18,40x40@8/44,0x0@8/18",
        "32.89x18@8/18,16x16@8/20,200x18@0/54,200x16@0/52,200x50@0/86,200x50@0/90,86.64x18@8/18",
        "16x16@8/20,80x40@8/40,86.64x18@8/18,100x75@8/75,100.64x32@8/32,60x16@8/18,16x16@8/18.33",
        "200x36@0/72,50x52@8/52,0x0@8/18,55.11x18@8/18,0x40@8/44,40x30@8/34,27.56x18@8/18",
    };
    const char *why = NULL;
    char url[32];
    int ok = 1;

    for (unsigned i = 0; i < COUNTOF(BOXES); i++) {
        CHECK((size_t)snprintf(url, sizeof url, "/api/imgfall/%u", i) < sizeof url, "an address did not fit its buffer");
        fold_row(&ok, &why, param_value_is(js, url, "v", BOXES[i]), "NOT REACHED: a missing image has not the box Chrome gives it");
    }
    {
        const Probe rows[] = { { "image-fallback", ok, "/api/imgfall/0", SESS_EXPLORE, why } };

        probes_append(tab, n, rows, 1);
    }
}

TF_ROWS(probes_imgfallback);
