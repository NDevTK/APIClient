/* css-counter-styles-3 §3's prelude and descriptors. See css_counter_style_descriptors.h. Values are tokenized
   with lexbor's CSS tokenizer, so an escaped identifier is one <custom-ident> and a string is its unescaped
   value, as CSS Syntax 3 decides them. */
#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc, lexbor_realloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/syntax/token.h>
#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/counter_style.h"   /* §6's predefined names */
#include "core/css/css_counter_style_descriptors.h"
#include "core/css/css_defaulting.h"   /* CSS Values 4 §4.2's `<custom-ident>` exclusions */
#include "core/css/css_math.h"
#include "core/css/css_serialize.h"

static const char *const CS_DESCRIPTOR_NAMES[CSS_CS_DESCRIPTOR_N] = {
    "system", "symbols", "additive-symbols", "negative", "prefix", "suffix", "pad", "range", "fallback",
    "speak-as",
};

/* An ASCII case-insensitive match against a lowercase keyword. */
static bool cs_keyword_is(const char *s, const char *lower)
{
    size_t i;

    for (i = 0; lower[i]; i++) {
        char c = s[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != lower[i]) return false;
    }
    return s[i] == '\0';
}

const char *css_counter_style_descriptor_name(CssCounterStyleDescriptor d)
{
    DCHECKF((unsigned)d < CSS_CS_DESCRIPTOR_N, "counter style descriptor %d is outside the enum", (int)d);
    return CS_DESCRIPTOR_NAMES[d];
}

int css_counter_style_descriptor_of(const char *name)
{
    int i;

    DCHECK(name != NULL, "an @counter-style descriptor was asked about no name");
    for (i = 0; i < CSS_CS_DESCRIPTOR_N; i++)
        if (cs_keyword_is(name, CS_DESCRIPTOR_NAMES[i])) return i;
    return -1;
}

/* ---- the component values of one value ---------------------------------------------------------------- */

/* One component value: an IDENT or STRING (`text` unescaped), a NUMBER (`num`, `integer` when CSS Syntax 3
   §4.3.13 typed it "integer"), a COMMA, or a FUNCTION (`text` its name, and `begin`..`end` the source span through
   its closing parenthesis); `other` is any other component, which no grammar here admits. */
typedef enum { CSC_IDENT, CSC_STRING, CSC_NUMBER, CSC_COMMA, CSC_FUNCTION, CSC_OTHER } CscType;

typedef struct {
    CscType type;
    char   *text;
    double  num;
    bool    integer;
    size_t  begin, end;
} CscItem;

typedef struct {
    CscItem *v;
    size_t   n;
    bool     ws;   /* whether a whitespace token separated or surrounded the components */
} CscList;

static void csc_free(CscList *l)
{
    size_t i;

    for (i = 0; i < l->n; i++) free(l->v[i].text);
    free(l->v);
    l->v = NULL;
    l->n = 0;
}

static char *csc_copy(const lxb_char_t *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);

    CHECK(out != NULL, "css: OOM copying an @counter-style token");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

static size_t csc_at(const char *value, size_t len, const lxb_css_syntax_token_t *t)
{
    const char *b = (const char *)lxb_css_syntax_token_base((lxb_css_syntax_token_t *)t)->begin;

    DCHECK(b >= value && b <= value + len, "a CSS token names a span outside the value it was tokenized from");
    return (size_t)(b - value);
}

/* `value`'s component values, whitespace and comments dropped (CSS Syntax 3 §5.5.8 "Consume a component value";
   a block or function runs to its matching closer or the end). False only when the tokenizer cannot be made. */
