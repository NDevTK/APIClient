/* css-images-4 §3 "Gradients". See css_gradient.h. */
#include <ctype.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_dimension.h"
#include "core/css/css_gradient.h"
#include "core/css/css_math.h"
#include "core/css/css_numeric_value.h"
#include "core/json_buf.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

#define GRD_N(a) (sizeof(a) / sizeof((a)[0]))

/* The longest prefix group any arm of §3 admits: the radial prefix at its widest, `<radial-shape>` (1),
   `<length-percentage>{2}` (2), `at` (1), a four-component `<position>` (4) and `in oklch longer hue` (4). A
   longer group matches no production, so refusing it is the grammar's answer and not a cap. */
#define GRD_MAX_WORDS 12

/* ---- spans ------------------------------------------------------------------------------------------------ */

/* CSS Syntax §4 makes an ident and a function name ASCII case-insensitive. */
static bool grd_word_is(const char *w, size_t n, const char *kw)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (kw[i] == '\0' || (char)tolower((unsigned char)w[i]) != kw[i]) return false;
    return kw[n] == '\0';
}

static void grd_trim(const char **s, size_t *n)
{
    while (*n > 0 && isspace((unsigned char)(*s)[0])) { (*s)++; (*n)--; }
    while (*n > 0 && isspace((unsigned char)(*s)[*n - 1])) (*n)--;
}

/* The next top-level comma group of a function's arguments, as a cursor: a stop list has no length limit. A
   comma inside parentheses or quotes is not a separator. Past the end marks exhaustion, so a trailing comma
   yields a final empty group and `linear-gradient(red,)` is refused. */
static bool grd_next_group(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len)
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

