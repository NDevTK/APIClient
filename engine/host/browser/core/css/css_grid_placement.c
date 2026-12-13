/* css-grid-1 §8.3's `<grid-line>` and §8.4's placement shorthands. See css_grid_placement.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_grid_placement.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_serialize.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

const char *const CSS_GRID_AREA_LONGHANDS[CSS_GRID_AREA_N] = {
    "grid-row-start", "grid-column-start", "grid-row-end", "grid-column-end",
};
const char *const CSS_GRID_ROW_LONGHANDS[2] = { "grid-row-start", "grid-row-end" };
const char *const CSS_GRID_COLUMN_LONGHANDS[2] = { "grid-column-start", "grid-column-end" };

static const CssGridLine GPL_AUTO = { CSS_GRID_LINE_AUTO, false, 0, NULL, NULL };

typedef struct {
    char  *p;
    size_t n, cap;
} GplBuf;

static void gpl_put(GplBuf *b, const char *s, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        size_t cap = b->cap ? b->cap : 32;
        char *grown;

        while (b->n + n + 1 > cap) cap *= 2;
        grown = lexbor_realloc(b->p, cap);
        CHECK(grown != NULL, "css-grid-1 §8: out of memory composing a specified value");
        b->p = grown;
        b->cap = cap;
    }
    memcpy(b->p + b->n, s, n);
    b->n += n;
    b->p[b->n] = '\0';
}

static void gpl_puts(GplBuf *b, const char *s) { gpl_put(b, s, strlen(s)); }

static void gpl_word(GplBuf *b, const char *s)
{
    if (b->n > 0) gpl_put(b, " ", 1);
    gpl_puts(b, s);
}

void css_grid_line_free(CssGridLine *l)
{
    free(l->math);
    free(l->name);
    *l = GPL_AUTO;
}

bool css_grid_line_is_custom_ident(const CssGridLine *l)
{
    return l->kind == CSS_GRID_LINE_LINE && !l->has_integer && l->name != NULL;
}

static bool gpl_token_is(const lxb_css_syntax_token_string_t *s, const char *lower)
{
    return s->length == strlen(lower) && strncasecmp((const char *)s->data, lower, s->length) == 0;
}

/* The value of an `<integer>` math function already known at parse time: css_math_specified_serialize simplifies
   with what is known before computed-value time, so a function with no element-relative leaf serializes as
   `calc(<number>)`. Rounded as css-values-4 §10.9 resolves an `<integer>` ("rounded to the nearest integer"). */
static bool gpl_math_known(const char *ser, long *out)
{
    size_t n = strlen(ser);
    char *end;
    double v;

    if (n < 7 || strncmp(ser, "calc(", 5) != 0 || ser[n - 1] != ')') return false;
    v = strtod(ser + 5, &end);
    if (end != ser + n - 1 || !isfinite(v)) return false;
    v = floor(v + 0.5);
    *out = v >= 2147483647.0 ? 2147483647L : v <= -2147483648.0 ? -2147483648L : (long)v;
    return true;
}

/* One `<grid-line>` being read: its components so far. */
typedef struct {
    CssGridLine l;
    int  count;
    bool ok, span, is_auto, math_known;
    long known;
} GplPart;

/* §8.3's restrictions over a part's components, the integer ranges and the arrangements `&&` and `||` admit:
   "An <integer> value of zero makes the declaration invalid", and a span takes `<integer [1,∞]>`. A math
   function's value is checked here only where parse time knows it, as Chrome 155.0.8059.84 does
   (css19-chrome/gp3: `calc(0.4)` is refused, `span calc(0)` kept), and a span's known 1 beside a name is dropped
   as css_grid_line_serialize drops a literal one (gp2: `span calc(1) a` reads back `span a`). */
static bool gpl_part_finish(GplPart *p, CssGridLine *out)
{
    CssGridLine *l = &p->l;
    bool ok = p->ok && p->count > 0;

    if (p->is_auto && p->count > 1) ok = false;
    if (p->span && !l->has_integer && l->name == NULL) ok = false;
    if (l->has_integer && l->math == NULL && (p->span ? l->integer < 1 : l->integer == 0)) ok = false;
    if (l->math != NULL && p->math_known && !p->span && p->known == 0) ok = false;
    if (!ok || p->is_auto) {
        css_grid_line_free(l);
        *out = GPL_AUTO;
        return ok;
    }
    l->kind = p->span ? CSS_GRID_LINE_SPAN : CSS_GRID_LINE_LINE;
    if (p->span && l->name != NULL && l->math != NULL && p->math_known && p->known == 1) {
        free(l->math);
        l->math = NULL;
        l->has_integer = false;
    }
    *out = *l;
    return true;
}

