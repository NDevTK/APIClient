/* CSS Easing Functions Level 2 §2 "Easing functions". See css_easing_function.h. */
#include <ctype.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_easing_function.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_shorthand.h"

/* The cubic Bézier keywords of §2.2 with the control points each is "equivalent to". */
static const struct { const char *name; double x1, y1, x2, y2; } EZ_BEZIER_KEYWORDS[] = {
    { "ease", 0.25, 0.1, 0.25, 1 }, { "ease-in", 0.42, 0, 1, 1 }, { "ease-out", 0, 0, 0.58, 1 },
    { "ease-in-out", 0.42, 0, 0.58, 1 },
};
/* §2.3's `<step-position>` keywords, in CssStepPosition order with `start` and `end` after. */
static const char *const EZ_POSITIONS[] = { "jump-start", "jump-end", "jump-none", "jump-both", "start", "end" };

typedef struct { char *s; size_t n, cap; } EzBuf;

static void ez_add(EzBuf *b, const char *t)
{
    size_t k = strlen(t);

    if (b->n + k + 1 > b->cap) {
        b->cap = (b->n + k + 1) * 2;
        b->s = realloc(b->s, b->cap);
        CHECK(b->s != NULL, "CSS Easing: OOM serializing an easing function");
    }
    memcpy(b->s + b->n, t, k + 1);
    b->n += k;
}

static void ez_add_number(EzBuf *b, double v, const char *unit)
{
    char *s = css_length_serialize_number(v, unit);

    ez_add(b, s);
    free(s);
}

static bool ez_is(const char *w, size_t n, const char *kw)
{
    return strlen(kw) == n && strncasecmp(w, kw, n) == 0;
}

/* Split `in` (a function's arguments) on top-level commas into at most `max` trimmed spans. The count, or -1
   for more than `max` or an empty argument. */
static int ez_args(const char *in, size_t n, const char **a, size_t *al, int max)
{
    size_t i, start = 0;
    int k = 0, depth = 0;

    for (i = 0;; i++) {
        if (i == n || (in[i] == ',' && depth == 0)) {
            size_t s = start, e = i;

            while (s < e && isspace((unsigned char)in[s])) s++;
            while (e > s && isspace((unsigned char)in[e - 1])) e--;
            if (e == s || k == max) return -1;
            a[k] = in + s;
            al[k] = e - s;
            k++;
            if (i == n) return k;
            start = i + 1;
        } else if (in[i] == '(') {
            depth++;
        } else if (in[i] == ')') {
            depth--;
        }
    }
}

/* A `<number>` (or, with `pct`, a `<percentage>` as a number of percent) known when parsed: a literal, or a
   math function css-values-4 §10.10.1 simplifies to one before computed-value time. A NaN result is censored
   to zero (§10.9.2). */
static bool ez_known(const char *w, size_t n, bool pct, double *out)
{
    lxb_css_math_production_t want = pct ? LXB_CSS_MATH_PRODUCTION_PERCENTAGE : LXB_CSS_MATH_PRODUCTION_NUMBER;
    char *ser, *end;
    size_t k;
    double v;

    if (pct) {
        if (n > 1 && w[n - 1] == '%' && css_shorthand_number(w, n - 1, out)) return true;
    } else if (css_shorthand_number(w, n, out)) {
        return true;
    }
    if (!css_math_matches(w, n, want)) return false;
    ser = css_math_specified_serialize(w, n, want, LXB_CSS_NUMBER_FORM_EXACT);
    if (ser == NULL) return false;
    k = strlen(ser);
    if (k < 7 || strncmp(ser, "calc(", 5) != 0 || ser[k - 1] != ')') { free(ser); return false; }
    v = strtod(ser + 5, &end);
    if (end != ser + k - 1 - (pct ? 1 : 0) || (pct && *end != '%')) { free(ser); return false; }
    free(ser);
    *out = isnan(v) ? 0 : v;
    return true;
}