static bool csc_split(const char *value, size_t len, CscList *out)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    CscList l = { NULL, 0, false };
    bool ok = false;

    CHECK(tkz != NULL, "css: the @counter-style descriptor tokenizer allocation failed");
    if (lxb_css_syntax_tokenizer_init(tkz) != LXB_STATUS_OK) goto done;
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)value, len);
    for (;;) {
        lxb_css_syntax_token_t *t = lxb_css_syntax_token(tkz);
        CscItem it = { CSC_OTHER, NULL, 0.0, false, 0, 0 };
        CscItem *grown;
        size_t depth = 0;

        if (t == NULL) goto done;
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE || t->type == LXB_CSS_SYNTAX_TOKEN_COMMENT) {
            if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) l.ws = true;
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        it.begin = csc_at(value, len, t);
        it.end = it.begin + lxb_css_syntax_token_base(t)->length;
        switch (t->type) {
        case LXB_CSS_SYNTAX_TOKEN_IDENT:
        case LXB_CSS_SYNTAX_TOKEN_STRING:
        case LXB_CSS_SYNTAX_TOKEN_FUNCTION: {
            const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);

            it.type = t->type == LXB_CSS_SYNTAX_TOKEN_IDENT    ? CSC_IDENT
                    : t->type == LXB_CSS_SYNTAX_TOKEN_STRING   ? CSC_STRING
                                                               : CSC_FUNCTION;
            it.text = csc_copy(s->data, s->length);
            break;
        }
        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            it.type = CSC_NUMBER;
            it.num = lxb_css_syntax_token_number(t)->num;
            it.integer = !lxb_css_syntax_token_number(t)->is_float;
            break;
        case LXB_CSS_SYNTAX_TOKEN_COMMA:
            it.type = CSC_COMMA;
            break;
        default:
            break;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS ||
            t->type == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET || t->type == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET)
            depth = 1;
        lxb_css_syntax_token_consume(tkz);
        /* A block's contents; one depth count suffices, since only the outermost span is kept and a mismatched
           closer inside is a value no grammar here admits whatever it nests. */
        while (depth > 0) {
            t = lxb_css_syntax_token(tkz);
            if (t == NULL) { free(it.text); goto done; }
            if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) { it.end = len; break; }
            it.end = csc_at(value, len, t) + lxb_css_syntax_token_base(t)->length;
            if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS ||
                t->type == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET || t->type == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET)
                depth++;
            else if (t->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS || t->type == LXB_CSS_SYNTAX_TOKEN_RS_BRACKET ||
                     t->type == LXB_CSS_SYNTAX_TOKEN_RC_BRACKET)
                depth--;
            lxb_css_syntax_token_consume(tkz);
        }
        grown = lexbor_realloc(l.v, (l.n + 1) * sizeof *grown);
        CHECK(grown != NULL, "css: OOM collecting an @counter-style value's components");
        l.v = grown;
        l.v[l.n++] = it;
    }
    ok = true;

done:
    lxb_css_syntax_tokenizer_destroy(tkz);
    if (ok) *out = l;
    else csc_free(&l);
    return ok;
}

/* ---- the productions ---------------------------------------------------------------------------------- */

/* A growing serialization. */
typedef struct {
    char  *s;
    size_t n, cap;
} CsText;

static void cst_add_n(CsText *b, const char *s, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        size_t cap = (b->n + n + 1) * 2;
        char *grown = lexbor_realloc(b->s, cap);

        CHECK(grown != NULL, "css: OOM serializing an @counter-style descriptor");
        b->s = grown;
        b->cap = cap;
    }
    memcpy(b->s + b->n, s, n);
    b->n += n;
    b->s[b->n] = '\0';
}

static void cst_add(CsText *b, const char *s) { cst_add_n(b, s, strlen(s)); }

static void cst_take(CsText *b, char *s)
{
    cst_add(b, s);
    free(s);
}

/* The walk over one value's components. */
typedef struct {
    const char    *value;
    const CscList *l;
    size_t         at;
} CsWalk;

static const CscItem *cs_peek(const CsWalk *w) { return w->at < w->l->n ? &w->l->v[w->at] : NULL; }

/* A math function's length leaf. A descriptor is parsed with no element, and Chrome resolves one against its
   initial font (MediaValuesCached); build that context before admitting one. */
