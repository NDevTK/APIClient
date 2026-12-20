/* css-values-4 §3 "Combining Values" over computed values. See css_interpolation.h. */
#include <math.h>
#include <stdio.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/animation/css_interpolation.h"
#include "core/css/css_color_interpolation.h"
#include "core/css/css_length.h"
#include "core/css/css_property_id.h"

/* The longhands Chrome 155.0.8059.84 interpolates (`interpolable: true` in its
   third_party/blink/renderer/core/css/css_properties.json5), sorted by code point. A property outside it is
   discrete or not animatable, so no pair of its values is transitionable without `allow-discrete`. */
static const char *const INTERPOLABLE[] = {
    "-webkit-border-horizontal-spacing", "-webkit-border-vertical-spacing", "-webkit-mask-box-image-outset",
    "-webkit-mask-box-image-slice", "-webkit-mask-box-image-source", "-webkit-mask-box-image-width",
    "-webkit-mask-position-x", "-webkit-mask-position-y", "-webkit-perspective-origin-x",
    "-webkit-perspective-origin-y", "-webkit-text-emphasis-color", "-webkit-text-fill-color",
    "-webkit-text-stroke-color", "-webkit-text-stroke-width", "-webkit-transform-origin-x",
    "-webkit-transform-origin-y", "-webkit-transform-origin-z", "accent-color", "aspect-ratio", "backdrop-filter",
    "background-color", "background-image", "background-position-x", "background-position-y", "background-size",
    "baseline-shift", "border-bottom-color", "border-bottom-left-radius", "border-bottom-right-radius",
    "border-bottom-width", "border-image-outset", "border-image-slice", "border-image-source", "border-image-width",
    "border-left-color", "border-left-width", "border-right-color", "border-right-width", "border-shape",
    "border-top-color", "border-top-left-radius", "border-top-right-radius", "border-top-width", "bottom",
    "box-shadow", "caret-color", "clip", "clip-path", "color", "column-count", "column-gap", "column-height",
    "column-rule-color", "column-rule-edge-inset-end", "column-rule-edge-inset-start",
    "column-rule-interior-inset-end", "column-rule-interior-inset-start", "column-rule-width", "column-width",
    "contain-intrinsic-height", "contain-intrinsic-width", "corner-bottom-left-shape", "corner-bottom-right-shape",
    "corner-top-left-shape", "corner-top-right-shape", "cx", "cy", "d", "fill", "fill-opacity", "filter",
    "flex-basis", "flex-grow", "flex-shrink", "flood-color", "flood-opacity", "font-palette", "font-size",
    "font-size-adjust", "font-stretch", "font-style", "font-variation-settings", "font-weight", "grid-column-gap",
    "grid-row-gap", "grid-template-columns", "grid-template-rows", "height", "inset-shadow", "left",
    "letter-spacing", "lighting-color", "line-height", "list-style-image", "margin-bottom", "margin-left",
    "margin-right", "margin-top", "mask-image", "mask-position", "mask-size", "math-depth", "max-height",
    "max-width", "min-height", "min-width", "object-position", "object-view-box", "offset-anchor",
    "offset-distance", "offset-path", "offset-position", "offset-rotate", "opacity", "order", "outline-color",
    "outline-offset", "outline-width", "padding-bottom", "padding-left", "padding-right", "padding-top",
    "perspective", "perspective-origin", "r", "right", "rotate", "row-gap", "row-rule-color",
    "row-rule-edge-inset-end", "row-rule-edge-inset-start", "row-rule-interior-inset-end",
    "row-rule-interior-inset-start", "row-rule-width", "rx", "ry", "scale", "scroll-margin-bottom",
    "scroll-margin-left", "scroll-margin-right", "scroll-margin-top", "scroll-padding-bottom",
    "scroll-padding-left", "scroll-padding-right", "scroll-padding-top", "shape-image-threshold", "shape-margin",
    "shape-outside", "stop-color", "stop-opacity", "stroke", "stroke-dasharray", "stroke-dashoffset",
    "stroke-miterlimit", "stroke-opacity", "stroke-width", "tab-size", "text-decoration-color",
    "text-decoration-inset", "text-decoration-thickness", "text-emphasis-color", "text-indent", "text-shadow",
    "text-size-adjust", "text-underline-offset", "top", "transform", "transform-origin", "translate",
    "vertical-align", "view-transition-class", "view-transition-group", "view-transition-name", "visibility",
    "width", "word-spacing", "x", "y", "z-index", "zoom",
};