/* The component values of one group; -1 when there are more than `max`, which no production admits. */
static int grd_words(const char *v, size_t n, const char **w, size_t *wl, int max)
{
    int cnt = 0;
    size_t i = 0;

    while (i < n) {
        size_t s;
        int depth = 0;
        char quote = 0;

        while (i < n && isspace((unsigned char)v[i])) i++;
        if (i >= n) break;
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
            } else if (depth == 0 && isspace((unsigned char)c)) {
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

/* A span copied to a NUL-terminated string, for the entries core/css/css_length.h states over one. OWNED. */
static char *grd_cstr(const char *w, size_t n)
{
    char *s = lexbor_malloc(n + 1);

    CHECK(s != NULL, "css gradient: OOM copying a component value");
    memcpy(s, w, n);
    s[n] = '\0';
    return s;
}

/* css-values-4 §5.6's `<length-percentage>`, or §6's `<length>` when `percentage_too` is false. */
static bool grd_length_predicate(const char *w, size_t n, bool percentage_too)
{
    char *probe = grd_cstr(w, n);
    bool ok = percentage_too ? css_length_is_length_percentage(probe) : css_length_is_length(probe);

    free(probe);
    return ok;
}

/* `<radial-size>`'s `[0,∞]`: a negative literal is invalid (css-values-4 §5.1), a math function is clamped at
   computed-value time instead (§9.1). */
static bool grd_nonneg(const char *w, size_t n, bool percentage_too)
{
    if (n > 0 && w[0] == '-' && !css_math_is_lone_function(w, n)) return false;
    return grd_length_predicate(w, n, percentage_too);
}

/* CSS Syntax 3 §4.3.3's number at the start of a span, as the offset its unit would start at; 0 for none. */
static size_t grd_number_end(const char *w, size_t n)
{
    size_t i = 0;
    bool digits = false;

    if (i < n && (w[i] == '+' || w[i] == '-')) i++;
    while (i < n && isdigit((unsigned char)w[i])) { i++; digits = true; }
    if (i < n && w[i] == '.') {
        i++;
        while (i < n && isdigit((unsigned char)w[i])) { i++; digits = true; }
    }
    if (!digits) return 0;
    if (i < n && (w[i] == 'e' || w[i] == 'E')) {
        size_t j = i + 1;
        bool exp = false;

        if (j < n && (w[j] == '+' || w[j] == '-')) j++;
        while (j < n && isdigit((unsigned char)w[j])) { j++; exp = true; }
        if (exp) i = j;
    }
    return i;
}

/* css-values-4 §7.1's `<angle>`: a dimension in deg, grad, rad or turn, or a math function typed `<angle>`. */
static bool grd_is_angle(const char *w, size_t n)
{
    size_t u;

    if (css_math_is_lone_function(w, n)) return css_math_matches(w, n, LXB_CSS_MATH_PRODUCTION_ANGLE);
    u = grd_number_end(w, n);
    return u > 0 && u < n && css_angle_unit(w + u, n - u);
}

/* §5.6's `<angle-percentage>`. A math function is asked as the one production, since its calculation context
   is what types a percentage inside it. */
static bool grd_is_angle_percentage(const char *w, size_t n)
{
    size_t u;

    if (css_math_is_lone_function(w, n)) return css_math_matches(w, n, LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE);
    u = grd_number_end(w, n);
    if (u == 0 || u >= n) return false;
    if (n - u == 1 && w[u] == '%') return true;
    return css_angle_unit(w + u, n - u);
}

/* The `<zero>` §3.1 and §3.3.1 write beside `<angle>`: "The unit identifier may be omitted if the <angle> is
   zero." */
static bool grd_is_zero(const char *w, size_t n)
{
    size_t i = 0;
    bool digit = false;

    if (n == 0) return false;
    if (w[0] == '+' || w[0] == '-') i = 1;
    for (; i < n; i++) {
        if (w[i] == '0') digit = true;
        else if (w[i] != '.') return false;
    }
    return digit;
}

/* ---- the grammar ------------------------------------------------------------------------------------------ */

/* §3.5.1: the two stop lists are "exactly identical in structure", differing only in their position type. */
typedef bool (*GrdPositionFn)(const char *w, size_t n);

static bool grd_pos_length(const char *w, size_t n)
{
    return grd_length_predicate(w, n, true);
}

/* `<angle-percentage> | <zero>`, both angular productions' arms. */
static bool grd_pos_angle(const char *w, size_t n)
{
    return grd_is_angle_percentage(w, n) || grd_is_zero(w, n);
}

static void grd_push(CssGradientSyntax *g, size_t *cap, CssGradientSpan color, CssGradientSpan pos)
{
    if (g->nstops == *cap) {
        size_t c = *cap ? *cap * 2 : 4;
        CssGradientStopSyntax *v = lexbor_realloc(g->stops, c * sizeof *v);

        CHECK(v != NULL, "css gradient: OOM growing a stop list");
        g->stops = v;
        *cap = c;
    }
    g->stops[g->nstops].color = color;
    g->stops[g->nstops].pos = pos;
    g->nstops++;
}

/* §3.5.1's `<color-stop-list> = <linear-color-stop> , [ <linear-color-hint>? , <linear-color-stop> ]#?` and
   its angular twin, read from comma group `pos` on: a hint never starts or ends the list and never follows a
   hint. One stop is a list (css-images-4's `#?`; Chrome 155 accepts `linear-gradient(red)`). A stop's second
   position is split into a second stop. */
static bool grd_stop_list(const char *text, size_t len, size_t pos, GrdPositionFn posfn, CssGradientSyntax *g)
{
    size_t cap = 0, stops = 0;
    bool hint = false;
    const char *grp;
    size_t gl;

    while (grd_next_group(text, len, &pos, &grp, &gl)) {
        const char *w[3];
        size_t wl[3];
        int n = grd_words(grp, gl, w, wl, 3), i;
        CssColor probe;

        if (n >= 1 && css_color_parse(w[0], wl[0], &probe)) {
            CssGradientSpan color = { w[0], wl[0] }, none = { NULL, 0 };

            for (i = 1; i < n; i++)
                if (!posfn(w[i], wl[i])) return false;
            if (n == 1) grd_push(g, &cap, color, none);
            for (i = 1; i < n; i++) grd_push(g, &cap, color, (CssGradientSpan){ w[i], wl[i] });
            stops++;
            hint = false;
            continue;
        }
        if (n == 1 && !hint && stops >= 1 && posfn(w[0], wl[0])) {
            grd_push(g, &cap, (CssGradientSpan){ NULL, 0 }, (CssGradientSpan){ w[0], wl[0] });
            hint = true;
            continue;
        }
        return false;
    }
    return stops >= 1 && !hint;
}

/* A family's prefix over the components of the first group: how many it consumed, 0 for absent, -1 for a
   term present and malformed (a `to` with no side, an `at` with no position), which must not be retried as a
   colour stop. */
typedef int (*GrdPrefixFn)(const char *const *w, const size_t *wl, int n, CssGradientSyntax *g);

/* §3.1's `[ <angle> | <zero> | to <side-or-corner> ]`, `<side-or-corner> = [left | right] || [top | bottom]`.
   The two-keyword corner is tried first, which is `||` read greedily. */
static int grd_linear_direction(const char *const *w, const size_t *wl, int n, CssGradientSyntax *g)
{
    int i, k;

    if (n >= 1 && (grd_is_angle(w[0], wl[0]) || grd_is_zero(w[0], wl[0]))) {
        g->angle = (CssGradientSpan){ w[0], wl[0] };
        return 1;
    }
    if (n < 1 || !grd_word_is(w[0], wl[0], "to")) return 0;
    for (k = n >= 3 ? 2 : 1; k >= 1; k--) {
        CssGradientSide h = CSS_GRADIENT_SIDE_NONE, v = CSS_GRADIENT_SIDE_NONE;
        bool ok = n >= 1 + k;

        for (i = 1; ok && i <= k; i++) {
            if (h == CSS_GRADIENT_SIDE_NONE && grd_word_is(w[i], wl[i], "left")) h = CSS_GRADIENT_SIDE_START;
            else if (h == CSS_GRADIENT_SIDE_NONE && grd_word_is(w[i], wl[i], "right")) h = CSS_GRADIENT_SIDE_END;
            else if (v == CSS_GRADIENT_SIDE_NONE && grd_word_is(w[i], wl[i], "top")) v = CSS_GRADIENT_SIDE_START;
            else if (v == CSS_GRADIENT_SIDE_NONE && grd_word_is(w[i], wl[i], "bottom")) v = CSS_GRADIENT_SIDE_END;
            else ok = false;
        }
        if (ok) {
            g->to_h = h;
            g->to_v = v;
            return 1 + k;
        }
    }
    return -1;
}

/* `at <position>` from component `i`; css-values-4 §8.3's Note refuses the three-value form outside
   `background-position`. Answers the index after it, or -1. */
static int grd_at(const char *const *w, const size_t *wl, int n, int i, CssGradientSyntax *g)
{
    unsigned took;

    if (i >= n || !grd_word_is(w[i], wl[i], "at")) return i;
    i++;
    took = css_position_match(w + i, wl + i, (unsigned)(n - i), false, &g->at);
    if (took == 0) return -1;
    g->has_at = true;
    return i + (int)took;
}

/* css-images-3 §3.2.1's `[ <radial-shape> || <radial-size> ]? [ at <position> ]?`, with its expanded grammar's
   pairing: `circle` takes one `<length>`, `ellipse` two `<length-percentage>`s, and an omitted shape is the
   one the size implies. Chrome 155 refuses `circle 10px 20px`, `circle 10%` and `ellipse 10px` (paint4-chrome/
   grad3-chrome155.txt). The two-value size is tried first, which is `{2}` read greedily. */
static int grd_radial_shape_size_at(const char *const *w, const size_t *wl, int n, CssGradientSyntax *g)
{
    static const struct { const char *kw; CssGradientExtent e; } EXTENT[] = {
        { "closest-side", CSS_GRADIENT_EXTENT_CLOSEST_SIDE },
        { "closest-corner", CSS_GRADIENT_EXTENT_CLOSEST_CORNER },
        { "farthest-side", CSS_GRADIENT_EXTENT_FARTHEST_SIDE },
        { "farthest-corner", CSS_GRADIENT_EXTENT_FARTHEST_CORNER },
    };
    bool sized = false;
    int i = 0;
    size_t k;

    while (i < n) {
        if (g->shape == CSS_GRADIENT_SHAPE_NONE && grd_word_is(w[i], wl[i], "circle")) {
            g->shape = CSS_GRADIENT_SHAPE_CIRCLE;
            i++;
            continue;
        }
        if (g->shape == CSS_GRADIENT_SHAPE_NONE && grd_word_is(w[i], wl[i], "ellipse")) {
            g->shape = CSS_GRADIENT_SHAPE_ELLIPSE;
            i++;
            continue;
        }
        if (sized) break;
        for (k = 0; k < GRD_N(EXTENT); k++)
            if (grd_word_is(w[i], wl[i], EXTENT[k].kw)) break;
        if (k < GRD_N(EXTENT)) {
            g->extent = EXTENT[k].e;
        } else if (i + 1 < n && grd_nonneg(w[i], wl[i], true) && grd_nonneg(w[i + 1], wl[i + 1], true)) {
            g->size[0] = (CssGradientSpan){ w[i], wl[i] };
            g->size[1] = (CssGradientSpan){ w[i + 1], wl[i + 1] };
            i++;
        } else if (grd_nonneg(w[i], wl[i], false)) {
            g->size[0] = (CssGradientSpan){ w[i], wl[i] };
        } else {
            break;
        }
        sized = true;
        i++;
    }
    if (g->shape == CSS_GRADIENT_SHAPE_CIRCLE && g->size[1].n > 0) return -1;
    if (g->shape == CSS_GRADIENT_SHAPE_ELLIPSE && g->size[0].n > 0 && g->size[1].n == 0) return -1;
    return grd_at(w, wl, n, i, g);
}

/* §3.3.1's `[ from [ <angle> | <zero> ] ]? [ at <position> ]?`, a sequence: `at ... from ...` is refused. */
static int grd_conic_from_at(const char *const *w, const size_t *wl, int n, CssGradientSyntax *g)
{
    int i = 0;

    if (i < n && grd_word_is(w[i], wl[i], "from")) {
        if (i + 1 >= n || !(grd_is_angle(w[i + 1], wl[i + 1]) || grd_is_zero(w[i + 1], wl[i + 1]))) return -1;
        g->angle = (CssGradientSpan){ w[i + 1], wl[i + 1] };
        i += 2;
    }
    return grd_at(w, wl, n, i, g);
}

/* `[ <family prefix> || <color-interpolation-method> ]` over one comma group, which must be consumed whole;
   the method is tried at both ends. An empty group is `linear-gradient(, red)`, refused. */
static bool grd_prefix(const char *grp, size_t gl, GrdPrefixFn prefix, CssGradientSyntax *g)
{
    const char *w[GRD_MAX_WORDS];
    size_t wl[GRD_MAX_WORDS];
    int n = grd_words(grp, gl, w, wl, GRD_MAX_WORDS), i, took;
    unsigned method, after = 0;
    CssColorInterpolationMethod m;

    if (n <= 0) return false;
    method = css_color_interpolation_method_match(w, wl, (unsigned)n, &m);
    i = (int)method;
    took = prefix(w + i, wl + i, n - i, g);
    if (took < 0) return false;
    i += took;
    if (method == 0 && i < n) after = css_color_interpolation_method_match(w + i, wl + i, (unsigned)(n - i), &m);
    i += (int)after;
    g->has_method = method > 0 || after > 0;
    if (g->has_method) g->method = m;
    return i == n;
}

bool css_gradient_parse(const char *text, size_t len, CssGradientSyntax *out)
{
    static const struct { const char *name; CssGradientType type; bool repeating; } NOTATION[] = {
        { "linear-gradient", CSS_GRADIENT_LINEAR, false },
        { "repeating-linear-gradient", CSS_GRADIENT_LINEAR, true },
        { "radial-gradient", CSS_GRADIENT_RADIAL, false },
        { "repeating-radial-gradient", CSS_GRADIENT_RADIAL, true },
        { "conic-gradient", CSS_GRADIENT_CONIC, false },
        { "repeating-conic-gradient", CSS_GRADIENT_CONIC, true },
    };
    GrdPrefixFn prefix;
    GrdPositionFn posfn;
    CssGradientSyntax g, tried;
    const char *args, *grp;
    size_t name_len, args_len, gl, cursor = 0, k;
    bool ok;

    DCHECK(text != NULL && out != NULL, "css gradient: a parse of no text or into nowhere");
    grd_trim(&text, &len);
    if (len < 3 || text[len - 1] != ')') return false;
    for (name_len = 0; name_len < len && text[name_len] != '('; name_len++) {}
    if (name_len == 0 || name_len >= len) return false;
    for (k = 0; k < GRD_N(NOTATION); k++)
        if (grd_word_is(text, name_len, NOTATION[k].name)) break;
    if (k == GRD_N(NOTATION)) return false;
    memset(&g, 0, sizeof g);
    g.type = NOTATION[k].type;
    g.repeating = NOTATION[k].repeating;
    prefix = g.type == CSS_GRADIENT_LINEAR ? grd_linear_direction
           : g.type == CSS_GRADIENT_RADIAL ? grd_radial_shape_size_at : grd_conic_from_at;
    /* §3.5.1: the linear and radial lists take `<length-percentage>`, the conic list `<angle-percentage>`. */
    posfn = g.type == CSS_GRADIENT_CONIC ? grd_pos_angle : grd_pos_length;
    args = text + name_len + 1;
    args_len = len - name_len - 2;
    if (!grd_next_group(args, args_len, &cursor, &grp, &gl)) return false;
    /* The prefix group is optional and no arm of any prefix is a `<color>`, so the first group is either the
       prefix or the first stop. A prefix that fails leaves no field written. */
    tried = g;
    if (grd_prefix(grp, gl, prefix, &tried)) {
        g = tried;
        ok = grd_stop_list(args, args_len, cursor, posfn, &g);
    } else {
        ok = grd_stop_list(args, args_len, 0, posfn, &g);
    }
    if (!ok) {
        css_gradient_syntax_free(&g);
        return false;
    }
    *out = g;
    return true;
}

void css_gradient_syntax_free(CssGradientSyntax *g)
{
    free(g->stops);
    g->stops = NULL;
    g->nstops = 0;
}

/* ---- the computed value ----------------------------------------------------------------------------------- */

static CssLength grd_pct_length(double pct)
{
    CssLength l;

    memset(&l, 0, sizeof l);
    l.kind = CSS_LENGTH_PERCENTAGE;
    l.px = css_px(0.0);
    l.pct = pct;
    l.keyword = CSS_KEYWORD_INVALID;
    return l;
}

static bool grd_length(const CssGradientContext *ctx, CssGradientSpan s, CssLength *out)
{
    char *t = grd_cstr(s.p, s.n);
    bool ok = css_length_parse(ctx->realm, ctx->font, t, CSS_KEYWORDS_NONE, out);

    free(t);
    return ok;
}

static CssMathResolver grd_resolver(const CssGradientContext *ctx, CssLengthMathLeaves *leaves)
{
    CssMathResolver r;

    leaves->realm = ctx->realm;
    leaves->font = ctx->font;
    r.length_px = css_length_math_leaf;
    r.ctx = leaves;
    r.realm = ctx->realm;
    return r;
}

/* A literal `<angle>` dimension in degrees, through css-values-4 §5.4.1's canonical-unit table. */
static bool grd_dimension_deg(CssGradientSpan s, double *deg)
{
    size_t u = grd_number_end(s.p, s.n);
    const char *canon;
    double per;
    char *num;

    if (u == 0 || u >= s.n || !css_numeric_canonical(s.p + u, s.n - u, &per, &canon)) return false;
    DCHECKF(strcmp(canon, "deg") == 0, "an <angle> unit `%.*s` whose canonical unit is `%s`", (int)(s.n - u),
            s.p + u, canon);
    num = grd_cstr(s.p, u);
    *deg = strtod(num, NULL) * per;
    free(num);
    return true;
}

/* An `<angle> | <zero>` in degrees: computed angles serialize in the canonical unit (Chrome 155 writes
   `0.25turn` as `90deg` and `calc(90deg + 0.5turn)` as `270deg`). */
static bool grd_angle(const CssGradientContext *ctx, CssGradientSpan s, double *deg)
{
    if (grd_is_zero(s.p, s.n)) { *deg = 0.0; return true; }
    if (css_math_is_lone_function(s.p, s.n)) {
        CssLengthMathLeaves leaves;
        CssMathResolver res = grd_resolver(ctx, &leaves);
        CssMathValue v;

        if (!css_math_eval(s.p, s.n, &res, LXB_CSS_MATH_PRODUCTION_ANGLE, &v)) return false;
        DCHECK(v.tree == NULL && !v.pct_term, "an <angle> math function kept a percentage term");
        *deg = v.num.px;
        return true;
    }
    return grd_dimension_deg(s, deg);
}

/* A conic stop position, `<angle-percentage> | <zero>`. A math function mixing an angle and a percentage is
   resolved against 360deg, as Chrome 155 does (`calc(10deg + 10%)` computes to `46deg`, paint4-chrome/
   grad2-chrome155.txt); one that is a percentage alone stays one. */
static bool grd_conic_position(const CssGradientContext *ctx, CssGradientSpan s, CssGradientPosition *out)
{
    size_t u;

    out->present = true;
    out->is_pct = false;
    out->deg = out->pct = 0.0;
    if (grd_is_zero(s.p, s.n)) return true;
    if (css_math_is_lone_function(s.p, s.n)) {
        CssLengthMathLeaves leaves;
        CssMathResolver res = grd_resolver(ctx, &leaves);
        CssMathValue v;

        if (!css_math_eval(s.p, s.n, &res, LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE, &v)) return false;
        if (v.tree != NULL) {
            out->deg = css_math_tree_resolve(v.tree, css_px(360.0)).px;
        } else if (css_math_matches(s.p, s.n, LXB_CSS_MATH_PRODUCTION_PERCENTAGE)) {
            out->is_pct = true;
            out->pct = v.pct;
        } else {
            out->deg = v.num.px + (v.pct_term ? v.pct * 3.6 : 0.0);
        }
        return true;
    }
    u = grd_number_end(s.p, s.n);
    if (u > 0 && s.n - u == 1 && s.p[u] == '%') {
        char *num = grd_cstr(s.p, u);

        out->is_pct = true;
        out->pct = strtod(num, NULL);
        free(num);
        return true;
    }
    return grd_dimension_deg(s, &out->deg);
}

/* One axis of `at <position>`'s computed value: a keyword is a percentage, an offset from the near edge is the
   offset, and one from the far edge is 100% less it (Chrome 155: `at right 10px bottom 20%` computes to
   `at calc(100% - 10px) 80%`). */
static bool grd_axis(const CssGradientContext *ctx, const char *kw, const char *off, size_t off_len, CssLength *out)
{
    bool far = kw != NULL && (strcmp(kw, "right") == 0 || strcmp(kw, "bottom") == 0);
    CssLength len;

    if (off == NULL) {
        DCHECK(kw != NULL, "a <position> axis with neither a keyword nor an offset");
        *out = grd_pct_length(strcmp(kw, "center") == 0 ? 50.0 : far ? 100.0 : 0.0);
        return true;
    }
    if (!grd_length(ctx, (CssGradientSpan){ off, off_len }, &len)) return false;
    if (far) {
        switch (len.kind) {
        case CSS_LENGTH_PERCENTAGE:
            len.pct = 100.0 - len.pct;
            break;
        case CSS_LENGTH_ABSOLUTE:
            len.kind = CSS_LENGTH_CALCULATED;
            len.pct = 100.0;
            len.px = css_px_scale(len.px, -1.0);
            break;
        case CSS_LENGTH_CALCULATED:
            if (len.tree != NULL) {
                DFAIL("a far-edge <position> offset is a calculation tree; subtracting it from 100% needs "
                      "css_math.h to build a Sum node over the tree");
                return false;
            }
            len.pct = 100.0 - len.pct;
            len.px = css_px_scale(len.px, -1.0);
            break;
        case CSS_LENGTH_KEYWORD:
            DFAIL("css_length_parse answered a keyword with CSS_KEYWORDS_NONE");
            return false;
        }
    }
    *out = len;
    return true;
}

bool css_gradient_compute(const CssGradientSyntax *g, const CssGradientContext *ctx, CssGradient *out)
{
    CssGradient r;
    size_t i;

    DCHECK(g != NULL && ctx != NULL && ctx->font != NULL && ctx->current != NULL && out != NULL,
           "css gradient: a computed value asked with no syntax, context or destination");
    memset(&r, 0, sizeof r);
    r.type = g->type;
    r.repeating = g->repeating;
    r.to_h = g->to_h;
    r.to_v = g->to_v;
    r.shape = g->shape;
    r.extent = g->extent;
    r.has_method = g->has_method;
    r.method = g->method;
    if (g->angle.n > 0) {
        r.has_angle = true;
        if (!grd_angle(ctx, g->angle, &r.angle_deg)) return false;
    }
    for (i = 0; i < 2 && g->size[i].n > 0; i++) {
        if (!grd_length(ctx, g->size[i], &r.size[i])) return false;
        /* css-values-4 §9.1: a math function out of `[0,∞]` is clamped at computed-value time (Chrome 155
           writes `calc(-10px)` as `0px`); one with a percentage is clamped where it resolves. */
        if (r.size[i].kind == CSS_LENGTH_ABSOLUTE) r.size[i].px = css_px_max(r.size[i].px, css_px(0.0));
        r.nsize++;
    }
    if (g->has_at) {
        r.has_at = true;
        if (!grd_axis(ctx, g->at.h_kw, g->at.h_off, g->at.h_off_len, &r.at[0])) return false;
        if (!grd_axis(ctx, g->at.v_kw, g->at.v_off, g->at.v_off_len, &r.at[1])) return false;
    }
    r.stops = lexbor_malloc(g->nstops * sizeof *r.stops);
    CHECK(r.stops != NULL, "css gradient: OOM holding computed stops");
    for (i = 0; i < g->nstops; i++) {
        const CssGradientStopSyntax *s = &g->stops[i];
        CssGradientStop *c = &r.stops[r.nstops];
        bool ok = true;

        memset(c, 0, sizeof *c);
        c->hint = s->color.n == 0;
        if (!c->hint) {
            ok = css_color_parse_in(s->color.p, s->color.n, ctx->current, &c->color);
            c->srgb_interpolating = css_color_is_currentcolor(s->color.p, s->color.n) || c->color.legacy_srgb;
        }
        if (ok && s->pos.n > 0) {
            if (g->type == CSS_GRADIENT_CONIC) {
                ok = grd_conic_position(ctx, s->pos, &c->pos);
            } else {
                c->pos.present = true;
                ok = grd_length(ctx, s->pos, &c->pos.len);
            }
        }
        if (!ok) {
            css_gradient_free(&r);
            return false;
        }
        r.nstops++;
    }
    *out = r;
    return true;
}

void css_gradient_free(CssGradient *g)
{
    free(g->stops);
    g->stops = NULL;
    g->nstops = 0;
}

/* ---- serialization ---------------------------------------------------------------------------------------- */

/* css-color-4 §13.3: whether every stop is sRGB-interpolating, which picks §3.5.2's default space. */
static bool grd_all_srgb_interpolating(const CssGradient *g)
{
    size_t i;

    for (i = 0; i < g->nstops; i++)
        if (!g->stops[i].hint && !g->stops[i].srgb_interpolating) return false;
    return true;
}

CssColorInterpolationMethod css_gradient_interpolation_method(const CssGradient *g)
{
    CssColorInterpolationMethod m;

    if (g->has_method) return g->method;
    m.space = grd_all_srgb_interpolating(g) ? CSS_COLOR_SPACE_SRGB : CSS_COLOR_SPACE_OKLAB;
    m.hue = CSS_HUE_SHORTER;
    return m;
}

static void grd_put(JsonBuf *b, bool *wrote, const char *s)
{
    if (*wrote) json_buf_raw(b, " ");
    json_buf_raw(b, s);
    *wrote = true;
}

static void grd_put_owned(JsonBuf *b, bool *wrote, char *s)
{
    grd_put(b, wrote, s);
    free(s);
}

static bool grd_is_pct(const CssLength *l, double pct)
{
    return l->kind == CSS_LENGTH_PERCENTAGE && l->pct == pct;
}

/* `at <position>`, omitted at its default of 50% 50% (Blink's PositionCSSValueIsDefault). */
static void grd_put_at(JsonBuf *b, bool *wrote, const CssGradient *g)
{
    if (!g->has_at || (grd_is_pct(&g->at[0], 50.0) && grd_is_pct(&g->at[1], 50.0))) return;
    grd_put(b, wrote, "at");
    grd_put_owned(b, wrote, css_length_serialize(&g->at[0]));
    grd_put_owned(b, wrote, css_length_serialize(&g->at[1]));
}

/* `in <space> [<hue> hue]`, omitted at its default: sRGB when every stop is sRGB-interpolating, Oklab otherwise
   (Blink's ShouldSerializeColorSpace; Chrome 155 writes `in oklab` beside legacy stops and drops it beside a
   lab() one). A shorter hue is the default and is not written. */
static void grd_put_method(JsonBuf *b, bool *wrote, const CssGradient *g)
{
    static const char *const HUE[] = { NULL, "longer hue", "increasing hue", "decreasing hue" };
    bool legacy = grd_all_srgb_interpolating(g);

    if (!g->has_method) return;
    if (!legacy && g->method.space == CSS_COLOR_SPACE_OKLAB && g->method.hue == CSS_HUE_SHORTER) return;
    if (legacy && g->method.space == CSS_COLOR_SPACE_SRGB) return;
    grd_put(b, wrote, "in");
    grd_put(b, wrote, css_color_space_name(g->method.space));
    if (g->method.hue != CSS_HUE_SHORTER && css_color_space_hue_index(g->method.space) >= 0)
        grd_put(b, wrote, HUE[g->method.hue]);
}

char *css_gradient_serialize(const CssGradient *g)
{
    static const char *const EXTENT[] = { NULL, "closest-side", "closest-corner", "farthest-side",
                                          "farthest-corner" };
    static const char *const NAME[] = { "linear-gradient(", "radial-gradient(", "conic-gradient(" };
    JsonBuf b = { 0 };
    bool wrote = false;
    size_t i;

    DCHECK(g != NULL && (unsigned)g->type < GRD_N(NAME), "css gradient: a serialization of no gradient");
    if (g->repeating) json_buf_raw(&b, "repeating-");
    json_buf_raw(&b, NAME[g->type]);
    switch (g->type) {
    case CSS_GRADIENT_LINEAR:
        /* Blink writes an angle unless it is 180deg and a `to` unless it is `to bottom`, the defaults. */
        if (g->has_angle && g->angle_deg != 180.0) {
            grd_put_owned(&b, &wrote, css_length_serialize_number(g->angle_deg, "deg"));
        } else if (!g->has_angle && (g->to_h != CSS_GRADIENT_SIDE_NONE || g->to_v != CSS_GRADIENT_SIDE_NONE) &&
                   !(g->to_h == CSS_GRADIENT_SIDE_NONE && g->to_v == CSS_GRADIENT_SIDE_END)) {
            grd_put(&b, &wrote, "to");
            if (g->to_h != CSS_GRADIENT_SIDE_NONE)
                grd_put(&b, &wrote, g->to_h == CSS_GRADIENT_SIDE_START ? "left" : "right");
            if (g->to_v != CSS_GRADIENT_SIDE_NONE)
                grd_put(&b, &wrote, g->to_v == CSS_GRADIENT_SIDE_START ? "top" : "bottom");
        }
        break;
    case CSS_GRADIENT_RADIAL:
        /* Blink writes `circle` only where the size would not imply it, and drops `ellipse` and
           `farthest-corner`, the defaults. */
        if (g->shape == CSS_GRADIENT_SHAPE_CIRCLE && (g->extent != CSS_GRADIENT_EXTENT_NONE || g->nsize == 0))
            grd_put(&b, &wrote, "circle");
        if (g->extent != CSS_GRADIENT_EXTENT_NONE && g->extent != CSS_GRADIENT_EXTENT_FARTHEST_CORNER)
            grd_put(&b, &wrote, EXTENT[g->extent]);
        for (i = 0; i < g->nsize; i++) grd_put_owned(&b, &wrote, css_length_serialize(&g->size[i]));
        grd_put_at(&b, &wrote, g);
        break;
    case CSS_GRADIENT_CONIC:
        if (g->has_angle && g->angle_deg != 0.0) {
            grd_put(&b, &wrote, "from");
            grd_put_owned(&b, &wrote, css_length_serialize_number(g->angle_deg, "deg"));
        }
        grd_put_at(&b, &wrote, g);
        break;
    }
    grd_put_method(&b, &wrote, g);
    for (i = 0; i < g->nstops; i++) {
        const CssGradientStop *s = &g->stops[i];
        bool item = false;

        if (wrote) json_buf_raw(&b, ", ");
        wrote = true;
        if (!s->hint) {
            char text[CSS_COLOR_FUNCTION_MAX];

            css_color_serialize_computed(&s->color, text);
            grd_put(&b, &item, text);
        }
        if (s->pos.present) {
            if (g->type != CSS_GRADIENT_CONIC) grd_put_owned(&b, &item, css_length_serialize(&s->pos.len));
            else if (s->pos.is_pct) grd_put_owned(&b, &item, css_length_serialize_pct(s->pos.pct));
            else grd_put_owned(&b, &item, css_length_serialize_number(s->pos.deg, "deg"));
        }
    }
    json_buf_raw(&b, ")");
    return json_buf_take(&b);
}

/* ---- the used value --------------------------------------------------------------------------------------- */

static double grd_resolve(CssLength len, double basis)
{
    return css_length_resolve_pct(len, css_px(basis)).px;
}

/* §3.1.1: the direction's bearing in degrees, 0 up and clockwise. A corner's line is perpendicular to the
   diagonal joining the two neighbouring corners, pointing into the corner's quadrant. */
static double grd_linear_bearing(const CssGradient *g, double w, double h)
{
    double sh = g->to_h == CSS_GRADIENT_SIDE_END ? 1.0 : -1.0, sv = g->to_v == CSS_GRADIENT_SIDE_END ? 1.0 : -1.0;

    if (g->has_angle) return g->angle_deg;
    if (g->to_h == CSS_GRADIENT_SIDE_NONE && g->to_v == CSS_GRADIENT_SIDE_NONE) return 180.0;
    if (g->to_h == CSS_GRADIENT_SIDE_NONE) return sv > 0 ? 180.0 : 0.0;
    if (g->to_v == CSS_GRADIENT_SIDE_NONE) return sh > 0 ? 90.0 : 270.0;
    return atan2(sh * h, -(sv * w)) * 180.0 / M_PI;
}

/* css-images-3 §3.2.1's ending shape for an extent keyword: a side size per axis, and for a corner the ellipse
   with the side keyword's aspect ratio through that corner (a circle's radius is the corner's distance). */
static void grd_radial_extent(const CssGradient *g, bool circle, double w, double h, double cx, double cy,
                              double *rx, double *ry)
{
    CssGradientExtent e = g->extent == CSS_GRADIENT_EXTENT_NONE ? CSS_GRADIENT_EXTENT_FARTHEST_CORNER : g->extent;
    bool farthest = e == CSS_GRADIENT_EXTENT_FARTHEST_SIDE || e == CSS_GRADIENT_EXTENT_FARTHEST_CORNER;
    double dl = fabs(cx), dr = fabs(w - cx), dt = fabs(cy), db = fabs(h - cy);
    double sx = farthest ? fmax(dl, dr) : fmin(dl, dr), sy = farthest ? fmax(dt, db) : fmin(dt, db);

    if (e == CSS_GRADIENT_EXTENT_CLOSEST_SIDE || e == CSS_GRADIENT_EXTENT_FARTHEST_SIDE) {
        if (circle) sx = sy = farthest ? fmax(sx, sy) : fmin(sx, sy);
        *rx = sx;
        *ry = sy;
        return;
    }
    /* The corner the keyword names is the one at distance (sx, sy): the nearest corner's two offsets are each
       axis's nearest side, and the farthest corner's the farthest. */
    if (circle) {
        *rx = *ry = hypot(sx, sy);
    } else if (sx == 0.0 || sy == 0.0) {
        *rx = sx;
        *ry = sy;
    } else {
        *rx = sx * M_SQRT2;
        *ry = sy * M_SQRT2;
    }
}

void css_gradient_used(const CssGradient *g, double w, double h, CssGradientUsed *out)
{
    CssGradientUsed u;
    double length = 0.0, bearing;
    size_t i, j, prev, colours = 0;
    bool *given;

    DCHECK(g != NULL && out != NULL && g->nstops >= 1, "css gradient: a used value of no gradient");
    DCHECKF(isfinite(w) && isfinite(h) && w >= 0.0 && h >= 0.0, "a gradient box of %g x %g", w, h);
    memset(&u, 0, sizeof u);
    u.type = g->type;
    u.repeating = g->repeating;
    u.method = css_gradient_interpolation_method(g);
    if (g->type == CSS_GRADIENT_LINEAR) {
        bearing = grd_linear_bearing(g, w, h) * M_PI / 180.0;
        u.ux = sin(bearing);
        u.uy = -cos(bearing);
        length = fabs(w * u.ux) + fabs(h * u.uy);
        u.x0 = w / 2.0 - u.ux * length / 2.0;
        u.y0 = h / 2.0 - u.uy * length / 2.0;
    } else {
        u.x0 = g->has_at ? grd_resolve(g->at[0], w) : w / 2.0;
        u.y0 = g->has_at ? grd_resolve(g->at[1], h) : h / 2.0;
    }
    if (g->type == CSS_GRADIENT_RADIAL) {
        bool circle = g->shape == CSS_GRADIENT_SHAPE_CIRCLE || (g->shape == CSS_GRADIENT_SHAPE_NONE && g->nsize == 1);

        if (g->nsize == 1) {
            u.rx = u.ry = fmax(0.0, grd_resolve(g->size[0], w));
        } else if (g->nsize == 2) {
            u.rx = fmax(0.0, grd_resolve(g->size[0], w));
            u.ry = fmax(0.0, grd_resolve(g->size[1], h));
        } else {
            grd_radial_extent(g, circle, w, h, u.x0, u.y0, &u.rx, &u.ry);
        }
        length = u.rx;
    }
    if (g->type == CSS_GRADIENT_CONIC) {
        u.from_deg = g->has_angle ? g->angle_deg : 0.0;
        length = 360.0;
    }
    u.stops = lexbor_malloc(g->nstops * sizeof *u.stops);
    given = lexbor_malloc(g->nstops * sizeof *given);
    CHECK(u.stops != NULL && given != NULL, "css gradient: OOM resolving stops");
    u.nstops = g->nstops;
    for (i = 0; i < g->nstops; i++) {
        const CssGradientStop *s = &g->stops[i];

        u.stops[i].hint = s->hint;
        u.stops[i].color = s->color;
        given[i] = s->pos.present;
        if (!s->pos.present) u.stops[i].pos = 0.0;
        else if (g->type == CSS_GRADIENT_CONIC) u.stops[i].pos = s->pos.is_pct ? s->pos.pct * 3.6 : s->pos.deg;
        else u.stops[i].pos = grd_resolve(s->pos.len, length);
        if (!s->hint) colours++;
    }
    /* §3.5.3 "Color Stop Fixup", in order: the first and last stops default to 0% and 100%; a position below an
       earlier one is raised to it; each run of unpositioned stops is spaced evenly between its neighbours. */
    if (!given[0]) { u.stops[0].pos = 0.0; given[0] = true; }
    if (!given[u.nstops - 1]) { u.stops[u.nstops - 1].pos = length; given[u.nstops - 1] = true; }
    {
        double high = u.stops[0].pos;

        for (i = 1; i < u.nstops; i++) {
            if (!given[i]) continue;
            if (u.stops[i].pos < high) u.stops[i].pos = high;
            high = u.stops[i].pos;
        }
    }
    for (prev = 0, i = 1; i < u.nstops; i++) {
        if (!given[i]) continue;
        for (j = prev + 1; j < i; j++)
            u.stops[j].pos = u.stops[prev].pos + (u.stops[i].pos - u.stops[prev].pos) * (double)(j - prev) / (double)(i - prev);
        prev = i;
    }
    free(given);
    u.first = u.stops[0].pos;
    u.period = u.stops[u.nstops - 1].pos - u.first;
    if (u.repeating && !(u.period > 0.0)) {
        /* §3.4: a repeating gradient whose stops coincide renders as the average colour of the same stops spaced
           evenly, in premultiplied sRGB. */
        double sum[4] = { 0.0, 0.0, 0.0, 0.0 };
        CssColor *c = NULL, avg;
        size_t k = 0;

        c = lexbor_malloc(colours * sizeof *c);
        CHECK(c != NULL, "css gradient: OOM averaging stops");
        for (i = 0; i < u.nstops; i++) {
            if (u.stops[i].hint) continue;
            c[k] = u.stops[i].color;
            css_color_convert(&c[k], CSS_COLOR_SPACE_SRGB);
            k++;
        }
        for (i = 0; k > 1 && i + 1 < k; i++) {
            for (j = i; j <= i + 1; j++) {
                double wgt = 0.5 / (double)(k - 1);

                sum[0] += c[j].c[0] * c[j].a * wgt;
                sum[1] += c[j].c[1] * c[j].a * wgt;
                sum[2] += c[j].c[2] * c[j].a * wgt;
                sum[3] += c[j].a * wgt;
            }
        }
        if (k == 1) { sum[0] = c[0].c[0] * c[0].a; sum[1] = c[0].c[1] * c[0].a; sum[2] = c[0].c[2] * c[0].a; sum[3] = c[0].a; }
        avg = c[0];
        avg.missing = 0u;
        avg.legacy_srgb = false;
        avg.a = sum[3];
        for (i = 0; i < 3; i++) avg.c[i] = sum[3] > 0.0 ? sum[i] / sum[3] : 0.0;
        free(c);
        u.stops[0].hint = false;
        u.stops[0].color = avg;
        u.nstops = 1;
        u.repeating = false;
        colours = 1;
    }
    u.npairs = colours > 0 ? colours - 1 : 0;
    u.pair = u.npairs ? lexbor_malloc(u.npairs * sizeof *u.pair) : NULL;
    CHECK(u.npairs == 0 || u.pair != NULL, "css gradient: OOM preparing interpolations");
    for (prev = SIZE_MAX, j = 0, i = 0; i < u.nstops; i++) {
        if (u.stops[i].hint) continue;
        if (prev != SIZE_MAX)
            css_color_interpolation_prepare(u.stops[prev].color, u.stops[i].color, &u.method, &u.pair[j++]);
        prev = i;
    }
    *out = u;
}

void css_gradient_used_free(CssGradientUsed *u)
{
    free(u->stops);
    free(u->pair);
    memset(u, 0, sizeof *u);
}

double css_gradient_used_line_position(const CssGradientUsed *u, double x, double y)
{
    double dx = x - u->x0, dy = y - u->y0, a;

    switch (u->type) {
    case CSS_GRADIENT_LINEAR:
        return dx * u->ux + dy * u->uy;
    case CSS_GRADIENT_RADIAL:
        /* §3.2.2's ellipse through the point, measured along the ray to the right, with §3.2.3's degenerate
           shapes as their limits: zero width mirrors a horizontal gradient, zero height is the last colour. */
        if (u->rx > 0.0 && u->ry > 0.0) return hypot(dx, dy * u->rx / u->ry);
        if (u->ry > 0.0 || u->rx == 0.0) return u->ry > 0.0 ? fabs(dx) : hypot(dx, dy);
        return dy == 0.0 ? fabs(dx) : INFINITY;
    case CSS_GRADIENT_CONIC:
        /* §3.3.2: 0deg points up and angles run clockwise. */
        a = atan2(dx, -dy) * 180.0 / M_PI - u->from_deg;
        a = fmod(a, 360.0);
        return a < 0.0 ? a + 360.0 : a;
    }
    DFAILF("gradient type %d is not one of css-images-4 §3's three families", (int)u->type);
    return 0.0;
}

static CssColor grd_srgb(CssColor c)
{
    css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
    return c;
}

CssColor css_gradient_used_color_at(const CssGradientUsed *u, double t)
{
    size_t i, a = SIZE_MAX, pair = 0;

    DCHECK(u->nstops >= 1, "css gradient: a colour on a gradient line with no stops");
    if (u->repeating) {
        t = fmod(t - u->first, u->period);
        if (t < 0.0) t += u->period;
        t += u->first;
    }
    /* §3.5.2: before the first stop and after the last the line is that stop's colour, whatever the method. */
    for (i = 0; i < u->nstops; i++) {
        size_t b;
        double h, p, c;

        if (u->stops[i].hint) continue;
        if (a == SIZE_MAX) {
            if (t < u->stops[i].pos || isnan(t)) return grd_srgb(u->stops[i].color);
            a = i;
            continue;
        }
        b = i;
        if (t < u->stops[b].pos) {
            p = (t - u->stops[a].pos) / (u->stops[b].pos - u->stops[a].pos);
            c = p;
            /* §3.5.2's transition hint: the weight is P to the power log_H(0.5). */
            if (b - a == 2) {
                h = (u->stops[a + 1].pos - u->stops[a].pos) / (u->stops[b].pos - u->stops[a].pos);
                if (h <= 0.0) c = 1.0;
                else if (h >= 1.0) c = 0.0;
                else c = pow(p, log(0.5) / log(h));
            }
            return grd_srgb(css_color_interpolation_at(&u->pair[pair], fmin(1.0, fmax(0.0, c))));
        }
        a = b;
        pair++;
    }
    return grd_srgb(u->stops[a].color);
}