static CssPx cs_length_leaf(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n;
    DFAILF("an @counter-style integer's math function has a `%.*s` leaf, which a descriptor parsed with no "
           "element cannot absolutize. Build the initial-font context Blink's MediaValuesCached gives "
           "ComputeInteger", (int)unit_len, unit);
    return css_px(0.0);
}

static int cs_clamp_int(double n)
{
    if (isnan(n)) return 0;
    return n >= (double)INT_MAX ? INT_MAX : n <= (double)INT_MIN ? INT_MIN : (int)n;
}

/* CSS Values 4 §5.2's <integer>, or §10.9's math function resolving to <number> rounded to the nearest one,
   no smaller than `min` (a literal only; §10.12 clamps a math function's result). Its serialization (a literal
   clamped to 32 bits, as Blink's integer is; a math function as §10.13 writes its specified value) is appended
   to `b` and its value is `*n`. */
static bool cs_integer(CsWalk *w, long min, CsText *b, int *n)
{
    const CscItem *it = cs_peek(w);
    char buf[16];

    if (it == NULL) return false;
    if (it->type == CSC_NUMBER && it->integer) {
        if (it->num < (double)min) return false;
        *n = cs_clamp_int(it->num);
        snprintf(buf, sizeof buf, "%d", *n);
        cst_add(b, buf);
        w->at++;
        return true;
    }
    if (it->type == CSC_FUNCTION) {
        const char *span = w->value + it->begin;
        size_t span_len = it->end - it->begin;
        CssMathResolver res = { cs_length_leaf, NULL, NULL };
        CssMathValue v;
        char *calc;

        if (!css_math_matches(span, span_len, LXB_CSS_MATH_PRODUCTION_INTEGER)) return false;
        if (!css_math_eval(span, span_len, &res, LXB_CSS_MATH_PRODUCTION_INTEGER, &v)) return false;
        DCHECK(v.tree == NULL && !v.pct_term, "an <integer> math function kept a percentage term");
        calc = css_math_specified_serialize(span, span_len, LXB_CSS_MATH_PRODUCTION_NUMBER,
                                            LXB_CSS_NUMBER_FORM_CSSOM);
        DCHECK(calc != NULL, "an <integer> math function css_math_matches admitted does not serialize as one");
        if (calc == NULL) return false;
        *n = cs_clamp_int(v.num.px);
        if (*n < min) *n = (int)min;
        cst_take(b, calc);
        w->at++;
        return true;
    }
    return false;
}

/* §3.8's <symbol> = <string> | <custom-ident>, appended to `v` and serialized to `b` (CSSOM §2.1's serialize a
   string or serialize an identifier). Chrome 155 refuses §3.8's at-risk <image>. */
static bool cs_symbol(CsWalk *w, CssCounterStyleValue *v, CsText *b)
{
    const CscItem *it = cs_peek(w);
    CssCounterSymbol *grown;

    if (it == NULL || (it->type != CSC_STRING && it->type != CSC_IDENT)) return false;
    if (it->type == CSC_IDENT && css_custom_ident_excluded(it->text)) return false;
    grown = lexbor_realloc(v->symbols, (v->n_symbols + 1) * sizeof *grown);
    CHECK(grown != NULL, "css: OOM collecting an @counter-style descriptor's symbols");
    v->symbols = grown;
    v->symbols[v->n_symbols].text = csc_copy((const lxb_char_t *)it->text, strlen(it->text));
    v->symbols[v->n_symbols].ident = it->type == CSC_IDENT;
    v->n_symbols++;
    cst_take(b, it->type == CSC_STRING ? css_serialize_string(it->text, strlen(it->text))
                                       : css_serialize_identifier(it->text, strlen(it->text)));
    w->at++;
    return true;
}

