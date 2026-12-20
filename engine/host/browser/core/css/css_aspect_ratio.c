/* css-sizing-4 §4.1's `aspect-ratio`. See css_aspect_ratio.h. */
#include <float.h>
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_aspect_ratio.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"

/* One `<number [0,∞]>` of a `<ratio>`: its span in the value, whether it is a math function, and a literal's
   value. */
typedef struct {
    const char *at;
    size_t      n;
    bool        math;
    double      num;
} ArTerm;

/* A value split into css-sizing-4 §4.1's two `||` terms; `terms` is 0 where no `<ratio>` was written. */
typedef struct {
    bool   has_auto;
    int    terms;
    ArTerm term[2];
} ArParts;

static bool ar_ident_is(const lxb_css_syntax_token_t *t, const char *lower)
{
    const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);

    return s->length == strlen(lower) && strncasecmp((const char *)s->data, lower, s->length) == 0;
}

/* The math function whose FUNCTION token `t` is, consumed through its closing parenthesis, as a term. */
static ArTerm ar_function(lxb_css_syntax_tokenizer_t *tkz, lxb_css_syntax_token_t *t, const char *end)
{
    ArTerm term = { (const char *)lxb_css_syntax_token_base(t)->begin, 0, true, 0.0 };
    const char *to = end;
    int depth = 1;

    lxb_css_syntax_token_consume(tkz);
    for (t = lxb_css_syntax_token(tkz);; t = lxb_css_syntax_token(tkz)) {
        CHECK(t != NULL, "css-sizing-4 §4.1: the aspect-ratio tokenizer failed to allocate a token");
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS ||
            t->type == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET || t->type == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET)
            depth++;
        if ((t->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS || t->type == LXB_CSS_SYNTAX_TOKEN_RS_BRACKET ||
             t->type == LXB_CSS_SYNTAX_TOKEN_RC_BRACKET) && --depth == 0) {
            to = (const char *)lxb_css_syntax_token_base(t)->begin + lxb_css_syntax_token_base(t)->length;
            lxb_css_syntax_token_consume(tkz);
            break;
        }
        lxb_css_syntax_token_consume(tkz);
    }
    term.n = (size_t)(to - term.at);
    return term;
}

/* `auto || <ratio>` over `n` bytes at `v`: TRUE with `*p` filled for a value inside the grammar. A `<ratio>` is
   one run of tokens, so `auto` may stand before or after it and never inside it. */
static bool ar_parse(const char *v, size_t n, ArParts *p)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    lxb_css_syntax_token_t *t;
    bool ok = true, slash = false, ratio_done = false;

    memset(p, 0, sizeof *p);
    CHECK(tkz != NULL && lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK,
          "css-sizing-4 §4.1: the aspect-ratio tokenizer could not be created");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)v, n);
    for (t = lxb_css_syntax_token(tkz); ok; t = lxb_css_syntax_token(tkz)) {
        CHECK(t != NULL, "css-sizing-4 §4.1: the aspect-ratio tokenizer failed to allocate a token");
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE || t->type == LXB_CSS_SYNTAX_TOKEN_COMMENT) {
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_IDENT && ar_ident_is(t, "auto") && !p->has_auto && !slash) {
            p->has_auto = true;
            ratio_done = p->terms > 0;
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_DELIM && lxb_css_syntax_token_delim_char(t) == '/' && p->terms == 1 &&
            !slash && !ratio_done) {
            slash = true;
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        /* A term opens the `<ratio>` or follows its `/`. */
        if (ratio_done || (p->terms == 1 && !slash) || p->terms == 2) {
            ok = false;
            break;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER) {
            const lxb_css_syntax_token_base_t *b = lxb_css_syntax_token_base(t);
            double num = lxb_css_syntax_token_number(t)->num;

            /* css-values-4 §5.7: a literal outside `[0,∞]` is invalid at parse time. */
            ok = num >= 0.0;
            p->term[p->terms++] = (ArTerm){ (const char *)b->begin, b->length, false, num };
            lxb_css_syntax_token_consume(tkz);
        } else if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
            ArTerm term = ar_function(tkz, t, v + n);

            /* css-values-4 §10.12: a math function's range is checked on its result, so it is only typed here. */
            ok = css_math_matches(term.at, term.n, LXB_CSS_MATH_PRODUCTION_NUMBER);
            p->term[p->terms++] = term;
        } else {
            ok = false;
        }
        if (slash) {
            slash = false;
            ratio_done = true;
        }
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    return ok && !slash && (p->has_auto || p->terms > 0);
}

typedef struct {
    char  *p;
    size_t n, cap;
} ArBuf;

