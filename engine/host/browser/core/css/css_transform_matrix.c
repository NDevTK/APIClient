/* css-transforms-1 §2 "The Transform Rendering Model" and css-transforms-2 §6 "Current Transformation Matrix".
   See css_transform_matrix.h for which edition's section numbers these are, for why §3.2's two-step product is
   NOT this algorithm, and for why every entry is a `CssPx`. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_dimension.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_length.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_function.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/element_scroll_position.h"
#include "core/svg/svg_geometry.h"
#include "core/css/css_transform_origin.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_tree.h"
#include "core/layout/flow_position.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/timing/thread_work.h"

/* A product and a sum over core/css/css_length.h's arithmetic, exact where an operand is a concrete 0 or 1, so
   an affine matrix's zero projective row cancels exactly and carries no fact. */
static CssPx css_tm_mul(CssPx a, CssPx b)
{
    if (a.env == CSS_ENV_NONE && b.env == CSS_ENV_NONE) return css_px(a.px * b.px);
    if (a.env == CSS_ENV_NONE) return a.px == 0.0 ? css_px(0.0) : a.px == 1.0 ? b : css_px_scale(b, a.px);
    if (b.env == CSS_ENV_NONE) return b.px == 0.0 ? css_px(0.0) : b.px == 1.0 ? a : css_px_scale(a, b.px);
    return css_px_mul(a, b);
}

static CssPx css_tm_add(CssPx a, CssPx b)
{
    if (a.env == CSS_ENV_NONE && b.env == CSS_ENV_NONE) return css_px(a.px + b.px);
    if (a.env == CSS_ENV_NONE && a.px == 0.0) return b;
    if (b.env == CSS_ENV_NONE && b.px == 0.0) return a;
    return css_px_add(a, b);
}

static bool css_tm_is(CssPx v, double k)
{
    return v.env == CSS_ENV_NONE && v.px == k;
}

CssTransformMatrix css_transform_matrix_identity(void)
{
    CssTransformMatrix out;

    out.a = css_px(1.0); out.b = css_px(0.0); out.c = css_px(0.0); out.d = css_px(1.0);
    out.e = css_px(0.0); out.f = css_px(0.0);
    out.p = css_px(0.0); out.q = css_px(0.0); out.s = css_px(1.0);
    return out;
}

/* The 3x3 as rows x, y, w over columns x, y, 1. */
static void css_tm_rows(const CssTransformMatrix *m, CssPx r[3][3])
{
    r[0][0] = m->a; r[0][1] = m->c; r[0][2] = m->e;
    r[1][0] = m->b; r[1][1] = m->d; r[1][2] = m->f;
    r[2][0] = m->p; r[2][1] = m->q; r[2][2] = m->s;
}

CssTransformMatrix css_transform_matrix_multiply(CssTransformMatrix outer, CssTransformMatrix inner)
{
    CssPx o[3][3], n[3][3], r[3][3];
    CssTransformMatrix out;
    int i, j, k;

    css_tm_rows(&outer, o);
    css_tm_rows(&inner, n);
    for (i = 0; i < 3; i++)
        for (j = 0; j < 3; j++) {
            r[i][j] = css_px(0.0);
            for (k = 0; k < 3; k++) r[i][j] = css_tm_add(r[i][j], css_tm_mul(o[i][k], n[k][j]));
        }
    out.a = r[0][0]; out.c = r[0][1]; out.e = r[0][2];
    out.b = r[1][0]; out.d = r[1][1]; out.f = r[1][2];
    out.p = r[2][0]; out.q = r[2][1]; out.s = r[2][2];
    return out;
}

void css_transform_matrix_map(CssTransformMatrix m, CssPx x, CssPx y, CssPx *out_x, CssPx *out_y)
{
    CssPx w;

    DCHECK(out_x != NULL && out_y != NULL,
           "css-transforms-1 §2 \"The Transform Rendering Model\"'s \"post-multiply the transformation matrix "
           "TM of the element by p local\" was asked with nowhere to put the mapped point");
    *out_x = css_tm_add(css_tm_add(css_tm_mul(m.a, x), css_tm_mul(m.c, y)), m.e);
    *out_y = css_tm_add(css_tm_add(css_tm_mul(m.b, x), css_tm_mul(m.d, y)), m.f);
    w = css_tm_add(css_tm_add(css_tm_mul(m.p, x), css_tm_mul(m.q, y)), m.s);
    /* css-transforms-2 §4.2 "Processing of Perspective-Transformed Boxes" maps a corner at w = 0 to (x ⋅ n,
       y ⋅ n) for "an implementation-dependent value" n, and cuts the w < 0 part out of the rendered polygon.
       A client rectangle takes Chromium's mapping (ui/gfx/geometry/transform.cc, Transform::MapPointInternal):
       it divides only by a normal w other than 1, so n is 1 at w = 0 and a corner behind the viewer is divided
       by its negative w, uncut. */
    if (css_tm_is(w, 1.0) || !isnormal(w.px)) return;
    *out_x = css_px_div(*out_x, w);
    *out_y = css_px_div(*out_y, w);
}

void css_transform_matrix_map_rect(CssTransformMatrix m, CssPx r[4])
{
    CssPx cx[4], cy[4], min_x, min_y, max_x, max_y;
    const CssPx right = css_px_add(r[0], r[2]), bottom = css_px_add(r[1], r[3]);

    /* An affine axis-aligned matrix that flips neither axis scales each extent, without `(y + h) - y`, a difference IEEE
       arithmetic need not return as `h`. */
    if (css_tm_is(m.b, 0.0) && css_tm_is(m.c, 0.0) && css_tm_is(m.p, 0.0) && css_tm_is(m.q, 0.0) && css_tm_is(m.s, 1.0) &&
        m.a.env == CSS_ENV_NONE && m.d.env == CSS_ENV_NONE && m.a.px >= 0.0 && m.d.px >= 0.0 && r[2].px >= 0.0 &&
        r[3].px >= 0.0) {
        css_transform_matrix_map(m, r[0], r[1], &r[0], &r[1]);
        r[2] = css_px_scale(r[2], m.a.px);
        r[3] = css_px_scale(r[3], m.d.px);
        return;
    }
    css_transform_matrix_map(m, r[0], r[1], &cx[0], &cy[0]);
    css_transform_matrix_map(m, right, r[1], &cx[1], &cy[1]);
    css_transform_matrix_map(m, right, bottom, &cx[2], &cy[2]);
    css_transform_matrix_map(m, r[0], bottom, &cx[3], &cy[3]);
    min_x = max_x = cx[0];
    min_y = max_y = cy[0];
    for (int i = 1; i < 4; i++) {
        min_x = css_px_min(min_x, cx[i]);
        max_x = css_px_max(max_x, cx[i]);
        min_y = css_px_min(min_y, cy[i]);
        max_y = css_px_max(max_y, cy[i]);
    }
    r[0] = min_x;
    r[1] = min_y;
    r[2] = css_px_sub(max_x, min_x);
    r[3] = css_px_sub(max_y, min_y);
}

