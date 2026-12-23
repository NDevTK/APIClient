/* css-backgrounds-3 §6.1's and css-text-decor-4 §4's `<shadow>#`. See css_shadow.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_math.h"
#include "core/css/css_shadow.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_value_parse.h"

/* A shadow's most component values: a colour, four lengths and `inset`. */
#define SHADOW_PARTS 6

/* One `<shadow>` as spans of its text: the colour (NULL when omitted), the lengths in order, and `inset`. */
typedef struct {
    const char *color;
    size_t color_n;
    const char *len[4];
    size_t len_n[4];
    int lengths;
    bool inset;
} ShadowItem;

typedef struct { char *s; size_t n, cap; } ShadowBuf;

static void sh_put(ShadowBuf *b, const char *s, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        size_t cap = (b->n + n + 1) * 2;
        char *p = lexbor_realloc(b->s, cap);

        CHECK(p != NULL, "css-backgrounds-3 §6.1: OOM building a shadow value");
        b->s = p;
        b->cap = cap;
    }
    memcpy(b->s + b->n, s, n);
    b->n += n;
    b->s[b->n] = '\0';
}

static void sh_puts(ShadowBuf *b, const char *s) { sh_put(b, s, strlen(s)); }

static void sh_take(ShadowBuf *b, char *s)
{
    CHECK(s != NULL, "css-backgrounds-3 §6.1: OOM serializing a shadow component");
    sh_puts(b, s);
    free(s);
}

/* The end of the comma-separated item starting at `p`: the first top-level `,` or the terminating NUL. A comma
   inside a function's parentheses or a string belongs to the component that holds it. */
static const char *sh_item_end(const char *p)
{
    int depth = 0;
    char quote = 0;

    for (; *p != '\0'; p++) {
        if (*p == '\\' && p[1] != '\0') p++;
        else if (quote) { if (*p == quote) quote = 0; }
        else if (*p == '"' || *p == '\'') quote = *p;
        else if (*p == '(') depth++;
        else if (*p == ')') depth--;
        else if (*p == ',' && depth == 0) break;
    }
    return p;
}

static bool sh_is_color(const char *w, size_t n)
{
    CssValueParse vp;
    bool ok;

    css_value_parse_begin(&vp);
    ok = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, w, n) != NULL;
    css_value_parse_end(&vp);
    return ok;
}

/* One `<shadow>` of `kind` over the NUL-terminated `item`, into `out` as spans of it. The three groups of the
   `&&` may come in any order, and the lengths are one contiguous run. */
static bool sh_item(const char *item, CssShadowKind kind, ShadowItem *out)
{
    const char *w[SHADOW_PARTS];
    size_t wl[SHADOW_PARTS], k;
    int n = css_shorthand_components(item, w, wl, SHADOW_PARTS), i;
    bool run_ended = false;

    memset(out, 0, sizeof *out);
    if (n < 2) return false;
    for (i = 0; i < n; i++) {
        if (wl[i] == 5 && strncasecmp(w[i], "inset", 5) == 0) {
            if (kind != CSS_SHADOW_BOX || out->inset) return false;
            out->inset = true;
        } else if (css_shorthand_length(w[i], wl[i], false, &k)) {
            if (run_ended || out->lengths == (kind == CSS_SHADOW_BOX ? 4 : 3)) return false;
            /* The blur radius is `<length [0,∞]>`; a math function's is clamped when computed. */
            if (out->lengths == 2 && k > 0 && w[i][0] == '-') return false;
            out->len[out->lengths] = w[i];
            out->len_n[out->lengths++] = wl[i];
            continue;
        } else if (out->color == NULL && sh_is_color(w[i], wl[i])) {
            out->color = w[i];
            out->color_n = wl[i];
        } else {
            return false;
        }
        if (out->lengths > 0) run_ended = true;
    }
    return out->lengths >= 2;
}

static char *sh_dupn(const char *s, size_t n)
{
    char *p = lexbor_malloc(n + 1);

    CHECK(p != NULL, "css-backgrounds-3 §6.1: OOM copying a shadow item");
    memcpy(p, s, n);
    p[n] = '\0';
    return p;
}

/* Calls `each` on every item of the `<shadow>#` list `value`, appending to `b` with ", " between items; false
   when an item is outside the grammar.
   Named residual: the walk runs to completion over one declaration's value, as core/css/css_cursor.c's does and
   for the same reason; the next diff is the one named there, and its absence shows the same way. */
typedef void (*ShadowEach)(const ShadowItem *it, ShadowBuf *b, void *ctx);

