/* A canvas operation's rows — see canvas_raster.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/canvas/canvas_raster.h"

/* ---- coverage ---------------------------------------------------------------------------------------------- */

typedef struct { uint8_t *cov; CanvasRegion r; } CoverageRows;

static void cover_span(void *user, int y, int x, int len, double coverage)
{
    const CoverageRows *c = user;

    memset(c->cov + (size_t)(y - c->r.y0) * (size_t)(c->r.x1 - c->r.x0) + (x - c->r.x0), (int)lrint(coverage * 255.0),
           (size_t)len);
}

/* The shape's coverage over `r`, a byte per pixel. Owned by the caller, or NULL where no pixel has any. */
static uint8_t *cover_region(const RasterEdges *edges, RasterFillRule rule, CanvasRegion r)
{
    CoverageRows c = { calloc((size_t)(r.x1 - r.x0), (size_t)(r.y1 - r.y0)), r };

    CHECK(c.cov != NULL, "a canvas shape's coverage could not be allocated");
    if (raster_fill(edges, rule, r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0, cover_span, &c) == 0) {
        free(c.cov);
        return NULL;
    }
    return c.cov;
}

static uint8_t scale_byte(uint8_t a, uint8_t b)
{
    return (uint8_t)((a * b + 127) / 255);
}

/* ---- the paint --------------------------------------------------------------------------------------------- */

static double wrap(double v, double size)
{
    v = fmod(v, size);
    return v < 0 ? v + size : v;
}

/* One texel of the image, transparent black outside the source rectangle unless the paint repeats or extends it. */
static bool image_texel(const CanvasPaint *p, double x, double y, float out[4])
{
    double w = p->src[2] - p->src[0], h = p->src[3] - p->src[1];
    const uint8_t *q;
    int ix, iy, i;

    if (p->repeat_x) x = p->src[0] + wrap(x - p->src[0], w);
    if (p->repeat_y) y = p->src[1] + wrap(y - p->src[1], h);
    if (p->extend) {
        x = fmin(fmax(x, p->src[0]), p->src[2] - 1e-6);
        y = fmin(fmax(y, p->src[1]), p->src[3] - 1e-6);
    }
    ix = (int)floor(x);
    iy = (int)floor(y);
    if (x < p->src[0] || y < p->src[1] || x >= p->src[2] || y >= p->src[3] || ix < 0 || iy < 0 ||
        ix >= p->image.width || iy >= p->image.height) {
        memset(out, 0, sizeof(float) * 4);
        return false;
    }
    q = p->image.px + ((size_t)iy * (size_t)p->image.width + (size_t)ix) * 4;
    for (i = 0; i < 4; i++) out[i] = (float)q[i] * (1.0f / 255.0f);
    for (i = 0; p->straight && i < 3; i++) out[i] *= out[3];
    return true;
}

/* The paint at device pixel (x, y). */
static CompositeSource paint_at(const CanvasPaint *p, int x, int y)
{
    double dx = x + 0.5, dy = y + 0.5, u, v;
    CompositeSource s;
    int i;

    if (p->kind == CANVAS_PAINT_COLOR) return p->color;
    u = p->inverse[0] * dx + p->inverse[2] * dy + p->inverse[4];
    v = p->inverse[1] * dx + p->inverse[3] * dy + p->inverse[5];
    if (p->kind == CANVAS_PAINT_GRADIENT) {
        CssColor c;

        if (!svg_gradient_color_at(p->gradient, u, v, &c)) return composite_source_of_color(0, 0, 0, 0);
        return composite_source_of_color(c.c[0], c.c[1], c.c[2], c.a * p->alpha);
    }
    if (!p->smooth) {
        image_texel(p, u, v, s.f);
    } else {
        /* Bilinear, between the four texels whose centres surround the point. */
        float t[4][4], fx, fy;
        double x0 = floor(u - 0.5) + 0.5, y0 = floor(v - 0.5) + 0.5;

        fx = (float)(u - x0);
        fy = (float)(v - y0);
        image_texel(p, x0, y0, t[0]);
        image_texel(p, x0 + 1, y0, t[1]);
        image_texel(p, x0, y0 + 1, t[2]);
        image_texel(p, x0 + 1, y0 + 1, t[3]);
        for (i = 0; i < 4; i++)
            s.f[i] = (t[0][i] * (1 - fx) + t[1][i] * fx) * (1 - fy) + (t[2][i] * (1 - fx) + t[3][i] * fx) * fy;
    }
    for (i = 0; i < 4; i++) {
        s.f[i] *= (float)p->alpha;
        s.b[i] = (uint8_t)lrintf(fminf(fmaxf(s.f[i], 0), 1) * 255.0f);
    }
    return s;
}

