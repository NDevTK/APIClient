/* css-transforms-1 §9's interpolation of transform lists, and css-transforms-2 §15's addition and accumulation of them. See css_transform_interpolation.h. */
#include <math.h>
#include <float.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_dimension.h"
#include "core/css/css_length.h"
#include "core/css/css_transform_interpolation.h"
#include "core/css/css_transform_matrix.h"

/* css-transforms-2 §14's primitives: two functions combine argument by argument where theirs is one. */
typedef enum {
    TI_TRANSLATE = 0,   /* translate3d() */
    TI_SCALE,           /* scale3d() */
    TI_ROTATE,          /* rotate3d() */
    TI_SKEW,            /* the three skews combine each with its own kind alone */
    TI_SKEW_X,
    TI_SKEW_Y,
    TI_PERSPECTIVE,
    TI_MATRIX           /* matrix() and matrix3d() */
} TiPrimitive;

/* A function as its primitive: a translation in `len`, a scale or a skew's degrees in `v`, a rotation's axis in `v` and its
   degrees in `v[3]`, a perspective's inverse depth in `v[0]`, and a matrix in `m`, row by column. */
typedef struct {
    TiPrimitive        prim;
    CssTransformFnKind kind;
    CssLength          len[3];
    double             v[4];
    double             m[4][4];
} TiFunction;

static TiPrimitive ti_primitive(CssTransformFnKind k)
{
    switch (k) {
    case CSS_TF_TRANSLATE: case CSS_TF_TRANSLATE_X: case CSS_TF_TRANSLATE_Y: case CSS_TF_TRANSLATE_Z: case CSS_TF_TRANSLATE3D:
        return TI_TRANSLATE;
    case CSS_TF_SCALE: case CSS_TF_SCALE_X: case CSS_TF_SCALE_Y: case CSS_TF_SCALE_Z: case CSS_TF_SCALE3D:
        return TI_SCALE;
    case CSS_TF_ROTATE: case CSS_TF_ROTATE_X: case CSS_TF_ROTATE_Y: case CSS_TF_ROTATE_Z: case CSS_TF_ROTATE3D:
        return TI_ROTATE;
    case CSS_TF_SKEW: return TI_SKEW;
    case CSS_TF_SKEW_X: return TI_SKEW_X;
    case CSS_TF_SKEW_Y: return TI_SKEW_Y;
    case CSS_TF_PERSPECTIVE: return TI_PERSPECTIVE;
    case CSS_TF_MATRIX: case CSS_TF_MATRIX3D: return TI_MATRIX;
    }
    CHECK_FAIL("a transform function is none of the kinds its grammar writes");
}

static CssLength ti_zero(void)
{
    CssLength l;

    memset(&l, 0, sizeof l);
    l.kind = CSS_LENGTH_ABSOLUTE;
    l.px = css_px(0.0);
    return l;
}

static double ti_degrees(const CssTransformFunction *f, unsigned i)
{
    double deg = 0.0;
    bool ok = f->angle_unit[i][0] == '\0' || css_angle_deg(f->angle_unit[i], strlen(f->angle_unit[i]), f->angle[i], &deg);

    DCHECK(ok, "a transform function holds an angle in a unit its grammar does not write");
    return deg;
}

/* The product of `n` functions as numbers, row by column; the caller has found no percentage in them. */
static void ti_product(const CssTransformFunction *fn, size_t n, double m[4][4])
{
    const CssTransformList list = { (CssTransformFunction *)fn, n };
    const CssTransformMatrix3d p = css_transform_list_matrix3d(&list);
    int r, c;

    for (r = 0; r < 4; r++)
        for (c = 0; c < 4; c++) m[r][c] = p.m[r][c].px;
}

/* The identity function of the kind `k` (css-transforms-1 §9 pads the shorter list with them): its perspective(none) is an
   inverse depth of 0, and its rotation has no axis. */