/* §2.1's linear(): `[ <number> && <percentage>{0,2} ]#`, canonicalized. At least two arguments (Chrome 155). */
static bool ez_linear(const char *in, size_t inl, CssEasingFunction *out)
{
    const char **a;
    size_t *al, i, np = 0;
    int k, j;
    bool *has;
    bool ok = true;
    double last;

    for (i = 0, k = 1, j = 0; i < inl; i++) {
        if (in[i] == '(') j++;
        else if (in[i] == ')') j--;
        else if (in[i] == ',' && j == 0) k++;
    }
    a = malloc((size_t)k * sizeof *a);
    al = malloc((size_t)k * sizeof *al);
    out->points = malloc((size_t)k * 2 * sizeof *out->points);
    has = malloc((size_t)k * 2 * sizeof *has);
    CHECK(a && al && out->points && has, "CSS Easing: OOM reading a linear() function");
    if (ez_args(in, inl, a, al, k) != k || k < 2) ok = false;
    for (j = 0; ok && j < k; j++) {
        const char *pw[4];
        size_t pl[4];
        char *item = malloc(al[j] + 1);
        int m, c, nums = 0, pcts = 0;
        double num = 0, p[2] = { 0, 0 };

        CHECK(item != NULL, "CSS Easing: OOM reading a linear() argument");
        memcpy(item, a[j], al[j]);
        item[al[j]] = '\0';
        m = css_shorthand_components(item, pw, pl, 3);
        for (c = 0; ok && c < m; c++) {
            double v;

            if (pcts < 2 && ez_known(pw[c], pl[c], true, &v)) p[pcts++] = v / 100.0;
            else if (nums == 0 && ez_known(pw[c], pl[c], false, &v)) { num = v; nums++; }
            else ok = false;
        }
        /* `<number> && <percentage>{0,2}`: the number is not between the two percentages. */
        if (m >= 3 && ez_known(pw[1], pl[1], false, &(double){ 0 })) ok = false;
        free(item);
        if (m < 1 || nums != 1) ok = false;
        if (!ok) break;
        if (pcts == 0) { out->points[np].output = num; has[np++] = false; }
        for (c = 0; c < pcts; c++) {
            out->points[np].output = num;
            out->points[np].input = p[c];
            has[np++] = true;
        }
    }
    free(a);
    free(al);
    if (!ok) { free(has); free(out->points); out->points = NULL; return false; }
    /* §2.1's canonicalize steps 1-4. */
    if (!has[0]) { out->points[0].input = 0; has[0] = true; }
    if (!has[np - 1]) { out->points[np - 1].input = 1; has[np - 1] = true; }
    last = out->points[0].input;
    for (i = 0; i < np; i++) {
        if (!has[i]) continue;
        if (out->points[i].input < last) out->points[i].input = last;
        last = out->points[i].input;
    }
    for (i = 1; i < np; i++) {
        size_t run = i, r;

        if (has[i]) continue;
        while (!has[run]) run++;
        for (r = i; r < run; r++)
            out->points[r].input = out->points[i - 1].input +
                (out->points[run].input - out->points[i - 1].input) * (double)(r - i + 1) / (double)(run - i + 1);
        i = run;
    }
    free(has);
    out->kind = CSS_EASING_LINEAR;
    out->npoints = np;
    return true;
}

/* One item parsed. `steps_math` receives a math function in steps() as its specified serialization (OWNED), the
   step count then being unknown; `keyword` the keyword the item was written as, else NULL. */
