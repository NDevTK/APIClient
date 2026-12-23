/* css-ui-4 §5.1.1's `cursor` grammar and computed value. See css_cursor.h. */
#include <limits.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <lexbor/css/syntax/token.h>
#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_cursor.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_serialize.h"

/* §5.1.1.1 "Predefined Cursors"' `<cursor-predefined>`, then Chrome 155's four prefixed keywords, each beside
   the keyword it computes to. */
static const struct {
    const char *name;
    const char *computed;
} CURSOR_PREDEFINED[] = {
    { "auto", NULL }, { "default", NULL }, { "none", NULL }, { "context-menu", NULL }, { "help", NULL },
    { "pointer", NULL }, { "progress", NULL }, { "wait", NULL }, { "cell", NULL }, { "crosshair", NULL },
    { "text", NULL }, { "vertical-text", NULL }, { "alias", NULL }, { "copy", NULL }, { "move", NULL },
    { "no-drop", NULL }, { "not-allowed", NULL }, { "grab", NULL }, { "grabbing", NULL },
    { "e-resize", NULL }, { "n-resize", NULL }, { "ne-resize", NULL }, { "nw-resize", NULL },
    { "s-resize", NULL }, { "se-resize", NULL }, { "sw-resize", NULL }, { "w-resize", NULL },
    { "ew-resize", NULL }, { "ns-resize", NULL }, { "nesw-resize", NULL }, { "nwse-resize", NULL },
    { "col-resize", NULL }, { "row-resize", NULL }, { "all-scroll", NULL }, { "zoom-in", NULL },
    { "zoom-out", NULL },
    { "-webkit-grab", "grab" }, { "-webkit-grabbing", "grabbing" }, { "-webkit-zoom-in", "zoom-in" },
    { "-webkit-zoom-out", "zoom-out" },
};

typedef struct {
    lxb_css_syntax_tokenizer_t *tkz;
    const char *base;
    size_t len;
} CursorWalk;

typedef struct { char *s; size_t n, cap; } CursorBuf;

static void cur_put(CursorBuf *b, const char *s)
{
    size_t n = strlen(s);

    if (b->n + n + 1 > b->cap) {
        size_t cap = (b->n + n + 1) * 2;
        char *p = lexbor_realloc(b->s, cap);

        CHECK(p != NULL, "css-ui-4 §5.1.1: OOM building a cursor value");
        b->s = p;
        b->cap = cap;
    }
    memcpy(b->s + b->n, s, n + 1);
    b->n += n;
}

/* The next token that is neither whitespace nor a comment, unconsumed. NULL is the tokenizer's allocation
   failure, which the grammar answers as no match. */
static lxb_css_syntax_token_t *cur_peek(CursorWalk *w)
{
    lxb_css_syntax_token_t *t = lxb_css_syntax_token(w->tkz);

    while (t != NULL && (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE || t->type == LXB_CSS_SYNTAX_TOKEN_COMMENT)) {
        lxb_css_syntax_token_consume(w->tkz);
        t = lxb_css_syntax_token(w->tkz);
    }
    return t;
}

static bool cur_name_is(lxb_css_syntax_token_t *t, const char *lower)
{
    const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);

    return s->length == strlen(lower) && strncasecmp((const char *)s->data, lower, s->length) == 0;
}

/* A hotspot math function's `<length>` leaf, which a `<number>` function whose lengths cancel holds
   (`calc(10 * sign(2px))`). Chrome 155 resolves the hotspot when it parses, with no element, so an absolute
   length is its CSS pixels and a relative one makes the value invalid: `*ctx`, a bool, records it. */
static CssPx cur_length_leaf(void *ctx, double n, const char *unit, size_t unit_len)
{
    double px;

    if (css_length_absolute_px(unit, unit_len, n, &px)) return css_px(px);
    *(bool *)ctx = true;
    return css_px(0.0);
}

/* A `<number>` hotspot coordinate, consumed: a number token, or a math function of the `<number>` production.
   Chrome 155 holds the hotspot as an integer point, so the value is truncated toward zero. */
