/* The compositing operators — see composite_operator.h. Skia's names for the two divisions: `div255` rounds a sum of
   products up, the exact one to nearest, and which an operator takes is Chromium's. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/graphics/composite_operator.h"

static const char *const NAMES[] = {
#define COMPOSITE_OPERATOR_NAME(id, name) name,
    COMPOSITE_OPERATORS(COMPOSITE_OPERATOR_NAME)
#undef COMPOSITE_OPERATOR_NAME
};

const char *composite_operator_name(CompositeOperator op)
{
    DCHECK((unsigned)op < COMPOSITE_OPERATOR_COUNT, "an operator outside the list was named");
    return NAMES[op];
}

CompositeOperator composite_operator_of(const char *name, size_t len)
{
    int i;

    for (i = 0; i < COMPOSITE_OPERATOR_COUNT; i++)
        if (strlen(NAMES[i]) == len && memcmp(NAMES[i], name, len) == 0) break;
    return (CompositeOperator)i;
}

bool composite_operator_is_unbounded(CompositeOperator op)
{
    return op == COMPOSITE_COPY || op == COMPOSITE_SOURCE_IN || op == COMPOSITE_SOURCE_OUT ||
           op == COMPOSITE_DESTINATION_IN || op == COMPOSITE_DESTINATION_ATOP;
}

static int div255(int v)       { return (v + 255) >> 8; }
static int div255_exact(int v) { return (v + 127) / 255; }
static int min_int(int a, int b) { return a < b ? a : b; }
static int max_int(int a, int b) { return a > b ? a : b; }

/* A component in [0, 1] to a byte, halves to even as the raster pipeline's conversion instruction rounds. */
static uint8_t quantize(float v)
{
    v = v < 0 ? 0 : v > 1 ? 1 : v;
    return (uint8_t)lrintf(v * 255.0f);
}

CompositeSource composite_source_of_color(double r, double g, double b, double a)
{
    const double c[3] = { r, g, b };
    CompositeSource s;
    int i;

    for (i = 0; i < 4; i++) {
        s.f[i] = (float)(i < 3 ? c[i] * a : a);
        s.b[i] = quantize(s.f[i]);
    }
    return s;
}

CompositeSource composite_source_of_bytes(const uint8_t premultiplied[4])
{
    CompositeSource s;
    int i;

    for (i = 0; i < 4; i++) {
        s.b[i] = premultiplied[i];
        s.f[i] = (float)premultiplied[i] * (1.0f / 255.0f);
    }
    return s;
}

/* The operators over bytes: one channel, `i` 3 for alpha. */
static int composite_channel(CompositeOperator op, int i, int s, int d, int sa, int da)
{
    int isa = 255 - sa, ida = 255 - da;

    switch (op) {
    case COMPOSITE_SOURCE_OVER:      return s + ((d * (256 - sa)) >> 8);
    case COMPOSITE_COPY:             return s;
    case COMPOSITE_SOURCE_IN:        return div255_exact(s * da);
    case COMPOSITE_SOURCE_OUT:       return div255_exact(s * ida);
    case COMPOSITE_DESTINATION_IN:   return div255_exact(d * sa);
    case COMPOSITE_DESTINATION_OUT:  return div255_exact(d * isa);
    case COMPOSITE_DESTINATION_OVER: return d + div255_exact(s * ida);
    case COMPOSITE_SOURCE_ATOP:      return div255(s * da + d * isa);
    case COMPOSITE_DESTINATION_ATOP: return div255(d * sa + s * ida);
    case COMPOSITE_XOR:              return div255(s * ida + d * isa);
    case COMPOSITE_LIGHTER:          return min_int(255, s + d);
    case COMPOSITE_SCREEN:           return s + d - div255_exact(s * d);
    case COMPOSITE_MULTIPLY:         return div255(s * ida + d * isa + s * d);
    default:                         break;
    }
    if (i == 3) return sa + div255(da * isa);
    switch (op) {
    case COMPOSITE_DARKEN:     return s + d - div255(max_int(s * da, d * sa));
    case COMPOSITE_LIGHTEN:    return s + d - div255(min_int(s * da, d * sa));
    case COMPOSITE_DIFFERENCE: return s + d - 2 * div255(min_int(s * da, d * sa));
    case COMPOSITE_EXCLUSION:  return s + d - 2 * div255(s * d);
    case COMPOSITE_HARD_LIGHT:
        return div255(s * ida + d * isa + (2 * s <= sa ? 2 * s * d : sa * da - 2 * (sa - s) * (da - d)));
    case COMPOSITE_OVERLAY:
        return div255(s * ida + d * isa + (2 * d <= da ? 2 * s * d : sa * da - 2 * (sa - s) * (da - d)));
    default:
        DFAILF("the operator %s has no arithmetic over bytes", composite_operator_name(op));
        return d;
    }
}

/* The separable blend modes over floats: one colour channel. */
static float blend_channel(CompositeOperator op, float s, float d, float sa, float da)
{
    float isa = 1 - sa, ida = 1 - da;

    if (op == COMPOSITE_COLOR_BURN) {
        if (d == da) return d + s * ida;
        if (s == 0) return d * isa;
        return sa * (da - fminf(da, (da - d) * sa / s)) + s * ida + d * isa;
    }
    if (op == COMPOSITE_COLOR_DODGE) {
        if (d == 0) return s * ida;
        if (s == sa) return s + d * isa;
        return sa * fminf(da, d * sa / (sa - s)) + s * ida + d * isa;
    }
    DCHECK(op == COMPOSITE_SOFT_LIGHT, "a separable blend mode with no arithmetic over floats was asked for");
    {
        float m = da > 0 ? d / da : 0, s2 = 2 * s, m4 = 4 * m;
        float lite = 4 * d <= da ? (m4 * m4 + m4) * (m - 1) + 7 * m : sqrtf(m) - m;

        return s * ida + d * isa + (s2 <= sa ? d * (sa + (s2 - sa) * (1 - m)) : d * sa + da * (s2 - sa) * lite);
    }
}