static bool ez_parse(const char *w, size_t n, CssEasingFunction *out, char **steps_math, const char **keyword)
{
    const char *open, *a[4], *in;
    size_t al[4], fl, inl, i;
    int k;

    memset(out, 0, sizeof *out);
    *steps_math = NULL;
    *keyword = NULL;
    if (ez_is(w, n, "linear")) { out->kind = CSS_EASING_LINEAR; *keyword = "linear"; return true; }
    for (i = 0; i < sizeof EZ_BEZIER_KEYWORDS / sizeof EZ_BEZIER_KEYWORDS[0]; i++)
        if (ez_is(w, n, EZ_BEZIER_KEYWORDS[i].name)) {
            out->kind = CSS_EASING_CUBIC_BEZIER;
            out->x1 = EZ_BEZIER_KEYWORDS[i].x1;
            out->y1 = EZ_BEZIER_KEYWORDS[i].y1;
            out->x2 = EZ_BEZIER_KEYWORDS[i].x2;
            out->y2 = EZ_BEZIER_KEYWORDS[i].y2;
            *keyword = EZ_BEZIER_KEYWORDS[i].name;
            return true;
        }
    if (ez_is(w, n, "step-start") || ez_is(w, n, "step-end")) {
        bool start = ez_is(w, n, "step-start");

        out->kind = CSS_EASING_STEPS;
        out->steps = 1;
        out->position = start ? CSS_STEP_START : CSS_STEP_END;
        *keyword = start ? "step-start" : "step-end";
        return true;
    }
    open = memchr(w, '(', n);
    if (!open || w[n - 1] != ')') return false;
    fl = (size_t)(open - w);
    in = open + 1;
    inl = n - fl - 2;
    if (ez_is(w, fl, "linear")) return ez_linear(in, inl, out);
    if (ez_is(w, fl, "cubic-bezier")) {
        double v[4];

        /* §2.2: `cubic-bezier( [ <number [0,1]>, <number> ]#{2} )`. */
        if (ez_args(in, inl, a, al, 4) != 4) return false;
        for (k = 0; k < 4; k++) {
            if (!ez_known(a[k], al[k], false, &v[k]) || !isfinite(v[k])) return false;
            if ((k == 0 || k == 2) && (v[k] < 0 || v[k] > 1)) return false;
        }
        out->kind = CSS_EASING_CUBIC_BEZIER;
        out->x1 = v[0];
        out->y1 = v[1];
        out->x2 = v[2];
        out->y2 = v[3];
        return true;
    }
    if (ez_is(w, fl, "steps")) {
        int pos = 1;
        double v;

        /* §2.3: `steps( <integer>, <step-position>?)`. */
        k = ez_args(in, inl, a, al, 2);
        if (k < 1) return false;
        if (k == 2) {
            for (pos = 0; pos < 6; pos++)
                if (ez_is(a[1], al[1], EZ_POSITIONS[pos])) break;
            if (pos == 6) return false;
        }
        out->kind = CSS_EASING_STEPS;
        out->position = (CssStepPosition)(pos + 1);
        if (css_shorthand_number(a[0], al[0], &v)) {
            /* "If the <step-position> is jump-none, the <integer> must be at least 2 ... Otherwise, the
               <integer> must be at least 1, or the function is invalid." */
            if (v != floor(v) || v < (out->position == CSS_STEP_JUMP_NONE ? 2 : 1)) return false;
            out->steps = (long)fmin(v, 2147483647.0);
            return true;
        }
        if (!css_math_matches(a[0], al[0], LXB_CSS_MATH_PRODUCTION_INTEGER)) return false;
        *steps_math = css_math_specified_serialize(a[0], al[0], LXB_CSS_MATH_PRODUCTION_INTEGER,
                                                   LXB_CSS_NUMBER_FORM_CSSOM);
        return *steps_math != NULL;
    }
    return false;
}

/* §2.3.1's serialize a steps() function, the count written as `count`. */
static void ez_steps_serialize(EzBuf *b, const char *count, CssStepPosition position)
{
    ez_add(b, "steps(");
    ez_add(b, count);
    if (position != CSS_STEP_JUMP_END && position != CSS_STEP_END) {
        ez_add(b, ", ");
        ez_add(b, EZ_POSITIONS[position - 1]);
    }
    ez_add(b, ")");
}