static bool cur_number(CursorWalk *w, int *out)
{
    lxb_css_syntax_token_t *t = cur_peek(w);
    double d;

    if (t == NULL) return false;
    if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER) {
        d = lxb_css_syntax_token_number(t)->num;
        lxb_css_syntax_token_consume(w->tkz);
    } else if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        const char *begin = (const char *)lxb_css_syntax_token_base(t)->begin;
        size_t depth = 1, n;
        bool relative = false;
        CssMathResolver res = { cur_length_leaf, &relative, NULL };
        CssMathValue v;

        DCHECK(begin >= w->base && begin <= w->base + w->len,
               "a cursor token names a span outside the value it was tokenized from");
        lxb_css_syntax_token_consume(w->tkz);
        for (;;) {
            t = lxb_css_syntax_token(w->tkz);
            if (t == NULL || t->type == LXB_CSS_SYNTAX_TOKEN__EOF) return false;
            if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS) depth++;
            else if (t->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS && --depth == 0) break;
            lxb_css_syntax_token_consume(w->tkz);
        }
        n = (size_t)((const char *)lxb_css_syntax_token_base(t)->begin + 1 - begin);
        lxb_css_syntax_token_consume(w->tkz);
        if (!css_math_matches(begin, n, LXB_CSS_MATH_PRODUCTION_NUMBER)) return false;
        if (!css_math_eval(begin, n, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v) || relative) return false;
        DCHECK(v.tree == NULL && !v.pct_term, "a <number> math function kept a percentage term");
        d = v.num.px;
    } else {
        return false;
    }
    *out = isnan(d) ? 0 : d >= (double)INT_MAX ? INT_MAX : d <= (double)INT_MIN ? INT_MIN : (int)d;
    return true;
}

/* One `<url>` (a url token, or `url(<string>)`), consumed, as CSSOM's serialize-a-URL; NULL when the current
   token `t` starts none. `<url-set>` DFAILs: it is unbuilt. OWNED. */
static char *cur_url(CursorWalk *w, lxb_css_syntax_token_t *t)
{
    const lxb_css_syntax_token_string_t *s;
    char *url;

    if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION && (cur_name_is(t, "image-set") ||
                                                     cur_name_is(t, "-webkit-image-set"))) {
        DFAIL("css-ui-4 §5.1.1's <url-set>, image-set() restricted to <url>s, which Chrome 155 admits in "
              "`cursor` and computes with each url resolved and each resolution in dppx. Build "
              "css-images-4 §2.4 \"Resolution/Type Negotiation: the image-set() notation\" and admit it here");
        return NULL;
    }
    if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION && cur_name_is(t, "url")) {
        lxb_css_syntax_token_consume(w->tkz);
        t = cur_peek(w);
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN_STRING) return NULL;
        s = lxb_css_syntax_token_string(t);
        url = css_serialize_url((const char *)s->data, s->length);
        lxb_css_syntax_token_consume(w->tkz);
        t = cur_peek(w);
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) { free(url); return NULL; }
    } else if (t->type == LXB_CSS_SYNTAX_TOKEN_URL) {
        s = lxb_css_syntax_token_string(t);
        url = css_serialize_url((const char *)s->data, s->length);
    } else {
        return NULL;
    }
    CHECK(url != NULL, "css-ui-4 §5.1.1: OOM serializing a cursor url");
    lxb_css_syntax_token_consume(w->tkz);
    return url;
}

/* §5.1.1's `<cursor-image> = [ <url> | <url-set> ] <number>{2}?`, consumed and appended to `b` with the comma
   after it. `t` is the current token. Chrome 155 also admits css-color-5 §2's light-dark() over two of them,
   and computes it as the one the element's used color scheme
   picks: `pick` is -1 for the specified value, which keeps the function, and the scheme otherwise. */
static bool cur_image(CursorWalk *w, lxb_css_syntax_token_t *t, int pick, CursorBuf *b)
{
    char *url, *dark = NULL, num[32];
    int x, y;

    if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION && cur_name_is(t, "light-dark")) {
        lxb_css_syntax_token_consume(w->tkz);
        t = cur_peek(w);
        url = t ? cur_url(w, t) : NULL;
        t = url ? cur_peek(w) : NULL;
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN_COMMA) { free(url); return false; }
        lxb_css_syntax_token_consume(w->tkz);
        t = cur_peek(w);
        dark = t ? cur_url(w, t) : NULL;
        t = dark ? cur_peek(w) : NULL;
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) { free(url); free(dark); return false; }
        lxb_css_syntax_token_consume(w->tkz);
        if (pick < 0) {
            cur_put(b, "light-dark(");
            cur_put(b, url);
            cur_put(b, ", ");
            cur_put(b, dark);
            cur_put(b, ")");
        } else {
            cur_put(b, pick == CSS_COLOR_SCHEME_DARK ? dark : url);
        }
        free(dark);
    } else {
        url = cur_url(w, t);
        if (url == NULL) return false;
        cur_put(b, url);
    }
    free(url);
    t = cur_peek(w);
    if (t == NULL) return false;
    if (t->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        if (!cur_number(w, &x) || !cur_number(w, &y)) return false;
        snprintf(num, sizeof num, " %d %d", x, y);
        cur_put(b, num);
        t = cur_peek(w);
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN_COMMA) return false;
    }
    lxb_css_syntax_token_consume(w->tkz);
    cur_put(b, ", ");
    return true;
}