static bool sh_list(const char *value, CssShadowKind kind, ShadowEach each, void *ctx, ShadowBuf *b)
{
    const char *p = value, *e;
    ShadowItem it;
    char *item;
    bool ok;

    for (;;) {
        e = sh_item_end(p);
        item = sh_dupn(p, (size_t)(e - p));
        ok = sh_item(item, kind, &it);
        if (ok) {
            if (p != value) sh_puts(b, ", ");
            each(&it, b, ctx);
        }
        free(item);
        if (!ok) return false;
        if (*e == '\0') return true;
        p = e + 1;
    }
}

/* A length's specified serialization: a math function simplified, a unitless zero as `0px`, a literal as its
   number and lowercased unit. */
static void sh_put_specified_length(ShadowBuf *b, const char *w, size_t n)
{
    size_t k, u;
    double v;
    char unit[16];
    bool ok = css_shorthand_length(w, n, false, &k);

    DCHECK(ok, "a shadow length the grammar admitted is no <length> when serialized");
    if (k == 0) {
        sh_take(b, css_math_specified_serialize(w, n, LXB_CSS_MATH_PRODUCTION_LENGTH, LXB_CSS_NUMBER_FORM_CSSOM));
        return;
    }
    ok = css_shorthand_number(w, k, &v);
    DCHECK(ok, "a shadow length's number the grammar admitted does not parse");
    if (k == n) {
        sh_puts(b, "0px");
        return;
    }
    DCHECK(n - k < sizeof unit, "a CSS length unit is longer than every unit css-values-4 §6 names");
    for (u = 0; u < n - k && u < sizeof unit - 1; u++)
        unit[u] = (char)((w[k + u] >= 'A' && w[k + u] <= 'Z') ? w[k + u] - 'A' + 'a' : w[k + u]);
    unit[u] = '\0';
    sh_take(b, css_length_serialize_number_in(v, unit, LXB_CSS_NUMBER_FORM_CSSOM));
}

static void sh_each_specified(const ShadowItem *it, ShadowBuf *b, void *ctx)
{
    int i;

    (void)ctx;
    if (it->color != NULL) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, it->color, it->color_n);
        DCHECK(d != NULL, "a shadow colour the grammar admitted does not parse as a <color>");
        if (d != NULL)
            sh_take(b, css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_COLOR, LXB_CSS_NUMBER_FORM_CSSOM));
        css_value_parse_end(&vp);
        sh_puts(b, " ");
    }
    for (i = 0; i < it->lengths; i++) {
        if (i > 0) sh_puts(b, " ");
        sh_put_specified_length(b, it->len[i], it->len_n[i]);
    }
    if (it->inset) sh_puts(b, " inset");
}

char *css_shadow_specified(const char *value, CssShadowKind kind)
{
    ShadowBuf b = { 0 };
    const char *w[2];
    size_t wl[2];

    DCHECK(value != NULL, "a shadow value was parsed with no text");
    if (css_shorthand_components(value, w, wl, 2) == 1 && wl[0] == 4 && strncasecmp(w[0], "none", 4) == 0) {
        sh_puts(&b, "none");
        return b.s;
    }
    if (!sh_list(value, kind, sh_each_specified, NULL, &b)) {
        free(b.s);
        return NULL;
    }
    return b.s;
}

typedef struct {
    JSContext *realm;
    const CssFontMetrics *font;
    CssColorScheme scheme;
    CssShadowKind kind;
} ShadowComputeCtx;

static void sh_put_computed_length(ShadowBuf *b, const ShadowComputeCtx *c, const char *w, size_t n,
                                   bool non_negative)
{
    char *copy = sh_dupn(w, n);
    CssLength len;
    bool ok = css_length_parse(c->realm, c->font, copy, CSS_KEYWORDS_NONE, &len);

    free(copy);
    DCHECK(ok && len.kind == CSS_LENGTH_ABSOLUTE,
           "a shadow length the specified-value grammar admitted is not an absolute length once computed");
    sh_take(b, css_length_serialize_px(non_negative && len.px.px < 0.0 ? 0.0 : len.px.px));
}

static bool sh_holds_currentcolor(const char *s)
{
    for (; *s != '\0'; s++)
        if (strncasecmp(s, "currentcolor", 12) == 0) return true;
    return false;
}

static void sh_each_computed(const ShadowItem *it, ShadowBuf *b, void *ctx)
{
    const ShadowComputeCtx *c = ctx;
    int i, all = c->kind == CSS_SHADOW_BOX ? 4 : 3;

    if (it->color == NULL || css_color_is_currentcolor(it->color, it->color_n)) {
        sh_puts(b, "currentcolor");
    } else {
        char text[CSS_COLOR_FUNCTION_MAX], *copy = sh_dupn(it->color, it->color_n);
        CssColor color;
        bool ok;

        if (sh_holds_currentcolor(copy))
            DFAILF("a shadow colour `%s` holds `currentcolor` inside a function, whose computed value css-color-4 "
                   "§15.5 \"Resolving other colors\" keeps unresolved (\"The currentcolor keyword computes to itself\"). Build the computed form of "
                   "a colour function over currentcolor in core/css/css_color.h and keep it here", copy);
        free(copy);
        ok = css_color_parse_in(it->color, it->color_n, NULL, c->scheme, &color);

        DCHECK(ok, "a shadow colour the grammar admitted does not compute");
        css_color_serialize_computed(&color, text);
        sh_puts(b, text);
    }
    for (i = 0; i < all; i++) {
        sh_puts(b, " ");
        if (i < it->lengths) sh_put_computed_length(b, c, it->len[i], it->len_n[i], i == 2);
        else sh_puts(b, "0px");
    }
    if (it->inset) sh_puts(b, " inset");
}