static TiFunction ti_identity(CssTransformFnKind k)
{
    TiFunction t;
    int i;

    memset(&t, 0, sizeof t);
    t.kind = k;
    t.prim = ti_primitive(k);
    for (i = 0; i < 3; i++) t.len[i] = ti_zero();
    for (i = 0; i < 3 && t.prim == TI_SCALE; i++) t.v[i] = 1.0;
    for (i = 0; i < 4; i++) t.m[i][i] = 1.0;
    return t;
}

static TiFunction ti_of(const CssTransformFunction *f)
{
    TiFunction t = ti_identity(f->kind);

    switch (f->kind) {
    case CSS_TF_TRANSLATE_Y: t.len[1] = f->length[0]; break;
    case CSS_TF_TRANSLATE_Z: t.len[2] = f->length[0]; break;
    case CSS_TF_TRANSLATE3D: t.len[2] = f->length[2]; /* fall through */
    case CSS_TF_TRANSLATE:
        if (f->argc > 1) t.len[1] = f->length[1];     /* fall through */
    case CSS_TF_TRANSLATE_X: t.len[0] = f->length[0]; break;
    case CSS_TF_SCALE_Y: t.v[1] = f->number[0]; break;
    case CSS_TF_SCALE_Z: t.v[2] = f->number[0]; break;
    case CSS_TF_SCALE3D: t.v[2] = f->number[2];       /* fall through */
    case CSS_TF_SCALE: t.v[1] = f->argc > 1 ? f->number[1] : f->number[0];   /* fall through */
    case CSS_TF_SCALE_X: t.v[0] = f->number[0]; break;
    case CSS_TF_ROTATE3D: memcpy(t.v, f->number, 3 * sizeof t.v[0]); t.v[3] = ti_degrees(f, 0); break;
    case CSS_TF_ROTATE_X: t.v[0] = 1.0; t.v[3] = ti_degrees(f, 0); break;
    case CSS_TF_ROTATE_Y: t.v[1] = 1.0; t.v[3] = ti_degrees(f, 0); break;
    case CSS_TF_ROTATE:
    case CSS_TF_ROTATE_Z: t.v[2] = 1.0; t.v[3] = ti_degrees(f, 0); break;
    case CSS_TF_SKEW: t.v[1] = f->argc > 1 ? ti_degrees(f, 1) : 0.0;         /* fall through */
    case CSS_TF_SKEW_X:
    case CSS_TF_SKEW_Y: t.v[0] = ti_degrees(f, 0); break;
    /* css-transforms-2 §12.2: a depth under 1px renders as 1px. */
    case CSS_TF_PERSPECTIVE: t.v[0] = f->perspective_none ? 0.0 : 1.0 / fmax(f->length[0].px.px, 1.0); break;
    case CSS_TF_MATRIX:
    case CSS_TF_MATRIX3D: ti_product(f, 1, t.m); break;
    }
    return t;
}

static void ti_angle(CssTransformFunction *f, unsigned i, double deg)
{
    f->angle[i] = deg;
    memcpy(f->angle_unit[i], "deg", sizeof "deg");
}

