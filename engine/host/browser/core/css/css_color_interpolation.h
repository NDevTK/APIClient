/* CSS Color 4 §13 "Color Interpolation", shared by CSS Color 5's color-mix() and css-images-4 §3.5.2 "Coloring
 * the Gradient Line". A pair of colours is prepared once (§13.4's missing components, §13.6's hue fix-up,
 * §13.5's premultiplication) and evaluated at any progress, because a gradient asks one pair at every pixel. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_INTERPOLATION_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_INTERPOLATION_H
#include "core/css/css_color.h"

/* Two colours in the interpolation space, ready for §13.2's component-wise linear interpolation: `pa`/`pb` are
   the three components, premultiplied by their alpha where §13.5 premultiplies (not a hue, not with a missing
   alpha), and the alphas. `missing` holds what is missing in both, which stays missing in the result. */
typedef struct {
    CssColorInterpolationMethod method;
    int hue;
    double pa[3], pb[3];
    double alpha_a, alpha_b;
    unsigned missing;
} CssColorInterpolation;

/* `c` converted to `space` with §13.4's carried-forward missing components. The result is an interpolation
   space's value, never a legacy sRGB one. */
void css_color_to_interpolation_space(CssColor *c, CssColorSpace space);

/* Prepares `a` to `b` in `m`'s space. */
void css_color_interpolation_prepare(CssColor a, CssColor b, const CssColorInterpolationMethod *m,
                                     CssColorInterpolation *out);

/* The colour at progress `p` in [0, 1] (the amount of `b`), in the interpolation space. */
CssColor css_color_interpolation_at(const CssColorInterpolation *ip, double p);

#endif