static CssPx css_tm_det2(CssPx a, CssPx b, CssPx c, CssPx d)
{
    return css_px_sub(css_tm_mul(a, d), css_tm_mul(b, c));
}

bool css_transform_matrix_unmap(CssTransformMatrix m, CssPx x, CssPx y, CssPx *out_x, CssPx *out_y)
{
    CssPx r[3][3], p[3];
    int i, j, k;

    css_tm_rows(&m, r);
    /* The adjugate times (x, y, 1), whose third coordinate divides the determinant out. */
    for (i = 0; i < 3; i++) {
        j = (i + 1) % 3;
        k = (i + 2) % 3;
        p[i] = css_tm_add(css_tm_add(css_tm_mul(css_tm_det2(r[1][j], r[1][k], r[2][j], r[2][k]), x),
                                     css_tm_mul(css_tm_det2(r[2][j], r[2][k], r[0][j], r[0][k]), y)),
                          css_tm_det2(r[0][j], r[0][k], r[1][j], r[1][k]));
    }
    if (!isnormal(p[2].px)) return false;
    *out_x = css_tm_is(p[2], 1.0) ? p[0] : css_px_div(p[0], p[2]);
    *out_y = css_tm_is(p[2], 1.0) ? p[1] : css_px_div(p[1], p[2]);
    return true;
}

/* css-transforms-1 §5 "Transform reference box: the transform-box property"'s reference box of `el` on one axis,
   its width or (`vertical`) its height: "For elements with associated CSS layout box, the used value for
   fill-box is content-box and for stroke-box and view-box is border-box". A table's border box is its wrapper's in Chrome
   159.0.8154.112, captions included. */
static CssPx css_tm_reference_size(lxb_dom_element_t *el, bool vertical)
{
    if (css_computed_transform_box_is_content(el)) return used_value_content_px(el, vertical);
    return vertical ? css_px_add(used_value_border_edge_px(el, true), block_flow_table_captions_height(el))
                    : used_value_border_edge_px(el, false);
}

static bool css_tm_reference_size_ask(lxb_dom_element_t *el, bool vertical)
{
    CssPx unused;

    if (css_computed_transform_box_is_content(el)) return used_value_content_ask(el, vertical, &unused);
    return used_value_border_edge_ask(el, vertical, &unused) &&
           (!vertical || block_flow_table_captions_height_ask(el, &unused));
}

/* One `<length-percentage>` of `el`'s transform or transform-origin against the reference box size `ref` on
   its axis: css-transforms-1 §7 "The Transform Functions" ("A percentage for horizontal translations is
   relative to the width of the reference box") and css-transforms-1 §4 ("A percentage for the horizontal
   offset is relative to the width of the reference box"). The percentage is a used value, since
   css-values-4 §10.11 "Computed Value" leaves it unresolved at computed-value time. `ref` is NULL on the
   pass that reads only the linear part. */
static CssPx css_tm_length_px(const CssLength *len, const CssPx *ref)
{
    DCHECK(len->kind != CSS_LENGTH_KEYWORD,
           "a transform or transform-origin length is a keyword; core/css/css_transform_function.c and "
           "core/css/css_transform_origin.c parse with no keyword set and compute keywords to percentages");
    if (len->kind == CSS_LENGTH_ABSOLUTE) return len->px;
    if (ref == NULL) return css_px(0.0);
    return css_length_resolve_pct(*len, *ref);
}

/* An angle argument in degrees: css-values-4 §7.1's canonical unit, or 0 for §7's `<zero>`, which the parse
   stores with an empty unit. */
static double css_tm_angle_deg(const CssTransformFunction *fn, unsigned i)
{
    double deg;
    bool ok;

    if (fn->angle_unit[i][0] == '\0') return 0.0;
    ok = css_angle_deg(fn->angle_unit[i], strlen(fn->angle_unit[i]), fn->angle[i], &deg);
    DCHECK(ok, "a transform angle carries a unit core/css/css_transform_function.c admitted and "
               "css_angle_deg does not convert; the two read one unit table");
    return deg;
}

/* sin and cos of `deg` degrees, exact where they are 0 or ±1: π/180 is not a binary fraction, so
   sin(90 · π/180) is 1 but cos(90 · π/180) is 6.1e-17, and a quarter turn would shear by that much. */
static void css_tm_sin_cos(double deg, double *s, double *c)
{
    double r = fmod(deg, 360.0);

    if (r < 0.0) r += 360.0;
    if (r == 0.0)        { *s = 0.0;  *c = 1.0; }
    else if (r == 90.0)  { *s = 1.0;  *c = 0.0; }
    else if (r == 180.0) { *s = 0.0;  *c = -1.0; }
    else if (r == 270.0) { *s = -1.0; *c = 0.0; }
    else                 { *s = sin(deg * M_PI / 180.0); *c = cos(deg * M_PI / 180.0); }
}

/* tan of `deg` degrees, exactly 0 at the multiples of 180 for css_tm_sin_cos's reason. */
static double css_tm_tan(double deg)
{
    return fmod(deg, 180.0) == 0.0 ? 0.0 : tan(deg * M_PI / 180.0);
}

static CssTransformMatrix3d css_tm4_identity(void)
{
    CssTransformMatrix3d out;
    int r, c;

    for (r = 0; r < 4; r++)
        for (c = 0; c < 4; c++) out.m[r][c] = css_px(r == c ? 1.0 : 0.0);
    return out;
}

static CssTransformMatrix3d css_tm4_multiply(const CssTransformMatrix3d *a, const CssTransformMatrix3d *b)
{
    CssTransformMatrix3d out;
    int r, c, k;

    for (r = 0; r < 4; r++)
        for (c = 0; c < 4; c++) {
            out.m[r][c] = css_px(0.0);
            for (k = 0; k < 4; k++) out.m[r][c] = css_tm_add(out.m[r][c], css_tm_mul(a->m[r][k], b->m[k][c]));
        }
    return out;
}

static CssTransformMatrix3d css_tm4_translation(CssPx x, CssPx y, CssPx z)
{
    CssTransformMatrix3d out = css_tm4_identity();

    out.m[0][3] = x; out.m[1][3] = y; out.m[2][3] = z;
    return out;
}

