/* css-syntax-3 §5.5.8's component values of a text. See css_component_value.h. */
#include <stdbool.h>
#include <stdint.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_code_point.h"
#include "core/css/css_component_value.h"

static bool cc_ws(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f';
}

static bool cc_digit(const char *p, const char *end)
{
    return p < end && *p >= '0' && *p <= '9';
}

/* §4.3.8 "Check if two code points are a valid escape". */
static bool cc_escape(const char *p, const char *end)
{
    return p < end && *p == '\\' && !(p + 1 < end && (p[1] == '\n' || p[1] == '\r' || p[1] == '\f'));
}

/* Past an escape's backslash and code point; one of several hex digits goes on as ident code points, and its closing white
   space is taken with it (§4.3.7 "Consume an escaped code point"). */
static const char *cc_escape_end(const char *p, const char *end)
{
    size_t n;
    int digits = 0;

    p++;
    while (p < end && digits < 6 && ((*p >= '0' && *p <= '9') || (*p >= 'a' && *p <= 'f') || (*p >= 'A' && *p <= 'F'))) {
        p++;
        digits++;
    }
    if (digits > 0) return p < end && cc_ws(*p) ? p + (*p == '\r' && p + 1 < end && p[1] == '\n' ? 2 : 1) : p;
    if (p == end) return p;
    (void)css_cp_at(p, end, &n);
    return p + n;
}

/* §4.3.12 "Consume an ident sequence". */
static const char *cc_ident_end(const char *p, const char *end)
{
    size_t n;

    while (p < end) {
        if (cc_escape(p, end)) p = cc_escape_end(p, end);
        else if (css_cp_is_ident(css_cp_at(p, end, &n))) p += n;
        else break;
    }
    return p;
}

/* §4.3.9 "Check if three code points would start an ident sequence". */
static bool cc_starts_ident(const char *p, const char *end)
{
    if (p < end && *p == '-') {
        p++;
        if (p < end && *p == '-') return true;
    }
    return p < end && (cc_escape(p, end) || css_cp_is_ident_start(css_cp_at(p, end, NULL)));
}

/* §4.3.10 "Check if three code points would start a number". */
static bool cc_starts_number(const char *p, const char *end)
{
    if (p < end && (*p == '+' || *p == '-')) p++;
    return cc_digit(p, end) || (p < end && *p == '.' && cc_digit(p + 1, end));
}

/* §4.3.13 "Consume a number", then §4.3.3's percent sign or unit. */
static const char *cc_numeric_end(const char *p, const char *end)
{
    if (*p == '+' || *p == '-') p++;
    while (cc_digit(p, end)) p++;
    if (p < end && *p == '.' && cc_digit(p + 1, end))
        for (p++; cc_digit(p, end);) p++;
    if (p < end && (*p == 'e' || *p == 'E')) {
        const char *e = p + 1;

        if (e < end && (*e == '+' || *e == '-')) e++;
        if (cc_digit(e, end)) {
            while (cc_digit(e, end)) e++;
            p = e;
        }
    }
    if (cc_starts_ident(p, end)) return cc_ident_end(p, end);
    return p < end && *p == '%' ? p + 1 : p;
}

static const char *cc_string_end(const char *p, const char *end)
{
    const char quote = *p++;

    while (p < end && *p != quote) p += *p == '\\' && p + 1 < end ? 2 : 1;
    return p < end ? p + 1 : p;
}

/* One token (§4.3.1 "Consume a token") at `p`; `*depth` counts the functions and blocks it opens or closes. */
static const char *cc_token_end(const char *p, const char *end, int *depth)
{
    const char *start = p;
    size_t n;

    if (*p == '"' || *p == '\'') return cc_string_end(p, end);
    if (cc_starts_number(p, end)) return cc_numeric_end(p, end);
    if (cc_starts_ident(p, end)) {
        p = cc_ident_end(p, end);
        if (p == end || *p != '(') return p;
        p++;
        if (p - start == 4 && strncasecmp(start, "url(", 4) == 0) {
            const char *arg = p;

            while (arg < end && cc_ws(*arg)) arg++;
            if (arg == end || (*arg != '"' && *arg != '\'')) {
                /* §4.3.6 "Consume a url token": its bytes are no tokens. */
                while (p < end && *p != ')') p += *p == '\\' && p + 1 < end ? 2 : 1;
                return p < end ? p + 1 : p;
            }
        }
        ++*depth;
        return p;
    }
    if (*p == '#' || *p == '@') return cc_ident_end(p + 1, end);
    if (*p == '(' || *p == '[' || *p == '{') ++*depth;
    else if (*p == ')' || *p == ']' || *p == '}') --*depth;
    (void)css_cp_at(p, end, &n);
    return p + n;
}

const char *css_component_value_start(const char *p, const char *end)
{
    DCHECK(p != NULL && p <= end, "a value's components were asked for with no text or past its end");
    for (;;) {
        while (p < end && cc_ws(*p)) p++;
        if (end - p < 2 || p[0] != '/' || p[1] != '*') return p;
        for (p += 2; p < end && !(p[0] == '*' && p + 1 < end && p[1] == '/');) p++;
        p = end - p < 2 ? end : p + 2;
    }
}

const char *css_component_value_end(const char *p, const char *end)
{
    int depth = 0;

    DCHECK(p != NULL && p < end, "a component's end was asked for where no component starts");
    for (;;) {
        p = cc_token_end(p, end, &depth);
        if (depth <= 0) return p;
        p = css_component_value_start(p, end);
        if (p == end) return p;
    }
}

int css_component_values(const char *v, size_t n, const char **w, size_t *wl, int max)
{
    const char *p = v, *const end = v + n;
    int k = 0;

    DCHECK(v != NULL && w != NULL && wl != NULL && max > 0, "a value's components were asked for with nowhere to put one");
    while ((p = css_component_value_start(p, end)) < end) {
        if (k == max) return -1;
        w[k] = p;
        p = css_component_value_end(p, end);
        wl[k] = (size_t)(p - w[k]);
        k++;
    }
    return k;
}

bool css_comma_list_next(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len)
{
    const char *p, *const end = text + len;

    if (*pos > len) return false;
    *out = text + *pos;
    for (p = css_component_value_start(*out, end); p < end && *p != ',';)
        p = css_component_value_start(css_component_value_end(p, end), end);
    *out_len = (size_t)(p - *out);
    *pos = (size_t)(p - text) + 1;
    return true;
}