static bool gpl_is_open(lxb_css_syntax_token_type_t t)
{
    return t == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS ||
           t == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET || t == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET;
}

static bool gpl_is_close(lxb_css_syntax_token_type_t t)
{
    return t == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS || t == LXB_CSS_SYNTAX_TOKEN_RS_BRACKET ||
           t == LXB_CSS_SYNTAX_TOKEN_RC_BRACKET;
}

/* One component token of a part. A function is consumed whole, through its closing token, and must be an
   `<integer>` math function. */
static void gpl_component(lxb_css_syntax_tokenizer_t *tkz, lxb_css_syntax_token_t *t, const char *end, GplPart *p)
{
    CssGridLine *l = &p->l;

    p->count++;
    if (t->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);

        if (gpl_token_is(s, "span")) {
            p->ok = p->ok && !p->span;
            p->span = true;
        } else if (gpl_token_is(s, "auto")) {
            p->is_auto = true;
        } else if (l->name != NULL) {
            p->ok = false;
        } else {
            l->name = lexbor_malloc(s->length + 1);
            CHECK(l->name != NULL, "css-grid-1 §8.3: out of memory copying a `<custom-ident>`");
            memcpy(l->name, s->data, s->length);
            l->name[s->length] = '\0';
            /* §8.3: "the <custom-ident> additionally excludes the keywords span and auto", over css-values-4
               §4.2's own exclusions. */
            if (css_custom_ident_excluded(l->name)) p->ok = false;
        }
        lxb_css_syntax_token_consume(tkz);
        return;
    }
    if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER && !lxb_css_syntax_token_number(t)->is_float && !l->has_integer) {
        double v = lxb_css_syntax_token_number(t)->num;

        /* Chrome 155.0.8059.84 clamps a literal to a 32-bit signed integer (gp1: `99999999999` reads back
           `2147483647`). */
        l->has_integer = true;
        l->integer = v >= 2147483647.0 ? 2147483647L : v <= -2147483648.0 ? -2147483648L : (long)v;
        lxb_css_syntax_token_consume(tkz);
        return;
    }
    if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION && !l->has_integer) {
        const char *from = (const char *)lxb_css_syntax_token_base(t)->begin, *to = end;
        int depth = 1;

        lxb_css_syntax_token_consume(tkz);
        for (t = lxb_css_syntax_token(tkz);; t = lxb_css_syntax_token(tkz)) {
            CHECK(t != NULL, "css-grid-1 §8.3: the placement tokenizer failed to allocate a token");
            if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
            if (gpl_is_open(t->type)) depth++;
            if (gpl_is_close(t->type) && --depth == 0) {
                to = (const char *)lxb_css_syntax_token_base(t)->begin + lxb_css_syntax_token_base(t)->length;
                lxb_css_syntax_token_consume(tkz);
                break;
            }
            lxb_css_syntax_token_consume(tkz);
        }
        /* css-values-4 §10.9: "math functions that resolve to <number> can be used in any place that only
           accepts <integer>". */
        if (!css_math_matches(from, (size_t)(to - from), LXB_CSS_MATH_PRODUCTION_INTEGER)) {
            p->ok = false;
            return;
        }
        l->math = css_math_specified_serialize(from, (size_t)(to - from), LXB_CSS_MATH_PRODUCTION_INTEGER,
                                               LXB_CSS_NUMBER_FORM_CSSOM);
        DCHECK(l->math != NULL, "an `<integer>` math function css_math_matches admitted has no specified "
                                "serialization");
        l->has_integer = true;
        p->math_known = gpl_math_known(l->math, &p->known);
        return;
    }
    p->ok = false;
    lxb_css_syntax_token_consume(tkz);
}

