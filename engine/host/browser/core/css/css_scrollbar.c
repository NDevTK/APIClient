/* See css_scrollbar.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_scrollbar.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_value_parse.h"

static char *sb_dup(const char *s, size_t n)
{
    char *out = strndup(s, n);

    CHECK(out != NULL, "out of memory for a scroll bar property's value");
    return out;
}

static bool sb_word_is(const char *w, size_t n, const char *kw) { return n == strlen(kw) && strncasecmp(w, kw, n) == 0; }

/* The two colours of `value` as they stand in it, OWNED; false for a value that is not two components. */
static bool sb_two(const char *value, char *out[2])
{
    const char *w[3];
    size_t n[3];

    if (css_shorthand_components(value, w, n, 3) != 2) return false;
    out[0] = sb_dup(w[0], n[0]);
    out[1] = sb_dup(w[1], n[1]);
    return true;
}

static char *sb_joined(char *a, char *b)
{
    const size_t size = strlen(a) + strlen(b) + 2;
    char *out = malloc(size);

    CHECK(out != NULL, "out of memory for a scrollbar-color value");
    snprintf(out, size, "%s %s", a, b);
    free(a);
    free(b);
    return out;
}

/* `<color>` `text` as CSSOM writes it, OWNED, or NULL where it is none. */
static char *sb_color_specified(const char *text)
{
    CssValueParse vp;
    const lxb_css_rule_declaration_t *d;
    char *out = NULL, *canonical;

    if (css_wide_keyword(text)) return NULL;
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, text, strlen(text));
    if (d != NULL) out = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_COLOR, LXB_CSS_NUMBER_FORM_CSSOM);
    css_value_parse_end(&vp);
    canonical = out != NULL ? css_color_specified_serialize(out, LXB_CSS_NUMBER_FORM_CSSOM) : NULL;
    if (canonical == NULL) return out;
    free(out);
    return canonical;
}

char *css_scrollbar_color_specified(const char *value)
{
    char *part[2], *text[2];
    const char *w[1];
    size_t n[1];

    DCHECK(value != NULL, "a scrollbar-color value was parsed with no text");
    if (css_shorthand_components(value, w, n, 1) == 1 && sb_word_is(w[0], n[0], "auto")) return sb_dup("auto", 4);
    if (!sb_two(value, part)) return NULL;
    for (int k = 0; k < 2; k++) {
        text[k] = sb_color_specified(part[k]);
        free(part[k]);
    }
    if (text[0] != NULL && text[1] != NULL) return sb_joined(text[0], text[1]);
    free(text[0]);
    free(text[1]);
    return NULL;
}

bool css_scrollbar_color_names_current(const char *value) { return strcasestr(value, "currentcolor") != NULL; }

char *css_scrollbar_color_computed(CssColorScheme scheme, const CssColor *current, const char *specified)
{
    char *part[2];

    DCHECK(specified != NULL && (current != NULL || !css_scrollbar_color_names_current(specified)),
           "a scrollbar-color was computed of no specified value, or of `currentcolor` with no colour");
    if (strcmp(specified, "auto") == 0) return sb_dup("auto", 4);
    if (!sb_two(specified, part)) {
        DFAILF("`%s` is no scrollbar-color css_scrollbar_color_specified wrote", specified);
        return sb_dup("auto", 4);
    }
    for (int k = 0; k < 2; k++) {
        char text[CSS_COLOR_FUNCTION_MAX];
        CssColor c;
        bool ok;

        if (css_color_is_currentcolor(part[k], strlen(part[k]))) continue;
        ok = css_color_parse_in(part[k], strlen(part[k]), current, scheme, &c);
        DCHECKF(ok, "the scrollbar-color part `%s` the grammar admitted does not compute", part[k]);
        css_color_serialize_computed(&c, text);
        free(part[k]);
        part[k] = sb_dup(text, strlen(text));
    }
    return sb_joined(part[0], part[1]);
}

bool css_scrollbar_color_used(const char *computed, const CssColor *current, CssColor out[2])
{
    char *part[2];

    if (strcmp(computed, "auto") == 0) return false;
    if (!sb_two(computed, part)) {
        DFAILF("`%s` is no scrollbar-color css_scrollbar_color_computed wrote", computed);
        return false;
    }
    for (int k = 0; k < 2; k++) {
        const bool ok = css_color_parse_in(part[k], strlen(part[k]), current, CSS_COLOR_SCHEME_LIGHT, &out[k]);

        DCHECKF(ok, "the computed scrollbar-color part `%s` is no colour", part[k]);
        free(part[k]);
    }
    return true;
}

char *css_scrollbar_color_resolved(const char *computed, const CssColor *current)
{
    char text[2][CSS_COLOR_FUNCTION_MAX], *part[2];

    if (strcmp(computed, "auto") == 0 || !sb_two(computed, part)) return sb_dup("auto", 4);
    for (int k = 0; k < 2; k++) {
        const bool is_current = css_color_is_currentcolor(part[k], strlen(part[k]));

        if (is_current) {
            CssColor c = *current;

            css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
            css_color_serialize_computed(&c, text[k]);
            free(part[k]);
            part[k] = sb_dup(text[k], strlen(text[k]));
        }
    }
    return sb_joined(part[0], part[1]);
}

const char *css_scrollbar_gutter_specified(const char *value)
{
    const char *w[3];
    size_t n[3];
    int k;

    DCHECK(value != NULL, "a scrollbar-gutter value was parsed with no text");
    switch (css_shorthand_components(value, w, n, 3)) {
    case 1:
        return sb_word_is(w[0], n[0], "auto") ? "auto" : sb_word_is(w[0], n[0], "stable") ? "stable" : NULL;
    case 2:
        k = sb_word_is(w[0], n[0], "stable") ? 1 : 0;
        return sb_word_is(w[1 - k], n[1 - k], "stable") && sb_word_is(w[k], n[k], "both-edges") ? "stable both-edges" : NULL;
    default:
        return NULL;
    }
}