/* The whole grammar over `value`: the specified value where `pick` is -1, the computed one otherwise (a
   light-dark() picked by `pick`, a prefixed keyword unprefixed). NULL for a value outside it. OWNED.
   Named residual: the walk runs to completion over one declaration's value, as every host-owned longhand
   grammar does. Not covered: yielding at the work quantum inside a value, which is page-grown input. The
   next diff makes css_shorthand_longhand_value's grammars step machines that park between component values.
   Its absence shows as one turn charged a whole long value with no suspend point offered. */
static char *cur_walk(const char *value, int pick)
{
    CursorWalk w = { NULL, value, 0 };
    CursorBuf b = { 0 };
    lxb_css_syntax_token_t *t;
    bool ok = false;
    size_t i;

    w.len = strlen(value);
    w.tkz = lxb_css_syntax_tokenizer_create();
    CHECK(w.tkz != NULL, "css-ui-4 §5.1.1: OOM creating the cursor tokenizer");
    if (lxb_css_syntax_tokenizer_init(w.tkz) != LXB_STATUS_OK) {
        lxb_css_syntax_tokenizer_destroy(w.tkz);
        return NULL;
    }
    lxb_css_syntax_tokenizer_buffer_set(w.tkz, (const lxb_char_t *)value, w.len);
    for (;;) {
        t = cur_peek(&w);
        if (t == NULL) break;
        if (t->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            if (!cur_image(&w, t, pick, &b)) break;
            continue;
        }
        for (i = 0; i < COUNTOF(CURSOR_PREDEFINED); i++)
            if (cur_name_is(t, CURSOR_PREDEFINED[i].name)) break;
        if (i == COUNTOF(CURSOR_PREDEFINED)) break;
        lxb_css_syntax_token_consume(w.tkz);
        t = cur_peek(&w);
        if (t == NULL || t->type != LXB_CSS_SYNTAX_TOKEN__EOF) break;
        cur_put(&b, pick >= 0 && CURSOR_PREDEFINED[i].computed ? CURSOR_PREDEFINED[i].computed
                                                               : CURSOR_PREDEFINED[i].name);
        ok = true;
        break;
    }
    lxb_css_syntax_tokenizer_destroy(w.tkz);
    if (!ok) {
        free(b.s);
        return NULL;
    }
    return b.s;
}

char *css_cursor_specified(const char *value)
{
    DCHECK(value != NULL, "a cursor value was parsed with no text");
    return cur_walk(value, -1);
}

char *css_cursor_computed(const char *specified, CssColorScheme scheme)
{
    char *out;

    DCHECK(specified != NULL, "a cursor's computed value was asked of no specified value");
    out = cur_walk(specified, (int)scheme);
    DCHECKF(out != NULL, "the cursor value `%s` did not come from css_cursor_specified: the grammar refuses it",
            specified);
    return out;
}

bool css_cursor_next_image(const char **at, CssCursorImage *out)
{
    const char *s = *at, *end;
    char *rest;

    if (strncmp(s, "url(\"", 5) != 0) return false;
    for (end = s + 5; *end != '"'; end++) {
        if (*end == '\\') end++;
        DCHECK(*end != '\0', "a computed cursor's url has no end; css_cursor_computed writes it as CSSOM's serialize-a-URL");
    }
    end += strlen("\")");
    *out = (CssCursorImage){ .item = lexbor_malloc((size_t)(end - s) + 1) };
    CHECK(out->item != NULL, "css-ui-4 §5.1.1: OOM copying a cursor url");
    memcpy(out->item, s, (size_t)(end - s));
    out->item[end - s] = '\0';
    if (*end == ' ') {
        out->x = (int)strtol(end + 1, &rest, 10);
        out->y = (int)strtol(rest, &rest, 10);
        end = rest;
    }
    DCHECK(strncmp(end, ", ", 2) == 0, "a computed cursor's image is followed by no other cursor");
    *at = end + 2;
    return true;
}
