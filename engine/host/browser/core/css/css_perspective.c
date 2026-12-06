/* css-transforms-2 §8 and §9's grammars. See css_perspective.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_perspective.h"
#include "core/css/css_position_value.h"
#include "core/css/css_transform_origin.h"

bool css_perspective_parse(JSContext *realm, const CssFontMetrics *font, const char *value, CssPx *out)
{
    CssLength len;

    DCHECK(value != NULL && out != NULL, "css-transforms-2 §8's grammar was asked with no value or no output");
    if (!css_length_parse(realm, font, value, CSS_KEYWORDS_NONE, &len)) return false;
    if (len.kind != CSS_LENGTH_ABSOLUTE) return false;
    /* A literal below the range is outside the grammar; a math function's result is clamped. */
    if (strchr(value, '(') == NULL) {
        if (len.px.env == CSS_ENV_NONE && len.px.px < 0.0) return false;
        *out = len.px;
        return true;
    }
    *out = css_px_max(len.px, css_px(0.0));
    return true;
}

bool css_perspective_origin_parse(JSContext *realm, const CssFontMetrics *font, const char *value,
                                  CssTransformOrigin *out)
{
    CssLength xy[2];

    DCHECK(value != NULL && out != NULL, "css-transforms-2 §9's grammar was asked with no value or no output");
    if (!css_position_compute_text(value, strlen(value), false, realm, font, xy)) return false;
    out->x = xy[0];
    out->y = xy[1];
    out->z = css_px(0.0);
    return true;
}
