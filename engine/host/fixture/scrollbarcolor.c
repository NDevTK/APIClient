#include "test_forced_rows.h"

/* The rows of the `scrollbarcolor` document (fixture/scrollbarcolor.h), one a statement of the page's. */
static void probes_scrollbarcolor(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "p0", "auto%7Cauto%7Cauto" },
        { "p1", "red%20blue%7Crgb(255%2C%200%2C%200)%20rgb(0%2C%200%2C%20255)%7Crgb(255%2C%200%2C%200)%20rgb(0%2C"
          "%200%2C%20255)" },
        { "p2", "%7Cauto%7Cauto" },
        { "p3", "%7Cauto%7Cauto" },
        { "p4", "%7Cauto%7Cauto" },
        { "p5", "currentcolor%20transparent%7Crgb(0%2C%20128%2C%200)%20rgba(0%2C%200%2C%200%2C%200)%7Crgb(0%2C%20"
          "128%2C%200)%20rgba(0%2C%200%2C%200%2C%200)" },
        { "p6", "red%20rgba(0%2C%200%2C%20255%2C%200.533)%7Crgb(255%2C%200%2C%200)%20rgba(0%2C%200%2C%20255%2C%20"
          "0.533)%7Crgb(255%2C%200%2C%200)%20rgba(0%2C%200%2C%20255%2C%200.533)" },
        { "p7", "rgba(1%2C%202%2C%203%2C%200.5)%20rgb(0%2C%20255%2C%200)%7Crgba(1%2C%202%2C%203%2C%200.5)%20rgb(0"
          "%2C%20255%2C%200)%7Crgba(1%2C%202%2C%203%2C%200.5)%20rgb(0%2C%20255%2C%200)" },
        { "p8", "light-dark(red%2C%20blue)%20canvas%7Crgb(255%2C%200%2C%200)%20rgb(255%2C%20255%2C%20255)%7Crgb(2"
          "55%2C%200%2C%200)%20rgb(255%2C%20255%2C%20255)" },
        { "p9", "color-mix(in%20srgb%2C%20red%2C%20blue)%20lab(50%2020%2030)%7Ccolor(srgb%200.5%200%200.5)%20lab("
          "50%2020%2030)%7Ccolor(srgb%200.5%200%200.5)%20lab(50%2020%2030)" },
        { "p10", "%7Cauto%7Cauto" },
        { "p11", "inherit%7Cauto%7Cauto" },
        { "p12", "%7Cauto%7Cauto" },
        { "p13", "rgb(from%20red%20g%20r%20b)%20oklch(0.5%200.1%2020)%7Ccolor(srgb%200%201%200)%20oklch(0.5%200.1%"
          "2020)%7Ccolor(srgb%200%201%200)%20oklch(0.5%200.1%2020)" },
        { "p14", "color-mix(in%20srgb%2C%20currentcolor%2C%20blue)%20red%7Ccolor(srgb%200%200.25098%200.5)%20rgb(2"
          "55%2C%200%2C%200)%7Ccolor(srgb%200%200.25098%200.5)%20rgb(255%2C%200%2C%200)" },
        { "p15", "%7Cauto%7Cauto" },
        { "p16", "%7Cauto%7Cauto" },
        { "p17", "lch(50%2030%2030)%20color(xyz-d65%200.5%200.2%200.3)%7Clch(50%2030%2030)%20color(xyz-d65%200.5%2"
          "00.2%200.3)%7Clch(50%2030%2030)%20color(xyz-d65%200.5%200.2%200.3)" },
        { "p18", "oklab(0.5%200.08%20-0.12)%20lab(none%2025%20none%20%2F%20none)%7Coklab(0.5%200.08%20-0.12)%20lab"
          "(none%2025%20none%20%2F%20none)%7Coklab(0.5%200.08%20-0.12)%20lab(none%2025%20none%20%2F%20none)" },
        { "p19", "lab(100%2020%2030)%20lab(calc(50%25)%2020%2030)%7Clab(100%2020%2030)%20lab(50%2020%2030)%7Clab(1"
          "00%2020%2030)%20lab(50%2020%2030)" },
        { "i", "rgb(255%2C%200%2C%200)%20rgb(0%2C%200%2C%20255)" },
        { "r", "rgb(255%2C%200%2C%200)%20rgb(0%2C%200%2C%20255)" },
        { "a", "rgb(128%2C%200%2C%20128)%20rgb(0%2C%20128%2C%20128)" },
        { "b", "rgb(255%2C%200%2C%200)%20rgb(0%2C%200%2C%20255)" },
        { "s", "true%2Cfalse" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "scrollbarcolor-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/sco/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/sco/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollbarcolor);
