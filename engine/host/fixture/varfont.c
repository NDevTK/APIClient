#include "test_forced_rows.h"

/* The rows of the `varfont` document (fixture/varfont.h), one a statement of the page's. */
static void probes_varfont(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "text", "%22tnum%22%2C%20%22ss01%22%200%2F%22ss01%22%200%2C%20%22tnum%22%7C%22tnum%22%202%2C%20%22tnum%22"
          "%200%2F%22tnum%22%200%7C%2Fnormal%7C%22tnum%22%20calc(2)%2F%22tnum%22%202%7C%2Fnormal%7C%2Fnorma"
          "l%7Cnormal%2Fnormal%7C%22tnum%22%2F%22tnum%22%7C%22wght%22%20700%2C%20%22opsz%22%2030%2F%22opsz%"
          "22%2030%2C%20%22wght%22%20700%7C%22wght%22%201%2C%20%22wght%22%202%2F%22wght%22%202%7C%2Fnormal%"
          "7C%22wght%22%20-1.5%2F%22wght%22%20-1.5%7C%22wght%22%20calc(2.5)%2F%22wght%22%202.5%7C%2Fnormal%"
          "7Cnone%2Fnone%7Cauto%2Fauto%7C%2Fauto" },
        { "width", "60%20100%7C110%20120%7C40%20100%7C85%20110%7C36%2060%7C10.3%2020%7C50%20100%7C65%20100%7C55%2010"
          "0%7C62%20100%7C62%20100%7C110%20120%7C50%20100%7C50%20100%7C62%20100%7C110%20120%7C90%20100%7C60"
          "%20100%7C90%20100%7C60%20100%7C90%20112%7C46.7%20100%7C62%20100%7C61%20100%7C60%20100%7C65%20100"
          "%7C110%20120%7C180%200" },
        { "canvas", "60%7C110%7C10.3%7C90" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "vfn-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/vfn/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a variable font's instance or its features are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/vfn/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_varfont);
