#include "core/animation/css_interpolation.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "test_forced_selftest.h"

/* The rows of the individual transforms, shadows, filters, shapes and ratios are of 159.0.8154.112's paused CSS animations
   (fixture/interpolation.h, fixture/keyframes.h), and a `transform`'s the list this engine computes, whose matrix Chrome shows.
   Each other row is a transition Chrome for Testing 155.0.8059.84 ran with a linear easing, paused at `p` (the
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
        { "transform", "none", "translateY(-40px) scale(2)", 0.25, "translateY(-10px) scale(1.25)" },
        { "transform", "translate(-50%, 0px)", "translate(50%, 20px)", 0.25, "translate(-25%, 5px)" },
        { "transform", "rotate(90deg)", "translateX(40px)", 0.5, "matrix3d(0.707107, 0.707107, 0, 0, -0.707107, 0.707107, 0, 0, 0, 0, 1, 0, 20, 0, 0, 1)" },
        { "transform", "scale(0)", "matrix(0, 0, 0, 0, 0, 0)", 0.25, NULL },
        { "rotate", "none", "80deg", 0.25, "20deg" },
        { "scale", "none", "2 3", 0.25, "1.25 1.5" },
        { "translate", "none", "40px 20px", 0.25, "10px 5px" },
        { "box-shadow", "none", "rgb(0, 0, 255) 4px 8px 16px 2px", 0.25, "rgba(0, 0, 255, 0.25) 1px 2px 4px 0.5px" },
        { "filter", "grayscale(1)", "grayscale(0) brightness(2)", 0.25, "grayscale(0.75) brightness(1.25)" },
        { "clip-path", "inset(0px)", "inset(40px 20px round 8px)", 0.25, "inset(10px 5px round 2px)" },
        { "aspect-ratio", "1 / 1", "4 / 1", 0.25, "1.41421 / 1" },
        { "clip", "auto", "rect(10px, 30px, 20px, 4px)", 0.25, NULL },
    };
    size_t i, wrong = 0;

    for (i = 0; i < COUNTOF(ROW); i++) {
        char *v = css_interpolation_merges(ctx, ROW[i].prop, ROW[i].a, ROW[i].b)
                      ? css_interpolation_at(ctx, ROW[i].prop, ROW[i].a, ROW[i].b, ROW[i].p, &BLACK) : NULL;

        if ((v == NULL) != (ROW[i].out == NULL) || (v != NULL && strcmp(v, ROW[i].out) != 0)) {
            wrong++;
            fprintf(stderr, "`%s` from `%s` to `%s` at %g is `%s`, and Chrome's is `%s`\n", ROW[i].prop, ROW[i].a, ROW[i].b,
                    ROW[i].p, v != NULL ? v : "no transition", ROW[i].out != NULL ? ROW[i].out : "no transition");
        }
        free(v);
    }
    CHECKF(wrong == 0, "%zu interpolated values are not Chrome's; each is named above", wrong);
}

TF_SELFTEST_CTX(css_interpolation_selftest);