/* `t` written as a function of its kind. */
static CssTransformFunction ti_function(const TiFunction *t)
{
    CssTransformFunction f;
    int r, c;

    memset(&f, 0, sizeof f);
    f.kind = t->kind;
    f.argc = 1;
    switch (t->kind) {
    case CSS_TF_TRANSLATE_X: f.length[0] = t->len[0]; break;
    case CSS_TF_TRANSLATE_Y: f.length[0] = t->len[1]; break;
    case CSS_TF_TRANSLATE_Z: f.length[0] = t->len[2]; break;
    case CSS_TF_TRANSLATE:
    case CSS_TF_TRANSLATE3D:
        memcpy(f.length, t->len, sizeof t->len);
        f.argc = t->kind == CSS_TF_TRANSLATE ? 2 : 3;
        break;
    case CSS_TF_SCALE_X: f.number[0] = t->v[0]; break;
    case CSS_TF_SCALE_Y: f.number[0] = t->v[1]; break;
    case CSS_TF_SCALE_Z: f.number[0] = t->v[2]; break;
    case CSS_TF_SCALE:
    case CSS_TF_SCALE3D:
        memcpy(f.number, t->v, 3 * sizeof t->v[0]);
        f.argc = t->kind == CSS_TF_SCALE3D ? 3 : t->v[0] == t->v[1] ? 1 : 2;
        break;
    case CSS_TF_ROTATE: case CSS_TF_ROTATE_X: case CSS_TF_ROTATE_Y: case CSS_TF_ROTATE_Z:
        ti_angle(&f, 0, t->v[3]);
        break;
    case CSS_TF_ROTATE3D:
        memcpy(f.number, t->v, 3 * sizeof t->v[0]);
        ti_angle(&f, 0, t->v[3]);
        f.argc = 4;
        break;
    case CSS_TF_SKEW: ti_angle(&f, 1, t->v[1]); f.argc = 2;   /* fall through */
    case CSS_TF_SKEW_X:
    case CSS_TF_SKEW_Y: ti_angle(&f, 0, t->v[0]); break;
    case CSS_TF_PERSPECTIVE:
        f.perspective_none = !(t->v[0] > 0.0 && isnormal(t->v[0]));
        f.length[0] = ti_zero();
        if (!f.perspective_none) f.length[0].px = css_px(1.0 / t->v[0]);
        break;
    case CSS_TF_MATRIX:
    case CSS_TF_MATRIX3D:
        f.kind = CSS_TF_MATRIX3D;
        f.argc = 16;
        for (c = 0; c < 4; c++)
            for (r = 0; r < 4; r++) f.number[c * 4 + r] = t->m[r][c];
        break;
    }
    return f;
}

/* css-values-4 §5.6.1: `ka` of `a` and `kb` of `b`, a calculation where the two hold a percentage and a length between them. */
static CssLength ti_length(const CssLength *a, const CssLength *b, double ka, double kb)
{
    const bool pct = a->kind != CSS_LENGTH_ABSOLUTE || b->kind != CSS_LENGTH_ABSOLUTE;
    const bool px = (a->kind != CSS_LENGTH_PERCENTAGE && (a->kind == CSS_LENGTH_CALCULATED || a->px.px != 0.0)) ||
                    (b->kind != CSS_LENGTH_PERCENTAGE && (b->kind == CSS_LENGTH_CALCULATED || b->px.px != 0.0));
    CssLength out = ti_zero();

    if (a->kind != CSS_LENGTH_PERCENTAGE) out.px = css_px_add(out.px, css_px_scale(a->px, ka));
    if (b->kind != CSS_LENGTH_PERCENTAGE) out.px = css_px_add(out.px, css_px_scale(b->px, kb));
    if (a->kind != CSS_LENGTH_ABSOLUTE) out.pct += a->pct * ka;
    if (b->kind != CSS_LENGTH_ABSOLUTE) out.pct += b->pct * kb;
    out.kind = !pct ? CSS_LENGTH_ABSOLUTE : px ? CSS_LENGTH_CALCULATED : CSS_LENGTH_PERCENTAGE;
    return out;
}

/* ---- rotations --------------------------------------------------------------------------------------------- */

typedef struct { double x, y, z, w; } TiQuaternion;

static TiQuaternion ti_quaternion(const double r[4])
{
    const double len = sqrt(r[0] * r[0] + r[1] * r[1] + r[2] * r[2]), half = r[3] * M_PI / 360.0;
    const double s = len > 0.0 ? sin(half) / len : 0.0;

    return (TiQuaternion){ r[0] * s, r[1] * s, r[2] * s, len > 0.0 ? cos(half) : 1.0 };
}

