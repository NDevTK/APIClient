/* The affine map of SVG 2 §8.5 "The ‘transform’ property": x' = a·x + c·y + e, y' = b·x + d·y + f. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_MATRIX_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_MATRIX_H

#include <math.h>
#include <stdbool.h>

typedef struct {
    double a, b, c, d, e, f;
} SvgMatrix;

/* The map of `i` and then `o`. */
static inline SvgMatrix svg_matrix_mul(SvgMatrix o, SvgMatrix i)
{
    return (SvgMatrix){ o.a * i.a + o.c * i.b, o.b * i.a + o.d * i.b, o.a * i.c + o.c * i.d, o.b * i.c + o.d * i.d,
                        o.a * i.e + o.c * i.f + o.e, o.b * i.e + o.d * i.f + o.f };
}

static inline SvgMatrix svg_matrix_translate_scale(double tx, double ty, double sx, double sy)
{
    return (SvgMatrix){ sx, 0, 0, sy, tx, ty };
}

/* The box (x0, y0, x1, y1) around where `m` puts the box `b`. */
static inline void svg_matrix_map_box(SvgMatrix m, const double b[4], double out[4])
{
    double r[4];

    for (int k = 0; k < 4; k++) {
        const double x = b[k & 1 ? 2 : 0], y = b[k & 2 ? 3 : 1];
        const double tx = m.a * x + m.c * y + m.e, ty = m.b * x + m.d * y + m.f;

        r[0] = k == 0 ? tx : fmin(r[0], tx);
        r[1] = k == 0 ? ty : fmin(r[1], ty);
        r[2] = k == 0 ? tx : fmax(r[2], tx);
        r[3] = k == 0 ? ty : fmax(r[3], ty);
    }
    for (int k = 0; k < 4; k++) out[k] = r[k];
}

/* Adds the box `b` to the union `u`, which is of none where `*any` is false. */
static inline void svg_box_unite(double u[4], bool *any, const double b[4])
{
    for (int k = 0; k < 4; k++) u[k] = !*any ? b[k] : k < 2 ? fmin(u[k], b[k]) : fmax(u[k], b[k]);
    *any = true;
}

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_MATRIX_H */
