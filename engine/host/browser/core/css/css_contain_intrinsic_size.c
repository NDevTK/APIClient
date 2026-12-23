/* css-sizing-4 §5.1's contain-intrinsic-* grammar. See css_contain_intrinsic_size.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_contain_intrinsic_size.h"
#include "core/css/css_shorthand.h"

bool css_contain_intrinsic_is(const char *longhand)
{
    static const char PREFIX[] = "contain-intrinsic-";
    const char *axis = longhand + sizeof PREFIX - 1;

    return strncmp(longhand, PREFIX, sizeof PREFIX - 1) == 0 && (strcmp(axis, "width") == 0 || strcmp(axis, "height") == 0 ||
                                                                 strcmp(axis, "inline-size") == 0 || strcmp(axis, "block-size") == 0);
}

/* `none` or a length that is not negative, after `auto ` where `remembered`. OWNED; NULL where it is neither. */
static char *ci_axis(const char *w, size_t n, bool remembered, lxb_css_number_form_t form)
{
    char *size, *out;
    double v;
    size_t k, len;

    if (n == 4 && strncasecmp(w, "none", 4) == 0) {
        size = strdup("none");
    } else {
        if (!css_shorthand_length(w, n, false, &k)) return NULL;
        /* The range is of a literal: a math function's result is clamped when it is computed. */
        if (k > 0 && css_shorthand_number(w, k, &v) && v < 0) return NULL;
        size = css_shorthand_length_specified(w, n, false, form);
    }
    CHECK(size != NULL, "css: a contain-intrinsic size could not be written");
    if (!remembered) return size;
    len = strlen(size) + sizeof "auto ";
    out = malloc(len);
    CHECK(out != NULL, "css: OOM writing a contain-intrinsic size");
    snprintf(out, len, "auto %s", size);
    free(size);
    return out;
}

bool css_contain_intrinsic_specified(const char *value, int axes, lxb_css_number_form_t form, char *out[2])
{
    const char *w[4];
    size_t len[4];
    const int n = css_shorthand_components(value, w, len, 2 * axes);
    int at = 0, k = 0;

    DCHECK(axes == 1 || axes == 2, "a contain-intrinsic size was asked for a number of axes there is not");
    out[0] = out[1] = NULL;
    while (at < n && k < axes) {
        const bool remembered = len[at] == 4 && strncasecmp(w[at], "auto", 4) == 0;

        at += remembered;
        out[k] = at < n ? ci_axis(w[at], len[at], remembered, form) : NULL;
        if (out[k] == NULL) break;
        at++;
        k++;
    }
    if (n < 1 || at < n || k == 0 || out[k - 1] == NULL) {
        free(out[0]);
        free(out[1]);
        out[0] = out[1] = NULL;
        return false;
    }
    if (axes == 2 && k == 1) {
        out[1] = strdup(out[0]);
        CHECK(out[1] != NULL, "css: OOM copying a contain-intrinsic size");
    }
    return true;
}
