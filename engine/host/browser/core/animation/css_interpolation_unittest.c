#include "core/animation/css_interpolation.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "test_forced_selftest.h"

/* Each row is a transition Chrome for Testing 155.0.8059.84 ran with a linear easing, paused at `p` (the
   commit that added css_interpolation.c has the page and its readings): the pair's computed values, and what
   getComputedStyle read, or NULL where Chrome started no CSSTransition. Values Chrome resolves past the
   computed value (line-height's px) are written as computed. */
static void css_interpolation_selftest(JSContext *ctx)
{
    static const CssColor BLACK = CSS_COLOR_INIT(CSS_COLOR_SPACE_SRGB, 0, 0, 0, 1, 0, true, "black");
    static const struct { const char *prop, *a, *b; double p; const char *out; } ROW[] = {
        { "opacity", "0", "1", 0.25, "0.25" },
        { "opacity", "0.2", "0.6", 0.25, "0.3" },
        { "opacity", "1", "0", -0.3, "1" },
        { "flex-grow", "0", "1", 0.25, "0.25" },
        { "font-weight", "400", "700", 0.25, "475" },
        { "z-index", "1", "10", 0.25, "3" },
        { "z-index", "1", "10", 0.5, "6" },
        { "z-index", "1", "-10", 0.5, "-4" },
        { "z-index", "auto", "10", 0.25, NULL },
        { "order", "1", "4", 0.5, "3" },
        { "margin-left", "0px", "100px", 0.25, "25px" },
        { "padding-left", "0px", "10px", -1, "0px" },
        { "font-size", "10px", "20px", 0.25, "12.5px" },
        { "left", "10px", "50%", 0, "calc(0% + 10px)" },
        { "left", "10px", "50%", 0.25, "calc(12.5% + 7.5px)" },
        { "left", "10%", "50%", 0.25, "20%" },
        { "left", "calc(10% + 4px)", "20px", 0.25, "calc(7.5% + 8px)" },
        { "width", "auto", "10px", 0.25, NULL },
        { "max-width", "none", "10px", 0.25, NULL },
        { "color", "rgb(255, 0, 0)", "rgb(0, 0, 255)", 0.25, "rgb(191, 0, 64)" },
        { "color", "rgb(255, 0, 0)", "rgba(0, 0, 255, 0)", 0.25, "rgba(255, 0, 0, 0.75)" },
        { "color", "rgb(255, 0, 0)", "rgb(0, 255, 0)", 0.5, "rgb(128, 128, 0)" },
        { "color", "rgb(255, 0, 0)", "currentcolor", 0.25, "rgb(191, 0, 0)" },
        { "visibility", "visible", "hidden", 0.99, "visible" },
        { "visibility", "hidden", "visible", 0, "hidden" },
        { "visibility", "hidden", "visible", 0.25, "visible" },
        { "visibility", "hidden", "collapse", 0.25, NULL },
        { "line-height", "1", "2", 0.25, "1.25" },
        { "line-height", "10px", "20px", 0.25, "12.5px" },
        { "line-height", "10px", "2", 0.25, NULL },
        { "line-height", "normal", "2", 0.25, NULL },
        { "tab-size", "4", "8", 0.25, "5" },
        { "tab-size", "4", "10px", 0.25, NULL },
        { "display", "block", "none", 0.25, NULL },
        { "clip", "rect(0px, 10px, 10px, 0px)", "rect(10px, 30px, 20px, 4px)", 0.25, "rect(2.5px, 15px, 12.5px, 1px)" },
        { "clip", "rect(0px, 10px, auto, 0px)", "rect(10px, 30px, auto, 4px)", 0.25, "rect(2.5px, 15px, auto, 1px)" },
        { "clip", "rect(0px, 1px, 1px, 0px)", "rect(0px, 2px, 2px, 0px)", 0.3333333, "rect(0px, 1.33333px, 1.33333px, 0px)" },
        { "clip", "rect(0px, 10px, auto, 0px)", "rect(10px, 30px, 20px, 4px)", 0.25, NULL },
        { "clip", "auto", "rect(10px, 30px, 20px, 4px)", 0.25, NULL },
    };
    size_t i;

    (void)ctx;
    for (i = 0; i < COUNTOF(ROW); i++) {
        bool merges = css_interpolation_merges(ROW[i].prop, ROW[i].a, ROW[i].b);
        char *v;

        CHECKF(merges == (ROW[i].out != NULL), "`%s` from `%s` to `%s` %s, where Chrome 155 %s", ROW[i].prop,
               ROW[i].a, ROW[i].b, merges ? "merges" : "does not merge",
               ROW[i].out ? "starts a transition" : "starts none");
        if (!merges) continue;
        v = css_interpolation_at(ROW[i].prop, ROW[i].a, ROW[i].b, ROW[i].p, &BLACK);
        CHECKF(strcmp(v, ROW[i].out) == 0, "`%s` from `%s` to `%s` at %g is `%s`, not Chrome 155's `%s`",
               ROW[i].prop, ROW[i].a, ROW[i].b, ROW[i].p, v, ROW[i].out);
        free(v);
    }
}

TF_SELFTEST_CTX(css_interpolation_selftest);
