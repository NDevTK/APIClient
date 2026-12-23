#include "core/graphics/raster_warp.h"

#include <math.h>

#include "check.h"

bool raster_warp_invert(const double m[9], double out[9])
{
    const double a = m[4] * m[8] - m[5] * m[7], b = m[5] * m[6] - m[3] * m[8], c = m[3] * m[7] - m[4] * m[6];
    const double det = m[0] * a + m[1] * b + m[2] * c;

    if (!(fabs(det) > 0.0) || !isfinite(1.0 / det)) return false;
    out[0] = a / det;
    out[1] = (m[2] * m[7] - m[1] * m[8]) / det;
    out[2] = (m[1] * m[5] - m[2] * m[4]) / det;
    out[3] = b / det;
    out[4] = (m[0] * m[8] - m[2] * m[6]) / det;
    out[5] = (m[2] * m[3] - m[0] * m[5]) / det;
    out[6] = c / det;
    out[7] = (m[1] * m[6] - m[0] * m[7]) / det;
    out[8] = (m[0] * m[4] - m[1] * m[3]) / det;
    return true;
}

bool raster_warp_bounds(const double m[9], const double r[4], double out[4])
{
    for (int k = 0; k < 4; k++) {
        const double x = r[k & 1 ? 2 : 0], y = r[k & 2 ? 3 : 1], w = m[6] * x + m[7] * y + m[8];
        const double u = (m[0] * x + m[1] * y + m[2]) / w, v = (m[3] * x + m[4] * y + m[5]) / w;

        if (!(w > 0.0) || !isfinite(u) || !isfinite(v)) return false;
        out[0] = k == 0 ? u : fmin(out[0], u);
        out[1] = k == 0 ? v : fmin(out[1], v);
        out[2] = k == 0 ? u : fmax(out[2], u);
        out[3] = k == 0 ? v : fmax(out[3], v);
    }
    return true;
}

/* `src` at (x, y), whose pixel (i, j) has its centre at (i + 0.5, j + 0.5), added to `sum` with its colours multiplied by its
   alpha. */
static void rw_sample(const RasterSurface *src, double x, double y, double sum[4])
{
    const double fx = floor(x - 0.5), fy = floor(y - 0.5), tx = x - 0.5 - fx, ty = y - 0.5 - fy;

    for (int j = 0; j < 2; j++)
        for (int i = 0; i < 2; i++) {
            const double w = (i ? tx : 1.0 - tx) * (j ? ty : 1.0 - ty), sx = fx + i, sy = fy + j;
            const uint8_t *p;

            if (!(w > 0.0) || !(sx >= src->x && sy >= src->y && sx < (double)src->x + src->width &&
                                sy < (double)src->y + src->height))
                continue;
            p = raster_surface_at(src, (int)sx, (int)sy);
            for (int c = 0; c < 3; c++) sum[c] += w * p[c] * p[3];
            sum[3] += w * p[3];
        }
}

void raster_warp(const RasterSurface *src, const double to_src[9], int grid, RasterSurface *dst)
{
    DCHECK(src != NULL && dst != NULL && grid > 0, "a surface was drawn through a map with an operand missing");
    if (src->width == 0 || src->height == 0) return;
    for (int y = dst->y; y < dst->y + dst->height; y++)
        for (int x = dst->x; x < dst->x + dst->width; x++) {
            double sum[4] = { 0.0, 0.0, 0.0, 0.0 };
            uint8_t *q;

            for (int j = 0; j < grid; j++)
                for (int i = 0; i < grid; i++) {
                    const double px = x + (i + 0.5) / grid, py = y + (j + 0.5) / grid;
                    const double w = to_src[6] * px + to_src[7] * py + to_src[8];

                    if (w > 0.0)
                        rw_sample(src, (to_src[0] * px + to_src[1] * py + to_src[2]) / w,
                                  (to_src[3] * px + to_src[4] * py + to_src[5]) / w, sum);
                }
            if (!(sum[3] > 0.0)) continue;
            q = raster_surface_at(dst, x, y);
            for (int c = 0; c < 3; c++) q[c] = raster_surface_quantize(sum[c] / sum[3] / 255.0);
            q[3] = raster_surface_quantize(sum[3] / (grid * grid) / 255.0);
        }
}
