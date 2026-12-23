/* The filter functions — see filter_effect.h. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/filter_effect.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* A blur wider than this is painted as one this wide. */
#define FILTER_BLUR_RADIUS_MAX 4096

static double unit(double v)
{
    return fmin(fmax(v, 0), 1);
}

/* Each channel scaled by `slope` and moved by `intercept`. */
static void linear(FilterEffect *e, double slope, double intercept)
{
    int i;

    for (i = 0; i < 3; i++) {
        e->matrix[i * 5] = slope;
        e->matrix[i * 4 + 3] = intercept;
    }
}

/* The matrix whose rows are `base` plus `a` times `by`. */
static void blend(FilterEffect *e, const double base[9], const double by[9], double a)
{
    int i;

    for (i = 0; i < 9; i++) e->matrix[i / 3 * 4 + i % 3] = base[i] + a * by[i];
}

bool filter_effect_color(const char *name, double amount, FilterEffect *out)
{
    static const double LUMA[9] = { 0.213, 0.715, 0.072, 0.213, 0.715, 0.072, 0.213, 0.715, 0.072 };
    static const double SATURATE[9] = { 0.787, -0.715, -0.072, -0.213, 0.285, -0.072, -0.213, -0.715, 0.928 };
    static const double HUE_COS[9] = { 0.787, -0.715, -0.072, -0.213, 0.285, -0.072, -0.213, -0.715, 0.928 };
    static const double HUE_SIN[9] = { -0.213, -0.715, 0.928, 0.143, 0.140, -0.283, -0.787, 0.715, 0.072 };
    static const double GRAY[9] = { 0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722 };
    static const double GRAY_KEEP[9] = { 0.7874, -0.7152, -0.0722, -0.2126, 0.2848, -0.0722, -0.2126, -0.7152, 0.9278 };
    static const double SEPIA[9] = { 0.393, 0.769, 0.189, 0.349, 0.686, 0.168, 0.272, 0.534, 0.131 };
    static const double SEPIA_KEEP[9] = { 0.607, -0.769, -0.189, -0.349, 0.314, -0.168, -0.272, -0.534, 0.869 };
    double angle = fmod(amount, 360) * (M_PI / 180);

    memset(out, 0, sizeof *out);
    out->kind = FILTER_EFFECT_MATRIX;
    out->opacity = 1;
    linear(out, 1, 0);
    if (strcmp(name, "brightness") == 0) {
        linear(out, amount, 0);
    } else if (strcmp(name, "contrast") == 0) {
        linear(out, amount, 0.5 - 0.5 * amount);
    } else if (strcmp(name, "invert") == 0) {
        linear(out, 1 - 2 * unit(amount), unit(amount));
    } else if (strcmp(name, "opacity") == 0) {
        out->opacity = unit(amount);
    } else if (strcmp(name, "grayscale") == 0) {
        blend(out, GRAY, GRAY_KEEP, 1 - unit(amount));
    } else if (strcmp(name, "sepia") == 0) {
        blend(out, SEPIA, SEPIA_KEEP, 1 - unit(amount));
    } else if (strcmp(name, "saturate") == 0) {
        blend(out, LUMA, SATURATE, amount);
    } else if (strcmp(name, "hue-rotate") == 0) {
        double part[9];
        int i;

        for (i = 0; i < 9; i++) part[i] = LUMA[i] + cos(angle) * HUE_COS[i];
        blend(out, part, HUE_SIN, sin(angle));
    } else {
        return false;
    }
    return true;
}

void filter_effect_matrix_row(const FilterEffect *e, uint8_t *px, size_t n)
{
    uint8_t s[4], o[4];
    size_t i;
    int k;

    for (i = 0; i < n; i++, px += 4) {
        if (px[3] == 0) continue;
        composite_unpremultiply(s, px);
        for (k = 0; k < 3; k++) {
            const double *m = e->matrix + k * 4;

            o[k] = (uint8_t)lrint(unit((m[0] * s[0] + m[1] * s[1] + m[2] * s[2]) / 255 + m[3]) * 255);
        }
        o[3] = (uint8_t)lrint(s[3] * e->opacity);
        composite_premultiply(px, o);
    }
}

/* `n` weights convolved with a box of `w`, into `out`'s n + w - 1. */
static void box(const double *in, int n, int w, double *out)
{
    double sum = 0;
    int i;

    for (i = 0; i < n + w - 1; i++) {
        if (i < n) sum += in[i];
        if (i >= w) sum -= in[i - w];
        out[i] = sum / w;
    }
}

float *filter_effect_blur_kernel(double sigma, bool canvas, int *radius)
{
    double *a, *b, sum = 0;
    float *k;
    int w, r, i;

    if (canvas && sigma < 2) {
        r = (int)ceil(3 * sigma);
        k = lexbor_calloc((size_t)r + 1, sizeof *k);
        CHECK(k != NULL, "a blur's kernel could not be allocated");
        for (i = 0; i <= r; i++) sum += (i ? 2 : 1) * (sigma > 0 ? exp(-(double)i * i / (2 * sigma * sigma)) : 1);
        for (i = 0; i <= r; i++) k[i] = (float)((sigma > 0 ? exp(-(double)i * i / (2 * sigma * sigma)) : 1) / sum);
        *radius = r;
        return k;
    }
    /* §9.14: "if d is odd, use three box-blurs of size "d"", and if it is even two of size d, a half pixel to either side,
       and one of d + 1. */
    w = (int)fmax(fmin(floor(sigma * 3 * sqrt(2 * M_PI) / 4 + 0.5), 2 * FILTER_BLUR_RADIUS_MAX / 3), 1);
    r = w % 2 ? 3 * (w - 1) / 2 : 3 * w / 2 - 1;
    a = lexbor_calloc(2 * (size_t)r + 1, sizeof *a);
    b = lexbor_calloc(2 * (size_t)r + 1, sizeof *b);
    k = lexbor_calloc((size_t)r + 1, sizeof *k);
    CHECK(a != NULL && b != NULL && k != NULL, "a blur's kernel could not be allocated");
    for (i = 0; i < w; i++) a[i] = 1.0 / w;
    box(a, w, w, b);
    box(b, 2 * w - 1, w % 2 ? w : w + 1, a);
    for (i = 0; i <= r; i++) k[i] = (float)a[r + i];
    lexbor_free(a);
    lexbor_free(b);
    *radius = r;
    return k;
}

void filter_effect_blur_line(uint8_t *dst, const uint8_t *src, int width, int height, int channels, const float *kernel,
                             int radius, bool vertical, int line)
{
    size_t step = (size_t)(vertical ? width : 1) * (size_t)channels;
    size_t start = (size_t)line * (size_t)(vertical ? 1 : width) * (size_t)channels;
    int n = vertical ? height : width, c, i, k;

    for (c = 0; c < channels; c++) {
        for (i = 0; i < n; i++) {
            float sum = kernel[0] * src[start + (size_t)i * step + (size_t)c];

            for (k = 1; k <= radius; k++) {
                if (i - k >= 0) sum += kernel[k] * src[start + (size_t)(i - k) * step + (size_t)c];
                if (i + k < n) sum += kernel[k] * src[start + (size_t)(i + k) * step + (size_t)c];
            }
            dst[start + (size_t)i * step + (size_t)c] = (uint8_t)lrintf(fminf(sum, 255));
        }
    }
}
