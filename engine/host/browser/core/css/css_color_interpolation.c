/* CSS Color 4 §13 "Color Interpolation". See css_color_interpolation.h. */
#include <math.h>

#include "check.h"
#include "core/css/css_color_interpolation.h"

/* CSS Color 4 §13.4 "Interpolating with Missing Components"' analogous-component categories. Whiteness and
   blackness have no analog; the XYZ spaces are "super-saturated RGB spaces". */
typedef enum { CCI_NONE, CCI_RED, CCI_GREEN, CCI_BLUE, CCI_LIGHTNESS, CCI_COLORFULNESS, CCI_HUE, CCI_OPP_A,
               CCI_OPP_B } CciCategory;

static void cci_categories(CssColorSpace space, CciCategory cat[3])
{
    switch (space) {
    case CSS_COLOR_SPACE_LAB: case CSS_COLOR_SPACE_OKLAB:
        cat[0] = CCI_LIGHTNESS; cat[1] = CCI_OPP_A; cat[2] = CCI_OPP_B; return;
    case CSS_COLOR_SPACE_LCH: case CSS_COLOR_SPACE_OKLCH:
        cat[0] = CCI_LIGHTNESS; cat[1] = CCI_COLORFULNESS; cat[2] = CCI_HUE; return;
    case CSS_COLOR_SPACE_HSL:
        cat[0] = CCI_HUE; cat[1] = CCI_COLORFULNESS; cat[2] = CCI_LIGHTNESS; return;
    case CSS_COLOR_SPACE_HWB:
        cat[0] = CCI_HUE; cat[1] = CCI_NONE; cat[2] = CCI_NONE; return;
    default:
        DCHECKF(css_color_space_hue_index(space) < 0, "colour space %d is cylindrical and has no categories here",
                (int)space);
        cat[0] = CCI_RED; cat[1] = CCI_GREEN; cat[2] = CCI_BLUE; return;
    }
}

/* §13.4's carried-forward components re-inserted after the conversion: a missing component whose category
   `space` also has, and, where every component of the source's remaining analogous set is missing, the whole of
   the destination's remaining set. Carrying is decided from `c`'s own missing components, before §11.2's
   powerless handling. */
void css_color_to_interpolation_space(CssColor *c, CssColorSpace space)
{
    CciCategory from[3], to[3];
    unsigned carried = 0u, src_rest = 0u, dst_rest = 0u, src_missing = c->missing;
    int i, j;

    if (c->space == space) return;
    cci_categories(c->space, from);
    cci_categories(space, to);
    for (i = 0; i < 3; i++) {
        bool analogous = false;

        for (j = 0; j < 3; j++) {
            if (from[i] != CCI_NONE && from[i] == to[j]) {
                analogous = true;
                if (src_missing & CSS_COLOR_MISSING_COMPONENT(i)) carried |= CSS_COLOR_MISSING_COMPONENT(j);
            }
        }
        if (!analogous) src_rest |= CSS_COLOR_MISSING_COMPONENT(i);
    }
    for (j = 0; j < 3; j++) {
        bool analogous = false;

        for (i = 0; i < 3; i++)
            if (to[j] != CCI_NONE && to[j] == from[i]) analogous = true;
        if (!analogous) dst_rest |= CSS_COLOR_MISSING_COMPONENT(j);
    }
    if (src_rest != 0u && (src_missing & src_rest) == src_rest) carried |= dst_rest;
    css_color_convert(c, space);
    for (i = 0; i < 3; i++)
        if (carried & CSS_COLOR_MISSING_COMPONENT(i)) c->c[i] = 0.0;
    c->missing |= carried;
}

