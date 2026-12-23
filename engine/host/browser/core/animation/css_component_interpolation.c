/* css-values-4 §3 over component values. See css_component_interpolation.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/animation/css_component_interpolation.h"
#include "core/animation/css_interpolation.h"
#include "core/css/css_value_components.h"

/* What a property does with two lists of different lengths, and what a component of it needs before or after it is combined. */
typedef enum {
    PC_ONE = 1,       /* one value: as many components in both */
    PC_REPEAT,        /* a comma-separated list, repeated to the least common multiple of the two lengths */
    PC_SHADOW,        /* a list of shadows, the shorter padded with transparent ones */
    PC_FILTER,        /* a list of functions, the shorter padded with the functions that change nothing */
    PC_RADIUS,        /* one or two radii */
    PC_SHAPE,         /* a basic shape */
    PC_RATIO,         /* css-sizing-4 §4's preferred aspect ratio, on its logarithm */
    PC_ORIGIN,        /* two or three lengths, the third 0px where it is left out */
    PC_OBLIQUE        /* css-fonts-4 §2.4's slope, `normal` being an oblique of 0deg */
} PcRule;

static const struct { const char *name; PcRule rule; bool nonnegative; } PC_PROPERTY[] = {
    { "accent-color", PC_ONE, false },                 { "aspect-ratio", PC_RATIO, false },
    { "backdrop-filter", PC_FILTER, false },           { "background-position", PC_REPEAT, false },
    { "background-size", PC_REPEAT, true },            { "border-bottom-left-radius", PC_RADIUS, true },
    { "border-bottom-right-radius", PC_RADIUS, true }, { "border-top-left-radius", PC_RADIUS, true },
    { "border-top-right-radius", PC_RADIUS, true },    { "box-shadow", PC_SHADOW, false },
    { "caret-color", PC_ONE, false },                  { "clip-path", PC_SHAPE, false },
    { "column-count", PC_ONE, true },                  { "fill", PC_ONE, false },
    { "filter", PC_FILTER, false },                    { "font-stretch", PC_ONE, true },
    { "font-style", PC_OBLIQUE, false },               { "font-variation-settings", PC_ONE, false },
    { "grid-template-columns", PC_ONE, true },         { "grid-template-rows", PC_ONE, true },
    { "mask-position", PC_REPEAT, false },             { "mask-size", PC_REPEAT, true },
    { "object-position", PC_ONE, false },              { "perspective", PC_ONE, true },
    { "perspective-origin", PC_ONE, false },           { "scrollbar-color", PC_ONE, false },
    { "shape-margin", PC_ONE, true },                  { "shape-outside", PC_SHAPE, false },
    { "stroke", PC_ONE, false },                       { "stroke-dasharray", PC_REPEAT, true },
    { "stroke-dashoffset", PC_ONE, false },            { "stroke-width", PC_ONE, true },
    { "text-emphasis-color", PC_ONE, false },          { "text-shadow", PC_SHADOW, false },
    { "text-size-adjust", PC_ONE, true },              { "transform-origin", PC_ORIGIN, false },
    { "vertical-align", PC_ONE, false },               { "zoom", PC_ONE, true },
};

static int pc_find(const char *property)
{
    size_t i;

    for (i = 0; i < sizeof PC_PROPERTY / sizeof PC_PROPERTY[0]; i++)
        if (strcmp(PC_PROPERTY[i].name, property) == 0) return (int)i;
    return -1;
}

bool css_component_interpolation_has(const char *property) { return pc_find(property) >= 0; }

static double pc_mix(double a, double b, double p) { return (1 - p) * a + p * b; }

static char *pc_dup(const char *s)
{
    char *d = strdup(s);

    CHECK(d != NULL, "css interpolation: OOM combining two values");
    return d;
}

static bool pc_is_word(const CssComponent *c, const char *word)
{
    return c->kind == CSS_COMPONENT_WORD && strcmp(c->text, word) == 0;
}

/* ---- component by component ----------------------------------------------------------------------------------- */

static bool pc_list(const CssComponent *a, size_t na, const CssComponent *b, size_t nb, double p, const CssColor *current,
                    bool nonnegative, CssComponents *out);

