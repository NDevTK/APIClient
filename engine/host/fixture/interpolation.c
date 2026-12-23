#include "test_forced_rows.h"

/* The rows of the `interpolation` document (fixture/interpolation.h), one a statement of the page's. */
static void probes_interpolation(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "box-shadow%3Argb(191%2C%200%2C%2064)%201px%202px%204px%200.5px" },
        { "1", "box-shadow%3Argba(0%2C%200%2C%20255%2C%200.25)%201px%202px%204px%200.5px" },
        { "2", "box-shadow%3Argb(191%2C%200%2C%2064)%203px%203px%200px%200px%2C%20rgba(255%2C%200%2C%200%2C%200."
          "25)%201px%201px%201px%200px" },
        { "3", "box-shadow%3Argb(255%2C%200%2C%200)%200px%200px%200px%200px%20inset" },
        { "4", "box-shadow%3Argb(0%2C%20128%2C%200)%202px%200px%204px%200px" },
        { "5", "text-shadow%3Argba(0%2C%200%2C%20255%2C%200.25)%201px%202px%204px" },
        { "6", "filter%3Ablur(2px)" },
        { "7", "filter%3Ablur(5px)%20opacity(0.8)" },
        { "8", "filter%3Agrayscale(0.75)%20brightness(1.25)" },
        { "9", "filter%3Ablur(4px)" },
        { "10", "filter%3Ahue-rotate(20deg)" },
        { "11", "filter%3Adrop-shadow(rgb(191%2C%200%2C%2064)%201px%201px%202px)" },
        { "12", "backdrop-filter%3Ablur(5px)" },
        { "13", "filter%3Asaturate(1.6)%20blur(3px)" },
        { "14", "background-position%3A25px%2010px" },
        { "15", "background-position%3A25%25%20calc(0%25%20%2B%2010px)" },
        { "16", "background-position%3A10px%2010px%2C%2016px%2016px" },
        { "17", "background-position%3Acalc(75%25%20-%206px)%200px" },
        { "18", "background-size%3A20px%2030px" },
        { "19", "background-size%3Aauto" },
        { "20", "background-size%3A20px%20auto" },
        { "21", "background-size%3Acover" },
        { "22", "border-radius%3A10px" },
        { "23", "border-radius%3Acalc(12.5%25%20%2B%203px)%20calc(12.5%25%20%2B%206px)" },
        { "24", "border-top-left-radius%3A5px%2012px" },
        { "25", "transform-origin%3A25px%2010px" },
        { "26", "transform-origin%3A2px%202px%2010px" },
        { "27", "perspective-origin%3A25px%2010px" },
        { "28", "perspective%3Anone" },
        { "29", "perspective%3A200px" },
        { "30", "clip-path%3Ainset(10px%205px%20round%202px)" },
        { "31", "clip-path%3Ainset(0px%2075%25%200px%200px)" },
        { "32", "clip-path%3Acircle(20%25%20at%2037.5%25%2037.5%25)" },
        { "33", "clip-path%3Apolygon(0px%200px%2C%2095%25%200px%2C%2085%25%2085%25)" },
        { "34", "clip-path%3Apolygon(0px%200px%2C%20100%25%200px)" },
        { "35", "clip-path%3Anone" },
        { "36", "clip-path%3Aellipse(20px%2030px)" },
        { "37", "background-image%3Alinear-gradient(rgb(255%2C%200%2C%200)%2C%20rgb(0%2C%200%2C%20255))" },
        { "38", "background-image%3Alinear-gradient(0deg%2C%20rgb(255%2C%200%2C%200)%200%25%2C%20rgb(0%2C%200%2C%"
          "20255)%20100%25)" },
        { "39", "background-image%3Anone" },
        { "40", "stroke-dashoffset%3A80px" },
        { "41", "stroke-dashoffset%3A75px" },
        { "42", "stroke-dasharray%3A5px%2C%2010px" },
        { "43", "stroke-dasharray%3A5px%2C%207px" },
        { "44", "stroke-dasharray%3Anone" },
        { "45", "stroke-width%3A2px" },
        { "46", "fill%3Argb(191%2C%200%2C%2064)" },
        { "47", "fill%3Anone" },
        { "48", "stroke%3Argb(64%2C%20128%2C%200)" },
        { "49", "aspect-ratio%3A1.41421%20%2F%201" },
        { "50", "aspect-ratio%3Aauto" },
        { "51", "font-variation-settings%3A%22wght%22%20200" },
        { "52", "font-stretch%3A125%25" },
        { "53", "font-style%3Aoblique%2010deg" },
        { "54", "column-count%3A2" },
        { "55", "column-count%3Aauto" },
        { "56", "vertical-align%3A10px" },
        { "57", "vertical-align%3Atop" },
        { "58", "grid-template-columns%3A1.5fr%2050px" },
        { "59", "grid-template-columns%3A1fr" },
        { "60", "background-color%3Argba(0%2C%20170%2C%200%2C%200.75)" },
        { "61", "outline-color%3Argb(191%2C%200%2C%2064)" },
        { "62", "text-indent%3A10%25" },
        { "63", "line-height%3A24px" },
        { "64", "letter-spacing%3A1px" },
        { "65", "word-spacing%3A2px" },
        { "66", "flex-basis%3Aauto" },
        { "67", "flex-basis%3Acalc(0%25%20%2B%2010px)" },
        { "68", "gap%3Anormal" },
        { "69", "row-gap%3A5px" },
        { "70", "font-weight%3A500" },
        { "71", "font-weight%3A475" },
        { "72", "width%3A300px" },
        { "73", "height%3A20px" },
        { "74", "max-height%3A100px" },
        { "75", "max-height%3Anone" },
        { "76", "margin-left%3A26.25px" },
        { "77", "inset%3A0px" },
        { "78", "z-index%3Aauto" },
        { "79", "color%3Aoklab(0.5%200.1%200.05)" },
        { "80", "background-color%3Argba(200%2C%20100%2C%200%2C%200.25)" },
        { "81", "mask-size%3A5px%20auto" },
        { "82", "stop-color%3Argb(191%2C%200%2C%2064)" },
        { "83", "tab-size%3A5" },
        { "84", "text-decoration-color%3Argb(191%2C%200%2C%2064)" },
        { "85", "text-decoration-thickness%3Aauto" },
        { "86", "text-decoration-thickness%3A5px" },
        { "87", "text-underline-offset%3A5px" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "interpolation-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/ipo/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an interpolated value is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ipo/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_interpolation);
