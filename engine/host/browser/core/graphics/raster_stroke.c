/* SVG 2 §13.5.7 "Computing the shape of the stroke". See raster_stroke.h for the construction. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#include "check.h"
#include "core/graphics/raster_path.h"
#include "core/graphics/raster_stroke.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

typedef struct { double x, y; } RsPt;

/* A flattened vertex; `join` marks a path-segment boundary, where §13.5.5's join applies. */
typedef struct {
    double x, y;
    bool   join;
} RsVertex;

typedef struct {
    RsPt  *v;
    size_t n, cap;
} RsPts;

static void rs_pts_push(RsPts *l, double x, double y)
{
    if (l->n == l->cap) {
        size_t cap = l->cap ? l->cap * 2 : 32;
        RsPt *v = (RsPt *)lexbor_realloc(l->v, cap * sizeof *v);

        CHECK(v != NULL, "raster: OOM growing a stroke outline");
        l->v = v;
        l->cap = cap;
    }
    l->v[l->n].x = x;
    l->v[l->n].y = y;
    l->n++;
}

/* The stroker's state: the subpath being collected, the stroke, the matrix and the output. */
typedef struct {
    const RasterStroke *s;
    const double *m;
    double hw;           /* half the stroke width, user units */
    double tol;          /* the flattening tolerance in user units */
    RasterEdges *out;
    RsVertex *v;         /* the current subpath's vertices, zero-length chords merged away */
    size_t n, cap;
    bool open;           /* a subpath has been started */
    bool segments;       /* the subpath has at least one path segment, possibly of zero length */
    double sub_x, sub_y; /* the start of the last subpath, where one continues after a CLOSE */
    RsPts left, right;   /* the two sides of the outline being built */
} RsStroker;

static void rs_vertex_push(RsStroker *k, double x, double y, bool join)
{
    if (k->n == k->cap) {
        size_t cap = k->cap ? k->cap * 2 : 32;
        RsVertex *v = (RsVertex *)lexbor_realloc(k->v, cap * sizeof *v);

        CHECK(v != NULL, "raster: OOM growing a stroked subpath");
        k->v = v;
        k->cap = cap;
    }
    k->v[k->n].x = x;
    k->v[k->n].y = y;
    k->v[k->n].join = join;
    k->n++;
}

/* One closed outline, mapped to device pixels, as edges. */
static void rs_emit(RsStroker *k, const RsPt *p, size_t n)
{
    const double *m = k->m;

    for (size_t i = 0; i < n; i++) {
        const RsPt *a = &p[i], *b = &p[(i + 1) % n];

        raster_edges_push(k->out, m[0] * a->x + m[2] * a->y + m[4], m[1] * a->x + m[3] * a->y + m[5],
                          m[0] * b->x + m[2] * b->y + m[4], m[1] * b->x + m[3] * b->y + m[5]);
    }
}

/* The angular step of a round shape of radius `hw` whose chords stay within the tolerance: a chord over angle δ
   deviates from its arc by hw·(1 − cos(δ/2)). A quarter turn at most, so a shape under the tolerance is not one
   chord. */
static double rs_arc_step(const RsStroker *k)
{
    double step = M_PI / 2;

    if (k->tol < k->hw) {
        double d = 2.0 * acos(1.0 - k->tol / k->hw);

        if (d < step) step = d;
    }
    return step;
}

/* The points strictly between P + o and P + o rotated by `angle` (radians, signed), on the circle of radius
   |o| about P. */
static void rs_arc(RsStroker *k, RsPts *l, double px, double py, double ox, double oy, double angle)
{
    double steps = ceil(fabs(angle) / rs_arc_step(k));

    CHECK(steps < (double)(SIZE_MAX / sizeof(RsPt) / 4), "a round stroke shape needs more points than memory "
                                                         "can address at this tolerance");
    for (size_t i = 1; i < (size_t)steps; i++) {
        double t = angle * ((double)i / steps), c = cos(t), s = sin(t);

        rs_pts_push(l, px + ox * c - oy * s, py + ox * s + oy * c);
    }
}

/* §13.5.4's cap at P for a subpath travelling in unit direction (dx, dy) as it reaches P: the outline arrives at
   P + n and leaves from P − n, where n is the left normal scaled to half the width. The start cap is the same
   shape for the reversed direction. */