/* css-transforms-2 §16's rotation about the normalized [x, y, z] by `deg`, with "sc = sin(alpha/2) ·
   cos(alpha/2)" and "sq = sin²(alpha/2)" taken as sin(alpha)/2 and (1 − cos(alpha))/2, the same numbers, so
   css_tm_sin_cos's exact quarter turns carry through. */
static CssTransformMatrix3d css_tm4_rotation(double x, double y, double z, double deg)
{
    CssTransformMatrix3d out = css_tm4_identity();
    double sn, cs, sc, sq;

    css_tm_sin_cos(deg, &sn, &cs);
    sc = sn / 2.0;
    sq = (1.0 - cs) / 2.0;
    out.m[0][0] = css_px(1.0 - 2.0 * (y * y + z * z) * sq);
    out.m[0][1] = css_px(2.0 * (x * y * sq - z * sc));
    out.m[0][2] = css_px(2.0 * (x * z * sq + y * sc));
    out.m[1][0] = css_px(2.0 * (x * y * sq + z * sc));
    out.m[1][1] = css_px(1.0 - 2.0 * (x * x + z * z) * sq);
    out.m[1][2] = css_px(2.0 * (y * z * sq - x * sc));
    out.m[2][0] = css_px(2.0 * (x * z * sq - y * sc));
    out.m[2][1] = css_px(2.0 * (y * z * sq + x * sc));
    out.m[2][2] = css_px(1.0 - 2.0 * (x * x + y * y) * sq);
    /* At a whole axis rotation the closed form is exact; this keeps rotateZ(90deg)'s zeros zero. */
    if (x == 0.0 && y == 0.0 && z == 1.0) {
        out.m[0][0] = css_px(cs); out.m[0][1] = css_px(-sn); out.m[1][0] = css_px(sn); out.m[1][1] = css_px(cs);
    }
    return out;
}

/* css-transforms-2 §16's perspective(d), the identity with m34 = −1/d. §8 "The perspective Property": "values
   less than 1px must be treated as 1px for rendering purposes", and §12.2 says the same of the function. */
static CssTransformMatrix3d css_tm4_perspective(CssPx d)
{
    CssTransformMatrix3d out = css_tm4_identity();

    out.m[3][2] = css_px_div(css_px(-1.0), css_px_max(d, css_px(1.0)));
    return out;
}

/* css-transforms-1 §12 "Mathematical Description of Transform Functions"' matrix for one 2D
   `<transform-function>`, and css-transforms-2 §16 "Mathematical Description of Transform Functions"' for one
   3D one. `ref` is the reference box (width, height), or NULL on the pass that reads only the linear part. */
static CssTransformMatrix3d css_tm_of_function(const CssTransformFunction *fn, const CssPx *ref)
{
    CssTransformMatrix3d out = css_tm4_identity();
    const CssPx *w = ref, *h = ref ? &ref[1] : NULL;
    const double *n = fn->number;
    double len;
    int r, c;

    DCHECK(fn->argc > 0, "css-transforms-1 §3's `<transform-list>` is `<transform-function>+` and every §7.1 "
                         "and css-transforms-2 §12.2 function has a required argument");
    switch (fn->kind) {
    case CSS_TF_MATRIX:
        out.m[0][0] = css_px(n[0]); out.m[1][0] = css_px(n[1]); out.m[0][1] = css_px(n[2]);
        out.m[1][1] = css_px(n[3]); out.m[0][3] = css_px(n[4]); out.m[1][3] = css_px(n[5]);
        break;
    /* css-transforms-1 §7.1: "If <ty> is not provided, ty has zero as a value". */
    case CSS_TF_TRANSLATE:
        out.m[0][3] = css_tm_length_px(&fn->length[0], w);
        if (fn->argc > 1) out.m[1][3] = css_tm_length_px(&fn->length[1], h);
        break;
    case CSS_TF_TRANSLATE_X:
        out.m[0][3] = css_tm_length_px(&fn->length[0], w);
        break;
    case CSS_TF_TRANSLATE_Y:
        out.m[1][3] = css_tm_length_px(&fn->length[0], h);
        break;
    case CSS_TF_TRANSLATE3D:
        out.m[0][3] = css_tm_length_px(&fn->length[0], w);
        out.m[1][3] = css_tm_length_px(&fn->length[1], h);
        out.m[2][3] = css_tm_length_px(&fn->length[2], NULL);
        break;
    case CSS_TF_TRANSLATE_Z:
        out.m[2][3] = css_tm_length_px(&fn->length[0], NULL);
        break;
    /* css-transforms-1 §7.1: "If the second parameter is not provided, it takes a value equal to the first." */
    case CSS_TF_SCALE:
        out.m[0][0] = css_px(n[0]);
        out.m[1][1] = css_px(fn->argc > 1 ? n[1] : n[0]);
        break;
    case CSS_TF_SCALE_X:
        out.m[0][0] = css_px(n[0]);
        break;
    case CSS_TF_SCALE_Y:
        out.m[1][1] = css_px(n[0]);
        break;
    case CSS_TF_SCALE3D:
        out.m[0][0] = css_px(n[0]); out.m[1][1] = css_px(n[1]); out.m[2][2] = css_px(n[2]);
        break;
    case CSS_TF_SCALE_Z:
        out.m[2][2] = css_px(n[0]);
        break;
    /* css-transforms-2 §12.2: rotateZ() is "same as rotate3d(0, 0, 1, <angle>), which is a 3d transform
       equivalent to the 2d transform rotate(<angle>)", and rotateX() and rotateY() are rotate3d(1, 0, 0, a) and
       rotate3d(0, 1, 0, a). */
    case CSS_TF_ROTATE:
    case CSS_TF_ROTATE_Z:
        out = css_tm4_rotation(0.0, 0.0, 1.0, css_tm_angle_deg(fn, 0));
        break;
    case CSS_TF_ROTATE_X:
        out = css_tm4_rotation(1.0, 0.0, 0.0, css_tm_angle_deg(fn, 0));
        break;
    case CSS_TF_ROTATE_Y:
        out = css_tm4_rotation(0.0, 1.0, 0.0, css_tm_angle_deg(fn, 0));
        break;
    /* §16: x, y and z "have been normalized"; css-transforms-2 §12.2 "3D Transform Functions": "A direction
       vector that cannot be normalized, such as [0,0,0], will cause the rotation to not be applied." */
    case CSS_TF_ROTATE3D:
        len = sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
        if (len > 0.0 && isfinite(len))
            out = css_tm4_rotation(n[0] / len, n[1] / len, n[2] / len, css_tm_angle_deg(fn, 0));
        break;
    /* css-transforms-1 §12's skew: m21 = tan(alpha) and m12 = tan(beta); css-transforms-1 §7.1: "If the
       second parameter is not provided, it has a zero value." */
    case CSS_TF_SKEW:
        out.m[0][1] = css_px(css_tm_tan(css_tm_angle_deg(fn, 0)));
        if (fn->argc > 1) out.m[1][0] = css_px(css_tm_tan(css_tm_angle_deg(fn, 1)));
        break;
    case CSS_TF_SKEW_X:
        out.m[0][1] = css_px(css_tm_tan(css_tm_angle_deg(fn, 0)));
        break;
    case CSS_TF_SKEW_Y:
        out.m[1][0] = css_px(css_tm_tan(css_tm_angle_deg(fn, 0)));
        break;
    /* css-transforms-2 §12.2: "16 values in column-major order": m11, m12, m13, m14, m21, …, m44. */
    case CSS_TF_MATRIX3D:
        for (c = 0; c < 4; c++)
            for (r = 0; r < 4; r++) out.m[r][c] = css_px(n[c * 4 + r]);
        break;
    /* css-transforms-2 §16: m34 = −1/d; "If the parameter d is none it is treated as infinity (and the
       resulting matrix is the identity matrix)", and css-transforms-2 §12.2: "If the depth value is less than
       1px, it must be treated as 1px". */
    case CSS_TF_PERSPECTIVE:
        if (!fn->perspective_none) out = css_tm4_perspective(css_tm_length_px(&fn->length[0], NULL));
        break;
    }
    return out;
}

