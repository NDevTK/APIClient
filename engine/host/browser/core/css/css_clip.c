/* css-masking-1 "Appendix A: The deprecated clip property". See css_clip.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_clip.h"
#include "core/css/css_math.h"
#include "core/css/css_shorthand.h"

/* One offset of `rect()` as a span of its value, `auto` or a `<length>`. */
typedef struct {
    const char *s;
    size_t n;
} ClipOffset;

typedef struct { char *s; size_t n, cap; } ClipBuf;

static void clip_put(ClipBuf *b, const char *s)
{
    size_t n = strlen(s);

    if (b->n + n + 1 > b->cap) {
        size_t cap = (b->n + n + 1) * 2;
        char *p = lexbor_realloc(b->s, cap);

        CHECK(p != NULL, "css-masking-1 Appendix A: OOM building a clip value");
        b->s = p;
        b->cap = cap;
    }
    memcpy(b->s + b->n, s, n + 1);
    b->n += n;
}

static void clip_take(ClipBuf *b, char *s)
{
    CHECK(s != NULL, "css-masking-1 Appendix A: OOM serializing a clip offset");
    clip_put(b, s);
    free(s);
}

static bool clip_is_auto(const char *s, size_t n) { return n == 4 && strncasecmp(s, "auto", 4) == 0; }

static const char *clip_trim(const char *s, size_t *n)
{
    while (*n > 0 && (*s == ' ' || *s == '\t' || *s == '\n' || *s == '\r' || *s == '\f')) { s++; (*n)--; }
    while (*n > 0 && (s[*n - 1] == ' ' || s[*n - 1] == '\t' || s[*n - 1] == '\n' || s[*n - 1] == '\r' ||
                      s[*n - 1] == '\f'))
        (*n)--;
    return s;
}

/* `rect( <top>, <right>, <bottom>, <left> )` over `value` into the four offsets' spans: the offsets are
   separated all by commas or all by whitespace, never a combination, and each is `auto` or a `<length>`. */
static bool clip_rect(const char *value, ClipOffset out[4])
{
    size_t n = strlen(value), i, start;
    const char *v = clip_trim(value, &n);
    const char *w[5];
    size_t wl[5];
    int depth = 0, k = 0, commas = 0;
    char *inner;

    if (n < 6 || strncasecmp(v, "rect(", 5) != 0 || v[n - 1] != ')') return false;
    /* The body between `rect(` and the `)` that closes it, which must be the value's last character. */
    for (i = 5; i < n - 1; i++) {
        if (v[i] == '(') depth++;
        else if (v[i] == ')' && --depth < 0) return false;
        else if (v[i] == ',' && depth == 0) commas++;
    }
    if (depth != 0) return false;
    if (commas == 0) {
        inner = lexbor_malloc(n - 5);
        CHECK(inner != NULL, "css-masking-1 Appendix A: OOM copying rect()'s arguments");
        memcpy(inner, v + 5, n - 6);
        inner[n - 6] = '\0';
        k = css_shorthand_components(inner, w, wl, 5);
        for (i = 0; k == 4 && i < 4; i++) {
            out[i].s = v + 5 + (size_t)(w[i] - inner);
            out[i].n = wl[i];
        }
        free(inner);
        if (k != 4) return false;
    } else {
        if (commas != 3) return false;
        for (i = start = 5, depth = 0; i <= n - 1; i++) {
            if (i < n - 1 && v[i] == '(') depth++;
            else if (i < n - 1 && v[i] == ')') depth--;
            else if (i == n - 1 || (v[i] == ',' && depth == 0)) {
                size_t len = i - start;
                const char *s = clip_trim(v + start, &len);
                const char *one[2];
                size_t onel[2];
                char *copy = lexbor_malloc(len + 1);

                CHECK(copy != NULL, "css-masking-1 Appendix A: OOM copying a rect() offset");
                memcpy(copy, s, len);
                copy[len] = '\0';
                /* An offset is one component value: `rect(1px, 2px 3px, 4px, 5px)` mixes the separators. */
                if (css_shorthand_components(copy, one, onel, 2) != 1) {
                    free(copy);
                    return false;
                }
                free(copy);
                out[k].s = s;
                out[k++].n = len;
                start = i + 1;
            }
        }
        DCHECKF(k == 4, "rect() with three top-level commas split into %d offsets", k);
    }
    for (i = 0; i < 4; i++) {
        size_t num;

        if (!clip_is_auto(out[i].s, out[i].n) && !css_shorthand_length(out[i].s, out[i].n, false, &num))
            return false;
    }
    return true;
}

/* An offset's specified serialization: `auto`, a math function simplified, a unitless zero as `0px`, a literal
   as its number and lowercased unit. */