static void rs_cap(RsStroker *k, RsPts *l, double px, double py, double dx, double dy)
{
    double nx = -dy * k->hw, ny = dx * k->hw;

    switch (k->s->cap) {
    case RASTER_LINE_CAP_BUTT:
        break;
    case RASTER_LINE_CAP_ROUND:
        /* the semicircle from P + n through P + d·hw to P − n */
        rs_arc(k, l, px, py, nx, ny, -M_PI);
        break;
    case RASTER_LINE_CAP_SQUARE:
        rs_pts_push(l, px + nx + dx * k->hw, py + ny + dy * k->hw);
        rs_pts_push(l, px - nx + dx * k->hw, py - ny + dy * k->hw);
        break;
    default:
        DFAIL("a stroke carried a line cap outside SVG 2 §13.5.4's three");
    }
}

static void rs_unit(double ax, double ay, double bx, double by, double *dx, double *dy)
{
    double len = hypot(bx - ax, by - ay);

    DCHECK(len > 0, "a stroke chord of zero length survived the merge of zero-length chords");
    *dx = (bx - ax) / len;
    *dy = (by - ay) / len;
}

/* The outline at vertex P between a chord in direction d1 and one in d2 (units). The side the path turns away
   from is the outer one and takes §13.5.5's join: `round` for a path-segment boundary under that value and for
   every vertex inside a flattened curve, whose offset curve is the limit of round joins between its chords. The
   inner side goes through P itself, so the overlap of the two chords' bodies stays inside the outline; inside a curve it
   is the point the two offsets meet at where both chords, the shorter of them `room` long, reach it, since an overlap at
   every chord would be counted twice in each pixel the edge crosses. */
static void rs_join(RsStroker *k, double px, double py, double d1x, double d1y, double d2x, double d2y,
                    double room, bool boundary)
{
    double hw = k->hw;
    double n1x = -d1y * hw, n1y = d1x * hw, n2x = -d2y * hw, n2y = d2x * hw;
    double cross = d1x * d2y - d1y * d2x, dot = d1x * d2x + d1y * d2y;
    double phi = atan2(fabs(cross), dot);   /* the turn, in [0, π] */
    RasterLineJoin join = boundary ? k->s->join : RASTER_LINE_JOIN_ROUND;
    /* cross > 0 turns towards the left normal, so the left side is inner; a reversal takes the left as outer */
    bool left_outer = !(cross > 0);
    RsPts *outer = left_outer ? &k->left : &k->right, *inner = left_outer ? &k->right : &k->left;
    double s = left_outer ? 1.0 : -1.0;
    double o1x = s * n1x, o1y = s * n1y, o2x = s * n2x, o2y = s * n2y;

    if (phi == 0.0) {
        rs_pts_push(&k->left, px + n2x, py + n2y);
        rs_pts_push(&k->right, px - n2x, py - n2y);
        return;
    }
    if (!boundary && hw * tan(phi / 2) < room) {
        double f = 1.0 / (1.0 + cos(phi));

        rs_pts_push(inner, px - (o1x + o2x) * f, py - (o1y + o2y) * f);
    } else {
        rs_pts_push(inner, px - o1x, py - o1y);
        rs_pts_push(inner, px, py);
        rs_pts_push(inner, px - o2x, py - o2y);
    }
    rs_pts_push(outer, px + o1x, py + o1y);
    switch (join) {
    case RASTER_LINE_JOIN_ROUND:
        /* the outer offset turns with the path: negative when the left side is outer */
        rs_arc(k, outer, px, py, o1x, o1y, left_outer ? -phi : phi);
        break;
    case RASTER_LINE_JOIN_MITER:
        /* §13.5.5: θ is the angle between the two segments, π − φ, so the ratio 1 / sin(θ/2) is 1 / cos(φ/2);
           the miter tip is where the two offset lines meet, (o1 + o2) / (1 + cos φ) from P. */
        if (phi < M_PI && 1.0 / cos(phi / 2) <= k->s->miter_limit) {
            double f = 1.0 / (1.0 + cos(phi));

            rs_pts_push(outer, px + (o1x + o2x) * f, py + (o1y + o2y) * f);
        }
        break;
    case RASTER_LINE_JOIN_BEVEL:
        break;
    default:
        DFAIL("a stroke carried a line join outside the three Chrome parses of SVG 2 §13.5.5's five");
    }
    rs_pts_push(outer, px + o2x, py + o2y);
}