/* The matrix of every function in `list`, post-multiplied left to right: §2's step 3, "Multiply by each of
   the transform functions in transform property from left to right". */
static CssTransformMatrix3d css_tm_of_list(const CssTransformList *list, const CssPx *ref)
{
    CssTransformMatrix3d out = css_tm4_identity(), fm;
    size_t i;

    for (i = 0; i < list->n; i++) {
        fm = css_tm_of_function(&list->fn[i], ref);
        out = css_tm4_multiply(&out, &fm);
    }
    return out;
}

/* The same product over an element's operations. */
static CssTransformMatrix3d css_tm_of_operations(const CssTransformOperations *ops, const CssPx *ref)
{
    CssTransformMatrix3d out = css_tm4_identity(), fm;
    size_t i;

    for (i = 0; i < ops->own_n; i++) {
        fm = css_tm_of_function(ops->own[i], ref);
        out = css_tm4_multiply(&out, &fm);
    }
    for (i = 0; ops->list != NULL && i < ops->list->n; i++) {
        fm = css_tm_of_function(&ops->list->fn[i], ref);
        out = css_tm4_multiply(&out, &fm);
    }
    return out;
}

CssTransformMatrix3d css_transform_list_matrix3d(const CssTransformList *list)
{
    size_t i, k;

    DCHECK(list != NULL, "a transform list's matrix was asked of no list");
    for (i = 0; i < list->n; i++)
        for (k = 0; k < CSS_TF_LENGTH_MAX; k++)
            DCHECK(list->fn[i].length[k].kind != CSS_LENGTH_PERCENTAGE &&
                       list->fn[i].length[k].kind != CSS_LENGTH_CALCULATED,
                   "a transform list with a percentage reached the matrix that has no reference box to resolve it "
                   "against; the caller refuses one first");
    return css_tm_of_list(list, NULL);
}

/* Whether a 4x4 maps every point by its translation alone: its upper-left 3x3 the identity and its projective
   row 0 0 0 1. Then T(A)·M·T(−A) is M for every A, so the origin and the position are not read. */
static bool css_tm4_is_translation(const CssTransformMatrix3d *m)
{
    int r, c;

    for (r = 0; r < 4; r++)
        for (c = 0; c < 3; c++)
            if (!css_tm_is(m->m[r][c], r == c ? 1.0 : 0.0)) return false;
    return css_tm_is(m->m[3][3], 1.0);
}

CssTransformMatrix css_transform_matrix3d_flatten(const CssTransformMatrix3d *m)
{
    CssTransformMatrix out;

    out.a = m->m[0][0]; out.c = m->m[0][1]; out.e = m->m[0][3];
    out.b = m->m[1][0]; out.d = m->m[1][1]; out.f = m->m[1][3];
    out.p = m->m[3][0]; out.q = m->m[3][1]; out.s = m->m[3][3];
    return out;
}

/* Whether `fn` reads the reference box on each axis through a percentage translation, added to `*x` and `*y`. */
static void css_tm_function_reads(const CssTransformFunction *fn, bool *x, bool *y)
{
    switch (fn->kind) {
    case CSS_TF_TRANSLATE:
    case CSS_TF_TRANSLATE3D:
        *x |= fn->length[0].kind != CSS_LENGTH_ABSOLUTE;
        *y |= fn->argc > 1 && fn->length[1].kind != CSS_LENGTH_ABSOLUTE;
        break;
    case CSS_TF_TRANSLATE_X:
        *x |= fn->length[0].kind != CSS_LENGTH_ABSOLUTE;
        break;
    case CSS_TF_TRANSLATE_Y:
        *y |= fn->length[0].kind != CSS_LENGTH_ABSOLUTE;
        break;
    default:
        break;
    }
}

static void css_tm_list_reads(const CssTransformList *list, bool *x, bool *y)
{
    size_t i;

    for (i = 0; list != NULL && i < list->n; i++) css_tm_function_reads(&list->fn[i], x, y);
}

/* An origin's offsets from the top left corner of `el`'s reference box, whose size is `ref` where the caller
   holds it: css-transforms-1 §4's and css-transforms-2 §9's percentages each "relative to the width of the
   reference box", and the same for the height. */
static void css_tm_origin_offsets(lxb_dom_element_t *el, CssTransformOrigin o, const CssPx *ref_in, CssPx out[3])
{
    CssPx ref[2] = { css_px(0.0), css_px(0.0) };

    if (ref_in != NULL) {
        ref[0] = ref_in[0];
        ref[1] = ref_in[1];
    } else {
        if (o.x.kind != CSS_LENGTH_ABSOLUTE) ref[0] = css_tm_reference_size(el, false);
        if (o.y.kind != CSS_LENGTH_ABSOLUTE) ref[1] = css_tm_reference_size(el, true);
    }
    out[0] = css_tm_length_px(&o.x, &ref[0]);
    out[1] = css_tm_length_px(&o.y, &ref[1]);
    out[2] = o.z;
}

