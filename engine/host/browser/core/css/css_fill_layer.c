/* The layer grammar `background` and `mask` share. See css_fill_layer.h. */
#include <ctype.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/css_fill_layer.h"
#include "core/css/css_image.h"
#include "core/css/css_serialize.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_position_value.h"
#include "solver/reclaim.h"

char *css_fill_layer_strdup(const char *s)
{
    char *out = reclaim_strdup(s);

    CHECK(out != NULL, "cssom: OOM copying a term of a layer");
    return out;
}

char *css_fill_layer_dupn(const char *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);

    CHECK(out != NULL, "cssom: OOM copying a term of a layer");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

/* A CSS keyword comparison over a span, and the canonical lower-case spelling CSSOM serializes back out. */
static bool word_is(const char *w, size_t n, const char *kw)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (kw[i] == '\0' || (char)tolower((unsigned char)w[i]) != kw[i]) return false;
    return kw[n] == '\0';
}

const char *css_fill_layer_keyword(const char *const *set, unsigned n, const char *w, size_t len)
{
    unsigned i;

    for (i = 0; i < n; i++)
        if (word_is(w, len, set[i])) return set[i];
    return NULL;
}

bool css_fill_layer_next_group(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len)
{
    size_t i, start;
    int depth = 0;
    char quote = 0;

    if (*pos > len) return false;
    i = start = *pos;
    while (i < len) {
        char c = text[i];

        if (quote) {
            if (c == '\\' && i + 1 < len) i++;
            else if (c == quote) quote = 0;
        } else if (c == '"' || c == '\'') {
            quote = c;
        } else if (c == '(') {
            depth++;
        } else if (c == ')') {
            if (depth > 0) depth--;
        } else if (c == ',' && depth == 0) {
            break;
        }
        i++;
    }
    *out = text + start;
    *out_len = i - start;
    *pos = i + 1;
    return true;
}

int css_fill_layer_words(const char *v, size_t n, const char **w, size_t *wl, int max)
{
    int cnt = 0;
    size_t i = 0;

    while (i < n) {
        size_t s;
        int depth = 0;
        char quote = 0;

        while (i < n && isspace((unsigned char)v[i])) i++;
        if (i >= n) break;
        if (v[i] == '/') {
            if (cnt == max) return -1;
            w[cnt] = v + i;
            wl[cnt] = 1;
            cnt++;
            i++;
            continue;
        }
        s = i;
        while (i < n) {
            char c = v[i];

            if (quote) {
                if (c == '\\' && i + 1 < n) i++;
                else if (c == quote) quote = 0;
            } else if (c == '"' || c == '\'') {
                quote = c;
            } else if (c == '(') {
                depth++;
            } else if (c == ')') {
                if (depth > 0) depth--;
            } else if (depth == 0 && (isspace((unsigned char)c) || c == '/')) {
                break;
            }
            i++;
        }
        if (cnt == max) return -1;
        w[cnt] = v + s;
        wl[cnt] = i - s;
        cnt++;
    }
    return cnt;
}

char *css_fill_layer_group_at(const char *text, unsigned k, unsigned *count)
{
    size_t len = strlen(text), pos;
    const char *g;
    size_t gl;
    unsigned i = 0;
    char *out = NULL;

    for (pos = 0; css_fill_layer_next_group(text, len, &pos, &g, &gl);) {
        if (i == k) {
            while (gl > 0 && isspace((unsigned char)g[0])) { g++; gl--; }
            while (gl > 0 && isspace((unsigned char)g[gl - 1])) gl--;
            out = css_fill_layer_dupn(g, gl);
        }
        i++;
    }
    if (count) *count = i;
    return out;
}

void css_fill_layer_buf_init(CssFillLayerBuf *b)
{
    b->cap = 64;
    b->n = 0;
    b->s = lexbor_malloc(b->cap);
    CHECK(b->s != NULL, "cssom: OOM building a list of layers");
    b->s[0] = '\0';
}

void css_fill_layer_buf_add(CssFillLayerBuf *b, const char *p, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        char *grown;

        while (b->n + n + 1 > b->cap) b->cap *= 2;
        grown = lexbor_realloc(b->s, b->cap);
        CHECK(grown != NULL, "cssom: OOM growing a list of layers");
        b->s = grown;
    }
    memcpy(b->s + b->n, p, n);
    b->n += n;
    b->s[b->n] = '\0';
}

void css_fill_layer_buf_addz(CssFillLayerBuf *b, const char *p) { css_fill_layer_buf_add(b, p, strlen(p)); }

/* css-backgrounds-3 §2.4 "Tiling Images: the background-repeat property": `<repeat-style> = repeat-x | repeat-y |
   [repeat | space | round | no-repeat]{1,2}`. */
static const char *const REPEAT_SINGLE[] = { "repeat-x", "repeat-y" };
static const char *const REPEAT_AXIS[] = { "repeat", "space", "round", "no-repeat" };
static const char *const SIZE_WHOLE[] = { "cover", "contain" };

