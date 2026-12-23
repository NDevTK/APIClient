/* See css_font_settings.h. */
#include "core/css/css_font_settings.h"

#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_math.h"
#include "core/css/css_shorthand.h"
#include "core/json_buf.h"

/* The bounds of the grammar's integers (css-values-4 §5.2 "Integers": Chrome's are 32 bits wide). */
#define FS_INTEGER_MAX 2147483647.0

bool css_font_settings_property(const char *name, bool *variation)
{
    *variation = strcmp(name, "font-variation-settings") == 0;
    return *variation || strcmp(name, "font-feature-settings") == 0;
}

static bool fs_space(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f'; }

static int fs_hex(char c)
{
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
}

/* The tag of the string at `*p`, its escapes read (CSS Syntax §4.3.7 "Consume an escaped code point"), and `*p` past it. */
static bool fs_tag(const char **p, char tag[4])
{
    const char *s = *p;
    const char quote = *s;
    unsigned cp;
    int n = 0;

    if (quote != '"' && quote != '\'') return false;
    for (s++; *s != '\0' && *s != quote; n++) {
        if (*s == '\\' && fs_hex(s[1]) >= 0) {
            int digits = 0;

            for (cp = 0, s++; digits < 6 && fs_hex(*s) >= 0; digits++, s++) cp = cp * 16 + (unsigned)fs_hex(*s);
            if (fs_space(*s)) s++;
        } else {
            if (*s == '\\') s++;
            cp = (unsigned char)*s++;
        }
        if (n == 4 || cp < 0x20 || cp > 0x7E) return false;
        tag[n] = (char)cp;
    }
    *p = s + 1;
    return *s == quote && n == 4;
}

/* The end of the item `p` is in: its comma outside parentheses, or the end of the value. */
static const char *fs_item_end(const char *p)
{
    for (int depth = 0; *p != '\0' && !(*p == ',' && depth == 0); p++) depth += (*p == '(') - (*p == ')');
    return p;
}

static void fs_put_tag(JsonBuf *b, const char tag[4])
{
    json_buf_raw(b, "\"");
    for (int i = 0; i < 4; i++) {
        if (tag[i] == '"' || tag[i] == '\\') json_buf_raw(b, "\\");
        json_buf_raw_n(b, &tag[i], 1);
    }
    json_buf_raw(b, "\"");
}

static void fs_put_number(JsonBuf *b, double v, bool variation)
{
    char *text;

    if (!variation && v == 1.0) return;
    text = css_length_serialize_number(v, "");
    json_buf_raw(b, " ");
    json_buf_raw(b, text);
    free(text);
}

/* The value after a tag, `w[0, n)`, as it is specified. */
static bool fs_put_specified(JsonBuf *b, const char *w, size_t n, bool variation)
{
    double v;
    char *math;

    if (n == 0 || (n == 2 && !variation && strncasecmp(w, "on", 2) == 0)) return !variation;
    if (n == 3 && !variation && strncasecmp(w, "off", 3) == 0) v = 0.0;
    else if (!css_shorthand_number(w, n, &v)) {
        math = css_math_specified_serialize(w, n, LXB_CSS_MATH_PRODUCTION_NUMBER, LXB_CSS_NUMBER_FORM_CSSOM);
        if (math == NULL) return false;
        json_buf_raw(b, " ");
        json_buf_raw(b, math);
        free(math);
        return true;
    } else if (!variation && memchr(w, '.', n) != NULL) return false;
    fs_put_number(b, v, variation);
    return true;
}

char *css_font_settings_specified(const char *value, bool variation)
{
    JsonBuf b = { 0 };
    const char *p = value, *w, *next;
    size_t n;

    while (fs_space(*p)) p++;
    n = strlen(p);
    while (n > 0 && fs_space(p[n - 1])) n--;
    if (n == 6 && strncasecmp(p, "normal", 6) == 0) {
        json_buf_raw(&b, "normal");
        return json_buf_take(&b);
    }
    for (bool first = true;; first = false) {
        char tag[4];

        if (!first) json_buf_raw(&b, ", ");
        while (fs_space(*p)) p++;
        if (!fs_tag(&p, tag)) break;
        fs_put_tag(&b, tag);
        while (fs_space(*p)) p++;
        w = p;
        next = p = fs_item_end(p);
        while (next > w && fs_space(next[-1])) next--;
        if (!fs_put_specified(&b, w, (size_t)(next - w), variation)) break;
        if (*p == '\0') return json_buf_take(&b);
        p++;
    }
    free(json_buf_take(&b));
    return NULL;
}

typedef struct { char tag[4]; double value; size_t at; } FsSetting;

static int fs_by_tag(const void *a, const void *b)
{
    const FsSetting *p = a, *q = b;
    int tag = memcmp(p->tag, q->tag, 4);

    return tag != 0 ? tag : (p->at > q->at) - (p->at < q->at);
}

char *css_font_settings_computed(JSContext *realm, const CssFontMetrics *font, const char *specified, bool variation)
{
    JsonBuf b = { 0 };
    const char *p = specified;
    FsSetting *v = NULL, s;
    size_t n = 0, cap = 0, k;

    if (strcmp(specified, "normal") == 0) {
        json_buf_raw(&b, "normal");
        return json_buf_take(&b);
    }
    while (fs_tag(&p, s.tag)) {
        const char *w = p + (*p == ' ');
        size_t len;

        p = fs_item_end(p);
        len = (size_t)(p - w);
        s.value = 1.0;
        if (p > w && !css_shorthand_number(w, len, &s.value)) {
            char *math = strndup(w, len);
            bool ok = math != NULL && css_length_math_number(realm, font, math, &s.value);

            DCHECKF(ok, "`%s` holds a number that no longer computes", specified);
            if (!ok) s.value = 0.0;
            free(math);
            if (!variation) s.value = (double)(long long)(s.value + (s.value < 0 ? -0.5 : 0.5));
        }
        if (!variation) s.value = s.value > FS_INTEGER_MAX ? FS_INTEGER_MAX : s.value < -FS_INTEGER_MAX ? -FS_INTEGER_MAX : s.value;
        if (n == cap) {
            FsSetting *grown = lexbor_realloc(v, (cap = cap ? 2 * cap : 8) * sizeof *grown);

            CHECK(grown != NULL, "out of memory computing a font's settings");
            v = grown;
        }
        s.at = n;
        v[n++] = s;
        if (*p == '\0') break;
        p += 2;
    }
    qsort(v, n, sizeof *v, fs_by_tag);
    for (k = 0; k < n; k++) {
        if (k + 1 < n && memcmp(v[k].tag, v[k + 1].tag, 4) == 0) continue;   /* the last of a tag's settings counts */
        if (b.n != 0) json_buf_raw(&b, ", ");
        fs_put_tag(&b, v[k].tag);
        fs_put_number(&b, v[k].value, variation);
    }
    lexbor_free(v);
    return json_buf_take(&b);
}

bool css_font_settings_next(const char *computed, size_t *at, uint32_t *tag, double *value)
{
    const char *p = computed + *at;
    char t[4];

    if (!fs_tag(&p, t)) return false;
    *tag = (uint32_t)(unsigned char)t[0] << 24 | (uint32_t)(unsigned char)t[1] << 16 | (uint32_t)(unsigned char)t[2] << 8 |
           (uint32_t)(unsigned char)t[3];
    *value = *p == ' ' ? strtod(p, NULL) : 1.0;
    while (*p != '\0' && *p != ',') p++;
    *at = (size_t)(p - computed) + (*p == ',' ? 2 : 0);
    return true;
}
