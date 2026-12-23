/* css-viewport-1's zoom. See css_zoom.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/css/value.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_zoom.h"

char *css_zoom_specified(const char *value)
{
    static const lxb_css_math_production_t PRODUCTIONS[] = { LXB_CSS_MATH_PRODUCTION_NUMBER,
                                                             LXB_CSS_MATH_PRODUCTION_PERCENTAGE };
    const char *w[1];
    size_t n[1];
    bool percentage;
    double v;

    if (css_shorthand_components(value, w, n, 1) != 1) return NULL;
    if (n[0] == 6 && strncasecmp(w[0], "normal", 6) == 0) {
        char *out = strdup("normal");

        CHECK(out != NULL, "css: OOM copying a zoom keyword");
        return out;
    }
    for (size_t i = 0; i < sizeof PRODUCTIONS / sizeof PRODUCTIONS[0]; i++)
        if (css_math_matches(w[0], n[0], PRODUCTIONS[i]))
            return css_math_specified_serialize(w[0], n[0], PRODUCTIONS[i], LXB_CSS_NUMBER_FORM_CSSOM);
    percentage = n[0] > 1 && w[0][n[0] - 1] == '%';
    if (!css_shorthand_number(w[0], n[0] - (percentage ? 1 : 0), &v) || v < 0.0) return NULL;
    return css_length_serialize_number(v, percentage ? "%" : "");
}