/* ---- the operations ---------------------------------------------------------------------------------------- */

static CompositeSource source_scaled(CompositeSource s, uint8_t by)
{
    uint8_t part[4];
    int i;

    for (i = 0; i < 4; i++) part[i] = scale_byte(s.b[i], by);
    return composite_source_of_bytes(part);
}

/* Step 6's "Composite A within the clipping region over the current output bitmap using the current compositing and
   blending operator". An operator that changes pixels the source leaves transparent composites every pixel of the
   region with the source as the shape covers it; any other one composites the covered pixels alone, in proportion. */
void canvas_raster_mark(const CanvasPixels *dst, const CanvasMark *mark, CanvasRegion r)
{
    static const uint8_t CLEAR[4] = { 0, 0, 0, 0 };
    bool unbounded = composite_operator_is_unbounded(mark->op);
    uint8_t *cov;
    int x, y;

    DCHECK(r.x0 >= 0 && r.y0 >= 0 && r.x0 < r.x1 && r.y0 < r.y1 && r.x1 <= dst->width && r.y1 <= dst->height,
           "a canvas operation was painted outside its bitmap");
    cov = cover_region(mark->edges, mark->rule, r);
    for (y = r.y0; (cov != NULL || unbounded) && y < r.y1; y++) {
        const uint8_t *c = cov ? cov + (size_t)(y - r.y0) * (size_t)(r.x1 - r.x0) : NULL;
        const uint8_t *clip = mark->clip ? mark->clip + (size_t)y * (size_t)dst->width : NULL;
        uint8_t *q = dst->px + ((size_t)y * (size_t)dst->width + (size_t)r.x0) * 4;

        for (x = r.x0; x < r.x1; x++, q += 4) {
            uint8_t shape = c ? c[x - r.x0] : 0, region = clip ? clip[x] : 255;
            CompositeSource s;

            if (region == 0 || (shape == 0 && !unbounded)) continue;
            s = shape ? paint_at(&mark->paint, x, y) : composite_source_of_bytes(CLEAR);
            if (!unbounded) {
                composite_pixel(mark->op, q, &s, scale_byte(shape, region));
                continue;
            }
            if (shape != 255 && shape != 0) s = source_scaled(s, shape);
            composite_pixel(mark->op, q, &s, region);
        }
    }
    free(cov);
}

void canvas_raster_clear(const CanvasPixels *dst, const RasterEdges *edges, const uint8_t *clip, CanvasRegion r)
{
    uint8_t *cov = cover_region(edges, RASTER_FILL_NONZERO, r);
    int x, y, i;

    for (y = r.y0; cov != NULL && y < r.y1; y++) {
        const uint8_t *c = cov + (size_t)(y - r.y0) * (size_t)(r.x1 - r.x0);
        const uint8_t *region = clip ? clip + (size_t)y * (size_t)dst->width : NULL;
        uint8_t *q = dst->px + ((size_t)y * (size_t)dst->width + (size_t)r.x0) * 4;

        for (x = r.x0; x < r.x1; x++, q += 4) {
            uint8_t a = region ? scale_byte(c[x - r.x0], region[x]) : c[x - r.x0];

            for (i = 0; a != 0 && i < 4; i++) q[i] = scale_byte(q[i], (uint8_t)(255 - a));
        }
    }
    free(cov);
}