/* The length of the shorter chord at `b`. */
static double rs_room(const RsVertex *a, const RsVertex *b, const RsVertex *c)
{
    return fmin(hypot(b->x - a->x, b->y - a->y), hypot(c->x - b->x, c->y - b->y));
}

/* The outline of an open run of vertices p[0..n-1] (n ≥ 2, no zero-length chord): the left side forward, the end
   cap, the right side back, the start cap. */
static void rs_open(RsStroker *k, const RsVertex *p, size_t n)
{
    double hw = k->hw, dx, dy, ex, ey;

    k->left.n = k->right.n = 0;
    rs_unit(p[0].x, p[0].y, p[1].x, p[1].y, &dx, &dy);
    rs_pts_push(&k->left, p[0].x - dy * hw, p[0].y + dx * hw);
    rs_pts_push(&k->right, p[0].x + dy * hw, p[0].y - dx * hw);
    for (size_t j = 1; j + 1 < n; j++) {
        rs_unit(p[j].x, p[j].y, p[j + 1].x, p[j + 1].y, &ex, &ey);
        rs_join(k, p[j].x, p[j].y, dx, dy, ex, ey, rs_room(&p[j - 1], &p[j], &p[j + 1]), p[j].join);
        dx = ex;
        dy = ey;
    }
    rs_pts_push(&k->left, p[n - 1].x - dy * hw, p[n - 1].y + dx * hw);
    rs_pts_push(&k->right, p[n - 1].x + dy * hw, p[n - 1].y - dx * hw);
    rs_cap(k, &k->left, p[n - 1].x, p[n - 1].y, dx, dy);
    for (size_t j = k->right.n; j-- > 0;) rs_pts_push(&k->left, k->right.v[j].x, k->right.v[j].y);
    rs_unit(p[0].x, p[0].y, p[1].x, p[1].y, &dx, &dy);
    rs_cap(k, &k->left, p[0].x, p[0].y, -dx, -dy);
    rs_emit(k, k->left.v, k->left.n);
}

/* A zero-length subpath or dash at P travelling in unit direction d: §13.5.4's two caps back to back, a circle
   for `round`, a square for `square` and nothing for `butt`. */
static void rs_dot(RsStroker *k, double px, double py, double dx, double dy)
{
    double nx = -dy * k->hw, ny = dx * k->hw;

    if (k->s->cap == RASTER_LINE_CAP_BUTT) return;
    k->left.n = 0;
    rs_pts_push(&k->left, px + nx, py + ny);
    rs_cap(k, &k->left, px, py, dx, dy);
    rs_pts_push(&k->left, px - nx, py - ny);
    rs_cap(k, &k->left, px, py, -dx, -dy);
    rs_emit(k, k->left.v, k->left.n);
}

/* A closed subpath of m ≥ 2 distinct vertices, joined at every vertex (vertex 0 by its closepath): the left
   offset loop forward and the right one back. */
static void rs_closed(RsStroker *k, const RsVertex *p, size_t m)
{
    k->left.n = k->right.n = 0;
    for (size_t j = 0; j < m; j++) {
        const RsVertex *a = &p[(j + m - 1) % m], *b = &p[j], *c = &p[(j + 1) % m];
        double dx, dy, ex, ey;

        rs_unit(a->x, a->y, b->x, b->y, &dx, &dy);
        rs_unit(b->x, b->y, c->x, c->y, &ex, &ey);
        rs_join(k, b->x, b->y, dx, dy, ex, ey, rs_room(a, b, c), j == 0 || b->join);
    }
    rs_emit(k, k->left.v, k->left.n);
    for (size_t i = 0, j = k->right.n; i < --j; i++) {
        RsPt t = k->right.v[i];

        k->right.v[i] = k->right.v[j];
        k->right.v[j] = t;
    }
    rs_emit(k, k->right.v, k->right.n);
}

/* §13.5.6's dash positions for a subpath of length `len`, each <start, end> handed to rs_dash_piece. */
static void rs_dash_piece(RsStroker *k, const RsVertex *p, size_t n, const double *cum, double s, double e);