static TiQuaternion ti_quaternion_times(TiQuaternion a, TiQuaternion b)
{
    return (TiQuaternion){ a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y, a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
                           a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w, a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z };
}

/* css-transforms-2 §13.1.2's spherical interpolation, along the shorter arc. */
static TiQuaternion ti_slerp(TiQuaternion a, TiQuaternion b, double t)
{
    double c = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w, sign = 1.0, s, half, ka, kb;

    if (c < 0.0) {
        sign = -1.0;
        c = -c;
    }
    c = fmin(c, 1.0);
    s = sqrt(1.0 - c * c);
    if (s < 1e-5) return a;
    half = acos(c);
    ka = sign * sin((1.0 - t) * half) / s;
    kb = sin(t * half) / s;
    return (TiQuaternion){ ka * a.x + kb * b.x, ka * a.y + kb * b.y, ka * a.z + kb * b.z, ka * a.w + kb * b.w };
}

static void ti_axis_normal(const double from[3], double out[3])
{
    const double len = sqrt(from[0] * from[0] + from[1] * from[1] + from[2] * from[2]);
    int i;

    for (i = 0; i < 3; i++) out[i] = len > 0.0 ? from[i] / len : i == 2;
}

/* The one axis both rotations turn about, normalized into `axis`; false where they have two. A rotation of no axis, else of no
   angle, takes the other's: css-transforms-2 §14 interpolates the angle alone there. */
static bool ti_common_axis(const double a[4], const double b[4], double axis[3])
{
    const double aa = a[0] * a[0] + a[1] * a[1] + a[2] * a[2], bb = b[0] * b[0] + b[1] * b[1] + b[2] * b[2];
    const double dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    bool za = aa == 0.0, zb = bb == 0.0;

    if (!za && !zb) {
        za = fabs(a[3]) < 1e-4;
        zb = fabs(b[3]) < 1e-4;
    }
    if (za && zb) {
        axis[0] = axis[1] = 0.0;
        axis[2] = 1.0;
        return true;
    }
    ti_axis_normal(za ? b : a, axis);
    if (za || zb) return true;
    return dot >= 0.0 && fabs(1.0 - dot * dot / (aa * bb)) <= 1e-4;
}

/* The rotation `ka` of `a` with `kb` of `b` where they have one axis, and else what `q` turns by. */
static void ti_rotation(const double a[4], const double b[4], double ka, double kb, TiQuaternion q, double out[4])
{
    double axis[3];

    if (ti_common_axis(a, b, axis)) {
        const bool za = a[0] == 0.0 && a[1] == 0.0 && a[2] == 0.0, zb = b[0] == 0.0 && b[1] == 0.0 && b[2] == 0.0;

        memcpy(out, axis, sizeof axis);
        out[3] = (za ? 0.0 : a[3]) * ka + (zb ? 0.0 : b[3]) * kb;
        return;
    }
    ti_axis_normal((const double[3]){ q.x, q.y, q.z }, out);
    out[3] = 2.0 * acos(fmax(-1.0, fmin(q.w, 1.0))) * 180.0 / M_PI;
}

/* ---- css-transforms-2 §13 "Interpolation of Matrices" -------------------------------------------------------- */

typedef struct {
    double       translate[3], scale[3], skew[3], perspective[4];   /* skew: XY, XZ, YZ */
    TiQuaternion q;
} TiDecomposed;

static bool ti_is_2d(const double m[4][4])
{
    return m[0][2] == 0.0 && m[1][2] == 0.0 && m[2][0] == 0.0 && m[2][1] == 0.0 && m[2][2] == 1.0 && m[2][3] == 0.0 &&
           m[3][0] == 0.0 && m[3][1] == 0.0 && m[3][2] == 0.0 && m[3][3] == 1.0;
}

