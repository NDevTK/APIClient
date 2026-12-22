/* Two-dimensional affine matrices as six doubles, a to f: x' = a x + c y + e, y' = b x + d y + f. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_AFFINE_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_AFFINE_H

#include <math.h>
#include <stdbool.h>

static inline bool affine_is_identity(const double m[6])
{
    return m[0] == 1 && m[1] == 0 && m[2] == 0 && m[3] == 1 && m[4] == 0 && m[5] == 0;
}

static inline void affine_map(const double m[6], double x, double y, double *ox, double *oy)
{
    double nx = m[0] * x + m[2] * y + m[4], ny = m[1] * x + m[3] * y + m[5];

    *ox = nx;
    *oy = ny;
}

/* `out` = `outer` times `inner`: a point goes through `inner` first. `out` may be either operand. */
static inline void affine_multiply(double out[6], const double outer[6], const double inner[6])
{
    double r[6] = {
        outer[0] * inner[0] + outer[2] * inner[1], outer[1] * inner[0] + outer[3] * inner[1],
        outer[0] * inner[2] + outer[2] * inner[3], outer[1] * inner[2] + outer[3] * inner[3],
        outer[0] * inner[4] + outer[2] * inner[5] + outer[4], outer[1] * inner[4] + outer[3] * inner[5] + outer[5],
    };
    int i;

    for (i = 0; i < 6; i++) out[i] = r[i];
}

/* The inverse of `m` at `out`, which may be `m`. False, with `out` unwritten, for one that has none. */
static inline bool affine_invert(double out[6], const double m[6])
{
    double det = m[0] * m[3] - m[1] * m[2], r[6];
    int i;

    if (det == 0 || !isfinite(det) || !isfinite(m[4]) || !isfinite(m[5])) return false;
    r[0] = m[3] / det;
    r[1] = -m[1] / det;
    r[2] = -m[2] / det;
    r[3] = m[0] / det;
    r[4] = (m[2] * m[5] - m[3] * m[4]) / det;
    r[5] = (m[1] * m[4] - m[0] * m[5]) / det;
    for (i = 0; i < 6; i++) {
        if (!isfinite(r[i])) return false;
    }
    for (i = 0; i < 6; i++) out[i] = r[i];
    return true;
}

#endif