/* The same, with an SVG element's reference box (svg_geometry.h) resolved against its nearest viewport. */
static void css_tm_origin_used(lxb_dom_element_t *el, CssTransformOrigin o, CssPx out[3])
{
    double vw, vh, box[4];
    CssPx ref[2];

    if (css_transform_category(el) != CSS_TRANSFORMABLE_SVG) {
        css_tm_origin_offsets(el, o, NULL, out);
        return;
    }
    svg_geometry_viewport_size(el, &vw, &vh);
    svg_geometry_reference_box(el, vw, vh, box);
    ref[0] = css_px(box[2]);
    ref[1] = css_px(box[3]);
    css_tm_origin_offsets(el, o, ref, out);
}

static bool css_tm_origin_used_ask(lxb_dom_element_t *el, CssTransformOrigin o)
{
    if (css_transform_category(el) == CSS_TRANSFORMABLE_SVG) return svg_geometry_reference_box_ask(el);
    return (o.x.kind == CSS_LENGTH_ABSOLUTE || css_tm_reference_size_ask(el, false)) &&
           (o.y.kind == CSS_LENGTH_ABSOLUTE || css_tm_reference_size_ask(el, true));
}

CssTransformMatrix css_transform_matrix_svg_local(lxb_dom_element_t *el, const double *given, double vw, double vh)
{
    CssTransformOperations ops;
    CssTransformMatrix3d m, t;
    CssPx origin[3], ref[2];
    double own[4];
    const double *box = given;

    DCHECK(el != NULL && css_transform_category(el) == CSS_TRANSFORMABLE_SVG,
           "an SVG element's own transformation matrix was asked of an element SVG 2 does not lay out");
    if (!css_transform_operations(el, &ops)) return css_transform_matrix_identity();
    if (box == NULL) {
        svg_geometry_reference_box(el, vw, vh, own);
        box = own;
    }
    /* css-transforms-1 §7: "A percentage for horizontal translations is relative to the width of the reference
       box", and §5: "A reference box adds an additional offset to the origin specified by the transform-origin
       property". */
    ref[0] = css_px(box[2]);
    ref[1] = css_px(box[3]);
    m = css_tm_of_operations(&ops, ref);
    css_tm_origin_offsets(el, *css_computed_transform_origin(el), ref, origin);
    origin[0] = css_px_add(origin[0], css_px(box[0]));
    origin[1] = css_px_add(origin[1], css_px(box[1]));
    t = css_tm4_translation(origin[0], origin[1], origin[2]);
    m = css_tm4_multiply(&t, &m);
    t = css_tm4_translation(css_px_scale(origin[0], -1.0), css_px_scale(origin[1], -1.0),
                            css_px_scale(origin[2], -1.0));
    m = css_tm4_multiply(&m, &t);
    return css_transform_matrix3d_flatten(&m);
}

void css_transform_origin_used(lxb_dom_element_t *el, CssPx out[3])
{
    DCHECK(el != NULL && out != NULL && css_transform_is_transformable(el),
           "css-transforms-1 §4's used transform-origin was asked of no element, with nowhere to put it, or of "
           "an element its `Applies to: transformable elements` line excludes");
    css_tm_origin_used(el, *css_computed_transform_origin(el), out);
}

bool css_transform_origin_used_ask(lxb_dom_element_t *el)
{
    DCHECK(el != NULL && css_transform_is_transformable(el),
           "css-transforms-1 §4's used transform-origin was asked of no element or of one it does not apply to");
    return css_tm_origin_used_ask(el, *css_computed_transform_origin(el));
}

void css_perspective_origin_used(lxb_dom_element_t *el, CssPx out[3])
{
    DCHECK(el != NULL && out != NULL && css_transform_is_transformable(el),
           "css-transforms-2 §9's used perspective-origin was asked of no element, with nowhere to put it, or "
           "of an element its `Applies to: transformable elements` line excludes");
    css_tm_origin_used(el, *css_computed_perspective_origin(el), out);
}

bool css_perspective_origin_used_ask(lxb_dom_element_t *el)
{
    DCHECK(el != NULL && css_transform_is_transformable(el),
           "css-transforms-2 §9's used perspective-origin was asked of no element or of one it does not apply "
           "to");
    return css_tm_origin_used_ask(el, *css_computed_perspective_origin(el));
}

/* What `el`'s matrix reads of layout, decided from its computed values alone. `anchored` is false when the
   list's linear part is the identity: §2's origin bracket T(o)·M·T(−o) is then M exactly for every o, and so
   is the conjugation by the element's own position, so neither is read. */
typedef struct {
    bool               applies;      /* a transformable element with a transform function */
    CssTransformOperations ops;
    CssTransformOrigin origin;
    bool               anchored;
    bool               read_x, read_y;   /* the reference box's width and height */
    bool               content_box;
} CssTmPlan;

/* `el`'s parent when §8's perspective applies to it with a value other than `none`, written to `d`; NULL
   otherwise. §8's `Applies to:` line is transformable elements. */
static lxb_dom_element_t *css_tm_perspective_parent(lxb_dom_element_t *el, CssPx *d)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    CssPerspective p;

    if (parent == NULL) return NULL;
    p = css_computed_perspective(parent);
    if (p.none || !css_transform_is_transformable(parent)) return NULL;
    *d = p.depth;
    return parent;
}

/* css-transforms-2 §4.1.1 "Perspective"'s perspective matrix of `parent`: "Translate by the computed X and Y
   values of perspective-origin", "Multiply by the matrix that would be obtained from the perspective()
   transform function, where the length is provided by the value of the perspective property", "Translate by
   the negated computed X and Y values of perspective-origin". §9 measures the origin from the parent's
   reference box corner, anchored at its layout position as the element's own origin is. */
static CssTransformMatrix3d css_tm_perspective_matrix(lxb_dom_element_t *parent, CssPx d, lxb_dom_element_t *frame)
{
    CssTransformMatrix3d m, t;
    CssPx o[3], ax, ay;
    FlowPoint corner;

    LAYOUT_READ(flow_origin_within_ask(parent, frame, &corner));

    css_perspective_origin_used(parent, o);
    ax = css_px_add(corner.x, o[0]);
    ay = css_px_add(corner.y, o[1]);
    if (css_computed_transform_box_is_content(parent)) {
        ax = css_px_add(ax, used_value_leading_edge_px(parent, false));
        ay = css_px_add(ay, used_value_leading_edge_px(parent, true));
    }
    t = css_tm4_translation(ax, ay, css_px(0.0));
    m = css_tm4_perspective(d);
    m = css_tm4_multiply(&t, &m);
    t = css_tm4_translation(css_px_scale(ax, -1.0), css_px_scale(ay, -1.0), css_px(0.0));
    return css_tm4_multiply(&m, &t);
}