/* Appends `a` and `b` combined; false where they do not. */
static bool pc_component(const CssComponent *a, const CssComponent *b, double p, const CssColor *current, bool nonnegative,
                         CssComponents *out)
{
    CssComponent c = css_component(a->kind);
    CssComponents args = { NULL, 0, 0 };
    char *color;

    /* A colour a property keeps as specified is a word (`red`), or one on either side. */
    if (a->kind != b->kind || (a->kind == CSS_COMPONENT_WORD && strcmp(a->text, b->text) != 0)) {
        if (a->text == NULL || b->text == NULL || a->args != NULL || b->args != NULL) return false;
        color = css_interpolation_color_at(a->text, b->text, p, current);
        if (color == NULL) return false;
        c.kind = CSS_COMPONENT_COLOR;
        c.text = color;
        css_components_add(out, &c);
        free(color);
        return true;
    }
    switch (a->kind) {
    case CSS_COMPONENT_COMMA:
    case CSS_COMPONENT_SLASH: break;
    case CSS_COMPONENT_WORD:
        c.text = a->text;
        break;
    case CSS_COMPONENT_NUMBER:
        if (strcmp(a->unit, b->unit) != 0) return false;
        memcpy(c.unit, a->unit, sizeof c.unit);
        c.v = pc_mix(a->v, b->v, p);
        if (nonnegative) c.v = fmax(c.v, 0);
        break;
    case CSS_COMPONENT_LENGTH:
        c.has_px = a->has_px || b->has_px;
        c.has_pct = a->has_pct || b->has_pct;
        c.px = pc_mix(a->px, b->px, p);
        c.pct = pc_mix(a->pct, b->pct, p);
        /* A calc()'s clamp waits for its used value (css-values-4 §10.12 "Range Checking"). */
        if (nonnegative && !(c.has_px && c.has_pct)) {
            c.px = fmax(c.px, 0);
            c.pct = fmax(c.pct, 0);
        }
        /* A length that vanished leaves the percentage alone, as css_interpolation.c's lengths do. */
        if (c.has_pct && c.px == 0) c.has_px = false;
        break;
    case CSS_COMPONENT_COLOR:
        color = css_interpolation_color_at(a->text, b->text, p, current);
        DCHECKF(color != NULL, "a computed colour `%s` or `%s` does not parse back", a->text, b->text);
        c.text = color;
        css_components_add(out, &c);
        free(color);
        return true;
    case CSS_COMPONENT_FUNCTION:
        if (strcmp(a->text, b->text) != 0 || !pc_list(a->args, a->n, b->args, b->n, p, current, nonnegative, &args)) {
            css_components_free(&args);
            return false;
        }
        c.text = a->text;
        c.args = args.v;
        c.n = args.n;
        css_components_add(out, &c);
        css_components_free(&args);
        return true;
    }
    css_components_add(out, &c);
    return true;
}

static bool pc_list(const CssComponent *a, size_t na, const CssComponent *b, size_t nb, double p, const CssColor *current,
                    bool nonnegative, CssComponents *out)
{
    size_t i;

    if (na != nb) return false;
    for (i = 0; i < na; i++)
        if (!pc_component(&a[i], &b[i], p, current, nonnegative, out)) return false;
    return true;
}

/* ---- comma-separated lists -------------------------------------------------------------------------------------- */

typedef struct { CssComponent *v; size_t n; } PcItem;   /* borrowed from the list it is an item of */
typedef struct { PcItem *v; size_t n; } PcItems;

/* The items of `l` between its top-level commas, `none` being none. */
static PcItems pc_items(const CssComponents *l)
{
    PcItems out = { calloc(l->n + 1, sizeof *out.v), 0 };
    size_t i, from = 0;

    CHECK(out.v != NULL, "css interpolation: OOM combining two lists");
    if (l->n == 0 || (l->n == 1 && pc_is_word(&l->v[0], "none"))) return out;
    for (i = 0; i <= l->n; i++) {
        if (i < l->n && l->v[i].kind != CSS_COMPONENT_COMMA) continue;
        out.v[out.n++] = (PcItem){ l->v + from, i - from };
        from = i + 1;
    }
    return out;
}

static size_t pc_gcd(size_t a, size_t b) { return b == 0 ? a : pc_gcd(b, a % b); }

/* A size of one length has `auto` for its other (css-backgrounds-3 §2.9 "Sizing Images: the background-size property"). */
static PcItem pc_full_size(PcItem i, CssComponent room[2])
{
    if (i.n != 1 || i.v[0].kind != CSS_COMPONENT_LENGTH) return i;
    room[0] = i.v[0];
    room[1] = css_component(CSS_COMPONENT_WORD);
    room[1].text = (char *)"auto";
    return (PcItem){ room, 2 };
}

