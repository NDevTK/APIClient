/* CSS Color 5 §3 "Mixing Colors: the color-mix() Function". See css_color_mix.h. */
#include <math.h>
#include <string.h>

#include <lexbor/css/css.h>
#include <lexbor/css/math/parse.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_color_interpolation.h"
#include "core/css/css_color_mix.h"
#include "core/css/css_math.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* One component value at the top level of an argument: its byte span in the input, its first token's type,
   the number a `<percentage>` token carries, and whether it is a math function. */
typedef struct {
    size_t start, end;
    lxb_css_syntax_token_type_t type;
    double pct;
    bool math;
} CcmComponent;

/* One comma-separated argument. The grammar admits at most four components in one (the method's
   `in <polar-color-space> <hue> hue`), so a fifth is recorded only as `over`, which no production matches. */
typedef struct {
    CcmComponent comp[4];
    unsigned n;
    bool over;
} CcmSegment;

/* A mix item: a colour and its percentage, `pct` negative where the author omitted it. */
typedef struct {
    CssColor color;
    double pct;
} CcmItem;

static bool ccm_name_is(const lxb_char_t *data, size_t len, const char *name)
{
    size_t i;

    if (strlen(name) != len) return false;
    for (i = 0; i < len; i++) {
        unsigned char c = data[i];

        if (c >= 'A' && c <= 'Z') c = (unsigned char)(c - 'A' + 'a');
        if (c != (unsigned char)name[i]) return false;
    }
    return true;
}

static bool ccm_opens(lxb_css_syntax_token_type_t t)
{
    return t == LXB_CSS_SYNTAX_TOKEN_FUNCTION || t == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET ||
           t == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS || t == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET;
}

static bool ccm_closes(lxb_css_syntax_token_type_t t)
{
    return t == LXB_CSS_SYNTAX_TOKEN_RS_BRACKET || t == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS ||
           t == LXB_CSS_SYNTAX_TOKEN_RC_BRACKET;
}

static void ccm_push_segment(CcmSegment **segs, size_t *n, size_t *cap)
{
    if (*n == *cap) {
        CcmSegment *g;

        *cap = *cap ? *cap * 2 : 4;
        g = lexbor_realloc(*segs, *cap * sizeof *g);
        CHECK(g != NULL, "css color-mix: OOM growing the argument list");
        *segs = g;
    }
    memset(&(*segs)[*n], 0, sizeof **segs);
    (*n)++;
}

/* The top-level arguments of the color-mix() function at the start of `text`, split on CSS Syntax 3's comma
   tokens at depth one. False where the input does not begin with that function or carries anything after its
   close; a function the input leaves unclosed ends at the input's end, as CSS Syntax 3 §5.5.10 "Consume a
   function" ends one at EOF. Each component's span ends where its last token does. */