/* css-transforms-1 §11.2.1 "Decomposing a 2D matrix": translate, rotate, skew, scale. */
static bool ti_decompose_2d(const double m[4][4], TiDecomposed *d)
{
    double a = m[0][0], b = m[1][0], c = m[0][1], e = m[1][1], shear, angle;
    const double det = a * e - b * c;

    if (det == 0.0) return false;
    d->translate[0] = m[0][3];
    d->translate[1] = m[1][3];
    if (det < 0.0) d->scale[a < e ? 0 : 1] = -1.0;
    d->scale[0] *= sqrt(a * a + b * b);
    a /= d->scale[0];
    b /= d->scale[0];
    shear = a * c + b * e;
    c -= a * shear;
    e -= b * shear;
    d->scale[1] *= sqrt(c * c + e * e);
    d->skew[0] = shear / d->scale[1];
    angle = atan2(b, a);
    d->q = (TiQuaternion){ 0.0, 0.0, sin(0.5 * angle), cos(0.5 * angle) };
    return true;
}

static double ti_dot3(const double a[3], const double b[3]) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

static void ti_cross3(const double a[3], const double b[3], double out[3])
{
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}

/* Takes `c`'s length into `*scale` and leaves its direction. */
static bool ti_take_scale(double c[3], double *scale)
{
    int i;

    *scale = sqrt(ti_dot3(c, c));
    if (!isnormal(*scale)) return false;
    for (i = 0; i < 3; i++) c[i] /= *scale;
    return true;
}

/* Takes `along`'s part of `c` out of it, and answers how much that was. */
static double ti_take_shear(double c[3], const double along[3])
{
    double k = ti_dot3(along, c);
    int i;

    if (fabs(k) < FLT_EPSILON) k = 0.0;
    for (i = 0; i < 3; i++) c[i] -= along[i] * k;
    return k;
}

/* The quaternion of the rotation whose columns are `c`: from the trace, or, where that is near -1, from the largest entry of the
   diagonal. */
static TiQuaternion ti_quaternion_of(double c[3][3])
{
    const double t = c[0][0] + c[1][1] + c[2][2];
    double r, s;

    if (1.0 + t > 0.001) {
        r = sqrt(1.0 + t);
        s = 0.5 / r;
        return (TiQuaternion){ (c[1][2] - c[2][1]) * s, (c[2][0] - c[0][2]) * s, (c[0][1] - c[1][0]) * s, 0.5 * r };
    }
    if (c[0][0] > c[1][1] && c[0][0] > c[2][2]) {
        r = sqrt(1.0 + c[0][0] - c[1][1] - c[2][2]);
        s = 0.5 / r;
        return (TiQuaternion){ 0.5 * r, (c[1][0] + c[0][1]) * s, (c[2][0] + c[0][2]) * s, (c[1][2] - c[2][1]) * s };
    }
    if (c[1][1] > c[2][2]) {
        r = sqrt(1.0 - c[0][0] + c[1][1] - c[2][2]);
        s = 0.5 / r;
        return (TiQuaternion){ (c[1][0] + c[0][1]) * s, 0.5 * r, (c[2][1] + c[1][2]) * s, (c[2][0] - c[0][2]) * s };
    }
    r = sqrt(1.0 - c[0][0] - c[1][1] + c[2][2]);
    s = 0.5 / r;
    return (TiQuaternion){ (c[2][0] + c[0][2]) * s, (c[2][1] + c[1][2]) * s, 0.5 * r, (c[0][1] - c[1][0]) * s };
}