static bool pc_repeat(const CssComponents *a, const CssComponents *b, double p, bool size, bool nonnegative, CssComponents *out)
{
    const CssComponent comma = css_component(CSS_COMPONENT_COMMA);
    PcItems x = pc_items(a), y = pc_items(b);
    bool ok = x.n > 0 && y.n > 0;
    size_t i, n = ok ? x.n / pc_gcd(x.n, y.n) * y.n : 0;

    for (i = 0; ok && i < n; i++) {
        CssComponent ra[2], rb[2];
        PcItem s = x.v[i % x.n], e = y.v[i % y.n];

        if (size) {
            s = pc_full_size(s, ra);
            e = pc_full_size(e, rb);
        }
        if (i > 0) css_components_add(out, &comma);
        ok = pc_list(s.v, s.n, e.v, e.n, p, NULL, nonnegative, out);
    }
    free(x.v);
    free(y.v);
    return ok;
}

/* ---- shadows ------------------------------------------------------------------------------------------------------ */

/* css-backgrounds-3 §6.1's `transparent 0 0 0 0` that has `like`'s lengths and its `inset`. */
static void pc_no_shadow(const CssComponent *like, size_t n, CssComponents *out)
{
    size_t i;

    for (i = 0; i < n; i++) {
        CssComponent c = like[i];

        if (c.kind == CSS_COMPONENT_COLOR) c.text = (char *)"rgba(0, 0, 0, 0)";
        c.px = 0;
        css_components_add(out, &c);
    }
}

/* A blur radius is the third length, and not negative. */
static void pc_clamp_blur(CssComponent *v, size_t n)
{
    size_t i, lengths = 0;

    for (i = 0; i < n; i++)
        if (v[i].kind == CSS_COMPONENT_LENGTH && ++lengths == 3) v[i].px = fmax(v[i].px, 0);
}

static bool pc_shadow(const CssComponents *a, const CssComponents *b, double p, const CssColor *current, CssComponents *out)
{
    const CssComponent comma = css_component(CSS_COMPONENT_COMMA);
    PcItems x = pc_items(a), y = pc_items(b);
    size_t i, n = x.n > y.n ? x.n : y.n;
    bool ok = true;

    for (i = 0; ok && i < n; i++) {
        CssComponents zero = { NULL, 0, 0 };
        PcItem s = i < x.n ? x.v[i] : y.v[i], e = i < y.n ? y.v[i] : x.v[i];
        size_t from;

        if (i >= x.n || i >= y.n) {
            pc_no_shadow(i >= x.n ? e.v : s.v, i >= x.n ? e.n : s.n, &zero);
            if (i >= x.n) s = (PcItem){ zero.v, zero.n };
            else e = (PcItem){ zero.v, zero.n };
        }
        if (i > 0) css_components_add(out, &comma);
        from = out->n;
        ok = pc_list(s.v, s.n, e.v, e.n, p, current, false, out);
        pc_clamp_blur(out->v + from, out->n - from);
        css_components_free(&zero);
    }
    free(x.v);
    free(y.v);
    if (ok && n == 0) {
        CssComponent none = css_component(CSS_COMPONENT_WORD);

        none.text = (char *)"none";
        css_components_add(out, &none);
    }
    return ok;
}

/* ---- filters ------------------------------------------------------------------------------------------------------- */

/* filter-effects-1 §5.1 "Filter Functions"' "initial value for interpolation" of each function of a number, and its greatest. */
static const struct { const char *name; double initial, greatest; } PC_FILTERS[] = {
    { "brightness", 1, INFINITY }, { "contrast", 1, INFINITY }, { "grayscale", 0, 1 }, { "invert", 0, 1 },
    { "opacity", 1, 1 },           { "saturate", 1, INFINITY }, { "sepia", 0, 1 },
};

static int pc_filter(const char *name)
{
    size_t i;

    for (i = 0; i < sizeof PC_FILTERS / sizeof PC_FILTERS[0]; i++)
        if (strcmp(PC_FILTERS[i].name, name) == 0) return (int)i;
    return -1;
}

