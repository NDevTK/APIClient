/* See legacy_color.h. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/legacy_color.h"

/* Step 9 keeps this many characters. */
#define LEGACY_COLOR_LENGTH 128

static int hex_value(char c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static bool is_space(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r'; }

bool html_parse_legacy_color(const char *s, size_t n, char out[HTML_LEGACY_COLOR_MAX])
{
    char digits[LEGACY_COLOR_LENGTH + 2];   /* and what step 12 appends */
    size_t len = 0, i, part, lead;
    uint32_t rgb;

    DCHECK(s != NULL || n == 0, "a legacy colour was parsed from no text of a length");
    if (n == 0) return false;
    while (n > 0 && is_space(s[0])) { s++; n--; }
    while (n > 0 && is_space(s[n - 1])) n--;
    if (enumerated_attribute_keyword_match("transparent", s, n)) return false;
    if (css_color_named_rgb(s, n, &rgb)) {
        snprintf(out, HTML_LEGACY_COLOR_MAX, "#%06x", (unsigned)rgb);
        return true;
    }
    if (n == 4 && s[0] == '#' && hex_value(s[1]) >= 0 && hex_value(s[2]) >= 0 && hex_value(s[3]) >= 0) {
        snprintf(out, HTML_LEGACY_COLOR_MAX, "#%c%c%c%c%c%c", s[1], s[1], s[2], s[2], s[3], s[3]);
        return true;
    }
    /* One digit for each code point, two for one past U+FFFF, and "0" for one that is no hex digit; a leading `#` counts
       towards the length kept and is then dropped. */
    for (i = 0; i < n && len < LEGACY_COLOR_LENGTH; i++) {
        unsigned char c = (unsigned char)s[i];

        if ((c & 0xC0) == 0x80) continue;
        digits[len] = hex_value(s[i]) >= 0 || (s[i] == '#' && len == 0) ? s[i] : '0';
        len++;
        if (c >= 0xF0 && len < LEGACY_COLOR_LENGTH) digits[len++] = '0';
    }
    if (len > 0 && digits[0] == '#') memmove(digits, digits + 1, --len);
    while (len == 0 || len % 3 != 0) digits[len++] = '0';
    part = len / 3;
    lead = part > 8 ? part - 8 : 0;
    while (part - lead > 2 && digits[lead] == '0' && digits[part + lead] == '0' && digits[2 * part + lead] == '0') lead++;
    out[0] = '#';
    for (i = 0; i < 3; i++) {
        /* A component of one digit is that number. */
        out[1 + 2 * i] = part - lead > 1 ? digits[i * part + lead] : '0';
        out[2 + 2 * i] = digits[i * part + lead + (part - lead > 1)];
    }
    out[7] = '\0';
    return true;
}