/* compositing-1 §9.2 "Non-separable blend modes": Lum, Sat, SetSat and SetLum with ClipColor, over premultiplied
   components. */
static float lum(const float c[3]) { return c[0] * 0.30f + c[1] * 0.59f + c[2] * 0.11f; }
static float min3(const float c[3]) { return fminf(c[0], fminf(c[1], c[2])); }
static float max3(const float c[3]) { return fmaxf(c[0], fmaxf(c[1], c[2])); }

static void set_sat(float c[3], float s)
{
    float mn = min3(c), range = max3(c) - mn;
    int i;

    for (i = 0; i < 3; i++) c[i] = range == 0 ? 0 : (c[i] - mn) * s / range;
}

static void set_lum(float c[3], float l, float a)
{
    float diff = l - lum(c), mn, mx;
    int i;

    for (i = 0; i < 3; i++) c[i] += diff;
    mn = min3(c);
    mx = max3(c);
    l = lum(c);
    for (i = 0; i < 3; i++) {
        if (mn < 0 && l != mn) c[i] = l + (c[i] - l) * l / (l - mn);
        if (mx > a && mx != l) c[i] = l + (c[i] - l) * (a - l) / (mx - l);
        if (c[i] < 0) c[i] = 0;
    }
}

static void blend_non_separable(CompositeOperator op, float out[3], const float s[4], const float d[4])
{
    float sa = s[3], da = d[3];
    bool hue = op == COMPOSITE_HUE, saturation = op == COMPOSITE_SATURATION, color = op == COMPOSITE_COLOR;
    const float *from = hue || color ? s : d;
    float scale = color ? da : sa;
    int i;

    for (i = 0; i < 3; i++) out[i] = from[i] * scale;
    if (hue) set_sat(out, (max3(d) - min3(d)) * sa);
    if (saturation) set_sat(out, (max3(s) - min3(s)) * da);
    set_lum(out, op == COMPOSITE_LUMINOSITY ? lum(s) * da : lum(d) * sa, sa * da);
}

static bool composite_operator_is_over_floats(CompositeOperator op)
{
    return op == COMPOSITE_COLOR_DODGE || op == COMPOSITE_COLOR_BURN || op == COMPOSITE_SOFT_LIGHT ||
           op == COMPOSITE_HUE || op == COMPOSITE_SATURATION || op == COMPOSITE_COLOR || op == COMPOSITE_LUMINOSITY;
}

/* A covered part of the pixel: the operators for which scaling the source by the coverage and interpolating the
   result between the two pixels are one answer scale the source. */
static bool composite_operator_takes_coverage_as_alpha(CompositeOperator op)
{
    return op == COMPOSITE_SOURCE_OVER || op == COMPOSITE_DESTINATION_OVER || op == COMPOSITE_DESTINATION_OUT ||
           op == COMPOSITE_SOURCE_ATOP || op == COMPOSITE_XOR || op == COMPOSITE_LIGHTER;
}

void composite_pixel(CompositeOperator op, uint8_t *dst, const CompositeSource *src, uint8_t coverage)
{
    CompositeSource scaled;
    uint8_t out[4];
    int i;

    DCHECK((unsigned)op < COMPOSITE_OPERATOR_COUNT, "a pixel was composited with an operator outside the list");
    if (coverage == 0) return;
    if (coverage != 255 && composite_operator_takes_coverage_as_alpha(op)) {
        for (i = 0; i < 4; i++) {
            scaled.b[i] = (uint8_t)div255_exact(src->b[i] * coverage);
            scaled.f[i] = src->f[i] * ((float)coverage * (1.0f / 255.0f));
        }
        src = &scaled;
        coverage = 255;
    }
    if (composite_operator_is_over_floats(op)) {
        const float *s = src->f;
        float d[4], c[3];

        for (i = 0; i < 4; i++) d[i] = (float)dst[i] * (1.0f / 255.0f);
        if (op == COMPOSITE_COLOR_DODGE || op == COMPOSITE_COLOR_BURN || op == COMPOSITE_SOFT_LIGHT) {
            for (i = 0; i < 3; i++) out[i] = quantize(blend_channel(op, s[i], d[i], s[3], d[3]));
        } else {
            blend_non_separable(op, c, s, d);
            for (i = 0; i < 3; i++) out[i] = quantize(s[i] * (1 - d[3]) + d[i] * (1 - s[3]) + c[i]);
        }
        out[3] = quantize(s[3] + d[3] * (1 - s[3]));
    } else {
        for (i = 0; i < 4; i++)
            out[i] = (uint8_t)min_int(255, composite_channel(op, i, src->b[i], dst[i], src->b[3], dst[3]));
    }
    for (i = 0; i < 4; i++)
        dst[i] = coverage == 255 ? out[i] : (uint8_t)div255(dst[i] * (255 - coverage) + out[i] * coverage);
}

void composite_unpremultiply(uint8_t out[4], const uint8_t premultiplied[4])
{
    float inverse = premultiplied[3] ? 1.0f / ((float)premultiplied[3] * (1.0f / 255.0f)) : 0;
    int i;

    for (i = 0; i < 3; i++) out[i] = quantize((float)premultiplied[i] * (1.0f / 255.0f) * inverse);
    out[3] = premultiplied[3];
}

void composite_premultiply(uint8_t out[4], const uint8_t straight[4])
{
    int i;

    for (i = 0; i < 3; i++) out[i] = (uint8_t)div255_exact(straight[i] * straight[3]);
    out[3] = straight[3];
}