/* css-transforms-2 §13.1.1 "Decomposing a 3D matrix"; false for a singular one. */
static bool ti_decompose(const double m[4][4], TiDecomposed *d)
{
    double c[3][3], x[3][3], p[3], det;   /* the upper 3x3's columns, and its adjugate's rows */
    int i, k;

    memset(d, 0, sizeof *d);
    for (i = 0; i < 3; i++) d->scale[i] = 1.0;
    d->perspective[3] = d->q.w = 1.0;
    if (ti_is_2d(m)) return ti_decompose_2d(m, d);
    if (!isnormal(m[3][3])) return false;
    for (k = 0; k < 3; k++) {
        for (i = 0; i < 3; i++) c[k][i] = m[i][k] / m[3][3];
        p[k] = m[3][k] / m[3][3];
        d->translate[k] = m[k][3] / m[3][3];
    }
    ti_cross3(c[1], c[2], x[0]);
    ti_cross3(c[2], c[0], x[1]);
    ti_cross3(c[0], c[1], x[2]);
    det = ti_dot3(c[0], x[0]);
    if (!isnormal((float)det)) return false;
    /* The perspective row by the inverse of the matrix without it. */
    if (p[0] != 0.0 || p[1] != 0.0 || p[2] != 0.0) {
        for (i = 0; i < 3; i++) d->perspective[i] = (p[0] * x[0][i] + p[1] * x[1][i] + p[2] * x[2][i]) / det;
        d->perspective[3] = 1.0 - ti_dot3(d->perspective, d->translate);
    }
    if (!ti_take_scale(c[0], &d->scale[0])) return false;
    d->skew[0] = ti_take_shear(c[1], c[0]);
    if (!ti_take_scale(c[1], &d->scale[1])) return false;
    d->skew[0] /= d->scale[1];
    d->skew[1] = ti_take_shear(c[2], c[0]);
    d->skew[2] = ti_take_shear(c[2], c[1]);
    if (!ti_take_scale(c[2], &d->scale[2])) return false;
    d->skew[1] /= d->scale[2];
    d->skew[2] /= d->scale[2];
    /* A flipped coordinate system negates all three. */
    ti_cross3(c[1], c[2], x[0]);
    if (ti_dot3(c[0], x[0]) < 0.0)
        for (k = 0; k < 3; k++) {
            d->scale[k] = -d->scale[k];
            for (i = 0; i < 3; i++) c[k][i] = -c[k][i];
        }
    d->q = ti_quaternion_of(c);
    return true;
}

static void ti_times(double m[4][4], const double by[4][4])
{
    double out[4][4];
    int r, c, k;

    for (r = 0; r < 4; r++)
        for (c = 0; c < 4; c++)
            for (out[r][c] = 0.0, k = 0; k < 4; k++) out[r][c] += m[r][k] * by[k][c];
    memcpy(m, out, sizeof out);
}

/* css-transforms-2 §13.1.3 "Recomposing to a 3D matrix". */
static void ti_recompose(const TiDecomposed *d, double m[4][4])
{
    const TiQuaternion q = d->q;
    const double translate[4][4] = { { 1, 0, 0, d->translate[0] }, { 0, 1, 0, d->translate[1] }, { 0, 0, 1, d->translate[2] },
                                     { 0, 0, 0, 1 } };
    const double rotate[4][4] = {
        { 1 - 2 * (q.y * q.y + q.z * q.z), 2 * (q.x * q.y - q.z * q.w), 2 * (q.x * q.z + q.y * q.w), 0 },
        { 2 * (q.x * q.y + q.z * q.w), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z - q.x * q.w), 0 },
        { 2 * (q.x * q.z - q.y * q.w), 2 * (q.y * q.z + q.x * q.w), 1 - 2 * (q.x * q.x + q.y * q.y), 0 }, { 0, 0, 0, 1 } };
    const double skew[4][4] = { { 1, d->skew[0], d->skew[1], 0 }, { 0, 1, d->skew[2], 0 }, { 0, 0, 1, 0 }, { 0, 0, 0, 1 } };
    const double scale[4][4] = { { d->scale[0], 0, 0, 0 }, { 0, d->scale[1], 0, 0 }, { 0, 0, d->scale[2], 0 }, { 0, 0, 0, 1 } };
    int i;

    memset(m, 0, 16 * sizeof m[0][0]);
    for (i = 0; i < 3; i++) m[i][i] = 1.0;
    memcpy(m[3], d->perspective, sizeof d->perspective);
    ti_times(m, translate);
    ti_times(m, rotate);
    ti_times(m, skew);
    ti_times(m, scale);
}

