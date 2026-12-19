#include "test_forced_rows.h"

/* The rows of the `colormix` document (fixture/colormix.h): CSS Color 5 §3's color-mix() over CSS Color 4
   §13's interpolation, read back as rounded components and an alpha. */
static void probes_colormix(const char *js, Probe *tab, int *n) {
    const char *cm_why = NULL; int cm_tt = 1;
    const char *ca_why = NULL; int ca_tt = 1;
    const char *kl_why = NULL; int kl_tt = 1;
    const char *kh_why = NULL; int kh_tt = 1;
    const char *ko_why = NULL; int ko_tt = 1;
#define CM_IS(k, v) param_value_is(js, "/api/colormix", k, v)
    int reached = !!strstr(js, "\"/api/colormix\"");
    const char *nr = "NOT REACHED: no /api/colormix record, so the document aborted before its fetch";
    fold_row(&cm_tt, &cm_why, reached, nr);
    fold_row(&ca_tt, &ca_why, reached, nr);
    fold_row(&cm_tt, &cm_why, CM_IS("a", "128_0_128_1"),
             "CSS Color 5 §3.3: color-mix(in srgb, red, blue) is not the 50% mix (128, 0, 128)");
    fold_row(&cm_tt, &cm_why, CM_IS("v", "235_244_249_1"),
             "CSS Color 5 §3.3: color-mix(in srgb, var(--accent) 8%, #fff) with --accent #0376b8 is not "
             "(235, 244, 249)");
    fold_row(&cm_tt, &cm_why, CM_IS("n", "191_128_191_1"),
             "CSS Color 5 §3.3: a nested color-mix() argument is not mixed first");
    fold_row(&cm_tt, &cm_why, CM_IS("c", "64_191_0_1"),
             "CSS Color 4 §6.4: a currentcolor color-mix() argument is not the element's own used `color`");
    fold_row(&cm_tt, &cm_why, CM_IS("r", "color(srgb-linear_0.5_0_0.5)"),
             "CSS Color 5 §11.1: a mix in srgb-linear is not interpolated in linear light, or does not "
             "serialize as color(srgb-linear ...)");
    fold_row(&cm_tt, &cm_why, CM_IS("x", "0_0_255_1"),
             "CSS Color 5 §3.2: a percentage over 100% does not drop the declaration to the initial currentcolor");
    fold_row(&ca_tt, &ca_why, CM_IS("t", "0_0_255_0.4"),
             "CSS Color 4 §13.5: blue 40% with transparent is not premultiplied to rgba(0, 0, 255, 0.4)");
    fold_row(&ca_tt, &ca_why, CM_IS("l", "128_0_128_0.6"),
             "css-values-5 §6.1: percentages summing under 100% do not leave their leftover as alpha");
    /* Chrome for Testing 155.0.8059.84 refuses a one-item color-mix() (css6-chrome/fn-light-pref.txt), so `#s`
       keeps the initial `currentcolor`, its black `color`. */
    fold_row(&ca_tt, &ca_why, CM_IS("s", "0_0_0_1"),
             "CSS Color 5 §3: a one-item color-mix(), which Chrome 155 refuses, was accepted");
    /* Expected values are WPT's css/css-color/parsing/color-computed-color-mix-function.html at three
       significant figures; k2 and k5 are CSS Color 4 §19's sample code where WPT prints fewer figures. */
    fold_row(&kl_tt, &kl_why, reached, nr);
    fold_row(&kl_tt, &kl_why, CM_IS("k1", "oklab(0.3_0.4_0.5)"),
             "CSS Color 5 §3.1: a color-mix() with no interpolation method does not mix in Oklab");
    fold_row(&kl_tt, &kl_why, CM_IS("k2", "oklab(0.726_-0.0162_-0.156)") && CM_IS("k3", "lab(64.8_34.1_-56)"),
             "CSS Color 4 §11.2: white and blue do not convert to Oklab or Lab and mix to the midpoint");
    fold_row(&kl_tt, &kl_why, CM_IS("k4", "lch(64.8_65.6_301)") && CM_IS("k5", "oklch(0.726_0.157_264)"),
             "CSS Color 4 §4.4: white's powerless hue in LCH or OkLCh does not become missing and take blue's");
    fold_row(&kl_tt, &kl_why, CM_IS("k6", "lch(25_0_none)"),
             "CSS Color 4 §4.4: two converted colours with powerless hues do not mix to a missing hue");
    fold_row(&kl_tt, &kl_why, CM_IS("k7", "lch(30_40_70)"),
             "CSS Color 4 §13.4: a missing hue is not filled from the other colour");
    fold_row(&kl_tt, &kl_why, CM_IS("k8", "oklch(0.2_0.2_90)") && CM_IS("k9", "oklch(0.2_0.25_45)"),
             "CSS Color 4 §13.4: a wholly missing analogous set (oklab's a and b) is not carried into OkLCh's "
             "chroma and hue, or a partly missing one is");
    fold_row(&kh_tt, &kh_why, reached, nr);
    fold_row(&kh_tt, &kh_why, CM_IS("h1", "color(srgb_0.625_0.625_0.875)") &&
                              CM_IS("h2", "color(srgb_0.5_0.5_1)"),
             "CSS Color 5 §11.1: a mix in hsl or hwb is not mixed there and serialized as color(srgb ...)");
    fold_row(&kh_tt, &kh_why, CM_IS("h3", "color(srgb_0.25_0.333_0.75)") &&
                              CM_IS("h4", "color(srgb_0.25_0.333_0.75)") &&
                              CM_IS("h5", "color(srgb_0.25_0.333_0.75)"),
             "CSS Color 4 §13.6: longer, increasing or decreasing hue does not take the arc it names");
    fold_row(&kh_tt, &kh_why, CM_IS("h6", "lch(100_0_10)"),
             "CSS Color 4 §13.6.1: shorter hue does not cross 0 degrees");
    fold_row(&kh_tt, &kh_why, CM_IS("h7", "color(srgb_0.88_0.8_0.72)"),
             "CSS Color 4 §13.4: hsl(none none none) does not keep its missing components into a mix in hsl");
    fold_row(&kh_tt, &kh_why, CM_IS("h8", "hsl(60_40pc_40pc_a_none)") && CM_IS("h9", "lch(30_40_50_a_none)"),
             "CSS Color 5 §11.1: a mix whose alpha stays missing does not serialize in its own function with "
             "`/ none`");
    fold_row(&ko_tt, &ko_why, reached, nr);
    fold_row(&ko_tt, &ko_why, CM_IS("o1", "lab(29_39_20)") && CM_IS("o2", "oklch(0.4_0.1_40)"),
             "CSS Color 4 §15.2/§15.3: a lab() or oklch() value does not resolve and serialize in its own space, "
             "or its hue is not normalized into [0, 360)");
    fold_row(&ko_tt, &ko_why, CM_IS("o3", "hsl(none_50pc_50pc)"),
             "CSS Color 4 §16.2.2: an hsl() value with a missing component does not serialize as hsl() with none");
    fold_row(&ko_tt, &ko_why, CM_IS("o4", "color(display-p3_1_0_0)"),
             "CSS Color 4 §15.4: a color() value does not resolve in its own space");
    fold_row(&ko_tt, &ko_why, CM_IS("cv", "lab(29_39_20)"),
             "CSS Color 4 §16.2.1: a canvas fill style of lab(29% 39 20) does not read back as lab(29 39 20)");
#undef CM_IS
    const Probe rows[] = {
        { "color-mix-srgb", cm_tt, "/api/colormix", SESS_EXPLORE, cm_why },
        { "color-mix-alpha", ca_tt, "/api/colormix", SESS_EXPLORE, ca_why },
        { "color-mix-lab-family", kl_tt, "/api/colormix", SESS_EXPLORE, kl_why },
        { "color-mix-polar-hue", kh_tt, "/api/colormix", SESS_EXPLORE, kh_why },
        { "color-own-space", ko_tt, "/api/colormix", SESS_EXPLORE, ko_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_colormix);