static void rs_dashes(RsStroker *k, const RsVertex *p, size_t n, const double *cum)
{
    const RasterStroke *st = k->s;
    size_t count = st->dash_n % 2 ? st->dash_n * 2 : st->dash_n, index = 0;
    double len = cum[n - 1], sum = 0, offset, acc, dashlength, position;

    for (size_t i = 0; i < count; i++) sum += st->dash[i % st->dash_n];
    if (sum == 0) {
        rs_dash_piece(k, p, n, cum, 0, len);
        return;
    }
    offset = st->dash_offset;
    if (offset < 0) offset = sum - fabs(offset);
    offset = fmod(offset, sum);
    if (offset < 0) offset += sum;
    acc = st->dash[0];
    while (acc < offset) acc += st->dash[++index % st->dash_n];
    dashlength = fmin(acc - offset, len);
    if (index % 2 == 0) rs_dash_piece(k, p, n, cum, 0, dashlength);
    position = dashlength;
    while (position < len) {
        index = (index + 1) % count;
        dashlength = fmin(st->dash[index % st->dash_n], len - position);
        if (index % 2 == 0) rs_dash_piece(k, p, n, cum, position, position + dashlength);
        position += dashlength;
    }
}

/* The dash from distance s to e along p (cumulative lengths `cum`): the point at s, every vertex strictly
   between, the point at e. A dash of zero length is a dot in the direction of the path there (SVG 2 §9.4
   "Path directionality": at a boundary, the following segment's). */
static void rs_dash_piece(RsStroker *k, const RsVertex *p, size_t n, const double *cum, double s, double e)
{
    size_t i = 0, first;
    RsVertex *piece;
    size_t pn = 0;
    double t, sx, sy, ex, ey;

    DCHECK(s <= e, "a dash ends before it starts");
    while (i + 2 < n && cum[i + 1] <= s) i++;
    t = (s - cum[i]) / (cum[i + 1] - cum[i]);
    sx = p[i].x + (p[i + 1].x - p[i].x) * t;
    sy = p[i].y + (p[i + 1].y - p[i].y) * t;
    if (e == s) {
        double dx, dy;

        rs_unit(p[i].x, p[i].y, p[i + 1].x, p[i + 1].y, &dx, &dy);
        rs_dot(k, sx, sy, dx, dy);
        return;
    }
    first = i + 1;
    piece = (RsVertex *)lexbor_malloc((n + 2) * sizeof *piece);
    CHECK(piece != NULL, "raster: OOM extracting a dash");
    piece[pn++] = (RsVertex){ sx, sy, false };
    for (i = first; i < n && cum[i] < e; i++) {
        /* interpolation can land the start point on the first vertex kept */
        if (p[i].x == piece[pn - 1].x && p[i].y == piece[pn - 1].y) continue;
        piece[pn++] = p[i];
    }
    i--;
    DCHECK(i + 1 < n, "a dash ends past its subpath");
    t = (e - cum[i]) / (cum[i + 1] - cum[i]);
    ex = p[i].x + (p[i + 1].x - p[i].x) * t;
    ey = p[i].y + (p[i + 1].y - p[i].y) * t;
    if (ex != piece[pn - 1].x || ey != piece[pn - 1].y) piece[pn++] = (RsVertex){ ex, ey, false };
    piece[pn - 1].join = false;
    if (pn == 1) {
        double dx, dy;

        rs_unit(p[i].x, p[i].y, p[i + 1].x, p[i + 1].y, &dx, &dy);
        rs_dot(k, sx, sy, dx, dy);
    } else {
        rs_open(k, piece, pn);
    }
    lexbor_free(piece);
}

/* Stroke the collected subpath and start an empty one. */
static void rs_flush(RsStroker *k, bool closed)
{
    size_t n = k->n;

    if (!k->open) return;
    k->open = false;
    k->n = 0;
    if (!k->segments) return;   /* a lone moveto has no segment to stroke */
    if (closed && n > 1) {
        DCHECK(k->v[n - 1].x == k->v[0].x && k->v[n - 1].y == k->v[0].y,
               "a closed subpath's last vertex is not its first; the CLOSE chord was not appended");
        n--;   /* the cyclic walk reaches vertex 0 again */
    }
    if (n == 1) {
        /* SVG 2 §9.4: a path of zero length points along the positive x-axis */
        rs_dot(k, k->v[0].x, k->v[0].y, 1, 0);
        return;
    }
    if (k->s->dash_n > 0) {
        /* a closed subpath is dashed along its closing chord too, which ends at the vertex dropped above */
        size_t m = closed ? n + 1 : n;
        double *cum = (double *)lexbor_malloc(m * sizeof *cum);

        CHECK(cum != NULL, "raster: OOM measuring a dashed subpath");
        cum[0] = 0;
        for (size_t i = 1; i < m; i++)
            cum[i] = cum[i - 1] + hypot(k->v[i].x - k->v[i - 1].x, k->v[i].y - k->v[i - 1].y);
        rs_dashes(k, k->v, m, cum);
        lexbor_free(cum);
        return;
    }
    if (closed) rs_closed(k, k->v, n);
    else rs_open(k, k->v, n);
}