void canvas_raster_clip(uint8_t *mask, int width, const uint8_t *prev, const RasterEdges *edges, RasterFillRule rule,
                        CanvasRegion r)
{
    uint8_t *cov;
    size_t at = (size_t)r.y0 * (size_t)width, n = (size_t)(r.y1 - r.y0) * (size_t)width, i;

    DCHECK(r.x0 == 0 && r.x1 == width, "a clipping region was built over part of its rows");
    cov = cover_region(edges, rule, r);
    for (i = 0; i < n; i++) mask[at + i] = !cov ? 0 : prev ? scale_byte(cov[i], prev[at + i]) : cov[i];
    free(cov);
}

/* ---- the shadow ----------------------------------------------------------------------------------------------- */

void canvas_raster_alpha(uint8_t *alpha, const CanvasMark *mark, CanvasRegion r)
{
    uint8_t *cov = cover_region(mark->edges, mark->rule, r);
    size_t n = (size_t)(r.x1 - r.x0) * (size_t)(r.y1 - r.y0), i;
    int w = r.x1 - r.x0;

    for (i = 0; i < n; i++)
        alpha[i] = !cov || cov[i] == 0
                       ? 0 : scale_byte(cov[i], paint_at(&mark->paint, r.x0 + (int)(i % (size_t)w),
                                                         r.y0 + (int)(i / (size_t)w)).b[3]);
    free(cov);
}

void canvas_raster_shadow(const CanvasPixels *dst, const uint8_t *alpha, CanvasRegion at, const CssColor *color,
                          const uint8_t *clip, CompositeOperator op, CanvasRegion r)
{
    CompositeSource full = composite_source_of_color(color->c[0], color->c[1], color->c[2], color->a);
    bool unbounded = composite_operator_is_unbounded(op);
    int x, y;

    for (y = r.y0; y < r.y1; y++) {
        uint8_t *q = dst->px + ((size_t)y * (size_t)dst->width + (size_t)r.x0) * 4;

        for (x = r.x0; x < r.x1; x++, q += 4) {
            bool in = x >= at.x0 && x < at.x1 && y >= at.y0 && y < at.y1;
            uint8_t a = in ? alpha[(size_t)(y - at.y0) * (size_t)(at.x1 - at.x0) + (size_t)(x - at.x0)] : 0;
            CompositeSource s;

            if (a == 0 && !unbounded) continue;
            s = source_scaled(full, a);
            composite_pixel(op, q, &s, clip ? clip[(size_t)y * (size_t)dst->width + (size_t)x] : 255);
        }
    }
}

void canvas_raster_layer(const CanvasPixels *dst, const uint8_t *layer, CanvasRegion at, const uint8_t *clip,
                         CompositeOperator op, CanvasRegion r)
{
    static const uint8_t CLEAR[4] = { 0, 0, 0, 0 };
    bool unbounded = composite_operator_is_unbounded(op);
    int x, y;

    for (y = r.y0; y < r.y1; y++) {
        uint8_t *q = dst->px + ((size_t)y * (size_t)dst->width + (size_t)r.x0) * 4;

        for (x = r.x0; x < r.x1; x++, q += 4) {
            bool in = x >= at.x0 && x < at.x1 && y >= at.y0 && y < at.y1;
            const uint8_t *p = in ? layer + ((size_t)(y - at.y0) * (size_t)(at.x1 - at.x0) + (size_t)(x - at.x0)) * 4 : CLEAR;
            CompositeSource s;

            if (p[3] == 0 && !unbounded) continue;
            s = composite_source_of_bytes(p);
            composite_pixel(op, q, &s, clip ? clip[(size_t)y * (size_t)dst->width + (size_t)x] : 255);
        }
    }
}