unsigned css_fill_layer_match_repeat(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    const char *kw;

    if (n == 0) return 0;
    kw = css_fill_layer_keyword(REPEAT_SINGLE, (unsigned)COUNTOF(REPEAT_SINGLE), w[0], wl[0]);
    if (kw) { *out = css_fill_layer_strdup(kw); return 1; }
    kw = css_fill_layer_keyword(REPEAT_AXIS, (unsigned)COUNTOF(REPEAT_AXIS), w[0], wl[0]);
    if (!kw) return 0;
    if (n >= 2) {
        const char *second = css_fill_layer_keyword(REPEAT_AXIS, (unsigned)COUNTOF(REPEAT_AXIS), w[1], wl[1]);

        /* css-backgrounds-3 §2.4: `repeat no-repeat` is `repeat-x` and an equal pair is its one word, and are written so. */
        if (second) {
            CssFillLayerBuf b;

            if (second == kw) { *out = css_fill_layer_strdup(kw); return 2; }
            if (kw == REPEAT_AXIS[0] && second == REPEAT_AXIS[3]) { *out = css_fill_layer_strdup("repeat-x"); return 2; }
            if (kw == REPEAT_AXIS[3] && second == REPEAT_AXIS[0]) { *out = css_fill_layer_strdup("repeat-y"); return 2; }

            css_fill_layer_buf_init(&b);
            css_fill_layer_buf_addz(&b, kw);
            css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, second);
            *out = b.s;
            return 2;
        }
    }
    *out = css_fill_layer_strdup(kw);
    return 1;
}

/* css-backgrounds-3 §2.6's `<bg-position>`: the longest run of words that is one, as css-values-4 §8.3.1 "Parsing <position>"
   consumes as many as possible. */
unsigned css_fill_layer_match_position(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    unsigned k;

    for (k = n < 4 ? n : 4; k >= 1; k--) {
        *out = css_position_specified(w[0], (size_t)(w[k - 1] + wl[k - 1] - w[0]), true);
        if (*out != NULL) return k;
    }
    return 0;
}

/* One component of `<bg-size>`'s `[ <length-percentage [0,∞]> | auto ]{1,2}` arm. css-values-4 §5.1 "Range
   Restrictions and Range Definition Notation" makes a negative LITERAL a dropped declaration while §9.1
   "Numeric Functions" says a math function "never cause[s] a declaration to become invalid" and is clamped at
   used-value time instead, so the sign is read off the literal and a `calc()` is admitted. */
static bool size_component(const char *w, size_t n)
{
    char *probe;
    bool ok;

    if (word_is(w, n, "auto")) return true;
    if (n > 0 && w[0] == '-' && !css_math_is_lone_function(w, n)) return false;
    probe = css_fill_layer_dupn(w, n);
    ok = css_length_is_length_percentage(probe);
    free(probe);
    return ok;
}

/* css-backgrounds-3 §2.9 "Sizing Images: the background-size property": `<bg-size> = [ <length-percentage [0,∞]> | auto ]{1,2} |
   cover | contain`. Two values, but `auto` for two of them. */
unsigned css_fill_layer_match_size(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    const char *kw;
    bool two;
    CssFillLayerBuf b;

    if (n == 0) return 0;
    kw = css_fill_layer_keyword(SIZE_WHOLE, (unsigned)COUNTOF(SIZE_WHOLE), w[0], wl[0]);
    if (kw) { *out = css_fill_layer_strdup(kw); return 1; }
    if (!size_component(w[0], wl[0])) return 0;
    two = n >= 2 && size_component(w[1], wl[1]);
    if (word_is(w[0], wl[0], "auto") && (!two || word_is(w[1], wl[1], "auto"))) {
        *out = css_fill_layer_strdup("auto");
        return two ? 2 : 1;
    }
    css_fill_layer_buf_init(&b);
    css_fill_layer_buf_add(&b, w[0], wl[0]);
    css_fill_layer_buf_addz(&b, " ");
    if (two) css_fill_layer_buf_add(&b, w[1], wl[1]);
    else css_fill_layer_buf_addz(&b, "auto");
    *out = b.s;
    return two ? 2 : 1;
}

/* `<image> | none`, a url in its serialized form (CSSOM §2.1's serialize a URL), any other image as written. */
unsigned css_fill_layer_match_image(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    char *url;

    if (n == 0) return 0;
    if (word_is(w[0], wl[0], "none")) { *out = css_fill_layer_strdup("none"); return 1; }
    if (!css_image_is_image(w[0], wl[0])) return 0;
    url = css_image_kind(w[0], wl[0]) == CSS_IMAGE_URL ? css_image_url(w[0], wl[0]) : NULL;
    *out = url != NULL ? css_serialize_url(url, strlen(url)) : css_fill_layer_dupn(w[0], wl[0]);
    free(url);
    return 1;
}