/* `a` and `b` in the fractions `ka` and `kb`, a scale and the last perspective entry counted from 1 where `accumulates`; the
   rotation is `a`'s then `b`'s there, and else `kb` of the way between. */
static bool ti_matrix(const double a[4][4], const double b[4][4], double ka, double kb, bool accumulates, double out[4][4])
{
    TiDecomposed x, y;
    const double one = accumulates ? 1.0 : 0.0;
    int i;

    if (!ti_decompose(a, &x) || !ti_decompose(b, &y)) return false;
    for (i = 0; i < 3; i++) {
        x.translate[i] = x.translate[i] * ka + y.translate[i] * kb;
        x.scale[i] = x.scale[i] * ka + y.scale[i] * kb - one;
        x.skew[i] = x.skew[i] * ka + y.skew[i] * kb;
    }
    for (i = 0; i < 4; i++) x.perspective[i] = x.perspective[i] * ka + y.perspective[i] * kb - (i == 3 ? one : 0.0);
    x.q = accumulates ? ti_quaternion_times(x.q, y.q) : ti_slerp(x.q, y.q, kb);
    ti_recompose(&x, out);
    return true;
}

/* ---- the lists --------------------------------------------------------------------------------------------- */

static bool ti_is_3d(CssTransformFnKind k)
{
    return k == CSS_TF_TRANSLATE3D || k == CSS_TF_TRANSLATE_Z || k == CSS_TF_SCALE3D || k == CSS_TF_SCALE_Z;
}

/* css-transforms-2 §14: two functions of one kind combine as it, and of two as their primitive. */
static CssTransformFnKind ti_common_kind(const TiFunction *a, const TiFunction *b)
{
    const bool d3 = ti_is_3d(a->kind) || ti_is_3d(b->kind);

    if (a->kind == b->kind) return a->kind;
    if (a->prim == TI_TRANSLATE) return d3 ? CSS_TF_TRANSLATE3D : CSS_TF_TRANSLATE;
    if (a->prim == TI_SCALE) return d3 ? CSS_TF_SCALE3D : CSS_TF_SCALE;
    return a->prim == TI_ROTATE ? CSS_TF_ROTATE3D : a->kind;
}

/* `ka` of `a` with `kb` of `b`, two functions of one primitive; false for a singular matrix. */
static bool ti_combine(const TiFunction *a, const TiFunction *b, double ka, double kb, bool accumulates, TiFunction *out)
{
    int i;

    DCHECK(a->prim == b->prim, "two transform functions of two primitives were combined argument by argument");
    *out = *a;
    out->kind = ti_common_kind(a, b);
    switch (a->prim) {
    case TI_TRANSLATE:
        for (i = 0; i < 3; i++) out->len[i] = ti_length(&a->len[i], &b->len[i], ka, kb);
        return true;
    case TI_SCALE:
        for (i = 0; i < 3; i++) out->v[i] = a->v[i] * ka + b->v[i] * kb - (accumulates ? 1.0 : 0.0);
        return true;
    case TI_SKEW: case TI_SKEW_X: case TI_SKEW_Y: case TI_PERSPECTIVE:
        for (i = 0; i < 2; i++) out->v[i] = a->v[i] * ka + b->v[i] * kb;
        return true;
    case TI_ROTATE: {
        const TiQuaternion qa = ti_quaternion(a->v), qb = ti_quaternion(b->v);
        TiQuaternion q = accumulates ? ti_quaternion_times(qa, qb) : ti_slerp(qa, qb, kb);

        if (accumulates && q.w < 0.0) q = (TiQuaternion){ -q.x, -q.y, -q.z, -q.w };
        ti_rotation(a->v, b->v, ka, kb, q, out->v);
        return true;
    }
    case TI_MATRIX: return ti_matrix(a->m, b->m, ka, kb, accumulates, out->m);
    }
    CHECK_FAIL("two transform functions of no primitive were combined");
}

