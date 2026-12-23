#include "test_forced_rows.h"

/* The rows of the `cssfilter` document (fixture/cssfilter.h), one a statement of the page's. */
static void probes_cssfilter(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "666%7C469%7C876%7C08f%7Cc4a%7Cc83%7C57a%7C1b6%7C4af%7C57a%7C038%7C004%7C37c%201b6%200e2%2028a%20"
          "0f0%7C37c%201c4%202a8%200f0%7C37c%20f00%200f0%200f0%7C37c%20080%20020%200f0%7C37c%20e82%7C7b2%7C"
          "37c%200f0%200f0%7C666%20888%7Ce82%20000%200f0%7C0ff%20ff0%20f00%2000f%7Cf00%20999%20888%20f00%7C"
          "f00%20708%20b04%2020d%2000f%7C788%20887%7Cf00%2000f%7Cf00%7C231%7Cebc%7C579%7C372%7Ce8c%7Cfed%7C"
          "100%7Cc73%7C679%7Cb1a%7Cb8b%7Ca51%7C17d%7Ca50%7C59e%7Cffe%7Ce82%7C231%7C256%7C101%7Ce72" },
        { "text", "none%2Fnone%7Cblur()%2Fblur(0px)%7Cdrop-shadow(1px%201px)%2Fdrop-shadow(rgb(0%2C%200%2C%200)%201"
          "px%201px%200px)%7Cdrop-shadow(red%201px%201px%202px)%2Fdrop-shadow(rgb(255%2C%200%2C%200)%201px%"
          "201px%202px)%7Cgrayscale(50%25)%20invert()%2Fgrayscale(0.5)%20invert(1)%7Chue-rotate(0.5turn)%2F"
          "hue-rotate(180deg)%7Copacity(100%25)%2Fopacity(1)%7C%2Fnone%7C%2Fnone%7Ctrue%7Ctrue%7Ctrue%7Cfal"
          "se" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ffx-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/ffx/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a filter's or a blend's pixels are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ffx/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssfilter);