/* The interpolation type of a property: which computed values it holds and how a pair combines. */
typedef enum {
    CI_NONE = 0,     /* not interpolable */
    CI_NUMBER,       /* css-values-4 §5.3.1 "Computation and Combination of <number>" */
    CI_INTEGER,      /* §5.2.1 "Computation and Combination of <integer>"; `auto` is no integer */
    CI_LENGTH,       /* §5.6.1 "Computation and Combination of Percentage and Dimension Mixes" */
    CI_COLOR,        /* §8.1.1 "Combination of <color>" */
    CI_VISIBILITY,   /* Chrome 155's visible-wins step (see the header) */
    CI_LINE_HEIGHT,  /* a number or a length, each with its own kind; `normal` is neither */
    CI_TAB_SIZE,     /* a number or a length, each with its own kind */
    CI_CLIP,         /* css-masking-1 Appendix A's rect(), offset by offset; `auto` is no length */
    CI_UNBUILT       /* a type this file does not build yet */
} CiType;

/* The properties whose computed value is a number or an integer, each with its grammar's range: css-color-4 §3.3
   "Transparency: the opacity property" and SVG 2's three opacities [0,1], css-flexbox-1 §7.2 "Components of Flexibility"'s two factors and
   css-fonts-4 §2.2 "Font weight: the font-weight property" over [1,1000], SVG 2's stroke-miterlimit [1,∞). */
static const struct { const char *name; CiType type; double lo, hi; } CI_NUMBERS[] = {
    { "fill-opacity", CI_NUMBER, 0, 1 },       { "flex-grow", CI_NUMBER, 0, INFINITY },
    { "flex-shrink", CI_NUMBER, 0, INFINITY }, { "font-weight", CI_NUMBER, 1, 1000 },
    { "opacity", CI_NUMBER, 0, 1 },            { "order", CI_INTEGER, -INFINITY, INFINITY },
    { "stop-opacity", CI_NUMBER, 0, 1 },       { "stroke-miterlimit", CI_NUMBER, 1, INFINITY },
    { "stroke-opacity", CI_NUMBER, 0, 1 },     { "z-index", CI_INTEGER, -INFINITY, INFINITY },
};

static int ci_cmp(const void *k, const void *e) { return strcmp((const char *)k, *(const char *const *)e); }

bool css_interpolation_property_interpolable(const char *property)
{
    return css_interpolation_property_index(property) >= 0;
}

int css_interpolation_property_index(const char *property)
{
    const char *const *at;

    DCHECK(property != NULL, "whether a property interpolates was asked of no property");
    at = bsearch(property, INTERPOLABLE, sizeof INTERPOLABLE / sizeof INTERPOLABLE[0], sizeof INTERPOLABLE[0],
                 ci_cmp);
    return at != NULL ? (int)(at - INTERPOLABLE) : -1;
}

const char *css_interpolation_property_at(size_t i)
{
    return i < sizeof INTERPOLABLE / sizeof INTERPOLABLE[0] ? INTERPOLABLE[i] : NULL;
}

/* `property`'s type and, for a number, its range. */
static CiType ci_type(const char *property, double *lo, double *hi)
{
    CssPropertyId id;
    size_t i;

    *lo = -INFINITY;
    *hi = INFINITY;
    if (!css_interpolation_property_interpolable(property)) return CI_NONE;
    for (i = 0; i < sizeof CI_NUMBERS / sizeof CI_NUMBERS[0]; i++)
        if (strcmp(CI_NUMBERS[i].name, property) == 0) {
            *lo = CI_NUMBERS[i].lo;
            *hi = CI_NUMBERS[i].hi;
            return CI_NUMBERS[i].type;
        }
    if (strcmp(property, "clip") == 0) return CI_CLIP;
    id = css_property_id_of(property);
    if (id == CSS_PROPERTY_INVALID) return CI_UNBUILT;
    if (css_property_range(id) == CSS_RANGE_NON_NEGATIVE) *lo = 0;
    switch (css_property_shape(id)) {
    case CSS_COMPUTED_SHAPE_LENGTH: return CI_LENGTH;
    case CSS_COMPUTED_SHAPE_COLOR: return CI_COLOR;
    case CSS_COMPUTED_SHAPE_LINE_HEIGHT: *lo = 0; return CI_LINE_HEIGHT;
    case CSS_COMPUTED_SHAPE_TAB_SIZE: *lo = 0; return CI_TAB_SIZE;
    case CSS_COMPUTED_SHAPE_KEYWORD:
        DCHECKF(strcmp(property, "visibility") == 0, "`%s` is a keyword property Chrome interpolates and this file "
                "gives no type: build its interpolation type", property);
        return CI_VISIBILITY;
    default:
        return CI_UNBUILT;
    }
}

/* A computed value that is a whole number in CSSOM's serialization, written to `*out` only then. */
static bool ci_number(const char *s, double *out)
{
    char *end = NULL;
    double v = strtod(s, &end);

    if (end == s || *end != '\0') return false;
    *out = v;
    return true;
}