char *css_shadow_computed(JSContext *realm, const CssFontMetrics *font, CssColorScheme scheme,
                          const char *specified, CssShadowKind kind)
{
    ShadowComputeCtx c = { realm, font, scheme, kind };
    ShadowBuf b = { 0 };
    bool ok;

    DCHECK(specified != NULL, "a shadow's computed value was asked of no specified value");
    if (css_shadow_is_none(specified)) {
        sh_puts(&b, "none");
        return b.s;
    }
    ok = sh_list(specified, kind, sh_each_computed, &c, &b);
    DCHECKF(ok, "the shadow value `%s` did not come from css_shadow_specified: the grammar refuses it", specified);
    return b.s;
}

char *css_shadow_resolved(const char *computed, const CssColor *current)
{
    static const char KEYWORD[] = "currentcolor";
    char text[CSS_COLOR_FUNCTION_MAX];
    ShadowBuf b = { 0 };
    const char *p = computed, *at;
    CssColor c;

    DCHECK(computed != NULL && current != NULL, "a shadow's resolved value was asked with no computed value or "
                                                "no used colour");
    c = *current;
    css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
    css_color_serialize_computed(&c, text);
    /* A computed shadow holds `currentcolor` only as an item's first word, never inside a colour function. */
    while ((at = strstr(p, KEYWORD)) != NULL) {
        sh_put(&b, p, (size_t)(at - p));
        sh_puts(&b, text);
        p = at + sizeof KEYWORD - 1;
    }
    sh_puts(&b, p);
    return b.s;
}

bool css_shadow_is_none(const char *computed)
{
    DCHECK(computed != NULL, "whether a shadow is `none` was asked of no value");
    return strcasecmp(computed, "none") == 0;
}

typedef struct {
    const CssColor *current;
    CssShadow *v;
    size_t n, cap;
} ShadowUsedCtx;

static void sh_each_used(const ShadowItem *it, ShadowBuf *b, void *ctx)
{
    ShadowUsedCtx *c = ctx;
    CssShadow s = { .inset = it->inset };
    double len[4] = { 0 };
    size_t k;

    (void)b;
    DCHECK(it->color != NULL, "a computed shadow names no colour; css_shadow_computed writes one for each");
    if (css_color_is_currentcolor(it->color, it->color_n)) {
        s.color = *c->current;
    } else {
        bool ok = css_color_parse_in(it->color, it->color_n, NULL, CSS_COLOR_SCHEME_LIGHT, &s.color);

        DCHECK(ok, "a computed shadow's colour does not parse");
    }
    css_color_convert(&s.color, CSS_COLOR_SPACE_SRGB);
    for (int i = 0; i < it->lengths; i++) {
        bool ok = css_shorthand_length(it->len[i], it->len_n[i], false, &k) && k > 0 &&
                  css_shorthand_number(it->len[i], k, &len[i]);

        DCHECK(ok && it->len_n[i] == k + 2 && !memcmp(it->len[i] + k, "px", 2),
               "a computed shadow's length is not a number of pixels; css_shadow_computed writes one");
    }
    s.x = len[0];
    s.y = len[1];
    s.blur = len[2];
    s.spread = len[3];
    if (c->n == c->cap) {
        c->cap = c->cap ? c->cap * 2 : 4;
        c->v = realloc(c->v, c->cap * sizeof *c->v);
        CHECK(c->v != NULL, "css-backgrounds-3 §6.1: OOM reading a computed shadow list");
    }
    c->v[c->n++] = s;
}

size_t css_shadow_used(const char *computed, CssShadowKind kind, const CssColor *current, CssShadow **out)
{
    ShadowUsedCtx c = { current, NULL, 0, 0 };
    ShadowBuf b = { 0 };
    bool ok;

    DCHECK(computed != NULL && current != NULL && out != NULL, "a shadow's used values were asked with an operand missing");
    *out = NULL;
    if (css_shadow_is_none(computed)) return 0;
    ok = sh_list(computed, kind, sh_each_used, &c, &b);
    DCHECKF(ok, "the shadow value `%s` is not one css_shadow_computed wrote: the grammar refuses it", computed);
    free(b.s);
    *out = c.v;
    return c.n;
}