/* Appends the function of `like`'s name that changes nothing. */
static void pc_no_filter(const CssComponent *like, CssComponents *out)
{
    const int f = pc_filter(like->text);
    CssComponents args = { NULL, 0, 0 };
    CssComponent c = *like;
    size_t i;

    pc_no_shadow(like->args, like->n, &args);
    for (i = 0; i < args.n; i++) args.v[i].v = f >= 0 ? PC_FILTERS[f].initial : 0;
    c.args = args.v;
    c.n = args.n;
    css_components_add(out, &c);
    css_components_free(&args);
}

static void pc_clamp_filter(CssComponent *c)
{
    const int f = pc_filter(c->text);
    size_t i;

    if (strcmp(c->text, "drop-shadow") == 0) pc_clamp_blur(c->args, c->n);
    for (i = 0; i < c->n; i++) {
        if (f >= 0) c->args[i].v = fmin(fmax(c->args[i].v, 0), PC_FILTERS[f].greatest);
        if (strcmp(c->text, "blur") == 0) c->args[i].px = fmax(c->args[i].px, 0);
    }
}

static bool pc_filters(const CssComponents *a, const CssComponents *b, double p, const CssColor *current, CssComponents *out)
{
    CssComponents x = { NULL, 0, 0 }, y = { NULL, 0, 0 };
    size_t i;
    bool ok = true;

    if (!(a->n == 1 && pc_is_word(&a->v[0], "none"))) css_components_add_all(&x, a->v, a->n);
    if (!(b->n == 1 && pc_is_word(&b->v[0], "none"))) css_components_add_all(&y, b->v, b->n);
    /* A url() has no value between it and another. */
    for (i = 0; i < x.n; i++) ok = ok && x.v[i].kind == CSS_COMPONENT_FUNCTION;
    for (i = 0; i < y.n; i++) ok = ok && y.v[i].kind == CSS_COMPONENT_FUNCTION;
    for (i = x.n; ok && i < y.n; i++) pc_no_filter(&y.v[i], &x);
    for (i = y.n; ok && i < x.n; i++) pc_no_filter(&x.v[i], &y);
    ok = ok && pc_list(x.v, x.n, y.v, y.n, p, current, false, out);
    for (i = 0; ok && i < out->n; i++) pc_clamp_filter(&out->v[i]);
    if (ok && out->n == 0) {
        CssComponent none = css_component(CSS_COMPONENT_WORD);

        none.text = (char *)"none";
        css_components_add(out, &none);
    }
    css_components_free(&x);
    css_components_free(&y);
    return ok;
}

/* ---- radii and basic shapes ------------------------------------------------------------------------------------------ */

/* The one to four values of `v`, by CSS 2.1 §8.3's rule for the sides a declaration leaves out, as four. */
static void pc_four(const CssComponent *v, size_t n, CssComponents *out)
{
    DCHECK(n >= 1 && n <= 4, "a list of sides holds none or more than four");
    css_components_add(out, &v[0]);
    css_components_add(out, &v[n > 1 ? 1 : 0]);
    css_components_add(out, &v[n > 2 ? 2 : 0]);
    css_components_add(out, &v[n > 3 ? 3 : n > 1 ? 1 : 0]);
}

static bool pc_same(const CssComponent *a, const CssComponent *b)
{
    char *x = css_components_text(a, 1), *y = css_components_text(b, 1);
    const bool same = strcmp(x, y) == 0;

    free(x);
    free(y);
    return same;
}

/* How many of the four at `v` a declaration has to write. */
static size_t pc_fewest(const CssComponent *v)
{
    if (!pc_same(&v[3], &v[1])) return 4;
    if (!pc_same(&v[2], &v[0])) return 3;
    return pc_same(&v[1], &v[0]) ? 1 : 2;
}

/* css-shapes-1 §3.1's inset() with every offset and radius written: four offsets, `round`, four radii, a slash and four. */
static void pc_full_inset(const CssComponent *c, CssComponents *out)
{
    CssComponent zero = css_component(CSS_COMPONENT_LENGTH), word = css_component(CSS_COMPONENT_WORD);
    const CssComponent slash = css_component(CSS_COMPONENT_SLASH);
    size_t round, cut;

    for (round = 0; round < c->n && !pc_is_word(&c->args[round], "round"); round++) {}
    for (cut = round; cut < c->n && c->args[cut].kind != CSS_COMPONENT_SLASH; cut++) {}
    pc_four(c->args, round, out);
    word.text = (char *)"round";
    css_components_add(out, &word);
    zero.has_px = true;
    if (round == c->n) pc_four(&zero, 1, out);
    else pc_four(c->args + round + 1, cut - round - 1, out);
    css_components_add(out, &slash);
    if (round == c->n) pc_four(&zero, 1, out);
    else if (cut == c->n) pc_four(c->args + round + 1, cut - round - 1, out);
    else pc_four(c->args + cut + 1, c->n - cut - 1, out);
}