/* A number followed by exactly `unit`, written to `*out` only then. */
static bool ci_dimension(const char *s, const char *unit, double *out)
{
    char *end = NULL;
    double v = strtod(s, &end);

    if (end == s || strcmp(end, unit) != 0) return false;
    *out = v;
    return true;
}

/* A computed <length-percentage> as css_length_serialize writes it: a length, a percentage or §10.13's
   two-term `calc(P% + Lpx)`. False for a keyword. */
typedef struct {
    bool has_px, has_pct;
    double px, pct;
} CiLength;

static bool ci_length(const char *s, CiLength *out)
{
    double pct, px;
    char op = 0;
    int n = 0;

    memset(out, 0, sizeof *out);
    if (ci_dimension(s, "px", &out->px)) return out->has_px = true;
    if (ci_dimension(s, "%", &out->pct)) return out->has_pct = true;
    if (sscanf(s, "calc(%lf%% %c %lfpx)%n", &pct, &op, &px, &n) == 3 && n > 0 && s[n] == '\0' &&
        (op == '+' || op == '-')) {
        out->has_px = out->has_pct = true;
        out->pct = pct;
        out->px = op == '+' ? px : -px;
        return true;
    }
    if (strchr(s, '(') != NULL)
        DFAILF("a computed length `%s` is a math function css-values-4 §10.14 \"Combination of Math Functions\" "
               "interpolates as a calculation tree: build that interpolation", s);
    return false;
}

/* A line height or tab size: a number, or an absolute length (`kind` 1 and 2), or neither (0). */
static int ci_number_or_px(const char *s, double *v)
{
    if (ci_number(s, v)) return 1;
    if (ci_dimension(s, "px", v)) return 2;
    return 0;
}

/* A computed clip as css_clip_computed writes it: `rect(` and four offsets, each `auto` (NAN in `px`) or an
   absolute length. False for `auto`. */
static bool ci_clip(const char *s, double px[4])
{
    const char *p = s;
    int i;

    if (strncmp(p, "rect(", 5) != 0) return false;
    p += 5;
    for (i = 0; i < 4; i++) {
        char *end = NULL;

        if (i > 0) {
            if (strncmp(p, ", ", 2) != 0) return false;
            p += 2;
        }
        if (strncmp(p, "auto", 4) == 0) {
            px[i] = NAN;
            p += 4;
            continue;
        }
        px[i] = strtod(p, &end);
        if (end == p || strncmp(end, "px", 2) != 0) return false;
        p = end + 2;
    }
    return strcmp(p, ")") == 0;
}

/* css-values-4 §3's "by computed value" over two rect()s: an offset interpolates where both are lengths, and an
   `auto` meets only an `auto`, which a length cannot be combined with. */
static bool ci_clip_merges(const char *a, const char *b)
{
    double x[4], y[4];
    int i;

    if (!ci_clip(a, x) || !ci_clip(b, y)) return false;
    for (i = 0; i < 4; i++)
        if (isnan(x[i]) != isnan(y[i])) return false;
    return true;
}

static bool ci_color(const char *s, const CssColor *current, CssColor *out, bool *srgb)
{
    bool ok = css_color_parse_in(s, strlen(s), current, CSS_COLOR_SCHEME_LIGHT, out);

    /* CSS Color 4 §13.3 "Color Space for Interpolation": currentcolor is an sRGB-interpolating colour. */
    *srgb = out->legacy_srgb || css_color_is_currentcolor(s, strlen(s));
    return ok;
}

bool css_interpolation_merges(const char *property, const char *a, const char *b)
{
    double lo, hi, x, y;
    CiLength la, lb;
    CiType t = ci_type(property, &lo, &hi);

    DCHECK(a != NULL && b != NULL, "a pair was asked to interpolate with a value missing");
    switch (t) {
    case CI_NONE: return false;
    case CI_NUMBER:
    case CI_INTEGER: return ci_number(a, &x) && ci_number(b, &y);
    case CI_LENGTH: return ci_length(a, &la) && ci_length(b, &lb);
    case CI_COLOR: return true;
    case CI_CLIP: return ci_clip_merges(a, b);
    case CI_VISIBILITY: return strcmp(a, "visible") == 0 || strcmp(b, "visible") == 0;
    case CI_LINE_HEIGHT:
    case CI_TAB_SIZE: return ci_number_or_px(a, &x) != 0 && ci_number_or_px(a, &x) == ci_number_or_px(b, &y);
    case CI_UNBUILT:
        /* Named residual. Not covered: a pair of a type this file does not build (a transform list, a filter list,
           a shadow list, an image, a paint, a position, a dash array), which Chrome's type merges per pair. Next
           diff: those types, transform first. Its absence shows as a CSSTransition for a pair Chrome starts none
           for, such as a box-shadow with and without `inset`. */
        return true;
    }
    DFAIL("an interpolation type was asked to merge with no arm for it");
    return false;
}

