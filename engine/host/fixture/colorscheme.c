#include "test_forced_rows.h"

/* The rows of the `colorscheme` document (fixture/colorscheme.h): css-color-adjust-1 §2's used colour scheme,
   css-color-5 §7's light-dark() and CSS Color 4 §6.2's system colours, each value Chrome 155's on the page. */
static void probes_colorscheme(const char *js, Probe *tab, int *n) {
    const char *ih_why = NULL; int ih_tt = 1;
    const char *us_why = NULL; int us_tt = 1;
    const char *se_why = NULL; int se_tt = 1;
#define CS_IS(k, v) param_value_is(js, "/api/colorscheme", k, v)
    int reached = !!strstr(js, "\"/api/colorscheme\"");
    const char *nr = "NOT REACHED: no /api/colorscheme record, so the document aborted before its fetch";
    fold_row(&ih_tt, &ih_why, reached, nr);
    fold_row(&ih_tt, &ih_why, CS_IS("c", "rgb4_5_6") && CS_IS("ci", "rgb4_5_6"),
             "CSS Color 4 §15: a light-dark() `color` inherited, or taken by `inherit`, into a light child is "
             "re-resolved there instead of carrying the parent's dark colour");
    fold_row(&ih_tt, &ih_why, CS_IS("vc", "rgb4_5_6"),
             "css-color-5 §7: a light-dark() substituted from a custom property does not resolve in the "
             "element's own dark scheme");
    fold_row(&ih_tt, &ih_why, CS_IS("kc", "rgb7_8_9"),
             "CSS Color 4 §15.5: an inherited `currentcolor` border colour is not resolved against the child's "
             "own `color`");
    fold_row(&ih_tt, &ih_why, CS_IS("fc", "rgb0_0_255") && CS_IS("fs", "url#grgb0_0_255"),
             "SVG 2 §13.2: a <paint> colour, or a URL's fallback colour, is not computed in the declaring dark "
             "element, so a light child re-resolves the inherited light-dark()");
    fold_row(&ih_tt, &ih_why, CS_IS("lc", "rgb255_255_255"),
             "CSS Color 4 §15: a light-scheme element does not inherit the dark page's resolved `color`");
    fold_row(&us_tt, &us_why, reached, nr);
    fold_row(&us_tt, &us_why, CS_IS("r", "rgb255_255_255"),
             "HTML §4.2.5.1: the first valid `<meta name=color-scheme>` (`dark`) does not make the page colour "
             "scheme dark, so the root's initial CanvasText is not white");
    fold_row(&us_tt, &us_why, CS_IS("lb", "rgb255_255_255") && CS_IS("lt", "rgb0_0_0"),
             "CSS Color 4 §6.2: Canvas and CanvasText in a light scheme are not Chrome's white and black");
    fold_row(&us_tt, &us_why, CS_IS("d", "rgb0_0_255") && CS_IS("b", "rgb255_0_0") && CS_IS("n", "rgb255_255_255"),
             "css-color-adjust-1 §2.3: `only dark`, `light dark` under a light preference, or an unsupported "
             "`foo` does not give the used scheme dark, light and the UA default light");
    fold_row(&se_tt, &se_why, reached, nr);
    fold_row(&se_tt, &se_why, CS_IS("ss", "light_dark_only") && CS_IS("sc", "light_dark_only"),
             "css-color-adjust-1 §2.2: `only light dark` does not specify and compute as `light dark only`");
#undef CS_IS
    const Probe rows[] = {
        { "color-scheme-inherit", ih_tt, "/api/colorscheme", SESS_EXPLORE, ih_why },
        { "color-scheme-used", us_tt, "/api/colorscheme", SESS_EXPLORE, us_why },
        { "color-scheme-serialize", se_tt, "/api/colorscheme", SESS_EXPLORE, se_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_colorscheme);