/* The same, with nothing written twice: §3.2 "Serialization of Basic Shapes". */
static void pc_short_inset(const CssComponents *v, CssComponents *out)
{
    const CssComponent *h = v->v + 5, *w = v->v + 10;
    bool both = true, none = true;
    size_t i;

    DCHECK(v->n == 14, "an inset() with every part written has fourteen components");
    css_components_add_all(out, v->v, pc_fewest(v->v));
    for (i = 0; i < 4; i++) {
        both = both && pc_same(&h[i], &w[i]);
        none = none && h[i].px == 0 && h[i].pct == 0 && w[i].px == 0 && w[i].pct == 0;
    }
    if (none) return;
    css_components_add(out, &v->v[4]);
    css_components_add_all(out, h, pc_fewest(h));
    if (both) return;
    css_components_add(out, &v->v[9]);
    css_components_add_all(out, w, pc_fewest(w));
}

static bool pc_has_position(const CssComponent *c)
{
    size_t i;

    for (i = 0; i < c->n; i++)
        if (pc_is_word(&c->args[i], "at")) return true;
    return false;
}

/* Appends `c`, a circle() or ellipse(), its position the centre it is where it states none. */
static void pc_placed(const CssComponent *c, CssComponents *out)
{
    CssComponent half = css_component(CSS_COMPONENT_LENGTH), at = css_component(CSS_COMPONENT_WORD);

    css_components_add_all(out, c->args, c->n);
    if (pc_has_position(c)) return;
    at.text = (char *)"at";
    half.has_pct = true;
    half.pct = 50;
    css_components_add(out, &at);
    css_components_add(out, &half);
    css_components_add(out, &half);
}

static bool pc_shape(const CssComponents *a, const CssComponents *b, double p, CssComponents *out)
{
    const CssComponent *x = a->n > 0 ? &a->v[0] : NULL, *y = b->n > 0 ? &b->v[0] : NULL;
    CssComponents s = { NULL, 0, 0 }, e = { NULL, 0, 0 }, mid = { NULL, 0, 0 }, args = { NULL, 0, 0 };
    CssComponent c = css_component(CSS_COMPONENT_FUNCTION);
    bool ok, inset;

    if (x == NULL || y == NULL || x->kind != CSS_COMPONENT_FUNCTION || y->kind != CSS_COMPONENT_FUNCTION || a->n != b->n ||
        strcmp(x->text, y->text) != 0)
        return false;
    inset = strcmp(x->text, "inset") == 0;
    if (inset) {
        pc_full_inset(x, &s);
        pc_full_inset(y, &e);
    } else if ((strcmp(x->text, "circle") == 0 || strcmp(x->text, "ellipse") == 0) && pc_has_position(x) != pc_has_position(y)) {
        pc_placed(x, &s);
        pc_placed(y, &e);
    } else {
        css_components_add_all(&s, x->args, x->n);
        css_components_add_all(&e, y->args, y->n);
    }
    ok = pc_list(s.v, s.n, e.v, e.n, p, NULL, false, &mid);
    if (ok && inset) pc_short_inset(&mid, &args);
    else if (ok) css_components_add_all(&args, mid.v, mid.n);
    if (ok) {
        c.text = x->text;
        c.args = args.v;
        c.n = args.n;
        css_components_add(out, &c);
        /* The reference box beside it. */
        ok = pc_list(a->v + 1, a->n - 1, b->v + 1, b->n - 1, p, NULL, false, out);
    }
    css_components_free(&s);
    css_components_free(&e);
    css_components_free(&mid);
    css_components_free(&args);
    return ok;
}

static bool pc_radius(const CssComponents *a, const CssComponents *b, double p, CssComponents *out)
{
    size_t i;

    if (a->n < 1 || a->n > 2 || b->n < 1 || b->n > 2) return false;
    for (i = 0; i < 2; i++)
        if (!pc_component(&a->v[i < a->n ? i : 0], &b->v[i < b->n ? i : 0], p, NULL, true, out)) return false;
    if (pc_same(&out->v[0], &out->v[1])) {
        CssComponents one = { NULL, 0, 0 };

        css_components_add(&one, &out->v[0]);
        css_components_free(out);
        *out = one;
    }
    return true;
}