static bool css_tm_perspective_matrix_ask(lxb_dom_element_t *parent, lxb_dom_element_t *frame)
{
    FlowPoint corner;
    CssPx unused;

    if (!css_perspective_origin_used_ask(parent) || !flow_origin_within_ask(parent, frame, &corner)) return false;
    return !css_computed_transform_box_is_content(parent) ||
           (used_value_px_ask(parent, "padding-left", &unused) && used_value_px_ask(parent, "padding-top", &unused));
}

static void css_tm_plan(lxb_dom_element_t *el, CssTmPlan *p)
{
    CssTransformMatrix3d linear;
    size_t i;

    memset(p, 0, sizeof *p);
    /* An SVG element under another one maps into its parent's user coordinate system, which is not the CSS
       layout space the chain is composed in: css-transforms-1 §6.4 "User coordinate space" ("the transform
       attribute and transform property define a transformation in the current user coordinate system of the
       parent"), and each viewport-establishing ancestor adds SVG 2 §8.2's equivalent transform. */
    if (lxb_dom_interface_node(el)->ns == LXB_NS_SVG && css_parent_element(el) != NULL &&
        lxb_dom_interface_node(css_parent_element(el))->ns == LXB_NS_SVG) {
        DFAIL("css-transforms-1 §2's current transformation matrix reached an SVG element under another one, "
              "whose matrix is in its parent's user coordinate system. BUILD SVG 2 §8.2 \"Computing the "
              "equivalent transform of an SVG viewport\" for each viewport-establishing ancestor and the "
              "chain from the outermost svg's content box, with SVG 2 §4.4.2 \"Interface SVGGraphicsElement\"'s "
              "getCTM over the same chain");
        return;
    }
    /* §3 "The transform Property"'s `Applies to: transformable elements` first, so a declaration on a box it
       does not apply to moves nothing, as core/css/css_transform.h states. */
    if (!css_transform_operations(el, &p->ops) || !css_transform_is_transformable(el)) return;
    linear = css_tm_of_operations(&p->ops, NULL);
    p->applies = true;
    p->anchored = !css_tm4_is_translation(&linear);
    for (i = 0; i < p->ops.own_n; i++) css_tm_function_reads(p->ops.own[i], &p->read_x, &p->read_y);
    css_tm_list_reads(p->ops.list, &p->read_x, &p->read_y);
    p->content_box = css_computed_transform_box_is_content(el);
    if (!p->anchored) return;
    p->origin = *css_computed_transform_origin(el);
    p->read_x |= p->origin.x.kind != CSS_LENGTH_ABSOLUTE;
    p->read_y |= p->origin.y.kind != CSS_LENGTH_ABSOLUTE;
}

/* The 4x4 of the plan's functions within its origin bracket. */
static CssTransformMatrix3d css_tm_element_own4(lxb_dom_element_t *el, const CssTmPlan *pp, lxb_dom_element_t *frame)
{
    CssTransformMatrix3d m, t;
    CssTmPlan p = *pp;
    CssPx ref[2] = { css_px(0.0), css_px(0.0) }, ax, ay;
    FlowPoint corner;

    if (p.read_x) ref[0] = css_tm_reference_size(el, false);
    if (p.read_y) ref[1] = css_tm_reference_size(el, true);
    m = css_tm_of_operations(&p.ops, ref);
    if (p.anchored) {
        /* css-transforms-2 §6's steps 2 and 8 bracket the product by the origin's X, Y and Z, which §4
           measures from the reference box's top-left corner and §5 places there ("A reference box adds an
           additional offset to the origin"). The chain is composed in the initial containing block's space, so
           the bracket is anchored at that corner's layout position plus the origin. */
        LAYOUT_READ(flow_origin_within_ask(el, frame, &corner));
        ax = css_px_add(corner.x, css_tm_length_px(&p.origin.x, &ref[0]));
        ay = css_px_add(corner.y, css_tm_length_px(&p.origin.y, &ref[1]));
        if (p.content_box) {
            ax = css_px_add(ax, used_value_leading_edge_px(el, false));
            ay = css_px_add(ay, used_value_leading_edge_px(el, true));
        }
        t = css_tm4_translation(ax, ay, p.origin.z);
        m = css_tm4_multiply(&t, &m);
        t = css_tm4_translation(css_px_scale(ax, -1.0), css_px_scale(ay, -1.0), css_px_scale(p.origin.z, -1.0));
        m = css_tm4_multiply(&m, &t);
    }
    return m;
}

/* How far the scroll positions stand the coordinates a chain has reached from those of layout: the displacement of the last box
   it passed (core/dom/element_scroll_position.h). */
typedef struct { CssPx at[2]; } CssTmSeen;

/* Moves `m`'s result from where `seen` stands to where `el`'s own box does, or for NULL to no displacement. */
static void css_tm_stand(CssTmSeen *seen, lxb_dom_element_t *el, CssTransformMatrix3d *m)
{
    CssPx to[2] = { css_px(0.0), css_px(0.0) };
    CssTransformMatrix3d t;

    if (el != NULL) (void)element_scroll_position_displacement(el, to);
    t = css_tm4_translation(css_px_sub(to[0], seen->at[0]), css_px_sub(to[1], seen->at[1]), css_px(0.0));
    *m = css_tm4_multiply(&t, m);
    seen->at[0] = to[0];
    seen->at[1] = to[1];
}

/* §2's four steps for `el` — its own transformation matrix, the map "from where the element would have
   rendered into that local coordinate system" — as css-transforms-2 §6's 4x4 in the initial containing block's
   space, the origin bracket anchored at §4's origin measured from §5's reference box corner at its layout
   position; then §4.1.4's parent perspective matrix. `carries_depth` is whether points with z ≠ 0 reach it
   (descendants accumulated into it in a 3D rendering context); otherwise an untransformed element maps z = 0
   to z = 0, where the perspective matrix's w is 1, and its flattened matrix is the identity. With `seen` the element
   and its parent stand where the scroll positions put them. `frame` is the box whose corner the space is measured from, NULL for
   the initial containing block. False, writing the identity, when neither applies. */
