/* css-size-adjust-1 §3's `text-size-adjust`. See css_text_size_adjust.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_math.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_text_size_adjust.h"

static char *tsa_dup(const char *s, size_t n)
{
    char *out = malloc(n + 1);

    CHECK(out != NULL, "css-size-adjust-1 §3: OOM copying a text-size-adjust value");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

char *css_text_size_adjust_specified(const char *value)
{
    const char *w[2];
    size_t wl[2];
    double pct;

    DCHECK(value != NULL, "a text-size-adjust value was parsed with no text");
    if (css_shorthand_components(value, w, wl, 2) != 1) return NULL;
    if (wl[0] == 4 && strncasecmp(w[0], "auto", 4) == 0) return tsa_dup("auto", 4);
    if (wl[0] == 4 && strncasecmp(w[0], "none", 4) == 0) return tsa_dup("none", 4);
    /* §3: "Negative values are invalid." A literal's sign is refused here; a math function's result is
       clamped at computed value time (css-values-4 §10.12 "Range Checking"). */
    if (wl[0] > 1 && w[0][wl[0] - 1] == '%' && css_shorthand_number(w[0], wl[0] - 1, &pct))
        return pct < 0.0 ? NULL : css_length_serialize_number(pct, "%");
    if (css_math_matches(w[0], wl[0], LXB_CSS_MATH_PRODUCTION_PERCENTAGE))
        return css_math_specified_serialize(w[0], wl[0], LXB_CSS_MATH_PRODUCTION_PERCENTAGE,
                                            LXB_CSS_NUMBER_FORM_CSSOM);
    return NULL;
}

char *css_text_size_adjust_computed(JSContext *realm, const CssFontMetrics *font, const char *spec)
{
    double pct;
    size_t n;

    DCHECK(spec != NULL, "a text-size-adjust computed value was asked of no specified value");
    if (strcmp(spec, "auto") == 0) return tsa_dup("auto", 4);
    /* Chrome 155 computes `none` as a multiplier of 1 (StyleBuilderConverter::ConvertTextSizeAdjust's
       TextSizeAdjust::AdjustNone), which getComputedStyle serializes `100%`. */
    if (strcmp(spec, "none") == 0) return css_length_serialize_number(100.0, "%");
    n = strlen(spec);
    if (n > 1 && spec[n - 1] == '%' && css_shorthand_number(spec, n - 1, &pct))
        return css_length_serialize_number(pct, "%");
    if (!css_length_math_number(realm, font, spec, &pct)) {
        DFAILF("`text-size-adjust: %s`: a specified value css_text_size_adjust_specified admitted is neither a "
               "keyword, a percentage nor a percentage math function", spec);
        return tsa_dup("auto", 4);
    }
    pct *= 100.0;
    return css_length_serialize_number(pct < 0.0 ? 0.0 : pct, "%");
}