static CssColorMixResult ccm_split(const char *text, size_t len, CcmSegment **segs, size_t *nsegs)
{
    lxb_css_syntax_tokenizer_t *tkz;
    const lxb_css_syntax_token_t *t;
    CssColorMixResult res = CSS_COLOR_MIX_FAILURE;
    CcmComponent *open = NULL;
    size_t cap = 0;
    unsigned depth = 1;

    *segs = NULL;
    *nsegs = 0;
    tkz = lxb_css_syntax_tokenizer_create();
    CHECK(tkz != NULL, "css color-mix: the CSS tokenizer allocation failed");
    CHECK(lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK, "css color-mix: the CSS tokenizer could not initialise");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)text, len);

    t = lxb_css_syntax_token_wo_ws(tkz);
    CHECK(t != NULL, "css color-mix: OOM tokenizing");
    if (t->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION ||
        !ccm_name_is(lxb_css_syntax_token_function(t)->data, lxb_css_syntax_token_function(t)->length,
                     "color-mix")) {
        res = CSS_COLOR_MIX_NOT_A_MIX;
        goto done;
    }
    lxb_css_syntax_token_consume(tkz);
    ccm_push_segment(segs, nsegs, &cap);
    for (;;) {
        lxb_css_syntax_token_type_t type;
        size_t off, tlen;
        CcmSegment *seg = &(*segs)[*nsegs - 1];

        t = lxb_css_syntax_token(tkz);
        CHECK(t != NULL, "css color-mix: OOM tokenizing");
        type = t->type;
        off = (size_t)t->offset;
        tlen = lxb_css_syntax_token_base(t)->length;
        if (type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (depth > 1) {
            DCHECK(open != NULL, "a nested block inside a color-mix() argument has no component that opened it");
            if (ccm_opens(type)) depth++;
            else if (ccm_closes(type) && --depth == 1) open->end = off + tlen;
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
            lxb_css_syntax_token_consume(tkz);
            break;
        }
        if (type == LXB_CSS_SYNTAX_TOKEN_COMMA) ccm_push_segment(segs, nsegs, &cap);
        else if (type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            if (seg->n == 4) seg->over = true;
            else {
                open = &seg->comp[seg->n++];
                open->start = off;
                open->end = off + tlen;
                open->type = type;
                if (type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) open->pct = lxb_css_syntax_token_percentage(t)->num;
                if (type == LXB_CSS_SYNTAX_TOKEN_FUNCTION)
                    open->math = lxb_css_math_function_by_name(lxb_css_syntax_token_function(t)->data,
                                                               lxb_css_syntax_token_function(t)->length) !=
                                 LXB_CSS_MATH_FUNCTION__UNDEF;
            }
            if (ccm_opens(type)) depth++;
        }
        lxb_css_syntax_token_consume(tkz);
    }
    /* An argument left open at the input's end runs to it. */
    if (depth > 1) open->end = len;
    t = lxb_css_syntax_token_wo_ws(tkz);
    CHECK(t != NULL, "css color-mix: OOM tokenizing");
    if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) res = CSS_COLOR_MIX_PARSED;

done:
    lxb_css_syntax_tokenizer_destroy(tkz);
    return res;
}

/* A `<length>` leaf inside a color-mix() percentage's math function (`calc(10% * sign(1em))`): the colour parse
   holds no element whose font a relative length resolves against. */
static CssPx ccm_length_leaf(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n; (void)unit; (void)unit_len;
    DFAIL("a color-mix() percentage's math function has a <length> leaf, and CSS Color 4 §4.5's colour parse "
          "holds no element to absolutize it against. BUILD the parse's context element (the canvas residual's "
          "step 1.2) and resolve the leaf through core/css/css_length.h against it");
    return css_px(0.0);
}

/* Component `m` as `<percentage [0,100]>`, in percent: a `<percentage>` token, whose value outside the range is
   invalid (CSS Color 5 §3.2: "Negative percentages are specifically disallowed"), or a css-values-4 §10 math
   function of that type, which §10.12 "Range Checking" clamps into the range instead. False where it is
   neither. */
static bool ccm_percentage(const char *text, const CcmComponent *m, double *out)
{
    CssMathResolver res = { ccm_length_leaf, NULL, NULL };
    CssMathValue v;
    double pct;

    if (m->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        if (!(m->pct >= 0.0 && m->pct <= 100.0)) return false;
        *out = m->pct;
        return true;
    }
    if (!m->math || !css_math_eval(text + m->start, m->end - m->start, &res, LXB_CSS_MATH_PRODUCTION_PERCENTAGE, &v))
        return false;
    DCHECK(v.tree == NULL, "a <percentage> math function kept a calculation tree, which only a percentage "
                           "resolved against another type can need");
    pct = v.pct_term ? v.pct : v.num.px;
    *out = pct < 0.0 ? 0.0 : (pct > 100.0 ? 100.0 : pct);
    return true;
}

/* An argument's colour and optional percentage: `<color> && <percentage [0,100]>?`, in either order. */
static bool ccm_item(const char *text, const CcmSegment *seg, const CssColor *current, CssColorScheme scheme,
                     CcmItem *out)
{
    const CcmComponent *col = &seg->comp[0];

    if (seg->over || seg->n == 0 || seg->n > 2) return false;
    out->pct = -1.0;
    if (seg->n == 2) {
        if (ccm_percentage(text, &seg->comp[1], &out->pct)) col = &seg->comp[0];
        else if (ccm_percentage(text, &seg->comp[0], &out->pct)) col = &seg->comp[1];
        else return false;
    }
    return css_color_parse_in(text + col->start, col->end - col->start, current, scheme, &out->color);
}