static void rs_move(void *u, double x, double y)
{
    RsStroker *k = u;

    rs_flush(k, false);
    k->open = true;
    k->segments = false;
    k->sub_x = x;
    k->sub_y = y;
    rs_vertex_push(k, x, y, false);
}

static void rs_line(void *u, double x, double y, bool end)
{
    RsStroker *k = u;

    if (!k->open) {
        /* SVG 2 §9.3.4: after a closepath "the next subpath starts at the same initial point" */
        k->open = true;
        k->segments = false;
        rs_vertex_push(k, k->sub_x, k->sub_y, false);
    }
    k->segments = true;
    if (k->v[k->n - 1].x == x && k->v[k->n - 1].y == y) {
        k->v[k->n - 1].join |= end;
        return;
    }
    rs_vertex_push(k, x, y, end);
}

static void rs_close(void *u)
{
    RsStroker *k = u;

    DCHECK(k->open, "a CLOSE reached the stroker with no subpath open");
    rs_line(k, k->sub_x, k->sub_y, true);
    rs_flush(k, true);
}

/* The half width, in device pixels, up to which a butt end's corner is placed within the tolerance. */
#define RS_END_EXACT_PX 64.0

void raster_path_stroke(const RasterPath *p, const double m[6], const RasterStroke *s, double tolerance_px,
                        RasterEdges *out)
{
    static const RasterPathSink SINK = { rs_move, rs_line, rs_close };
    RsStroker k = { 0 };
    double a = m[0] * m[0] + m[1] * m[1], b = m[0] * m[2] + m[1] * m[3], c = m[2] * m[2] + m[3] * m[3];
    /* the largest singular value of the linear part: the most a user unit is stretched */
    double smax = sqrt((a + c) / 2 + sqrt((a - c) * (a - c) / 4 + b * b));

    DCHECK(isfinite(s->width) && s->width > 0, "a stroke of non-positive width reached the stroker; SVG 2 "
                                               "§13.5.7 strokes nothing then and the caller paints nothing");
    DCHECK(s->miter_limit >= 1, "a stroke-miterlimit under 1, which SVG 2 §13.5.5 makes invalid");
    DCHECK(isfinite(tolerance_px) && tolerance_px > 0, "a stroke tolerance that is not a positive number");
    for (size_t i = 0; i < s->dash_n; i++)
        DCHECK(isfinite(s->dash[i]) && s->dash[i] >= 0, "a negative dash length, which §13.5.6 makes invalid");
    for (int i = 0; i < 6; i++) DCHECK(isfinite(m[i]), "a stroke's user-to-device matrix is not finite");
    if (!(smax > 0) || m[0] * m[3] - m[1] * m[2] == 0) return;
    k.s = s;
    k.m = m;
    k.hw = s->width / 2;
    k.tol = tolerance_px / smax;
    k.out = out;
    /* A chord whose sagitta is e leaves its curve of curvature κ at an angle of √(2eκ), which moves a butt end's corner
       hw·√(2eκ) along the path. Where κ is at most 1 / hw, e = tol² / (2·hw) keeps that within the tolerance. The points
       a curve costs grow as √hw, so a half width over RS_END_EXACT_PX is flattened as if it were that, and its corner
       may stray by √(hw / RS_END_EXACT_PX) tolerances. */
    raster_path_walk(p, fmin(k.tol, k.tol * (k.tol / (2 * fmin(k.hw, RS_END_EXACT_PX / smax)))), &SINK, &k);
    rs_flush(&k, false);
    lexbor_free(k.v);
    lexbor_free(k.left.v);
    lexbor_free(k.right.v);
}