/* The item serialized: `keyword` as itself, then §2.1.1's, §2.2.1's and §2.3.1's function serializations. */
static char *ez_serialize(const CssEasingFunction *f, const char *keyword, const char *steps_math)
{
    EzBuf b = { NULL, 0, 0 };
    size_t i;

    ez_add(&b, "");
    if (keyword != NULL) {
        ez_add(&b, keyword);
        return b.s;
    }
    switch (f->kind) {
    case CSS_EASING_LINEAR:
        ez_add(&b, "linear(");
        for (i = 0; i < f->npoints; i++) {
            if (i) ez_add(&b, ", ");
            ez_add_number(&b, f->points[i].output, "");
            ez_add(&b, " ");
            ez_add_number(&b, f->points[i].input * 100.0, "%");
        }
        ez_add(&b, ")");
        break;
    case CSS_EASING_CUBIC_BEZIER:
        ez_add(&b, "cubic-bezier(");
        ez_add_number(&b, f->x1, "");
        ez_add(&b, ", ");
        ez_add_number(&b, f->y1, "");
        ez_add(&b, ", ");
        ez_add_number(&b, f->x2, "");
        ez_add(&b, ", ");
        ez_add_number(&b, f->y2, "");
        ez_add(&b, ")");
        break;
    case CSS_EASING_STEPS:
        if (steps_math != NULL) {
            ez_steps_serialize(&b, steps_math, f->position);
        } else {
            char count[32];

            snprintf(count, sizeof count, "%ld", f->steps);
            ez_steps_serialize(&b, count, f->position);
        }
        break;
    default:
        DFAIL("an easing function of no kind §2 defines was serialized");
    }
    return b.s;
}

char *css_easing_function_specified(const char *w, size_t n)
{
    CssEasingFunction f;
    char *steps_math, *out;
    const char *keyword;

    if (!ez_parse(w, n, &f, &steps_math, &keyword)) return NULL;
    out = ez_serialize(&f, keyword, steps_math);
    free(steps_math);
    css_easing_function_release(&f);
    return out;
}

char *css_easing_function_computed(const CssMathResolver *res, const char *specified)
{
    CssEasingFunction f;
    char *steps_math, *out;
    const char *keyword;
    bool parsed = ez_parse(specified, strlen(specified), &f, &steps_math, &keyword);

    DCHECK(parsed, "a specified easing function this component serialized does not parse back");
    /* §2.3's step keywords "compute to" steps(); the other keywords compute to themselves (Chrome 155). */
    if (keyword != NULL && f.kind == CSS_EASING_STEPS) keyword = NULL;
    if (steps_math != NULL) {
        CssMathValue v;
        bool ok = css_math_eval(steps_math, strlen(steps_math), res, LXB_CSS_MATH_PRODUCTION_INTEGER, &v);
        double r;

        DCHECK(ok, "a steps() count this component admitted as an <integer> math function does not evaluate");
        /* css-values-4 §10.9: an `<integer>` math function is "rounded to the nearest integer"; the count's range
           is clamped at computed-value time (§10.12), to the least §2.3 admits for the position. */
        r = isnan(v.num.px) ? 0 : floor(v.num.px + 0.5);
        f.steps = (long)fmin(fmax(r, f.position == CSS_STEP_JUMP_NONE ? 2 : 1), 2147483647.0);
        free(steps_math);
        steps_math = NULL;
    }
    out = ez_serialize(&f, keyword, NULL);
    css_easing_function_release(&f);
    return out;
}

void css_easing_function_parse_computed(const char *computed, CssEasingFunction *out)
{
    char *steps_math;
    const char *keyword;
    bool parsed = ez_parse(computed, strlen(computed), out, &steps_math, &keyword);

    CHECK(parsed && steps_math == NULL, "a computed easing function this component serialized does not parse back");
}

void css_easing_function_release(CssEasingFunction *f)
{
    free(f->points);
    f->points = NULL;
    f->npoints = 0;
}