static void ar_put(ArBuf *b, const char *s)
{
    size_t k = strlen(s);

    if (b->n + k + 1 > b->cap) {
        b->cap = (b->n + k + 1) * 2;
        b->p = realloc(b->p, b->cap);
        CHECK(b->p != NULL, "css-sizing-4 §4.1: OOM serializing an aspect-ratio value");
    }
    memcpy(b->p + b->n, s, k + 1);
    b->n += k;
}

static void ar_take(ArBuf *b, char *s)
{
    CHECK(s != NULL, "css-sizing-4 §4.1: OOM serializing an aspect-ratio number");
    ar_put(b, s);
    free(s);
}

/* `auto`, then the ratio with an omitted second number as `1`; each term through `put`. */
static char *ar_serialize(const ArParts *p, char *(*put)(const ArTerm *, void *), void *ctx)
{
    ArBuf b = { NULL, 0, 0 };

    ar_put(&b, "");
    if (p->has_auto) ar_put(&b, "auto");
    if (p->terms > 0) {
        if (p->has_auto) ar_put(&b, " ");
        ar_take(&b, put(&p->term[0], ctx));
        ar_put(&b, " / ");
        if (p->terms == 2) ar_take(&b, put(&p->term[1], ctx));
        else ar_put(&b, "1");
    }
    return b.p;
}

static char *ar_put_specified(const ArTerm *t, void *ctx)
{
    (void)ctx;
    if (t->math)
        return css_math_specified_serialize(t->at, t->n, LXB_CSS_MATH_PRODUCTION_NUMBER, LXB_CSS_NUMBER_FORM_CSSOM);
    return css_length_serialize_number(t->num, "");
}

char *css_aspect_ratio_specified(const char *value)
{
    ArParts p;

    DCHECK(value != NULL, "an aspect-ratio value was parsed with no text");
    if (!ar_parse(value, strlen(value), &p)) return NULL;
    return ar_serialize(&p, ar_put_specified, NULL);
}

typedef struct {
    JSContext            *realm;
    const CssFontMetrics *font;
} ArComputeCtx;

static char *ar_put_computed(const ArTerm *t, void *ctx)
{
    const ArComputeCtx *c = ctx;
    double v;

    if (t->math) {
        char *text = malloc(t->n + 1);
        bool ok;

        CHECK(text != NULL, "css-sizing-4 §4.1: OOM copying an aspect-ratio math function");
        memcpy(text, t->at, t->n);
        text[t->n] = '\0';
        DCHECK(c->realm != NULL && c->font != NULL,
               "an aspect-ratio math function was computed with no realm or font to absolutize its leaves");
        ok = css_length_math_number(c->realm, c->font, text, &v);
        DCHECKF(ok, "the specified aspect-ratio term `%s` this component admitted as a <number> does not evaluate as "
                    "one", text);
        free(text);
        if (!ok) v = 0.0;
    } else {
        v = t->num;
    }
    /* Chrome 155 holds the pair as a gfx::SizeF (ui/gfx/geometry/size_f.h), whose constructor turns a float at or
       below 8 * FLT_EPSILON to 0, so `5e-7 / 1` computes to `0 / 1` (measured). That also is css-values-4 §10.12
       "Range Checking"'s clamp of a math function to the property's `[0,∞]`. */
    {
        float f = (float)v;

        v = f > 8.0f * FLT_EPSILON ? (double)f : 0.0;
    }
    return css_length_serialize_number(v, "");
}

char *css_aspect_ratio_computed(const char *specified, JSContext *realm, const CssFontMetrics *font)
{
    ArComputeCtx c = { realm, font };
    ArParts p;
    bool ok;

    DCHECK(specified != NULL, "an aspect-ratio computed value was asked of no specified value");
    ok = ar_parse(specified, strlen(specified), &p);
    DCHECKF(ok, "the specified aspect-ratio `%s` is not one css_aspect_ratio_specified writes", specified);
    if (!ok) return strdup("auto");
    return ar_serialize(&p, ar_put_computed, &c);
}

bool css_aspect_ratio_preferred(const char *computed, bool *with_auto, double *ratio)
{
    ArParts p;
    double w, h;
    bool ok;

    DCHECK(computed != NULL && with_auto != NULL && ratio != NULL,
           "a preferred aspect ratio was asked of no computed value or with nowhere to put it");
    ok = ar_parse(computed, strlen(computed), &p);
    DCHECKF(ok && p.terms != 1 && !(p.terms > 0 && (p.term[0].math || p.term[1].math)),
            "`%s` is not a computed aspect-ratio css_aspect_ratio_computed writes", computed);
    *with_auto = p.has_auto;
    if (!ok || p.terms != 2) return false;
    w = p.term[0].num;
    h = p.term[1].num;
    /* css-values-4 §5.7's degenerate ratio, for which css-sizing-4 §4.1 says "the property instead behaves as
       auto". */
    if (w == 0.0 || h == 0.0 || isinf(w) || isinf(h)) return false;
    *ratio = w / h;
    return true;
}
