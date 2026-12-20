/* css-values-4 §7.2's `<time>` as a list item. See css_time_value.h. */
#include <ctype.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_time_value.h"

/* A literal `<time>`: its number and its unit's length (`s` 1, `ms` 2). */
static bool tv_literal(const char *w, size_t n, double *v, size_t *unit)
{
    if (n > 2 && strncasecmp(w + n - 2, "ms", 2) == 0) *unit = 2;
    else if (n > 1 && (w[n - 1] == 's' || w[n - 1] == 'S')) *unit = 1;
    else return false;
    return css_shorthand_number(w, n - *unit, v);
}

char *css_time_value_specified(const char *w, size_t n, bool non_negative)
{
    double v;
    size_t unit;

    if (tv_literal(w, n, &v, &unit)) {
        if (non_negative && v < 0) return NULL;
        return css_length_serialize_number(v, unit == 2 ? "ms" : "s");
    }
    if (!css_math_matches(w, n, LXB_CSS_MATH_PRODUCTION_TIME)) return NULL;
    return css_math_specified_serialize(w, n, LXB_CSS_MATH_PRODUCTION_TIME, LXB_CSS_NUMBER_FORM_CSSOM);
}

bool css_time_value_literal_zero(const char *specified)
{
    double v;
    size_t unit;

    return tv_literal(specified, strlen(specified), &v, &unit) && v == 0;
}

double css_time_value_computed_s(const CssMathResolver *res, const char *specified, bool non_negative)
{
    size_t n = strlen(specified), unit;
    double v;
    CssMathValue m;
    bool ok;

    if (tv_literal(specified, n, &v, &unit)) return unit == 2 ? v / 1000.0 : v;
    ok = css_math_eval(specified, n, res, LXB_CSS_MATH_PRODUCTION_TIME, &m);
    DCHECK(ok, "a specified <time> math function this component admitted does not evaluate as a <time>");
    v = isnan(m.num.px) ? 0 : m.num.px;   /* css-values-4 §10.9.2: NaN is censored into zero */
    return non_negative && v < 0 ? 0 : v;
}

bool css_time_value_ms(const char *computed, double *ms)
{
    double v;
    size_t unit;

    if (!tv_literal(computed, strlen(computed), &v, &unit)) return false;
    *ms = unit == 2 ? v : v * 1000.0;
    return true;
}