/* ---- numbers with a meaning of their own -------------------------------------------------------------------------------- */

/* css-sizing-4 §4.4 "Interpolating Aspect Ratios": "converting both to a single number … and taking the logarithm". A pair with
   `auto` in one has no value between. */
static bool pc_ratio(const CssComponents *a, const CssComponents *b, double p, CssComponents *out)
{
    CssComponent c = css_component(CSS_COMPONENT_NUMBER);
    const CssComponent slash = css_component(CSS_COMPONENT_SLASH);
    double r[2];
    int i;

    for (i = 0; i < 2; i++) {
        const CssComponents *l = i == 0 ? a : b;

        if (l->n != 3 || l->v[0].kind != CSS_COMPONENT_NUMBER || l->v[2].kind != CSS_COMPONENT_NUMBER) return false;
        r[i] = l->v[0].v / l->v[2].v;
        if (!isnormal(r[i])) return false;
    }
    c.v = exp(pc_mix(log(r[0]), log(r[1]), p));
    css_components_add(out, &c);
    css_components_add(out, &slash);
    c.v = 1;
    css_components_add(out, &c);
    return true;
}

static bool pc_slope(const CssComponents *l, double *deg)
{
    *deg = 0;
    if (l->n == 1 && pc_is_word(&l->v[0], "normal")) return true;
    if (l->n != 2 || !pc_is_word(&l->v[0], "oblique") || l->v[1].kind != CSS_COMPONENT_NUMBER) return false;
    *deg = l->v[1].v;
    return true;
}

static bool pc_oblique(const CssComponents *a, const CssComponents *b, double p, CssComponents *out)
{
    CssComponent word = css_component(CSS_COMPONENT_WORD), angle = css_component(CSS_COMPONENT_NUMBER);
    double x, y;

    if (!pc_slope(a, &x) || !pc_slope(b, &y)) return false;
    angle.v = fmin(fmax(pc_mix(x, y, p), -90), 90);
    word.text = (char *)(angle.v == 0 ? "normal" : "oblique");
    css_components_add(out, &word);
    if (angle.v == 0) return true;
    memcpy(angle.unit, "deg", sizeof "deg");
    css_components_add(out, &angle);
    return true;
}

char *css_component_interpolation_at(const char *property, const char *a, const char *b, double p, const CssColor *current)
{
    const int at = pc_find(property);
    CssComponents x, y, r = { NULL, 0, 0 };
    char *out = NULL;
    bool ok = false;

    DCHECKF(at >= 0, "`%s` was combined component by component, and is a property of one type", property);
    if (strcmp(a, b) == 0) return pc_dup(a);
    css_components_parse(a, strlen(a), &x);
    css_components_parse(b, strlen(b), &y);
    switch (PC_PROPERTY[at].rule) {
    case PC_ONE: ok = pc_list(x.v, x.n, y.v, y.n, p, current, PC_PROPERTY[at].nonnegative, &r); break;
    case PC_REPEAT:
        ok = pc_repeat(&x, &y, p, strstr(property, "-size") != NULL, PC_PROPERTY[at].nonnegative, &r);
        break;
    case PC_SHADOW: ok = pc_shadow(&x, &y, p, current, &r); break;
    case PC_FILTER: ok = pc_filters(&x, &y, p, current, &r); break;
    case PC_RADIUS: ok = pc_radius(&x, &y, p, &r); break;
    case PC_SHAPE: ok = pc_shape(&x, &y, p, &r); break;
    case PC_RATIO: ok = pc_ratio(&x, &y, p, &r); break;
    case PC_ORIGIN: {
        CssComponent zero = css_component(CSS_COMPONENT_LENGTH);

        zero.has_px = true;
        if (x.n < y.n) css_components_add(&x, &zero);
        if (y.n < x.n) css_components_add(&y, &zero);
        ok = pc_list(x.v, x.n, y.v, y.n, p, current, false, &r);
        break;
    }
    case PC_OBLIQUE: ok = pc_oblique(&x, &y, p, &r); break;
    }
    /* css-multicol-1 §3.2's column count is an <integer [1,∞]>. */
    if (ok && strcmp(property, "column-count") == 0) r.v[0].v = fmax(floor(r.v[0].v + 0.5), 1);
    if (ok) out = css_components_text(r.v, r.n);
    css_components_free(&x);
    css_components_free(&y);
    css_components_free(&r);
    return out;
}
