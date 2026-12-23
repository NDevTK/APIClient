/* See css_hint_value.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_hint_value.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/legacy_color.h"
#include "core/html/parse_url.h"
#include <lexbor/core/base.h>

const char *const CSS_HINT_BORDER_WIDTHS[5] = {
    "border-top-width", "border-right-width", "border-bottom-width", "border-left-width", NULL
};
const char *const CSS_HINT_BORDER_STYLES[5] = {
    "border-top-style", "border-right-style", "border-bottom-style", "border-left-style", NULL
};
const char *const CSS_HINT_BORDER_COLORS[5] = {
    "border-top-color", "border-right-color", "border-bottom-color", "border-left-color", NULL
};

const char *const CSS_HINT_MARGINS_INLINE[3] = { "margin-left", "margin-right", NULL };
const char *const CSS_HINT_MARGINS_BLOCK[3] = { "margin-top", "margin-bottom", NULL };

const char *css_hint_attribute(const lxb_dom_element_t *el, const char *name, size_t *n)
{
    const lxb_char_t *v;

    *n = 0;
    if (!lxb_dom_element_has_attribute((lxb_dom_element_t *)el, (const lxb_char_t *)name, strlen(name))) return NULL;
    v = lxb_dom_element_get_attribute((lxb_dom_element_t *)el, (const lxb_char_t *)name, strlen(name), n);
    return v != NULL ? (const char *)v : "";
}

/* A longhand its shorthand's grammar gives nothing for is a wrong row of this origin's tables. */
void css_hint_declare(const char *property, const char *value, CssHintSink sink, void *ud)
{
    const char *const *longhands;
    unsigned n = 0, i;

    longhands = css_shorthand_longhands(property, &n);
    if (longhands == NULL) {
        sink(ud, property, value);
        return;
    }
    for (i = 0; i < n; i++) {
        char *out = css_shorthand_component(property, value, longhands[i], LXB_CSS_NUMBER_FORM_EXACT);

        DCHECKF(out != NULL, "a presentational hint declares `%s: %s`, which gives the longhand `%s` no value", property,
                value, longhands[i]);
        if (out == NULL) continue;
        sink(ud, longhands[i], out);
        free(out);
    }
}

bool css_hint_keyword(const lxb_dom_element_t *el, const char *name, const char *property, const CssHintKeyword *map,
                      CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, name, &n);

    if (v == NULL) return false;
    for (; map->keyword != NULL; map++) {
        if (!enumerated_attribute_keyword_match(map->keyword, v, n)) continue;
        css_hint_declare(property, map->value, sink, ud);
        return true;
    }
    return false;
}

/* The digits are written through, whatever their number: neither the rules nor CSS bound them. What follows the number is
   no error, and only a `%` right after it is read. */
char *css_hint_parse_dimension(const char *s, size_t n)
{
    size_t i = 0, start, end, fstart, fend;
    const char *unit;
    char *out;
    int len;

    while (i < n && strchr(" \t\n\f\r", s[i]) != NULL && s[i] != '\0') i++;
    if (i == n || s[i] < '0' || s[i] > '9') return NULL;
    start = i;
    while (i < n && s[i] >= '0' && s[i] <= '9') i++;
    end = fstart = fend = i;
    if (i < n && s[i] == '.') {
        fstart = ++i;
        while (i < n && s[i] >= '0' && s[i] <= '9') i++;
        fend = i;
    }
    unit = i < n && s[i] == '%' ? "%" : "px";
    while (start + 1 < end && s[start] == '0') start++;
    len = snprintf(NULL, 0, "%.*s%s%.*s%s", (int)(end - start), s + start, fend > fstart ? "." : "", (int)(fend - fstart),
                   s + fstart, unit);
    out = lexbor_malloc((size_t)len + 1);
    CHECK(out != NULL, "css hint: OOM writing a dimension");
    snprintf(out, (size_t)len + 1, "%.*s%s%.*s%s", (int)(end - start), s + start, fend > fstart ? "." : "",
             (int)(fend - fstart), s + fstart, unit);
    return out;
}

void css_hint_dimension(const lxb_dom_element_t *el, const char *name, CssHintDimension rule,
                        const char *const *properties, CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, name, &n);
    char *dimension = v != NULL ? css_hint_parse_dimension(v, n) : NULL;

    if (dimension == NULL) return;
    /* A zero is written with no other digit. */
    if (!(rule == CSS_HINT_DIMENSION_NONZERO && strpbrk(dimension, "123456789") == NULL) &&
        !(rule == CSS_HINT_LENGTH_ONLY && strchr(dimension, '%') != NULL))
        for (; *properties != NULL; properties++) sink(ud, *properties, dimension);
    free(dimension);
}

void css_hint_pixels(long long n, const char *const *properties, CssHintSink sink, void *ud)
{
    char text[32];

    snprintf(text, sizeof text, "%lldpx", n);
    for (; *properties != NULL; properties++) sink(ud, *properties, text);
}

void css_hint_color(const lxb_dom_element_t *el, const char *name, const char *const *properties, CssHintSink sink, void *ud)
{
    char color[HTML_LEGACY_COLOR_MAX];
    size_t n;
    const char *v = css_hint_attribute(el, name, &n);

    if (v == NULL || !html_parse_legacy_color(v, n, color)) return;
    for (; *properties != NULL; properties++) sink(ud, *properties, color);
}

/* A parenthesis is a substitution, which Chrome refuses here (`face="var(--a)"`). */
void css_hint_parsed(const lxb_dom_element_t *el, const char *name, const char *property, CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, name, &n);
    char *text, *value;

    if (v == NULL || n == 0 || memchr(v, '(', n) != NULL) return;
    text = lexbor_malloc(n + 1);
    CHECK(text != NULL, "css hint: OOM copying an attribute");
    memcpy(text, v, n);
    text[n] = '\0';
    value = cssom_parse_a_css_value(property, text);
    if (value != NULL) sink(ud, property, value);
    free(value);
    free(text);
}

void css_hint_background(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    size_t n;
    const char *v = css_hint_attribute(el, "background", &n);
    char *url, *value, *to;

    if (v == NULL || n == 0) return;
    url = html_encoding_parse_and_serialize_url_of(lxb_dom_interface_node(el)->owner_document, v, n);
    if (url == NULL) return;
    value = lexbor_malloc(2 * strlen(url) + sizeof "url(\"\")");
    CHECK(value != NULL, "css hint: OOM writing a background");
    /* An opaque path, a data: URL's, may hold the two characters a CSS string escapes; no URL holds a line break. */
    strcpy(value, "url(\"");
    to = value + strlen(value);
    for (const char *c = url; *c; c++) {
        if (*c == '"' || *c == '\\') *to++ = '\\';
        *to++ = *c;
    }
    strcpy(to, "\")");
    sink(ud, "background-image", value);
    free(value);
    free(url);
}

void css_hint_border_style(const char *style, CssHintSink sink, void *ud)
{
    for (int i = 0; i < 4; i++) sink(ud, CSS_HINT_BORDER_STYLES[i], style);
}