static void clip_put_specified(ClipBuf *b, ClipOffset o)
{
    size_t k, u;
    double v;
    char unit[16];
    bool ok;

    if (clip_is_auto(o.s, o.n)) {
        clip_put(b, "auto");
        return;
    }
    ok = css_shorthand_length(o.s, o.n, false, &k);
    DCHECK(ok, "a clip offset the grammar admitted is no <length> when serialized");
    if (k == 0) {
        clip_take(b, css_math_specified_serialize(o.s, o.n, LXB_CSS_MATH_PRODUCTION_LENGTH,
                                                  LXB_CSS_NUMBER_FORM_CSSOM));
        return;
    }
    ok = css_shorthand_number(o.s, k, &v);
    DCHECK(ok, "a clip offset's number the grammar admitted does not parse");
    if (k == o.n) {
        clip_put(b, "0px");
        return;
    }
    DCHECK(o.n - k < sizeof unit, "a CSS length unit is longer than every unit css-values-4 §6 names");
    for (u = 0; u < o.n - k && u < sizeof unit - 1; u++)
        unit[u] = (char)((o.s[k + u] >= 'A' && o.s[k + u] <= 'Z') ? o.s[k + u] - 'A' + 'a' : o.s[k + u]);
    unit[u] = '\0';
    clip_take(b, css_length_serialize_number_in(v, unit, LXB_CSS_NUMBER_FORM_CSSOM));
}

char *css_clip_specified(const char *value)
{
    ClipBuf b = { 0 };
    ClipOffset o[4];
    size_t n;
    const char *v;
    int i;

    DCHECK(value != NULL, "a clip value was parsed with no text");
    n = strlen(value);
    v = clip_trim(value, &n);
    if (clip_is_auto(v, n)) {
        clip_put(&b, "auto");
        return b.s;
    }
    if (!clip_rect(value, o)) return NULL;
    clip_put(&b, "rect(");
    for (i = 0; i < 4; i++) {
        if (i > 0) clip_put(&b, ", ");
        clip_put_specified(&b, o[i]);
    }
    clip_put(&b, ")");
    return b.s;
}

/* The four offsets of a value the grammar admitted, each absolute; `is_auto[i]` for an `auto` one. */
static void clip_offsets(JSContext *realm, const CssFontMetrics *font, const char *value, CssPx px[4],
                         bool is_auto[4])
{
    ClipOffset o[4];
    bool ok = clip_rect(value, o);
    int i;

    DCHECKF(ok, "`%s` was computed as a clip rect() the specified-value grammar did not produce", value);
    for (i = 0; i < 4 && ok; i++) {
        CssLength len;
        char *copy;

        is_auto[i] = clip_is_auto(o[i].s, o[i].n);
        px[i] = css_px(0.0);
        if (is_auto[i]) continue;
        copy = lexbor_malloc(o[i].n + 1);
        CHECK(copy != NULL, "css-masking-1 Appendix A: OOM copying a clip offset");
        memcpy(copy, o[i].s, o[i].n);
        copy[o[i].n] = '\0';
        ok = css_length_parse(realm, font, copy, CSS_KEYWORDS_NONE, &len);
        free(copy);
        DCHECKF(ok && len.kind == CSS_LENGTH_ABSOLUTE,
                "clip offset %d of `%s`, which the grammar admitted, is not an absolute length once computed", i,
                value);
        px[i] = len.px;
    }
}

char *css_clip_computed(JSContext *realm, const CssFontMetrics *font, const char *specified)
{
    ClipBuf b = { 0 };
    CssPx px[4];
    bool is_auto[4];
    int i;

    DCHECK(specified != NULL, "a clip value was computed from no specified value");
    if (strcasecmp(specified, "auto") == 0) {
        clip_put(&b, "auto");
        return b.s;
    }
    clip_offsets(realm, font, specified, px, is_auto);
    clip_put(&b, "rect(");
    for (i = 0; i < 4; i++) {
        if (i > 0) clip_put(&b, ", ");
        if (is_auto[i]) clip_put(&b, "auto");
        else clip_take(&b, css_length_serialize_px(px[i].px));
    }
    clip_put(&b, ")");
    return b.s;
}

bool css_clip_region(JSContext *realm, const CssFontMetrics *font, const char *value, const CssPx box[4],
                     CssPx out[4])
{
    CssPx px[4], top, right, bottom, left;
    bool is_auto[4];

    DCHECK(value != NULL && box != NULL && out != NULL, "a clipping region was asked with an operand missing");
    if (strcasecmp(value, "auto") == 0) return false;
    clip_offsets(realm, font, value, px, is_auto);
    /* "auto means the same as 0 for <top> and <left>, the same as the used value of the height plus the sum of
       vertical padding and border widths for <bottom>, and the same as the used value of the width plus the sum
       of the horizontal padding and border widths for <right>". */
    top = is_auto[0] ? css_px(0.0) : px[0];
    right = is_auto[1] ? box[2] : px[1];
    bottom = is_auto[2] ? box[3] : px[2];
    left = is_auto[3] ? css_px(0.0) : px[3];
    out[0] = css_px_add(box[0], left);
    out[1] = css_px_add(box[1], top);
    out[2] = css_px_max(css_px_sub(right, left), css_px(0.0));
    out[3] = css_px_max(css_px_sub(bottom, top), css_px(0.0));
    return true;
}