static void cs_push_int(CssCounterStyleValue *v, int n)
{
    int *grown = lexbor_realloc(v->ints, (v->n_ints + 1) * sizeof *grown);

    CHECK(grown != NULL, "css: OOM collecting an @counter-style descriptor's integers");
    v->ints = grown;
    v->ints[v->n_ints++] = n;
}

/* §2.1's <counter-style-name>: a <custom-ident> other than `none`, a predefined name ASCII-lowercased. With
   `prelude`, §3's non-overridable styles are refused too. Owned; NULL outside the grammar. */
static char *cs_style_name(const char *ident, bool prelude)
{
    static const char *const NON_OVERRIDABLE[] = { "decimal", "disc", "square", "circle", "disclosure-open",
                                                   "disclosure-closed" };
    char *lower = csc_copy((const lxb_char_t *)ident, strlen(ident));
    size_t i;

    if (css_custom_ident_excluded(ident) || cs_keyword_is(ident, "none")) { free(lower); return NULL; }
    for (i = 0; lower[i]; i++)
        if (lower[i] >= 'A' && lower[i] <= 'Z') lower[i] = (char)(lower[i] - 'A' + 'a');
    if (prelude)
        for (i = 0; i < sizeof NON_OVERRIDABLE / sizeof NON_OVERRIDABLE[0]; i++)
            if (strcmp(lower, NON_OVERRIDABLE[i]) == 0) { free(lower); return NULL; }
    if (counter_style_predefined(lower)) return lower;
    free(lower);
    return csc_copy((const lxb_char_t *)ident, strlen(ident));
}

static bool cs_name(CsWalk *w, CssCounterStyleValue *v, CsText *b)
{
    const CscItem *it = cs_peek(w);

    if (it == NULL || it->type != CSC_IDENT) return false;
    v->name = cs_style_name(it->text, false);
    if (v->name == NULL) return false;
    cst_take(b, css_serialize_identifier(v->name, strlen(v->name)));
    w->at++;
    return true;
}

/* §3.1: `cyclic | numeric | alphabetic | symbolic | additive | [fixed <integer>?] | [extends
   <counter-style-name>]`; a bare `fixed` serializes with its first symbol value 1, as Blink stores it. */
static bool cs_system(CsWalk *w, CssCounterStyleValue *v, CsText *b)
{
    static const struct { const char *kw; CssCounterStyleSystemKind kind; } KW[] = {
        { "cyclic", CSS_CS_SYSTEM_CYCLIC }, { "numeric", CSS_CS_SYSTEM_NUMERIC },
        { "alphabetic", CSS_CS_SYSTEM_ALPHABETIC }, { "symbolic", CSS_CS_SYSTEM_SYMBOLIC },
        { "additive", CSS_CS_SYSTEM_ADDITIVE },
    };
    const CscItem *it = cs_peek(w);
    size_t i;

    if (it == NULL || it->type != CSC_IDENT) return false;
    for (i = 0; i < sizeof KW / sizeof KW[0]; i++)
        if (cs_keyword_is(it->text, KW[i].kw)) {
            v->system = KW[i].kind;
            cst_add(b, KW[i].kw);
            w->at++;
            return true;
        }
    if (cs_keyword_is(it->text, "fixed")) {
        v->system = CSS_CS_SYSTEM_FIXED;
        cst_add(b, "fixed ");
        w->at++;
        if (cs_peek(w) == NULL) {
            v->first = 1;
            cst_add(b, "1");
            return true;
        }
        return cs_integer(w, INT_MIN, b, &v->first);
    }
    if (cs_keyword_is(it->text, "extends")) {
        v->system = CSS_CS_SYSTEM_EXTENDS;
        cst_add(b, "extends ");
        w->at++;
        return cs_name(w, v, b);
    }
    return false;
}

/* §3.6's `<integer [0,∞]> && <symbol>`, and one of §3.8's additive tuples, which is the same production:
   either order, serialized integer first. */
