/* css-scroll-snap-1's scroll-padding and scroll-margin longhands. See css_scroll_offset.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_scroll_offset.h"
#include "core/css/css_shorthand.h"

static const char MARGIN[] = "scroll-margin-", PADDING[] = "scroll-padding-";

bool css_scroll_offset_is(const char *longhand)
{
    static const char *const SIDES[] = {
        "top", "right", "bottom", "left", "block-start", "block-end", "inline-start", "inline-end",
    };
    const char *side = NULL;

    if (strncmp(longhand, MARGIN, sizeof MARGIN - 1) == 0) side = longhand + sizeof MARGIN - 1;
    else if (strncmp(longhand, PADDING, sizeof PADDING - 1) == 0) side = longhand + sizeof PADDING - 1;
    for (size_t i = 0; side != NULL && i < sizeof SIDES / sizeof SIDES[0]; i++)
        if (strcmp(side, SIDES[i]) == 0) return true;
    return false;
}

char *css_scroll_offset_component(const char *longhand, const char *w, size_t n, lxb_css_number_form_t form)
{
    bool padding = strncmp(longhand, PADDING, sizeof PADDING - 1) == 0;

    DCHECKF(css_scroll_offset_is(longhand), "`%s` is no scroll-padding or scroll-margin longhand", longhand);
    if (padding && n == 4 && strncasecmp(w, "auto", 4) == 0) {
        char *out = strdup("auto");

        CHECK(out != NULL, "css: OOM copying a scroll-padding keyword");
        return out;
    }
    /* §4.2's `[0,∞]`: a literal below it is outside the grammar, a math function's result is clamped when computed. */
    if (padding && n > 0 && w[0] == '-') {
        double v;
        size_t k;

        if (!css_shorthand_length(w, n, true, &k) || !css_shorthand_number(w, k, &v) || v < 0.0) return NULL;
    }
    return css_shorthand_length_specified(w, n, padding, form);
}
