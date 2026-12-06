/* CSS Color 5 §3 "Mixing Colors: the color-mix() Function". See css_color_mix.h. */
#include <math.h>
#include <string.h>

#include <lexbor/css/css.h>
#include <lexbor/css/math/parse.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_color_interpolation.h"
#include "core/css/css_color_mix.h"
#include "core/css/css_math.h"

/* A `<length>` leaf inside a color-mix() percentage's math function (`calc(10% * sign(1em))`): the colour parse
   holds no element whose font a relative length resolves against. */
static CssPx ccm_length_leaf(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n; (void)unit; (void)unit_len;
    DFAIL("a color-mix() percentage's math function has a <length> leaf, and CSS Color 4 §4.5's colour parse "
          "holds no element to absolutize it against. BUILD the parse's context element (the canvas residual's "
          "step 1.2) and resolve the leaf through core/css/css_length.h against it");
    return css_px(0.0);
}

/* A color-mix() argument's percentage, in percent, or -1 where the author omitted it: a literal in [0, 100]
   (lexbor refused one outside), or a css-values-4 §10 math function of the <percentage> type, which §10.12
   "Range Checking" clamps into the range. */
static double ccm_percentage(const lxb_css_value_color_mix_percentage_t *p)
{
    CssMathResolver res = { ccm_length_leaf, NULL, NULL };
    CssMathValue v;
    double pct;
    bool ok;

    if (p->type == LXB_CSS_VALUE__UNDEF) return -1.0;
    if (p->type == LXB_CSS_VALUE__PERCENTAGE) return p->num;
    DCHECK(p->type == LXB_CSS_VALUE__MATH && p->math != NULL,
           "a color-mix() percentage lexbor parsed is neither omitted, a literal nor a math function");
    ok = css_math_eval_tree(p->math, &res, LXB_CSS_MATH_PRODUCTION_PERCENTAGE, &v);
    DCHECK(ok, "a color-mix() percentage's math function lexbor typed as a <percentage> does not evaluate as one");
    if (!ok) return -1.0;
    DCHECK(v.tree == NULL, "a <percentage> math function kept a calculation tree, which only a percentage "
                           "resolved against another type can need");
    pct = v.pct_term ? v.pct : v.num.px;
    return pct < 0.0 ? 0.0 : (pct > 100.0 ? 100.0 : pct);
}

/* css-values-5 §6.1 "Normalizing Mix Percentages" with the force normalization flag set, in place over the two
   percentages (negative where omitted), answering the leftover percentage. */
static double ccm_normalize(double pct[2])
{
    double specified = 0.0, total = 0.0;
    size_t i, omitted = 0;

    for (i = 0; i < 2; i++) {
        if (pct[i] < 0.0) omitted++;
        else specified += pct[i];
    }
    if (specified > 100.0) specified = 100.0;
    for (i = 0; i < 2; i++) {
        if (pct[i] < 0.0) pct[i] = (100.0 - specified) / (double)omitted;
        total += pct[i];
    }
    if (total > 0.0)
        for (i = 0; i < 2; i++) pct[i] *= 100.0 / total;
    return total < 100.0 ? 100.0 - total : 0.0;
}

/* CSS Color 4 §13.3's method a color-mix() names: §3.1 "Colorspace for mixing": "If no color interpolation
   method is specified, assume Oklab", and §13.6's `shorter` where no hue method is named. */
static CssColorInterpolationMethod ccm_method(const lxb_css_value_color_mix_t *mix)
{
    CssColorInterpolationMethod m = { CSS_COLOR_SPACE_OKLAB, CSS_HUE_SHORTER };
    const lxb_css_data_t *name;
    bool ok;

    if (mix->space != LXB_CSS_VALUE__UNDEF) {
        name = lxb_css_value_by_id(mix->space);
        ok = name != NULL && css_color_space_by_interpolation_name((const char *)name->name, name->length, &m.space);
        DCHECK(ok, "lexbor's color-mix() kept an interpolation space CSS Color 4 §13.3 does not name");
    }
    switch (mix->hue) {
    case LXB_CSS_VALUE_LONGER:     m.hue = CSS_HUE_LONGER;     break;
    case LXB_CSS_VALUE_INCREASING: m.hue = CSS_HUE_INCREASING; break;
    case LXB_CSS_VALUE_DECREASING: m.hue = CSS_HUE_DECREASING; break;
    default:                       break;
    }
    return m;
}

CssColor css_color_mix_compute(const lxb_css_value_color_mix_t *mix, const CssColor colors[2])
{
    CssColorInterpolationMethod method = ccm_method(mix);
    double pct[2], leftover, combined;
    CssColorInterpolation ip;
    CssColor color;

    DCHECK(mix != NULL && colors != NULL, "css color-mix: a mix was computed from nothing");
    pct[0] = ccm_percentage(&mix->pct[0]);
    pct[1] = ccm_percentage(&mix->pct[1]);
    /* §3.3 "Calculating the Result of color-mix". */
    leftover = ccm_normalize(pct);
    combined = pct[0] + pct[1];
    css_color_interpolation_prepare(colors[0], colors[1], &method, &ip);
    color = css_color_interpolation_at(&ip, combined > 0.0 ? pct[1] / combined : 0.5);
    color.a *= 1.0 - leftover / 100.0;
    return color;
}