/* The `n` bytes at `v` as up to `max` `/`-separated `<grid-line>`s into `parts`; how many, or -1 for text outside
   the grammar (each part then freed). */
static int gpl_parse_parts(const char *v, size_t n, CssGridLine *parts, int max)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    lxb_css_syntax_token_t *t;
    GplPart cur = { { CSS_GRID_LINE_AUTO, false, 0, NULL, NULL }, 0, true, false, false, false, 0 };
    int k = 0, i;
    bool ok = true;

    CHECK(tkz != NULL && lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK,
          "css-grid-1 §8.3: the placement tokenizer could not be created");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)v, n);
    for (t = lxb_css_syntax_token(tkz); ok && cur.ok; t = lxb_css_syntax_token(tkz)) {
        CHECK(t != NULL, "css-grid-1 §8.3: the placement tokenizer failed to allocate a token");
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE || t->type == LXB_CSS_SYNTAX_TOKEN_COMMENT) {
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_DELIM && lxb_css_syntax_token_delim_char(t) == '/') {
            lxb_css_syntax_token_consume(tkz);
            ok = gpl_part_finish(&cur, &parts[k]);
            if (ok) k++;
            ok = ok && k < max;
            memset(&cur, 0, sizeof cur);
            cur.ok = true;
            continue;
        }
        gpl_component(tkz, t, v + n, &cur);
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    ok = ok && gpl_part_finish(&cur, &parts[k]);
    if (!ok) {
        css_grid_line_free(&cur.l);
        for (i = 0; i < k; i++) css_grid_line_free(&parts[i]);
        return -1;
    }
    return k + 1;
}

bool css_grid_line_parse(const char *v, size_t n, CssGridLine *out)
{
    DCHECK(v != NULL && out != NULL, "a `<grid-line>` was parsed from no text or into nowhere");
    if (gpl_parse_parts(v, n, out, 1) == 1) return true;
    *out = GPL_AUTO;
    return false;
}

char *css_grid_line_serialize(const CssGridLine *l, bool computed)
{
    GplBuf b = { NULL, 0, 0 };
    char num[24];

    if (l->kind == CSS_GRID_LINE_AUTO) {
        gpl_puts(&b, "auto");
        return b.p;
    }
    if (l->kind == CSS_GRID_LINE_SPAN) gpl_word(&b, "span");
    if (l->math != NULL) {
        DCHECK(!computed, "a computed grid line still holds an unresolved math function");
        gpl_word(&b, l->math);
    } else if (l->has_integer && !(l->kind == CSS_GRID_LINE_SPAN && l->name != NULL && l->integer == 1)) {
        char *c = computed ? css_length_serialize_number((double)l->integer, "") : NULL;

        snprintf(num, sizeof num, "%ld", l->integer);
        gpl_word(&b, c != NULL ? c : num);
        free(c);
    }
    if (l->name != NULL) {
        char *ident = css_serialize_identifier(l->name, strlen(l->name));

        gpl_word(&b, ident);
        free(ident);
    }
    return b.p;
}

/* The longhand list of §8.4's shorthand `name`, and its length; 0 for any other name. */
static unsigned gpl_longhands(const char *name, const char *const **out)
{
    if (strcmp(name, "grid-area") == 0) { *out = CSS_GRID_AREA_LONGHANDS; return CSS_GRID_AREA_N; }
    if (strcmp(name, "grid-row") == 0) { *out = CSS_GRID_ROW_LONGHANDS; return 2; }
    if (strcmp(name, "grid-column") == 0) { *out = CSS_GRID_COLUMN_LONGHANDS; return 2; }
    *out = NULL;
    return 0;
}

/* §8.4's value for an omitted longhand, copied from `from` ("When the second value is omitted, if the first
   value is a <custom-ident>, the grid-row-end/grid-column-end longhand is also set to that <custom-ident>;
   otherwise, it is set to auto"). */
static const CssGridLine *gpl_omitted(const CssGridLine *from)
{
    return css_grid_line_is_custom_ident(from) ? from : &GPL_AUTO;
}

