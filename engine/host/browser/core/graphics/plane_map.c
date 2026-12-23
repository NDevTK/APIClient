/* See plane_map.h. */
#include "core/graphics/plane_map.h"

#include <math.h>

#include "core/graphics/raster_warp.h"

/* The entry of `p`'s 4x4 at row `r` and column `c`, both in the order x, y, depth, w. */
static double *pm_at(PlaneMap *p, int r, int c)
{
    if (r == 2) return &p->z[c];
    if (c == 2) return &p->by_z[r == 3 ? 2 : r];
    return &p->m[(r == 3 ? 2 : r) * 3 + (c == 3 ? 2 : c)];
}

PlaneMap plane_map_multiply(const PlaneMap *outer, const PlaneMap *inner)
{
    PlaneMap o = *outer, i = *inner, out;

    for (int r = 0; r < 4; r++)
        for (int c = 0; c < 4; c++) {
            double v = 0.0;

            for (int k = 0; k < 4; k++) v += *pm_at(&o, r, k) * *pm_at(&i, k, c);
            *pm_at(&out, r, c) = v;
        }
    return out;
}

static double pm_det3(double a, double b, double c, double d, double e, double f, double g, double h, double i)
{
    return a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
}

/* As gfx::Transform::IsBackFaceVisible: the sign of the depth of the plane's normal under the inverse transpose, which is that of
   the depth entry's cofactor by the determinant. */
bool plane_map_faces_away(const PlaneMap *map)
{
    PlaneMap p = *map;
    const double *m = p.m;
    double det = 0.0;

    for (int c = 0; c < 4; c++) {
        double v[9];
        int n = 0;

        for (int r = 0; r < 4; r++)
            for (int k = 0; k < 4; k++)
                if (r != 2 && k != c) v[n++] = *pm_at(&p, r, k);
        det += (c % 2 ? -1.0 : 1.0) * p.z[c] * pm_det3(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8]);
    }
    return pm_det3(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8]) * det < 0.0;
}

bool plane_map_depth(const PlaneMap *map, double out[3])
{
    const double z[3] = { map->z[0], map->z[1], map->z[3] };
    double back[9];

    if (!raster_warp_invert(map->m, back)) return false;
    for (int c = 0; c < 3; c++) out[c] = z[0] * back[c] + z[1] * back[3 + c] + z[2] * back[6 + c];
    return isfinite(out[0]) && isfinite(out[1]) && isfinite(out[2]);
}