static double ci_mix(double a, double b, double p) { return (1 - p) * a + p * b; }

static char *ci_checked(char *s)
{
    CHECK(s != NULL, "css interpolation: OOM serializing an interpolated value");
    return s;
}

char *css_interpolation_at(const char *property, const char *a, const char *b, double p, const CssColor *current)
{
    double lo, hi, x, y, v;
    CiType t = ci_type(property, &lo, &hi);

    DCHECKF(css_interpolation_merges(property, a, b), "`%s: %s` and `%s` were interpolated and do not merge",
            property, a, b);
    switch (t) {
    case CI_NUMBER:
    case CI_INTEGER:
        ci_number(a, &x);
        ci_number(b, &y);
        v = ci_mix(x, y, p);
        /* §5.2.1's "rounding to the nearest integer", which css-values-4 §10.3's round() breaks toward +∞. */
        if (t == CI_INTEGER) v = floor(v + 0.5);
        return ci_checked(css_length_serialize_number(fmin(fmax(v, lo), hi), ""));
    case CI_LENGTH: {
        CiLength la, lb;
        double px, pct;

        ci_length(a, &la);
        ci_length(b, &lb);
        px = ci_mix(la.px, lb.px, p);
        pct = ci_mix(la.pct, lb.pct, p);
        /* §5.6.1: two lengths interpolate as a length and two percentages as a percentage, each clamped by
           §3.1; any other pair is a calc() whose clamp waits for the used value (§10.12 "Range Checking"). */
        if (!la.has_pct && !lb.has_pct) return ci_checked(css_length_serialize_px(fmax(px, lo)));
        if (!la.has_px && !lb.has_px) return ci_checked(css_length_serialize_pct(fmax(pct, lo)));
        return ci_checked(css_length_serialize_calc(pct, px));
    }
    case CI_COLOR: {
        CssColor ca, cb, r;
        CssColorInterpolationMethod m = { CSS_COLOR_SPACE_OKLAB, CSS_HUE_SHORTER };
        CssColorInterpolation ip;
        char out[CSS_COLOR_FUNCTION_MAX];
        bool sa, sb, ok;

        ok = ci_color(a, current, &ca, &sa) && ci_color(b, current, &cb, &sb);
        DCHECKF(ok, "a computed colour `%s` or `%s` does not parse back", a, b);
        /* CSS Color 4 §13.3: Oklab, "however, user agents must handle interpolation between two
           sRGB-interpolating colors in gamma-encoded sRGB space". */
        if (sa && sb) m.space = CSS_COLOR_SPACE_SRGB;
        css_color_interpolation_prepare(ca, cb, &m, &ip);
        r = css_color_interpolation_at(&ip, p);
        r = css_color_make(r.space, r.c[0], r.c[1], r.c[2], fmin(fmax(r.a, 0), 1), r.missing,
                           m.space == CSS_COLOR_SPACE_SRGB);
        css_color_serialize_computed(&r, out);
        return ci_checked(strdup(out));
    }
    case CI_CLIP: {
        double ra[4], rb[4];
        char *out = ci_checked(strdup("rect("));
        int i;

        ci_clip(a, ra);
        ci_clip(b, rb);
        for (i = 0; i < 4; i++) {
            char *part = isnan(ra[i]) ? strdup("auto") : css_length_serialize_px(ci_mix(ra[i], rb[i], p));
            size_t n = strlen(out);
            char *grown;

            ci_checked(part);
            grown = realloc(out, n + strlen(part) + 4);

            CHECK(grown != NULL, "css interpolation: OOM serializing an interpolated clip");
            out = grown;
            sprintf(out + n, "%s%s%s", i > 0 ? ", " : "", part, i == 3 ? ")" : "");
            free(part);
        }
        return out;
    }
    case CI_VISIBILITY:
        if (p <= 0) return ci_checked(strdup(a));
        if (p >= 1) return ci_checked(strdup(b));
        return ci_checked(strdup("visible"));
    case CI_LINE_HEIGHT:
    case CI_TAB_SIZE: {
        int k = ci_number_or_px(a, &x);

        ci_number_or_px(b, &y);
        v = fmax(ci_mix(x, y, p), lo);
        return ci_checked(k == 1 ? css_length_serialize_number(v, "") : css_length_serialize_px(v));
    }
    case CI_UNBUILT:
        DFAILF("`%s` was interpolated, and this file builds no interpolation type for it: build its type "
               "(css-values-4 §3 \"Combining Values\" names the section of each value type)", property);
        return ci_checked(strdup(p < 0.5 ? a : b));
    case CI_NONE:
        break;
    }
    DFAIL("a property with no interpolation type was interpolated");
    return ci_checked(strdup(p < 0.5 ? a : b));
}