/* css-values-5 §6.1 "Normalizing Mix Percentages" with the force normalization flag set, in place over
   `items`, answering the leftover percentage. */
static double ccm_normalize(CcmItem *items, size_t n)
{
    double specified = 0.0, total = 0.0;
    size_t i, omitted = 0;

    for (i = 0; i < n; i++) {
        if (items[i].pct < 0.0) omitted++;
        else specified += items[i].pct;
    }
    if (specified > 100.0) specified = 100.0;
    for (i = 0; i < n; i++) {
        if (items[i].pct < 0.0) items[i].pct = (100.0 - specified) / (double)omitted;
        total += items[i].pct;
    }
    if (total > 0.0)
        for (i = 0; i < n; i++) items[i].pct *= 100.0 / total;
    return total < 100.0 ? 100.0 - total : 0.0;
}

CssColorMixResult css_color_mix_parse(const char *text, size_t len, const CssColor *current, CssColorScheme scheme,
                                      CssColor *out)
{
    CcmSegment *segs;
    CcmItem *items = NULL;
    size_t nsegs, first = 0, n = 0, i;
    /* §3.1 "Colorspace for mixing": "If no color interpolation method is specified, assume Oklab." */
    CssColorInterpolationMethod method = { CSS_COLOR_SPACE_OKLAB, CSS_HUE_SHORTER };
    CssColorMixResult res;
    double leftover;
    CssColor color;

    DCHECK(text != NULL && out != NULL, "css color-mix: a parse was asked of no text or into nowhere");
    res = ccm_split(text, len, &segs, &nsegs);
    if (res != CSS_COLOR_MIX_PARSED) goto done;
    res = CSS_COLOR_MIX_FAILURE;
    /* `<color-interpolation-method>? ,`: css-values-4 §2 "Value Definition Syntax" omits the comma with the
       omitted method, so a first argument opening with the ident `in` is the method. */
    if (segs[0].n > 0 && segs[0].comp[0].type == LXB_CSS_SYNTAX_TOKEN_IDENT &&
        ccm_name_is((const lxb_char_t *)text + segs[0].comp[0].start, segs[0].comp[0].end - segs[0].comp[0].start,
                    "in")) {
        const char *w[4];
        size_t wl[4];
        unsigned k;

        if (segs[0].over) goto done;
        for (k = 0; k < segs[0].n; k++) {
            if (segs[0].comp[k].type != LXB_CSS_SYNTAX_TOKEN_IDENT) goto done;
            w[k] = text + segs[0].comp[k].start;
            wl[k] = segs[0].comp[k].end - segs[0].comp[k].start;
        }
        if (css_color_interpolation_method_match(w, wl, segs[0].n, &method) != segs[0].n) goto done;
        first = 1;
    }
    if (nsegs <= first) goto done;
    items = lexbor_malloc((nsegs - first) * sizeof *items);
    CHECK(items != NULL, "css color-mix: OOM holding the mix items");
    for (i = first; i < nsegs; i++)
        if (!ccm_item(text, &segs[i], current, scheme, &items[n++])) goto done;
    /* §3.3 "Calculating the Result of color-mix". */
    leftover = ccm_normalize(items, n);
    color = items[0].color;
    if (n == 1) css_color_to_interpolation_space(&color, method.space);
    else {
        double pct = items[0].pct;

        for (i = 1; i < n; i++) {
            double combined = pct + items[i].pct;

            CssColorInterpolation ip;

            css_color_interpolation_prepare(color, items[i].color, &method, &ip);
            color = css_color_interpolation_at(&ip, combined > 0.0 ? items[i].pct / combined : 0.5);
            pct = combined;
        }
    }
    color.a *= 1.0 - leftover / 100.0;
    *out = color;
    res = CSS_COLOR_MIX_PARSED;

done:
    free(items);
    free(segs);
    return res;
}