static bool ti_percentages(const CssTransformList *l, size_t from)
{
    size_t i, k;

    for (i = from; i < l->n; i++)
        for (k = 0; k < CSS_TF_LENGTH_MAX; k++)
            if (l->fn[i].length[k].kind != CSS_LENGTH_ABSOLUTE) return true;
    return false;
}

static bool ti_trees(const CssTransformList *l)
{
    size_t i, k;

    for (i = 0; i < l->n; i++)
        for (k = 0; k < CSS_TF_LENGTH_MAX; k++)
            if (l->fn[i].length[k].tree != NULL) return true;
    return false;
}

static void ti_list_alloc(CssTransformList *out, size_t n)
{
    out->n = 0;
    out->fn = n > 0 ? lexbor_malloc(n * sizeof *out->fn) : NULL;
    CHECK(n == 0 || out->fn != NULL, "css-transforms-1 §9: OOM combining two transform lists");
}

/* css-transforms-1 §9's rule for two lists: the functions the two begin with alike combine in pairs, the shorter list padded
   with identity functions where they match to its end, and the rest of each as one matrix. */
static bool ti_lists(const CssTransformList *a, const CssTransformList *b, double ka, double kb, bool accumulates,
                     CssTransformList *out)
{
    const size_t shorter = a->n < b->n ? a->n : b->n, longer = a->n < b->n ? b->n : a->n;
    size_t match = 0, i;
    TiFunction x, y, r;

    out->fn = NULL;
    out->n = 0;
    /* Named residual. Not covered: a length whose computed value is a calculation tree (a min() over a percentage). Next diff
       builds: css-values-4 §10.14's combination of two trees. Absence shows as: a transform holding one that flips at the
       midpoint where Chrome moves. */
    if (ti_trees(a) || ti_trees(b)) return false;
    while (match < shorter && ti_primitive(a->fn[match].kind) == ti_primitive(b->fn[match].kind)) match++;
    if (match == shorter) match = longer;
    if (match < longer && (ti_percentages(a, match) || ti_percentages(b, match))) return false;
    ti_list_alloc(out, match + 1);
    for (i = 0; i < match; i++) {
        x = i < a->n ? ti_of(&a->fn[i]) : ti_identity(b->fn[i].kind);
        y = i < b->n ? ti_of(&b->fn[i]) : ti_identity(a->fn[i].kind);
        if (!ti_combine(&x, &y, ka, kb, accumulates, &r)) goto singular;
        out->fn[out->n++] = ti_function(&r);
    }
    if (match < longer) {
        x = ti_identity(CSS_TF_MATRIX3D);
        y = x;
        ti_product(a->fn + match, a->n - match, x.m);
        ti_product(b->fn + match, b->n - match, y.m);
        if (!ti_combine(&x, &y, ka, kb, accumulates, &r)) goto singular;
        out->fn[out->n++] = ti_function(&r);
    }
    return true;
singular:
    css_transform_list_free(out);
    return false;
}

bool css_transform_list_interpolate(const CssTransformList *a, const CssTransformList *b, double p, CssTransformList *out)
{
    return ti_lists(a, b, 1.0 - p, p, false, out);
}

bool css_transform_list_accumulate(const CssTransformList *a, const CssTransformList *b, CssTransformList *out)
{
    return ti_lists(a, b, 1.0, 1.0, true, out);
}

void css_transform_list_add(const CssTransformList *a, const CssTransformList *b, CssTransformList *out)
{
    ti_list_alloc(out, a->n + b->n);
    if (a->n) memcpy(out->fn, a->fn, a->n * sizeof *a->fn);
    if (b->n) memcpy(out->fn + a->n, b->fn, b->n * sizeof *b->fn);
    out->n = a->n + b->n;
}