static bool css_tm_element4(lxb_dom_element_t *el, bool carries_depth, CssTmSeen *seen, lxb_dom_element_t *frame,
                            CssTransformMatrix3d *out)
{
    CssTransformMatrix3d t;
    CssTmPlan p;
    CssPx d;
    lxb_dom_element_t *parent;

    DCHECK(el != NULL && out != NULL, "css-transforms-1 §2's transformation matrix was asked for with no element");
    *out = css_tm4_identity();
    css_tm_plan(el, &p);
    if (!p.applies && !carries_depth) return false;
    if (seen != NULL) css_tm_stand(seen, el, out);
    if (p.applies) {
        t = css_tm_element_own4(el, &p, frame);
        *out = css_tm4_multiply(&t, out);
    }
    /* css-transforms-2 §4.1.4: "If parent element has a value for perspective which is not none, pre-multiply
       the parent element's perspective matrix into the transform." */
    parent = css_tm_perspective_parent(el, &d);
    if (parent != NULL) {
        if (seen != NULL) css_tm_stand(seen, parent, out);
        t = css_tm_perspective_matrix(parent, d, frame);
        *out = css_tm4_multiply(&t, out);
    }
    return p.applies || parent != NULL;
}

/* §3.2's percentages read the reference box of an element whose layout is the CSS box model's; SVG 2's, and
   an element with no box, have none this component can measure. */
static void css_tm_resolved_box_check(lxb_dom_element_t *el)
{
    switch (css_transform_category(el)) {
    case CSS_TRANSFORMABLE_CSS_BOX:
        return;
    case CSS_TRANSFORMABLE_SVG:
        DFAIL("css-transforms-1 §3.2: a percentage translation on an SVG element refers to §5's reference box, "
              "which for SVG elements without associated CSS layout box is SVG 2's. BUILD SVG 2 §8.10 "
              "\"Bounding boxes\"' object and stroke bounding boxes and the viewport's viewBox size as that box");
        return;
    case CSS_TRANSFORMABLE_NONE:
        DFAIL("css-transforms-1 §3.2: a percentage translation on an element that is not transformable (a "
              "non-replaced inline box, a column, or no box at all) has no §5 reference box to resolve against. "
              "BUILD the reference box user agents measure for such an element and resolve against it");
        return;
    }
}

bool css_transform_matrix_resolved(lxb_dom_element_t *el, CssTransformMatrix3d *out)
{
    const CssTransformList *list;
    CssPx ref[2] = { css_px(0.0), css_px(0.0) };
    bool x = false, y = false;

    DCHECK(el != NULL && out != NULL, "css-transforms-1 §3.2's matrix was asked of no element or into nowhere");
    list = css_computed_transform_list(el);
    if (list == NULL) return false;
    css_tm_list_reads(list, &x, &y);
    if (x || y) css_tm_resolved_box_check(el);
    if (x && css_transform_is_css_box_transformable(el)) ref[0] = css_tm_reference_size(el, false);
    if (y && css_transform_is_css_box_transformable(el)) ref[1] = css_tm_reference_size(el, true);
    *out = css_tm_of_list(list, ref);
    return true;
}

char *css_transform_matrix3d_serialize(const CssTransformMatrix3d *m)
{
    /* css-transforms-1 Terminology's 2D matrix: "a 4x4 matrix where the items m31, m32, m13, m23, m43, m14,
       m24, m34 are equal to 0 and m33, m44 are equal to 1". */
    static const int ZERO[8][2] = { { 0, 2 }, { 1, 2 }, { 2, 0 }, { 2, 1 }, { 2, 3 }, { 3, 0 }, { 3, 1 }, { 3, 2 } };
    static const int AFFINE[6][2] = { { 0, 0 }, { 1, 0 }, { 0, 1 }, { 1, 1 }, { 0, 3 }, { 1, 3 } };
    char *t[16], *out;
    size_t n = sizeof "matrix3d()" + 16 * 2;
    int i, k = 0;
    bool two_d = css_tm_is(m->m[2][2], 1.0) && css_tm_is(m->m[3][3], 1.0);

    DCHECK(m != NULL, "css-transforms-2 §2.1's serialization was asked with no matrix");
    for (i = 0; i < 8; i++) two_d = two_d && css_tm_is(m->m[ZERO[i][0]][ZERO[i][1]], 0.0);
    /* A negative zero is written as zero. */
    if (two_d)
        for (k = 0; k < 6; k++) t[k] = css_length_serialize_number(m->m[AFFINE[k][0]][AFFINE[k][1]].px + 0.0, "");
    else
        for (k = 0; k < 16; k++) t[k] = css_length_serialize_number(m->m[k % 4][k / 4].px + 0.0, "");
    for (i = 0; i < k; i++) n += strlen(t[i]);
    out = lexbor_malloc(n);
    CHECK(out != NULL, "css-transforms-2 §2.1: OOM serializing a resolved transform");
    strcpy(out, two_d ? "matrix(" : "matrix3d(");
    for (i = 0; i < k; i++) {
        if (i > 0) strcat(out, ", ");
        strcat(out, t[i]);
        free(t[i]);
    }
    strcat(out, ")");
    return out;
}

bool css_transform_matrix_resolved_ask(lxb_dom_element_t *el)
{
    const CssTransformList *list;
    bool x = false, y = false;

    DCHECK(el != NULL, "css-transforms-1 §3.2's matrix was asked of no element");
    list = css_computed_transform_list(el);
    if (list == NULL) return true;
    css_tm_list_reads(list, &x, &y);
    if (!css_transform_is_css_box_transformable(el)) return true;
    return (!x || css_tm_reference_size_ask(el, false)) && (!y || css_tm_reference_size_ask(el, true));
}

/* The layout `el`'s matrix reads, asked: false ("not yet") when a question was deferred. */
static bool css_tm_element_ask(lxb_dom_element_t *el, bool carries_depth, lxb_dom_element_t *frame)
{
    CssTmPlan p;
    FlowPoint corner;
    CssPx unused, d;
    bool done = true;
    lxb_dom_element_t *parent;

    css_tm_plan(el, &p);
    if (!p.applies && !carries_depth) return true;
    if (p.applies) {
        done = (!p.read_x || css_tm_reference_size_ask(el, false)) &&
               (!p.read_y || css_tm_reference_size_ask(el, true));
        if (done && p.anchored) {
            done = flow_origin_within_ask(el, frame, &corner);
            if (done && p.content_box)
                done = used_value_px_ask(el, "padding-left", &unused) &&
                       used_value_px_ask(el, "padding-top", &unused);
        }
    }
    parent = css_tm_perspective_parent(el, &d);
    return done && (parent == NULL || css_tm_perspective_matrix_ask(parent, frame));
}

/* Whether `on`'s child on the chain participates in a 3D rendering context `on` establishes or extends
   (css-transforms-2 §4.1.2 "3D Rendering Contexts": "An element participates in a 3D rendering context if its
   parent establishes or extends a 3D rendering context"), so the child's 4x4 is not flattened into `on`'s
   plane. */
