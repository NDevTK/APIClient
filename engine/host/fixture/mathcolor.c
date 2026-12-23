#include "test_forced_rows.h"

/* The rows of the `mathcolor` document (fixture/mathcolor.h), one a statement of the page's. */
static void probes_mathcolor(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "rgb(calc(1)%20calc(2)%20calc(3))%7Crgb(1%2C%202%2C%203)%7Crgb(1%2C%202%2C%203)" },
        { "1", "rgb(calc(1)calc(2)calc(3)%2Fcalc(.5))%7Crgba(1%2C%202%2C%203%2C%200.5)%7Crgba(1%2C%202%2C%203%2C"
          "%200.5)" },
        { "2", "rgb(calc(100%25%20%2F%203)%200%25%200%25)%7Crgb(85%2C%200%2C%200)%7Crgb(85%2C%200%2C%200)" },
        { "3", "rgba(calc(255%20*%20.5)%2C0%2C0%2Ccalc(1%20%2F%204))%7Crgba(128%2C%200%2C%200%2C%200.25)%7Crgba("
          "128%2C%200%2C%200%2C%200.25)" },
        { "4", "rgb(var(--c)%20%2F%20var(--a))%7Crgb(var(--c)%20%2F%20var(--a))%7Crgba(12%2C%2034%2C%2056%2C%200"
          ".5)" },
        { "5", "rgb(var(--c)%20%2F%20calc(var(--a)%20*%20.5))%7Crgb(var(--c)%20%2F%20calc(var(--a)%20*%20.5))%7C"
          "rgba(12%2C%2034%2C%2056%2C%200.25)" },
        { "6", "rgb(calc(var(--r)%20*%202)%2C%200%2C%200)%7Crgb(calc(var(--r)%20*%202)%2C%200%2C%200)%7Crgb(20%2"
          "C%200%2C%200)" },
        { "7", "rgb(calc(1px)%200%200)%7C%7Crgb(1%2C%202%2C%203)" },
        { "8", "rgb(calc(infinity)%20calc(-infinity)%20calc(0%2F0))%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C"
          "%200)" },
        { "9", "rgb(calc(1.6)%201.4%202.5)%7Crgb(2%2C%201%2C%203)%7Crgb(2%2C%201%2C%203)" },
        { "10", "rgb(max(10%2C%2020)%20min(1%2C%202)%20clamp(1%2C%205%2C%203))%7Crgb(20%2C%201%2C%203)%7Crgb(20%2"
          "C%201%2C%203)" },
        { "11", "rgb(calc(51)%20none%20102)%7Ccolor(srgb%200.2%20none%200.4)%7Ccolor(srgb%200.2%20none%200.4)" },
        { "12", "hsl(calc(var(--h)%20%2B%2010)%2050%25%2050%25)%7Chsl(calc(var(--h)%20%2B%2010)%2050%25%2050%25)%"
          "7Crgb(64%2C%20106%2C%20191)" },
        { "13", "hsl(calc(var(--h)%20*%201deg)%20var(--s)%2050%25)%7Chsl(calc(var(--h)%20*%201deg)%20var(--s)%205"
          "0%25)%7Crgb(64%2C%20128%2C%20191)" },
        { "14", "hsl(calc(var(--h)%20%2B%2010)%2C50%25%2Ccalc(50%25%20-%2010%25))%7Chsl(calc(var(--h)%20%2B%2010)"
          "%2C50%25%2Ccalc(50%25%20-%2010%25))%7Crgb(51%2C%2085%2C%20153)" },
        { "15", "hsl(calc(.5turn)%2050%25%2050%25%20%2F%20calc(50%25))%7Crgba(64%2C%20191%2C%20191%2C%200.5)%7Crg"
          "ba(64%2C%20191%2C%20191%2C%200.5)" },
        { "16", "hsla(var(--h)%2Cvar(--s)%2Ccalc(var(--s)%20*%20.5)%2Cvar(--a))%7Chsla(var(--h)%2Cvar(--s)%2Ccalc"
          "(var(--s)%20*%20.5)%2Cvar(--a))%7Crgba(32%2C%2064%2C%2096%2C%200.5)" },
        { "17", "hsl(var(--h)%2050%20calc(25%20%2B%2025))%7Chsl(var(--h)%2050%20calc(25%20%2B%2025))%7Crgb(64%2C%"
          "20128%2C%20191)" },
        { "18", "hsl(calc(infinity%20*%201deg)%2050%25%2050%25)%7Crgb(191%2C%2064%2C%2064)%7Crgb(191%2C%2064%2C%2"
          "064)" },
        { "19", "hsl(210%2Ccalc(50)%2C50%25)%7C%7Crgb(1%2C%202%2C%203)" },
        { "20", "hwb(calc(200%20%2B%2010)%20calc(10%25)%2020%25)%7Crgb(26%2C%20115%2C%20204)%7Crgb(26%2C%20115%2C"
          "%20204)" },
        { "21", "lab(calc(50)%20calc(20%20*%202)%200)%7Clab(calc(50)%20calc(40)%200)%7Clab(50%2040%200)" },
        { "22", "lab(calc(50%25)%2020%20calc(10%25))%7Clab(calc(50%25)%2020%20calc(10%25))%7Clab(50%2020%2012.5)" },
        { "23", "lch(50%20calc(30%20%2B%201)%20calc(10deg%20*%202))%7Clch(50%20calc(31)%20calc(20deg))%7Clch(50%2"
          "031%2020)" },
        { "24", "oklab(calc(.5)%20.1%20calc(-.1))%7Coklab(calc(0.5)%200.1%20calc(-0.1))%7Coklab(0.5%200.1%20-0.1)" },
        { "25", "oklch(calc(50%25%20%2B%2010%25)%20calc(.1%20*%202)%20calc(180%20%2B%2030)%20%2F%20calc(1%20-%20."
          "5))%7Coklch(calc(60%25)%20calc(0.2)%20calc(210)%20%2F%20calc(0.5))%7Coklch(0.6%200.2%20210%20%2F"
          "%200.5)" },
        { "26", "color(srgb%20calc(.5)%20calc(50%25)%200%20%2F%20calc(.25))%7Ccolor(srgb%20calc(0.5)%20calc(50%25"
          ")%200%20%2F%20calc(0.25))%7Ccolor(srgb%200.5%200.5%200%20%2F%200.25)" },
        { "27", "color(display-p3%20calc(1)%200%200)%7Ccolor(display-p3%20calc(1)%200%200)%7Ccolor(display-p3%201"
          "%200%200)" },
        { "28", "rgb(from%20red%20r%20g%20b)%7C-%7Ccolor(srgb%201%200%200)" },
        { "29", "rgb(from%20red%20calc(r%20-%2055)%20g%20b%20%2F%2050%25)%7C-%7Ccolor(srgb%200.784314%200%200%20%"
          "2F%200.5)" },
        { "30", "rgb(from%20rgb(51%20102%20153%20%2F%20.4)%20b%20g%20r%20%2F%20alpha)%7C-%7Ccolor(srgb%200.6%200."
          "4%200.2%20%2F%200.4)" },
        { "31", "rgb(from%20red%20r%20g%20b%20%2F%20calc(alpha%20*%20.5))%7C-%7Ccolor(srgb%201%200%200%20%2F%200."
          "5)" },
        { "32", "hsl(from%20red%20calc(h%20%2B%20120)%20s%20l)%7C-%7Ccolor(srgb%200%201%200)" },
        { "33", "hsl(from%20hsl(210%2050%25%2050%25)%20h%20s%20calc(l%20*%20.5))%7C-%7Ccolor(srgb%200.125%200.25%"
          "200.375)" },
        { "34", "hsl(from%20%2308f%20h%20s%20calc(l%20%2B%2010)%20%2F%20.5)%7C-%7Ccolor(srgb%200.2%200.626667%201"
          "%20%2F%200.5)" },
        { "35", "hwb(from%20red%20h%20w%20b)%7C-%7Ccolor(srgb%201%200%200)" },
        { "36", "lab(from%20lab(50%2020%2030)%20l%20a%20b)%7C-%7Clab(50%2020%2030)" },
        { "37", "lch(from%20lch(50%2030%2040)%20calc(l%20*%20.8)%20c%20h)%7C-%7Clch(40%2030%2040)" },
        { "38", "oklab(from%20oklab(.5%20.1%20-.1)%20l%20a%20b)%7C-%7Coklab(0.5%200.1%20-0.1)" },
        { "39", "oklch(from%20oklch(.5%20.1%20120)%20l%20c%20calc(h%20%2B%2090))%7C-%7Coklch(0.5%200.1%20210)" },
        { "40", "oklch(from%20var(--none%2C%20oklch(.5%20.1%20120))%20calc(l%20%2B%20.1)%20c%20h)%7C-%7Coklch(0.6"
          "%200.1%20120)" },
        { "41", "color(from%20red%20srgb%20r%20g%20b)%7C-%7Ccolor(srgb%201%200%200)" },
        { "42", "color(from%20color(display-p3%20.5%20.25%20.75)%20display-p3%20r%20g%20calc(b%20%2B%20.1))%7C-%7"
          "Ccolor(display-p3%200.5%200.25%200.85)" },
        { "43", "color(from%20color(xyz%20.25%20.5%20.75)%20xyz%20x%20y%20z)%7C-%7Ccolor(xyz-d65%200.25%200.5%200"
          ".75)" },
        { "44", "rgb(from%20currentcolor%20r%20g%20calc(b%20%2B%20100))%7C-%7Ccolor(srgb%200%200%200.392157)" },
        { "45", "rgb(from%20color(srgb%201.2%200%200)%20r%20g%20b)%7C-%7Ccolor(srgb%201.2%200%200)" },
        { "46", "rgb(from%20red%20none%20g%20b)%7C-%7Ccolor(srgb%20none%200%200)" },
        { "47", "rgb(from%20rgb(none%2051%20102)%20r%20g%20b)%7C-%7Ccolor(srgb%20none%200.2%200.4)" },
        { "48", "rgb(from%20red%200%20g%20b%2C1)%7C%7Crgb(1%2C%202%2C%203)" },
        { "49", "rgb(from%20red%20r%20g%20x)%7C%7Crgb(1%2C%202%2C%203)" },
        { "50", "hsl(from%20red%20h%20s)%7C%7Crgb(1%2C%202%2C%203)" },
        { "51", "rgb(from%20color-mix(in%20srgb%2Cred%2Cblue)%20r%20g%20b)%7C-%7Ccolor(srgb%200.5%200%200.5)" },
        { "52", "rgb(from%20light-dark(red%2Cblue)%20r%20g%20b)%7C-%7Ccolor(srgb%201%200%200)" },
        { "53", "rgb(from%20red%20r%20r%20r)%7C-%7Ccolor(srgb%201%201%201)" },
        { "54", "hsl(from%20red%20h%2050%25%2050%25)%7C-%7Ccolor(srgb%200.75%200.25%200.25)" },
        { "55", "rgb(from%20red%2050%25%2051%20b)%7C-%7Ccolor(srgb%200.5%200.2%200)" },
        { "56", "color-mix(in%20srgb%2Cred%20calc(10%25%20*%202)%2Cblue)%7C-%7Ccolor(srgb%200.2%200%200.8)" },
        { "57", "color-mix(in%20oklch%2Coklch(calc(.5)%20.2%20100)%2Coklch(.5%20.1%20200)%20calc(50%25))%7C-%7Cok"
          "lch(0.5%200.15%20150)" },
        { "58", "light-dark(rgb(calc(9)%200%200)%2Cred)%7C-%7Crgb(9%2C%200%2C%200)" },
        { "59", "color-mix(in%20srgb%2Cred%20calc(20%20*%201)%2Cblue)%7C%7Crgb(1%2C%202%2C%203)" },
        { "60", "color(from%20red%20--x%20r%20g%20b)%7C%7Crgb(1%2C%202%2C%203)" },
        { "61", "rgb(from%20red%20r%20g%20b%20%2F%20none)%7C-%7Ccolor(srgb%201%200%200%20%2F%20none)" },
        { "62", "device-cmyk(0%201%200%200)%7C%7Crgb(1%2C%202%2C%203)" },
        { "63", "rgb(sign(1px)%200%200)%7Crgb(1%2C%200%2C%200)%7Crgb(1%2C%200%2C%200)" },
        { "64", "hsl(from%20red%20none%20s%20l)%7C-%7Chsl(none%20100%25%2050%25)" },
        { "65", "hsl(from%20gray%20calc(h%20%2B%20200)%2050%25%20l)%7C-%7Ccolor(srgb%200.252941%200.584967%200.75"
          "098)" },
        { "66", "hwb(from%20rgb(51%20102%20102%20%2F%20none)%20h%20w%20b)%7C-%7Chwb(180%2020%25%2060%25%20%2F%20n"
          "one)" },
        { "67", "oklch(from%20oklch(.5%20.1%2030)%20calc(l%20*%203)%20calc(c%20*%20-1)%20h)%7C-%7Coklch(1%200%203"
          "0)" },
        { "68", "rgb(50%25%2051%20none)%7Ccolor(srgb%200.5%200.2%20none)%7Ccolor(srgb%200.5%200.2%20none)" },
        { "69", "rgb(1%202%203%20%2F%20200%25)%7Crgb(1%2C%202%2C%203)%7Crgb(1%2C%202%2C%203)" },
        { "70", "rgb(1%2C2%25%2C3)%7C%7Crgb(1%2C%202%2C%203)" },
        { "71", "hwb(1%2C2%25%2C3%25)%7C%7Crgb(1%2C%202%2C%203)" },
        { "72", "rgb(from%20rgb(from%20rgb(51%20102%20153)%20b%20g%20r)%20r%20g%20b)%7C-%7Ccolor(srgb%200.6%200.4"
          "%200.2)" },
        { "73", "color-mix(in%20srgb%2Crgb(from%20red%20b%20g%20r)%2Cred)%7C-%7Ccolor(srgb%200.5%200%200.5)" },
        { "74", "rgb(from%20color(srgb%20.5%20.5%20.5%20%2F%20.2)%20r%20g%20b%20%2F%20calc(alpha%20%2B%20.1))%7C-"
          "%7Ccolor(srgb%200.5%200.5%200.5%20%2F%200.3)" },
        { "75", "color(from%20hsl(120%20100%25%2050%25)%20srgb%20g%20r%20b%20%2F%2030%25)%7C-%7Ccolor(srgb%201%20"
          "0%200%20%2F%200.3)" },
        { "76", "hsl(from%20red%20calc(h%20%2B%201turn)%20s%20l)%7C%7Crgb(1%2C%202%2C%203)" },
        { "77", "hsl(from%20red%20calc(h%20*%201deg%20%2B%201turn)%20s%20l)%7C-%7Ccolor(srgb%201%200%200)" },
        { "78", "rgb(1%202%203%204)%7C%7Crgb(1%2C%202%2C%203)" },
        { "79", "rgb(1%202)%7C%7Crgb(1%2C%202%2C%203)" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "mathcolor-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/mcl/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the colour is Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/mcl/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mathcolor);
