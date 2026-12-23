/* See filter_surface.h. */
#include "core/graphics/filter_surface.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"

double filter_surface_outset(const FilterEffect *e, uint32_t n)
{
    double out = 0.0;

    for (uint32_t i = 0; i < n; i++) {
        if (e[i].kind == FILTER_EFFECT_MATRIX) continue;
        out += 3.0 * e[i].sigma;
        if (e[i].kind == FILTER_EFFECT_SHADOW) out += fmax(fabs(e[i].dx), fabs(e[i].dy));
    }
    return out;
}

static uint8_t *fs_alloc(size_t n)
{
    uint8_t *p = lexbor_calloc(n + 1, 1);

    CHECK(p != NULL, "out of memory for the image a filter is applied to");
    return p;
}

/* `px`, `w` by `h` premultiplied pixels, blurred in place. */
static void fs_blur(uint8_t *px, int w, int h, double sigma)
{
    uint8_t *other;
    float *kernel;
    int radius = 0;

    kernel = filter_effect_blur_kernel(sigma, false, &radius);
    if (radius > 0) {
        other = fs_alloc((size_t)w * (size_t)h * 4);
        for (int y = 0; y < h; y++) filter_effect_blur_line(other, px, w, h, 4, kernel, radius, false, y);
        for (int x = 0; x < w; x++) filter_effect_blur_line(px, other, w, h, 4, kernel, radius, true, x);
        lexbor_free(other);
    }
    lexbor_free(kernel);
}

/* filter-effects-1 §6.1's drop-shadow(): the image's alpha in the shadow's colour, moved and blurred, under the image. */
static void fs_shadow(uint8_t *px, int w, int h, const FilterEffect *e, double scale)
{
    uint8_t *shadow = fs_alloc((size_t)w * (size_t)h * 4);
    const int dx = (int)lrint(e->dx * scale), dy = (int)lrint(e->dy * scale);
    CssColor c = e->color;

    css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            const int sx = x - dx, sy = y - dy;
            CompositeSource paint;

            if (sx < 0 || sy < 0 || sx >= w || sy >= h) continue;
            paint = composite_source_of_color(c.c[0], c.c[1], c.c[2],
                                              c.a * px[((size_t)sy * (size_t)w + (size_t)sx) * 4 + 3] / 255.0);
            memcpy(shadow + ((size_t)y * (size_t)w + (size_t)x) * 4, paint.b, 4);
        }
    fs_blur(shadow, w, h, e->sigma * scale);
    for (size_t i = 0; i < (size_t)w * (size_t)h; i++) {
        CompositeSource over = composite_source_of_bytes(px + i * 4);

        memcpy(px + i * 4, shadow + i * 4, 4);
        composite_pixel(COMPOSITE_SOURCE_OVER, px + i * 4, &over, 255);
    }
    lexbor_free(shadow);
}

/* `at`, a coordinate outside [0, n), as the pixel the image mirrored at its edges has there. */
static int fs_mirror(int at, int n)
{
    int period = 2 * n, m = ((at % period) + period) % period;

    return m < n ? m : period - 1 - m;
}

void filter_surface_apply(RasterSurface *s, const FilterEffect *e, uint32_t n, double scale, bool mirror)
{
    const int pad = mirror ? (int)ceil(filter_surface_outset(e, n) * scale) : 0;
    const int w = s->width + 2 * pad, h = s->height + 2 * pad;
    uint8_t *px;

    if (s->width == 0 || s->height == 0 || n == 0) return;
    px = fs_alloc((size_t)w * (size_t)h * 4);
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            const int sx = pad ? fs_mirror(x - pad, s->width) : x, sy = pad ? fs_mirror(y - pad, s->height) : y;

            composite_premultiply(px + ((size_t)y * (size_t)w + (size_t)x) * 4,
                                  s->px + ((size_t)sy * (size_t)s->width + (size_t)sx) * 4);
        }
    for (uint32_t i = 0; i < n; i++) {
        switch ((FilterEffectKind)e[i].kind) {
        case FILTER_EFFECT_MATRIX: filter_effect_matrix_row(&e[i], px, (size_t)w * (size_t)h); break;
        case FILTER_EFFECT_BLUR:   fs_blur(px, w, h, e[i].sigma * scale); break;
        case FILTER_EFFECT_SHADOW: fs_shadow(px, w, h, &e[i], scale); break;
        }
    }
    for (int y = 0; y < s->height; y++)
        for (int x = 0; x < s->width; x++)
            composite_unpremultiply(s->px + ((size_t)y * (size_t)s->width + (size_t)x) * 4,
                                    px + ((size_t)(y + pad) * (size_t)w + (size_t)(x + pad)) * 4);
    lexbor_free(px);
}

void filter_surface_blend(RasterSurface *dst, const RasterSurface *src, CompositeOperator op, double alpha)
{
    for (int y = 0; y < src->height; y++) {
        const uint8_t *p = raster_surface_at(src, src->x, src->y + y);
        uint8_t *q = raster_surface_at(dst, src->x, src->y + y);

        for (int x = 0; x < src->width; x++, p += 4, q += 4) {
            CompositeSource s;
            uint8_t under[4];

            if (p[3] == 0) continue;
            s = composite_source_of_color(p[0] / 255.0, p[1] / 255.0, p[2] / 255.0, p[3] / 255.0 * alpha);
            composite_premultiply(under, q);
            composite_pixel(op, under, &s, 255);
            composite_unpremultiply(q, under);
        }
    }
}