/* CSS Color 4 §13.6 "Hue Interpolation"'s fix-up of the hues `*h1` and `*h2` for `method`. */
static void cci_hue_fixup(double *h1, double *h2, CssHueInterpolation method)
{
    double d = *h2 - *h1;

    switch (method) {
    case CSS_HUE_SHORTER:     /* §13.6.1 */
        if (d > 180.0) *h1 += 360.0;
        else if (d < -180.0) *h2 += 360.0;
        return;
    case CSS_HUE_LONGER:      /* §13.6.2 */
        if (d > 0.0 && d < 180.0) *h1 += 360.0;
        else if (d > -180.0 && d <= 0.0) *h2 += 360.0;
        return;
    case CSS_HUE_INCREASING:  /* §13.6.3 */
        if (*h2 < *h1) *h2 += 360.0;
        return;
    case CSS_HUE_DECREASING:  /* §13.6.4 */
        if (*h1 < *h2) *h1 += 360.0;
        return;
    }
    DFAILF("hue interpolation method %d is not one of §13.6's four", (int)method);
}

void css_color_interpolation_prepare(CssColor a, CssColor b, const CssColorInterpolationMethod *m,
                                     CssColorInterpolation *out)
{
    bool alpha_none;
    int i;

    DCHECK(m != NULL && out != NULL, "a colour interpolation was prepared with no method or nowhere to put it");
    out->method = *m;
    out->hue = css_color_space_hue_index(m->space);
    out->missing = 0u;
    css_color_to_interpolation_space(&a, m->space);
    css_color_to_interpolation_space(&b, m->space);
    /* §13.4: a component missing in one colour takes the other's value. */
    for (i = 0; i < 4; i++) {
        unsigned bit = i < 3 ? CSS_COLOR_MISSING_COMPONENT(i) : CSS_COLOR_MISSING_ALPHA;
        double *va = i < 3 ? &a.c[i] : &a.a, *vb = i < 3 ? &b.c[i] : &b.a;

        if ((a.missing & bit) && !(b.missing & bit)) { *va = *vb; a.missing &= ~bit; }
        else if ((b.missing & bit) && !(a.missing & bit)) { *vb = *va; b.missing &= ~bit; }
    }
    /* After the fill a value is missing only where both are, so one colour's flag answers for the pair. */
    out->missing = a.missing;
    if (out->hue >= 0 && !(a.missing & CSS_COLOR_MISSING_COMPONENT(out->hue)))
        cci_hue_fixup(&a.c[out->hue], &b.c[out->hue], m->hue);
    alpha_none = (a.missing & CSS_COLOR_MISSING_ALPHA) != 0;
    out->alpha_a = a.a;
    out->alpha_b = b.a;
    /* §13.5 "Interpolating with Alpha": premultiply every component but a hue, unless the alpha is missing. */
    for (i = 0; i < 3; i++) {
        bool premultiply = !alpha_none && i != out->hue;

        out->pa[i] = premultiply ? a.c[i] * a.a : a.c[i];
        out->pb[i] = premultiply ? b.c[i] * b.a : b.c[i];
    }
}

CssColor css_color_interpolation_at(const CssColorInterpolation *ip, double p)
{
    CssColor r = css_color_make(ip->method.space, 0.0, 0.0, 0.0, 0.0, ip->missing, false);
    bool alpha_none = (ip->missing & CSS_COLOR_MISSING_ALPHA) != 0;
    int i;

    DCHECKF(p >= 0.0 && p <= 1.0, "a colour interpolation progress %g outside [0, 1]", p);
    if (!alpha_none) r.a = ip->alpha_a * (1.0 - p) + ip->alpha_b * p;
    for (i = 0; i < 3; i++) {
        bool premultiply = !alpha_none && i != ip->hue;

        if (ip->missing & CSS_COLOR_MISSING_COMPONENT(i)) continue;
        r.c[i] = ip->pa[i] * (1.0 - p) + ip->pb[i] * p;
        if (premultiply && r.a != 0.0) r.c[i] /= r.a;
    }
    if (ip->hue >= 0 && !(r.missing & CSS_COLOR_MISSING_COMPONENT(ip->hue))) {
        /* §4.3 normalizes a `<hue>` into [0, 360); a fixed-up arc can leave the interpolated one above it. */
        r.c[ip->hue] = fmod(r.c[ip->hue], 360.0);
        if (r.c[ip->hue] < 0.0) r.c[ip->hue] += 360.0;
    }
    return r;
}