static bool cs_integer_and_symbol(CsWalk *w, CssCounterStyleValue *v, CsText *b)
{
    CsText num = { NULL, 0, 0 }, sym = { NULL, 0, 0 };
    bool have_int = false, have_sym = false;
    int n = 0;

    while (!have_int || !have_sym) {
        if (!have_int && cs_integer(w, 0, &num, &n)) { have_int = true; continue; }
        if (!have_sym && cs_symbol(w, v, &sym)) { have_sym = true; continue; }
        free(num.s);
        free(sym.s);
        return false;
    }
    cs_push_int(v, n);
    cst_take(b, num.s);
    cst_add(b, " ");
    cst_take(b, sym.s);
    return true;
}

static bool cs_comma(CsWalk *w)
{
    const CscItem *it = cs_peek(w);

    if (it == NULL || it->type != CSC_COMMA) return false;
    w->at++;
    return true;
}

/* §3.5's bound, `<integer> | infinite`, as `infinite_as` for the keyword. */
static bool cs_bound(CsWalk *w, int infinite_as, CsText *b, int *n)
{
    const CscItem *it = cs_peek(w);

    if (it != NULL && it->type == CSC_IDENT && cs_keyword_is(it->text, "infinite")) {
        *n = infinite_as;
        cst_add(b, "infinite");
        w->at++;
        return true;
    }
    return cs_integer(w, INT_MIN, b, n);
}

/* The grammar of descriptor `d` over the whole walk. */
static bool cs_parse(CssCounterStyleDescriptor d, CsWalk *w, CssCounterStyleValue *v, CsText *b)
{
    switch (d) {
    case CSS_CS_SYSTEM:
        return cs_system(w, v, b);
    case CSS_CS_SYMBOLS:
        /* §3.8: `<symbol>+`. */
        if (!cs_symbol(w, v, b)) return false;
        while (cs_peek(w) != NULL) {
            cst_add(b, " ");
            if (!cs_symbol(w, v, b)) return false;
        }
        return true;
    case CSS_CS_ADDITIVE_SYMBOLS:
        /* §3.8: `[ <integer [0,∞]> && <symbol> ]#`, "in order of strictly descending weight; otherwise, the
           declaration is invalid and must be ignored". */
        do {
            if (v->n_ints > 0) cst_add(b, ", ");
            if (!cs_integer_and_symbol(w, v, b)) return false;
            if (v->n_ints > 1 && v->ints[v->n_ints - 1] >= v->ints[v->n_ints - 2]) return false;
        } while (cs_comma(w));
        return true;
    case CSS_CS_NEGATIVE:
        /* §3.2: `<symbol> <symbol>?`. */
        if (!cs_symbol(w, v, b)) return false;
        if (cs_peek(w) == NULL) return true;
        cst_add(b, " ");
        return cs_symbol(w, v, b);
    case CSS_CS_PREFIX:
    case CSS_CS_SUFFIX:
        /* §3.3 and §3.4: `<symbol>`. */
        return cs_symbol(w, v, b);
    case CSS_CS_PAD:
        return cs_integer_and_symbol(w, v, b);
    case CSS_CS_RANGE: {
        /* §3.5: `[ [ <integer> | infinite ]{2} ]# | auto`; "if the lower bound of any range is higher than the
           upper bound, the entire descriptor is invalid and must be ignored". */
        const CscItem *it = cs_peek(w);
        int lo, hi;

        if (it != NULL && it->type == CSC_IDENT && cs_keyword_is(it->text, "auto")) {
            cst_add(b, "auto");
            w->at++;
            return true;
        }
        do {
            if (v->n_ints > 0) cst_add(b, ", ");
            if (!cs_bound(w, INT_MIN, b, &lo)) return false;
            cst_add(b, " ");
            if (!cs_bound(w, INT_MAX, b, &hi) || lo > hi) return false;
            cs_push_int(v, lo);
            cs_push_int(v, hi);
        } while (cs_comma(w));
        return true;
    }
    case CSS_CS_FALLBACK:
        /* §3.7: `<counter-style-name>`. */
        return cs_name(w, v, b);
    case CSS_CS_SPEAK_AS: {
        /* §3.9: `auto | bullets | numbers | words | spell-out | <counter-style-name>`, without Chrome's
           `spell-out` keyword. */
        static const char *const KW[] = { "auto", "bullets", "numbers", "words" };
        const CscItem *it = cs_peek(w);
        size_t i;

        if (it != NULL && it->type == CSC_IDENT)
            for (i = 0; i < sizeof KW / sizeof KW[0]; i++)
                if (cs_keyword_is(it->text, KW[i])) {
                    v->name = csc_copy((const lxb_char_t *)KW[i], strlen(KW[i]));
                    v->keyword = true;
                    cst_add(b, KW[i]);
                    w->at++;
                    return true;
                }
        return cs_name(w, v, b);
    }
    default:
        DFAILF("counter style descriptor %d is outside the enum", (int)d);
        return false;
    }
}