char *css_grid_placement_component(const char *shorthand, const char *value, const char *longhand)
{
    const char *const *lh;
    unsigned n = gpl_longhands(shorthand, &lh), which;
    CssGridLine parts[CSS_GRID_AREA_N];
    const CssGridLine *set[CSS_GRID_AREA_N];
    char *out;
    int k, i;

    DCHECK(value != NULL && longhand != NULL, "a grid placement shorthand was expanded with no value or longhand");
    DCHECKF(n > 0, "`%s` is not one of css-grid-1 §8.4's three placement shorthands", shorthand);
    for (which = 0; which < n && strcmp(lh[which], longhand) != 0; which++) {}
    if (which == n) return NULL;
    /* css-cascade-5 §3 "Shorthand Properties": a CSS-wide keyword "sets all of its sub-properties to that
       keyword". */
    if (css_wide_keyword(value)) {
        GplBuf b = { NULL, 0, 0 };

        gpl_puts(&b, value);
        return b.p;
    }
    k = gpl_parse_parts(value, strlen(value), parts, (int)n);
    if (k < 1) return NULL;
    /* §8.4: `grid-row`/`grid-column` set start before the slash and end after it. `grid-area` sets row-start,
       column-start, row-end, column-end in that order; an omitted column-start, row-end or column-end copies a
       `<custom-ident>` from row-start, row-start or column-start ("all four longhands are set to that value"
       when only row-start is given). */
    set[0] = &parts[0];
    if (n == 2) {
        set[1] = k > 1 ? &parts[1] : gpl_omitted(set[0]);
    } else {
        set[1] = k > 1 ? &parts[1] : gpl_omitted(set[0]);
        set[2] = k > 2 ? &parts[2] : gpl_omitted(set[0]);
        set[3] = k > 3 ? &parts[3] : gpl_omitted(set[1]);
    }
    out = css_grid_line_serialize(set[which], false);
    for (i = 0; i < k; i++) css_grid_line_free(&parts[i]);
    return out;
}

/* Whether the longhand `end`, beside `start`, holds the value §8.4 gives it when omitted. */
static bool gpl_omittable(const char *start, const char *end)
{
    CssGridLine l;
    bool parsed = css_grid_line_parse(start, strlen(start), &l), ident;

    DCHECKF(parsed, "`%s` is a grid placement longhand's canonical value that its own grammar does not parse back",
            start);
    ident = css_grid_line_is_custom_ident(&l);
    css_grid_line_free(&l);
    return strcmp(end, ident ? start : "auto") == 0;
}

char *css_grid_placement_value(const char *shorthand, const char *const *values)
{
    const char *const *lh;
    unsigned n = gpl_longhands(shorthand, &lh), i;
    GplBuf b = { NULL, 0, 0 };

    DCHECKF(n > 0, "`%s` is not one of css-grid-1 §8.4's three placement shorthands", shorthand);
    /* CSSOM §6.7.2: "If component values can be omitted or replaced with a shorter representation without
       changing the meaning of the value, omit/replace them." Each is omitted from the end, as the grammar only
       omits trailing values: Chrome 155.0.8059.84 writes `grid-area: a / auto / a` back as `a / auto` and
       `1 / 1 / 1 / 1` whole (css19-chrome/gp1). */
    if (n == 2) {
        if (gpl_omittable(values[0], values[1])) n = 1;
    } else if (gpl_omittable(values[1], values[3])) {
        n = 3;
        if (gpl_omittable(values[0], values[2])) {
            n = 2;
            if (gpl_omittable(values[0], values[1])) n = 1;
        }
    }
    for (i = 0; i < n; i++) {
        if (i > 0) gpl_puts(&b, " / ");
        gpl_puts(&b, values[i]);
    }
    return b.p;
}

bool css_grid_placement_validates_longhand(const char *longhand)
{
    unsigned i;

    for (i = 0; i < CSS_GRID_AREA_N; i++)
        if (strcmp(CSS_GRID_AREA_LONGHANDS[i], longhand) == 0) return true;
    return false;
}

char *css_grid_placement_longhand_value(const char *longhand, const char *value)
{
    CssGridLine l;
    char *out;

    DCHECKF(css_grid_placement_validates_longhand(longhand),
            "`%s` is not one of css-grid-1 §8.3's four line-based placement properties", longhand);
    if (!css_grid_line_parse(value, strlen(value), &l)) return NULL;
    out = css_grid_line_serialize(&l, false);
    css_grid_line_free(&l);
    return out;
}