static bool css_tm_child_participates(lxb_dom_element_t *on)
{
    return on != NULL && css_transform_style_used_preserve_3d(on);
}

bool css_transform_matrix_current_ask(lxb_dom_element_t *el)
{
    lxb_dom_element_t *on;

    DCHECK(el != NULL, "css-transforms-1 §2's current transformation matrix was asked of no element");
    for (on = el; on != NULL; on = css_parent_element(on))
        if (!css_tm_element_ask(on, on != el && css_tm_child_participates(on), NULL)) return false;
    return true;
}

bool css_transform_matrix_own_ask(lxb_dom_element_t *el, lxb_dom_element_t *frame, CssTransformMatrix *out)
{
    CssTransformMatrix3d m;

    DCHECK(el != NULL && out != NULL, "css-transforms-1 §2's own transformation matrix was asked of no element or with no out");
    if (!css_tm_element_ask(el, false, frame)) return false;
    (void)css_tm_element4(el, false, NULL, frame, &m);
    *out = css_transform_matrix3d_flatten(&m);
    return true;
}

bool css_transform_lays_plane(lxb_dom_element_t *el)
{
    CssTmPlan p;
    CssPx d;

    /* An element of an svg's content is mapped by the coordinate systems of SVG 2 §8, in the plane its svg lies in. */
    if (css_parent_element(el) == NULL || !css_transform_is_css_box_transformable(el)) return false;
    css_tm_plan(el, &p);
    if (p.applies && (p.anchored || css_tm_perspective_parent(el, &d) != NULL)) return true;
    return css_transform_in_3d_context(el) && (p.applies || css_transform_hides_backface(el));
}

/* Whether a child of `on`, whose used `transform-style` is `preserve-3d`, is on a plane of its own. */
static bool css_tm_holds_planes(lxb_dom_element_t *on)
{
    lxb_dom_node_t *root = lxb_dom_interface_node(on), *n;

    for (n = box_tree_next_in(root, root, true); n != NULL; n = box_tree_next_in(n, root, false)) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && css_parent_element(lxb_dom_interface_element(n)) == on &&
            css_transform_paints_apart(lxb_dom_interface_element(n)))
            return true;
    }
    return false;
}

bool css_transform_paints_apart(lxb_dom_element_t *el)
{
    return css_transform_lays_plane(el) ||
           (css_parent_element(el) != NULL && css_transform_style_used_preserve_3d(el) && css_tm_holds_planes(el));
}

/* The 4x4 of the plane map `m`, which leaves a point's depth as it is. */
static CssTransformMatrix3d css_tm4_of_plane(CssTransformMatrix m)
{
    CssTransformMatrix3d out = css_tm4_identity();

    out.m[0][0] = m.a; out.m[0][1] = m.c; out.m[0][3] = m.e;
    out.m[1][0] = m.b; out.m[1][1] = m.d; out.m[1][3] = m.f;
    out.m[3][0] = m.p; out.m[3][1] = m.q; out.m[3][3] = m.s;
    return out;
}

/* The product over the chain, whose rows for x, y and w are its flattened map. Its row for the depth, and its column by it, are
   those of `el`'s own 3D rendering context, or of its own transform outside one. */
static CssTransformMatrix3d css_tm_chain(lxb_dom_element_t *el, lxb_dom_element_t *stop, CssTmSeen *seen)
{
    CssTransformMatrix out = css_transform_matrix_identity();
    CssTransformMatrix3d acc = css_tm4_identity(), own = acc, m;
    lxb_dom_element_t *on;
    bool open = false, first = true;

    DCHECK(el != NULL, "css-transforms-1 §2's current transformation matrix was asked for with no element");
    /* "The current transformation matrix is computed by post-multiplying all transformation matrices starting
       from the viewport coordinate system and ending with the transformation matrix of an element": walked
       upward, each ancestor is the `outer` operand. Every element's matrix is already anchored at its own box
       in the initial containing block's space, so the product needs no further conjugation. Within a 3D
       rendering context the 4x4s accumulate (css-transforms-2 §4.1.4's accumulated 3D transformation
       matrix); a run of them is flattened where the next ancestor's used transform-style is flat, which
       §4.1.3 "Transformed element hierarchies" states as "create a flattened representation of their content". */
    for (on = el; on != NULL && on != stop; on = css_parent_element(on)) {
        if (css_tm_element4(on, on != el && css_tm_child_participates(on), seen, NULL, &m)) {
            acc = css_tm4_multiply(&m, &acc);
            open = true;
        }
        if (open && (css_parent_element(on) == stop || !css_tm_child_participates(css_parent_element(on)))) {
            if (first) own = acc;
            else out = css_transform_matrix_multiply(css_transform_matrix3d_flatten(&acc), out);
            acc = css_tm4_identity();
            open = first = false;
        }
    }
    if (seen != NULL) {
        css_tm_stand(seen, stop, &acc);
        out = css_transform_matrix_multiply(css_transform_matrix3d_flatten(&acc), out);
    }
    acc = css_tm4_of_plane(out);
    return css_tm4_multiply(&acc, &own);
}

CssTransformMatrix css_transform_matrix_within(lxb_dom_element_t *el, lxb_dom_element_t *stop)
{
    const CssTransformMatrix3d m = css_tm_chain(el, stop, NULL);

    return css_transform_matrix3d_flatten(&m);
}

lxb_dom_element_t *css_transform_context_root(lxb_dom_element_t *el)
{
    while (css_transform_in_3d_context(el)) el = css_parent_element(el);
    return el;
}

PlaneMap css_transform_context_map(lxb_dom_element_t *el)
{
    const CssTransformMatrix3d m = css_tm_chain(el, css_parent_element(css_transform_context_root(el)), NULL);
    static const int AT[3] = { 0, 1, 3 };
    PlaneMap out;

    for (int r = 0; r < 3; r++) {
        for (int c = 0; c < 3; c++) out.m[r * 3 + c] = m.m[AT[r]][AT[c]].px;
        out.by_z[r] = m.m[AT[r]][2].px;
    }
    for (int c = 0; c < 4; c++) out.z[c] = m.m[2][c].px;
    return out;
}

CssTransformMatrix3d css_transform_matrix_shown3d(lxb_dom_element_t *el, lxb_dom_element_t *stop)
{
    CssTmSeen seen;

    (void)element_scroll_position_displacement(el, seen.at);
    return css_tm_chain(el, stop, &seen);
}

CssTransformMatrix css_transform_matrix_shown(lxb_dom_element_t *el, lxb_dom_element_t *stop)
{
    const CssTransformMatrix3d m = css_transform_matrix_shown3d(el, stop);

    return css_transform_matrix3d_flatten(&m);
}