/* §2.1.2 "Output" for a canonicalized linear() function. */
static double ez_linear_output(const CssEasingFunction *f, double x, bool before)
{
    const CssLinearPoint *p = f->points;
    size_t n = f->npoints, i, a, b;

    if (n == 0) return x;   /* the `linear` keyword: linear(0, 1) */
    if (n == 1) return p[0].output;
    if (x == p[0].input && before) return p[0].output;
    for (i = n; i-- > 0;)
        if (p[i].input == x) return p[i].output;
    if (x < p[0].input) {
        a = 0;
        b = 1;
        if (p[a].input == p[b].input) return p[a].output;
    } else if (x > p[n - 1].input) {
        a = n - 2;
        b = n - 1;
        if (p[a].input == p[b].input) return p[b].output;
    } else {
        for (a = n - 1; a > 0 && !(p[a].input < x); a--) {}
        for (b = 0; b < n && !(p[b].input > x); b++) {}
        DCHECK(b < n, "a linear() input inside the points' range found no point above it");
    }
    return p[a].output + (x - p[a].input) * (p[b].output - p[a].output) / (p[b].input - p[a].input);
}

/* One coordinate of the Bézier through (0,0), (c1), (c2), (1,1) at parameter t. */
static double ez_bezier(double c1, double c2, double t)
{
    double u = 1 - t;

    return 3 * u * u * t * c1 + 3 * u * t * t * c2 + t * t * t;
}

/* §2.2.2 "Output". Inside [0,1], the y for x: the x coordinate is monotonic in t because both x values are in
   [0,1], so bisection over t converges to the one parameter whose x is `x`, to the double's resolution. Outside
   it, the tangent line through the end point the curve meets there. */
static double ez_bezier_output(const CssEasingFunction *f, double x)
{
    double lo = 0, hi = 1, t = x;

    if (x >= 0 && x <= 1) {
        while (hi - lo > 0) {
            double mid = (lo + hi) / 2;

            if (mid == lo || mid == hi) break;
            if (ez_bezier(f->x1, f->x2, mid) < x) lo = mid;
            else hi = mid;
        }
        t = (lo + hi) / 2;
        return ez_bezier(f->y1, f->y2, t);
    }
    if (x < 0) {
        /* t1 is p0; "If the x value of p1 is greater than 0, let t2 be p1. Otherwise, if the x value of p2 is
           greater than 0, let t2 be p2. Otherwise, return 0." */
        if (f->x1 > 0) return x * f->y1 / f->x1;
        if (f->x2 > 0) return x * f->y2 / f->x2;
        return 0;
    }
    /* t2 is p3, and t1 the first of p2 and p1 whose x is less than 1. */
    if (f->x2 < 1) return 1 + (x - 1) * (f->y2 - 1) / (f->x2 - 1);
    if (f->x1 < 1) return 1 + (x - 1) * (f->y1 - 1) / (f->x1 - 1);
    return 1;
}

/* §2.3.2 "Output". */
static double ez_steps_output(const CssEasingFunction *f, double x, bool before)
{
    double steps = (double)f->steps, jumps, cur;

    if (before) return 0;
    if (x < 0) return 0;
    if (x >= 1) return 1;
    cur = floor(x * steps);
    switch (f->position) {
    case CSS_STEP_START:
    case CSS_STEP_JUMP_START: cur += 1; jumps = steps; break;
    case CSS_STEP_END:
    case CSS_STEP_JUMP_END:   jumps = steps; break;
    case CSS_STEP_JUMP_NONE:  jumps = steps - 1; break;
    case CSS_STEP_JUMP_BOTH:  cur += 1; jumps = steps + 1; break;
    default:
        DFAIL("a steps() function holds no step position §2.3 defines");
        return 0;
    }
    return cur / jumps;
}

double css_easing_function_output(const CssEasingFunction *f, double input, bool before)
{
    switch (f->kind) {
    case CSS_EASING_LINEAR:       return ez_linear_output(f, input, before);
    case CSS_EASING_CUBIC_BEZIER: return ez_bezier_output(f, input);
    case CSS_EASING_STEPS:        return ez_steps_output(f, input, before);
    default:
        DFAIL("the output of an easing function of no kind §2 defines was asked");
        return input;
    }
}