void css_counter_style_value_free(CssCounterStyleValue *v)
{
    size_t i;

    DCHECK(v != NULL, "an @counter-style descriptor value was freed through nothing");
    for (i = 0; i < v->n_symbols; i++) free(v->symbols[i].text);
    free(v->symbols);
    free(v->ints);
    free(v->name);
    free(v->text);
    memset(v, 0, sizeof *v);
}

bool css_counter_style_value_parse(CssCounterStyleDescriptor d, const char *value, size_t len,
                                   CssCounterStyleValue *out)
{
    CssCounterStyleValue v;
    CsText b = { NULL, 0, 0 };
    CscList l;
    CsWalk w;
    bool ok;

    DCHECK(value != NULL && out != NULL, "an @counter-style descriptor grammar was asked about no value");
    memset(&v, 0, sizeof v);
    if (!csc_split(value, len, &l)) return false;
    w.value = value;
    w.l = &l;
    w.at = 0;
    cst_add(&b, "");
    ok = cs_parse(d, &w, &v, &b) && w.at == l.n;
    csc_free(&l);
    if (!ok) {
        free(b.s);
        css_counter_style_value_free(&v);
        return false;
    }
    v.text = b.s;
    *out = v;
    return true;
}

bool css_counter_style_symbols_define(CssCounterStyleSystemKind system, long symbols, long additive)
{
    switch (system) {
    case CSS_CS_SYSTEM_CYCLIC:
    case CSS_CS_SYSTEM_FIXED:
    case CSS_CS_SYSTEM_SYMBOLIC:   return symbols >= 1;
    case CSS_CS_SYSTEM_ALPHABETIC:
    case CSS_CS_SYSTEM_NUMERIC:    return symbols >= 2;
    case CSS_CS_SYSTEM_ADDITIVE:   return additive >= 1;
    case CSS_CS_SYSTEM_EXTENDS:    return symbols < 0 && additive < 0;
    }
    DFAILF("counter style system %d is outside the enum", (int)system);
    return false;
}

char *css_counter_style_descriptor_value(const char *name, const char *value, size_t len)
{
    int d = css_counter_style_descriptor_of(name);
    CssCounterStyleValue v;
    char *text;

    DCHECKF(d >= 0, "`%s` is no @counter-style descriptor", name);
    if (d < 0 || !css_counter_style_value_parse((CssCounterStyleDescriptor)d, value, len, &v)) return NULL;
    text = v.text;
    v.text = NULL;
    css_counter_style_value_free(&v);
    return text;
}

char *css_counter_style_prelude_name(const char *text, size_t len, bool trim)
{
    CscList l;
    char *name = NULL;

    DCHECK(text != NULL, "an @counter-style prelude was asked about no text");
    if (!csc_split(text, len, &l)) return NULL;
    if (l.n == 1 && l.v[0].type == CSC_IDENT && (trim || !l.ws)) name = cs_style_name(l.v[0].text, true);
    csc_free(&l);
    return name;
}
