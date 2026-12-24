/* The walk that paints a canvas's recorded operations — see canvas_flush.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/canvas/canvas_flush.h"
#include "core/canvas/canvas_path.h"
#include "core/canvas/canvas_gradient.h"
#include "core/canvas/canvas_op.h"
#include "core/canvas/canvas_pattern.h"
#include "core/canvas/canvas_raster.h"
#include "core/canvas/canvas_state.h"
#include "core/graphics/affine.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/raster_stroke.h"
#include "core/image/bitmap_image.h"
#include <lexbor/core/base.h>   /* lexbor_calloc: the allocator the engine gives its refusal edge */

/* What a step paints before it rests, in pixels. */
#define FLUSH_BAND_PIXELS 4096

/* How far a chord may lie from its curve: at the default tenth of a pixel, a rounded corner's pixels are up to 19 of 255
   from their coverage. */
#define FLUSH_TOLERANCE_PX 0.02

typedef enum { FLUSH_CLIP, FLUSH_SHAPE, FLUSH_SHADOW_ALPHA, FLUSH_BLUR_ROWS, FLUSH_BLUR_COLUMNS, FLUSH_SHADOW, FLUSH_MARK,
               FLUSH_LAYER, FLUSH_EFFECT, FLUSH_EFFECT_ROWS, FLUSH_EFFECT_COLUMNS, FLUSH_EFFECT_UNDER, FLUSH_COMPOSITE,
               FLUSH_NEXT } FlushStage;

struct CanvasFlush {
    const CanvasOp  *newest;       /* the recording's, borrowed from the canvas; the walk is over it alone */
    const CanvasOp **ops;          /* its operations, the oldest first */
    uint32_t         n, at;
    CanvasPixels     out;
    FlushStage       stage;
    int              line;         /* the next row (or column) of the stage */

    /* The clipping region of the current operation: `clip` is the coverage of the list ending at `clip_of`. */
    const CanvasOp  *clip_of;
    uint8_t         *clip, *building;
    const CanvasOp **clips;        /* the list being built, the oldest first */
    uint32_t         nclips, clip_at;

    RasterEdges      edges;        /* the current operation's shape */
    CanvasMark       mark;
    CanvasRegion     region;       /* the pixels it changes */
    CanvasRegion     shadow;       /* the pixels `alpha` holds, blurred through `other` */
    uint8_t         *alpha, *other;
    /* A filtered operation's image: the pixels of `shadow`, premultiplied, and the effect applied to it now, which a
       blur convolves through `other` and a drop shadow through both of them. */
    uint8_t         *layer;
    uint32_t         effect;
    float           *kernel;
    int              radius;
};

static void *flush_alloc(size_t n, size_t size)
{
    void *p = lexbor_calloc(n ? n : 1, size);

    CHECK(p != NULL, "a canvas's painting could not be allocated");
    return p;
}

static void flush_shape_end(CanvasFlush *f)
{
    raster_edges_free(&f->edges);
    raster_edges_init(&f->edges);
    lexbor_free(f->alpha);
    lexbor_free(f->other);
    lexbor_free(f->kernel);
    lexbor_free(f->layer);
    f->alpha = f->other = f->layer = NULL;
    f->kernel = NULL;
}

void canvas_flush_destroy(JSContext *ctx, void *flush)
{
    CanvasFlush *f = flush;

    (void)ctx;
    if (f == NULL) return;
    flush_shape_end(f);
    raster_edges_free(&f->edges);
    lexbor_free(f->ops);
    lexbor_free(f->clips);
    lexbor_free(f->clip);
    lexbor_free(f->building);
    lexbor_free(f->out.px);
    lexbor_free(f);
}

/* The list ending at `newest`, the oldest first, `newest`'s count of them. Owned. */
static const CanvasOp **flush_list(const CanvasOp *newest)
{
    const CanvasOp **v = flush_alloc(newest->count, sizeof *v), *o = newest;
    uint32_t i;

    for (i = newest->count; i-- > 0; o = canvas_op_of(o->prev)) {
        DCHECK(o != NULL, "a canvas's list of operations is shorter than its newest one counts");
        v[i] = o;
    }
    return v;
}

static CanvasFlush *flush_begin(const CanvasRecording *r)
{
    CanvasFlush *f = flush_alloc(1, sizeof *f);
    size_t n = (size_t)r->width * (size_t)r->height, i;

    raster_edges_init(&f->edges);
    f->newest = canvas_op_of(r->ops);
    f->out.width = r->width;
    f->out.height = r->height;
    f->out.px = flush_alloc(n, 4);
    if (r->base != NULL) memcpy(f->out.px, r->base, n * 4);
    for (i = 0; r->base == NULL && r->opaque && i < n; i++) f->out.px[i * 4 + 3] = 255;
    if (f->newest != NULL) {
        f->ops = flush_list(f->newest);
        f->n = f->newest->count;
    }
    return f;
}

/* ---- the current operation's shape, paint and region -------------------------------------------------------- */

static void flush_edges(const CanvasOp *o, RasterEdges *out)
{
    RasterPath p;

    raster_path_init(&p);
    p.v = o->path;   /* read only */
    p.n = o->path_n;
    if (o->kind == CANVAS_OP_STROKE) {
        const CanvasState *s = canvas_state_of(o->state);
        RasterStroke stroke = { s->line_width, (RasterLineCap)s->cap, (RasterLineJoin)s->join, fmax(s->miter_limit, 1),
                                s->dash, s->dash_n, s->dash_offset };

        raster_path_stroke(&p, o->m, &stroke, FLUSH_TOLERANCE_PX, out);
    } else {
        raster_path_flatten(&p, FLUSH_TOLERANCE_PX, out);
    }
}

/* The pixels of `within` the edges can touch; empty (x1 <= x0) for none. */
static CanvasRegion flush_bounds(const RasterEdges *e, CanvasRegion within)
{
    double x0 = INFINITY, y0 = INFINITY, x1 = -INFINITY, y1 = -INFINITY;
    CanvasRegion r = { 0, 0, 0, 0 };
    size_t i;

    for (i = 0; i < e->n; i++) {
        x0 = fmin(x0, fmin(e->v[i].x0, e->v[i].x1));
        x1 = fmax(x1, fmax(e->v[i].x0, e->v[i].x1));
        y0 = fmin(y0, fmin(e->v[i].y0, e->v[i].y1));
        y1 = fmax(y1, fmax(e->v[i].y0, e->v[i].y1));
    }
    x0 = fmax(floor(x0), within.x0);
    y0 = fmax(floor(y0), within.y0);
    x1 = fmin(ceil(x1), within.x1);
    y1 = fmin(ceil(y1), within.y1);
    if (!(x0 < x1) || !(y0 < y1)) return r;
    return (CanvasRegion){ (int)x0, (int)y0, (int)x1, (int)y1 };
}

/* The bitmap of an image paint, for the running step: core/image/bitmap_image.h's bytes stand no longer. */
static CanvasPixels flush_image(JSContext *ctx, JSValueConst pixels, int width, int height)
{
    size_t len = 0;
    const uint8_t *px = bitmap_image_pixel_bytes(ctx, pixels, &len);

    CHECK(px != NULL && len == (size_t)width * (size_t)height * 4, "a canvas paint's pixels are not its size");
    return (CanvasPixels){ .px = (uint8_t *)(uintptr_t)px, .width = width, .height = height };
}

/* The paint of an operation's shape. False where it paints nothing: a gradient of no stops, a matrix with no inverse. */
static bool flush_paint(JSContext *ctx, const CanvasOp *o, const CanvasState *s, CanvasPaint *p)
{
    CssColor c;

    memset(p, 0, sizeof *p);
    p->alpha = s->global_alpha;
    if (o->kind == CANVAS_OP_IMAGE) {
        p->kind = CANVAS_PAINT_IMAGE;
        p->image = flush_image(ctx, o->pixels, o->width, o->height);
        memcpy(p->src, o->src, sizeof p->src);
        p->extend = true;
        p->straight = o->straight;
        p->smooth = s->smoothing;
        return affine_invert(p->inverse, o->m);
    }
    if (canvas_gradient_value_is(o->paint)) {
        p->kind = CANVAS_PAINT_GRADIENT;
        p->gradient = canvas_gradient_paint(o->paint);
        return p->gradient != NULL && affine_invert(p->inverse, s->m);
    }
    if (JS_IsObject(o->paint)) {
        const CanvasPatternValue *v = canvas_pattern_value_of(o->paint);
        double m[6];

        CHECK(v != NULL, "a canvas operation's paint is neither a gradient's value nor a pattern's");
        p->kind = CANVAS_PAINT_IMAGE;
        p->image = flush_image(ctx, v->pixels, v->width, v->height);
        p->src[2] = v->width;
        p->src[3] = v->height;
        p->straight = v->straight;
        p->smooth = s->smoothing;
        p->repeat_x = v->repeat_x;
        p->repeat_y = v->repeat_y;
        affine_multiply(m, s->m, v->m);
        affine_multiply(m, m, v->image);
        return affine_invert(p->inverse, m);
    }
    c = o->kind == CANVAS_OP_STROKE ? s->stroke.color : s->fill.color;
    css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
    p->kind = CANVAS_PAINT_COLOR;
    p->color = composite_source_of_color(c.c[0], c.c[1], c.c[2], c.a * s->global_alpha);
    return true;
}

/* §4.12.5.1.19: "Shadows are only drawn if the opacity component of the alpha component of the color of shadowColor is
   nonzero and either the shadowBlur is nonzero, or the shadowOffsetX is nonzero, or the shadowOffsetY is nonzero." The
   shape is moved by the offsets, which "are not affected by the current transformation matrix", and its alpha convolved
   with a Gaussian of half shadowBlur's standard deviation over every pixel that reaches the bitmap. */
static bool flush_shadow_begin(CanvasFlush *f, const CanvasState *s)
{
    CanvasRegion within;
    size_t i, n;

    if (s->shadow_color.a <= 0 || (s->shadow_blur == 0 && s->shadow_x == 0 && s->shadow_y == 0)) return false;
    f->kernel = filter_effect_blur_kernel(s->shadow_blur / 2, true, &f->radius);
    within = (CanvasRegion){ -f->radius, -f->radius, f->out.width + f->radius, f->out.height + f->radius };
    for (i = 0; i < f->edges.n; i++) {
        f->edges.v[i].x0 += s->shadow_x;
        f->edges.v[i].x1 += s->shadow_x;
        f->edges.v[i].y0 += s->shadow_y;
        f->edges.v[i].y1 += s->shadow_y;
    }
    f->shadow = flush_bounds(&f->edges, within);
    if (f->shadow.x1 <= f->shadow.x0) f->shadow = (CanvasRegion){ 0, 0, 1, 1 };   /* a shape elsewhere: one clear pixel */
    f->shadow = (CanvasRegion){ f->shadow.x0 - f->radius, f->shadow.y0 - f->radius, f->shadow.x1 + f->radius,
                                f->shadow.y1 + f->radius };
    n = (size_t)(f->shadow.x1 - f->shadow.x0) * (size_t)(f->shadow.y1 - f->shadow.y0);
    f->alpha = flush_alloc(n, 1);
    f->other = flush_alloc(n, 1);
    return true;
}

/* The mark of the shadow's shape: the shape's, its paint moved with it. */
static CanvasMark flush_shadow_mark(const CanvasFlush *f, const CanvasState *s)
{
    const double back[6] = { 1, 0, 0, 1, -s->shadow_x, -s->shadow_y };
    CanvasMark m = f->mark;

    affine_multiply(m.paint.inverse, m.paint.inverse, back);
    return m;
}

/* The next rows of `r` a step takes, at least one, each pixel counted as `weight` of them. */
static CanvasRegion flush_band(CanvasFlush *f, CanvasRegion r, uint64_t weight)
{
    int width = r.x1 - r.x0, rows = (int)(FLUSH_BAND_PIXELS / ((uint64_t)(width > 0 ? width : 1) * weight));

    if (rows < 1) rows = 1;
    r.y0 = f->line;
    if (r.y1 - r.y0 > rows) r.y1 = r.y0 + rows;
    f->line = r.y1;
    return r;
}

/* ---- §4.12.5.1.20 "Filters" ---- */

/* The effect at `i` of a filtered operation: the filter's own in order and then the drawing's shadow, which step 4 of
   §4.12.5.1.22 "Drawing model" has the filtered image cast. False past the last one.
   Named residual. Not covered: an operator other than source-over composites the shadow and the image as one here and one
   after the other in the standard. Next diff builds: the shadow composited from the filtered layer's alpha. Absence shows
   as: a filtered shape with a shadow under `xor` keeping the shadow where the two overlap. */
static bool flush_effect_at(const CanvasState *s, uint32_t i, FilterEffect *out)
{
    if (i < s->effects_n) {
        *out = s->effects[i];
        return true;
    }
    if (i > s->effects_n || s->shadow_color.a <= 0 || (s->shadow_blur == 0 && s->shadow_x == 0 && s->shadow_y == 0))
        return false;
    memset(out, 0, sizeof *out);
    out->kind = FILTER_EFFECT_SHADOW;
    out->sigma = s->shadow_blur / 2;
    out->dx = s->shadow_x;
    out->dy = s->shadow_y;
    out->color = s->shadow_color;
    return true;
}

/* The box of an operation's path in device pixels, a stroke's grown by half its width, and `*length` the length of the lines
   between its points. An empty one answers false. */
static bool flush_path_box(const CanvasOp *o, const CanvasState *s, double box[4], double *length)
{
    static const double IDENTITY[6] = { 1, 0, 0, 1, 0, 0 };
    const double *m = o->kind == CANVAS_OP_STROKE ? o->m : IDENTITY;   /* any other path is in device pixels */
    /* A length of the path's own space is at most its product with the matrix's norm in pixels. */
    double norm = hypot(hypot(m[0], m[1]), hypot(m[2], m[3])), x = 0, y = 0, px, py, grow, reach;
    uint32_t i, k, n;
    bool first = true;

    box[0] = box[1] = INFINITY;
    box[2] = box[3] = -INFINITY;
    *length = 0;
    for (i = 0; i < o->path_n; i += n) {
        const double *v = &o->path[i + 1];
        CanvasPathOp op = (CanvasPathOp)(int)o->path[i];

        n = (uint32_t)canvas_path_op_width(op);
        reach = op == CANVAS_PATH_OP_ARC ? fmax(fabs(v[2]), fabs(v[3])) * norm : 0;
        *length += 6 * reach;
        for (k = 0; k + 1 < (op == CANVAS_PATH_OP_ARC ? 3 : n); k += 2) {
            px = x;
            py = y;
            affine_map(m, v[k], v[k + 1], &x, &y);
            if (!first) *length += hypot(x - px, y - py);
            first = false;
            box[0] = fmin(box[0], x - reach);
            box[1] = fmin(box[1], y - reach);
            box[2] = fmax(box[2], x + reach);
            box[3] = fmax(box[3], y + reach);
        }
    }
    grow = o->kind == CANVAS_OP_STROKE ? s->line_width / 2 * norm : 0;
    box[0] -= grow;
    box[1] -= grow;
    box[2] += grow;
    box[3] += grow;
    return box[0] <= box[2] && box[1] <= box[3];
}

/* The pixels of `box` grown by `out` that lie in the bitmap grown by it. */
static double flush_box_pixels(const double box[4], double out, int width, int height)
{
    double w = fmin(box[2] + out, width + out) - fmax(box[0] - out, -out);
    double h = fmin(box[3] + out, height + out) - fmax(box[1] - out, -out);

    return fmax(w, 0) * fmax(h, 0);
}

uint64_t canvas_flush_price(const CanvasOp *o, int width, int height)
{
    const CanvasState *s;
    double box[4], length, out = 0, blur = 0, sum = 0, px;
    FilterEffect e;
    uint32_t i;

    if (o->kind == CANVAS_OP_PUT) return (uint64_t)o->width * (uint64_t)o->height / 8 + 1;
    s = canvas_state_of(o->state);
    if (!flush_path_box(o, s, box, &length)) return 1;
    if (o->kind != CANVAS_OP_CLEAR) {
        for (i = 0; flush_effect_at(s, i, &e); i++) {
            out += ceil(3 * e.sigma) + 1 + fmax(fabs(e.dx), fabs(e.dy));
            blur += 2 * ceil(3 * e.sigma) + 2;
        }
        if (composite_operator_is_unbounded((CompositeOperator)s->op)) {
            box[0] = box[1] = 0;
            box[2] = width;
            box[3] = height;
        }
    }
    px = flush_box_pixels(box, 0, width, height) + flush_box_pixels(box, out, width, height) * blur + o->path_n + length / 8;
    for (i = 0; i < s->dash_n; i++) sum += s->dash[i];
    if (o->kind == CANVAS_OP_STROKE && sum > 0) px += length / sum * s->dash_n;
    if (!JS_IsNull(s->clip)) px += canvas_op_of(s->clip)->path_n;
    return (uint64_t)fmin(px, 1e15) + 1;
}

/* The operation's image is painted in a layer of its own that holds every pixel the effects can carry into the bitmap: the
   shape's, and as many around it as they reach together. */
static void flush_filter_begin(CanvasFlush *f, const CanvasState *s)
{
    const double inf = 1 << 20;
    double reach = 0;
    FilterEffect e;
    CanvasRegion r;
    uint32_t i;
    size_t k;
    int out;

    for (i = 0; flush_effect_at(s, i, &e); i++) reach += ceil(3 * e.sigma) + 1 + fmax(fabs(e.dx), fabs(e.dy));
    out = (int)ceil(fmin(reach, inf));
    r = flush_bounds(&f->edges, (CanvasRegion){ -out, -out, f->out.width + out, f->out.height + out });
    if (r.x1 <= r.x0) r = (CanvasRegion){ 0, 0, 1, 1 };   /* a shape elsewhere: a clear layer */
    f->shadow.x0 = r.x0 - out > -out ? r.x0 - out : -out;
    f->shadow.y0 = r.y0 - out > -out ? r.y0 - out : -out;
    f->shadow.x1 = r.x1 + out < f->out.width + out ? r.x1 + out : f->out.width + out;
    f->shadow.y1 = r.y1 + out < f->out.height + out ? r.y1 + out : f->out.height + out;
    f->layer = flush_alloc((size_t)(f->shadow.x1 - f->shadow.x0) * (size_t)(f->shadow.y1 - f->shadow.y0), 4);
    for (k = 0; k < f->edges.n; k++) {
        f->edges.v[k].x0 -= f->shadow.x0;
        f->edges.v[k].x1 -= f->shadow.x0;
        f->edges.v[k].y0 -= f->shadow.y0;
        f->edges.v[k].y1 -= f->shadow.y0;
    }
    if (!composite_operator_is_unbounded(f->mark.op)) {
        f->region.x0 = f->shadow.x0 > 0 ? f->shadow.x0 : 0;
        f->region.y0 = f->shadow.y0 > 0 ? f->shadow.y0 : 0;
        f->region.x1 = f->shadow.x1 < f->out.width ? f->shadow.x1 : f->out.width;
        f->region.y1 = f->shadow.y1 < f->out.height ? f->shadow.y1 : f->out.height;
    }
    f->effect = 0;
    f->stage = FLUSH_LAYER;
}

/* One step of a filtered operation's stages. */
static void flush_filter_run(CanvasFlush *f, const CanvasState *s)
{
    int w = f->shadow.x1 - f->shadow.x0, h = f->shadow.y1 - f->shadow.y0, x, y, sx, sy;
    CanvasRegion whole = { 0, 0, w, h }, r;
    size_t row = (size_t)w * 4;
    CanvasPixels layer = { f->layer, w, h };
    CompositeSource paint;
    FilterEffect e;

    switch (f->stage) {
    case FLUSH_LAYER: {
        const double back[6] = { 1, 0, 0, 1, f->shadow.x0, f->shadow.y0 };
        CanvasMark m = f->mark;

        affine_multiply(m.paint.inverse, m.paint.inverse, back);
        m.clip = NULL;
        m.op = COMPOSITE_SOURCE_OVER;
        canvas_raster_mark(&layer, &m, flush_band(f, whole, 1));
        if (f->line < h) return;
        break;
    }
    case FLUSH_EFFECT:
        if (!flush_effect_at(s, f->effect, &e)) {
            f->line = f->region.y0;
            f->stage = f->region.x1 > f->region.x0 ? FLUSH_COMPOSITE : FLUSH_NEXT;
            return;
        }
        r = flush_band(f, whole, 1);
        if (e.kind == FILTER_EFFECT_MATRIX) {
            filter_effect_matrix_row(&e, f->layer + (size_t)r.y0 * row, (size_t)w * (size_t)(r.y1 - r.y0));
            if (f->line < h) return;
            f->effect++;
            break;
        }
        if (f->other == NULL) f->other = flush_alloc((size_t)h, row);
        if (e.kind == FILTER_EFFECT_SHADOW) {
            CssColor c = e.color;

            /* The alpha of the image in the shadow's colour, moved by whole pixels. */
            if (f->alpha == NULL) f->alpha = flush_alloc((size_t)h, row);
            css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
            for (y = r.y0; y < r.y1; y++) {
                for (x = 0; x < w; x++) {
                    uint8_t *q = f->alpha + (size_t)y * row + (size_t)x * 4;

                    sx = x - (int)lrint(e.dx);
                    sy = y - (int)lrint(e.dy);
                    memset(q, 0, 4);
                    if (sx < 0 || sy < 0 || sx >= w || sy >= h) continue;
                    paint = composite_source_of_color(c.c[0], c.c[1], c.c[2],
                                                      c.a * f->layer[(size_t)sy * row + (size_t)sx * 4 + 3] / 255.0);
                    memcpy(q, paint.b, 4);
                }
            }
            if (f->line < h) return;
        }
        lexbor_free(f->kernel);
        f->kernel = filter_effect_blur_kernel(e.sigma, true, &f->radius);
        f->line = 0;
        f->stage = f->radius > 0 ? FLUSH_EFFECT_ROWS : e.kind == FILTER_EFFECT_SHADOW ? FLUSH_EFFECT_UNDER : FLUSH_EFFECT;
        if (f->stage == FLUSH_EFFECT) f->effect++;
        return;
    case FLUSH_EFFECT_ROWS:
    case FLUSH_EFFECT_COLUMNS: {
        bool down = f->stage == FLUSH_EFFECT_COLUMNS, shadow;
        uint8_t *image;

        flush_effect_at(s, f->effect, &e);
        shadow = e.kind == FILTER_EFFECT_SHADOW;
        image = shadow ? f->alpha : f->layer;
        filter_effect_blur_line(down ? image : f->other, down ? f->other : image, w, h, 4, f->kernel, f->radius, down,
                                f->line++);
        if (f->line < (down ? w : h)) return;
        f->line = 0;
        f->stage = !down ? FLUSH_EFFECT_COLUMNS : shadow ? FLUSH_EFFECT_UNDER : FLUSH_EFFECT;
        if (f->stage == FLUSH_EFFECT) f->effect++;
        return;
    }
    case FLUSH_EFFECT_UNDER:   /* the image over its shadow */
        r = flush_band(f, whole, 1);
        for (y = r.y0; y < r.y1; y++) {
            for (x = 0; x < w; x++) {
                size_t at = (size_t)y * row + (size_t)x * 4;

                paint = composite_source_of_bytes(f->layer + at);
                memcpy(f->layer + at, f->alpha + at, 4);
                composite_pixel(COMPOSITE_SOURCE_OVER, f->layer + at, &paint, 255);
            }
        }
        if (f->line < h) return;
        f->effect++;
        break;
    default:
        DFAIL("a filtered operation is at a stage that is not one of its own");
        return;
    }
    f->line = 0;
    f->stage = FLUSH_EFFECT;
}

static void flush_shape(JSContext *ctx, CanvasFlush *f)
{
    const CanvasOp *o = f->ops[f->at];
    CanvasRegion whole = { 0, 0, f->out.width, f->out.height };

    f->stage = FLUSH_NEXT;
    f->line = 0;
    if (o->kind == CANVAS_OP_PUT) {
        f->region = (CanvasRegion){ o->x, o->y, o->x + o->width, o->y + o->height };
        f->line = f->region.y0;
        f->stage = FLUSH_MARK;
        return;
    }
    flush_edges(o, &f->edges);
    f->region = flush_bounds(&f->edges, whole);
    if (o->kind != CANVAS_OP_CLEAR) {
        const CanvasState *s = canvas_state_of(o->state);

        f->mark = (CanvasMark){ &f->edges, (RasterFillRule)o->rule, f->clip, { 0 }, (CompositeOperator)s->op };
        if (!flush_paint(ctx, o, s, &f->mark.paint)) return;
        if (composite_operator_is_unbounded(f->mark.op)) f->region = whole;
        if (s->effects_n) {
            flush_filter_begin(f, s);
            return;
        }
        if (flush_shadow_begin(f, s)) {
            f->stage = FLUSH_SHADOW_ALPHA;
            f->line = f->shadow.y0;
            return;
        }
    }
    if (f->region.x1 <= f->region.x0) return;
    f->line = f->region.y0;
    f->stage = FLUSH_MARK;
}

/* ---- the stages --------------------------------------------------------------------------------------------- */

/* The current operation's clipping region: held from the operation before it, built a band of a CLIP at a time. */
static void flush_clip(CanvasFlush *f)
{
    const CanvasOp *o = f->ops[f->at], *want;
    CanvasRegion whole = { 0, 0, f->out.width, f->out.height };
    size_t n = (size_t)f->out.width * (size_t)f->out.height;

    want = o->kind == CANVAS_OP_PUT ? f->clip_of : canvas_op_of(canvas_state_of(o->state)->clip);
    if (want == f->clip_of) {
        f->stage = FLUSH_SHAPE;
        return;
    }
    if (want == NULL) {
        lexbor_free(f->clip);
        f->clip = NULL;
        f->clip_of = NULL;
        f->stage = FLUSH_SHAPE;
        return;
    }
    if (f->clips == NULL) {
        f->clips = flush_list(want);
        f->nclips = want->count;
        f->clip_at = 0;
        /* A list that goes on from the one held starts from its region. */
        if (f->clip_of != NULL && f->clip_of->count < want->count && f->clips[f->clip_of->count - 1] == f->clip_of) {
            f->clip_at = f->clip_of->count;
        } else {
            lexbor_free(f->clip);
            f->clip = NULL;
        }
        f->building = NULL;
    }
    if (f->building == NULL) {
        f->building = flush_alloc(n, 1);
        flush_edges(f->clips[f->clip_at], &f->edges);
        f->line = 0;
    }
    canvas_raster_clip(f->building, f->out.width, f->clip, &f->edges, (RasterFillRule)f->clips[f->clip_at]->rule,
                       flush_band(f, whole, 1));
    if (f->line < f->out.height) return;
    lexbor_free(f->clip);
    f->clip = f->building;
    f->building = NULL;
    flush_shape_end(f);
    if (++f->clip_at < f->nclips) return;
    f->clip_of = want;
    lexbor_free(f->clips);
    f->clips = NULL;
    f->stage = FLUSH_SHAPE;
}

/* putImageData's rows: the straight bytes at their place, premultiplied, or on an opaque bitmap their colours as they are,
   since §4.12.5.1.2 "The canvas settings" has it "effectively ignore every fourth byte in its input".
   Named residual. Not covered: Chrome 159 keeps those fourth bytes, which getImageData answers until something else is
   painted there. Next diff builds: an opaque bitmap's bytes held straight, each painter reading them as opaque. Absence
   shows as: `getImageData` on an `{alpha: false}` context answering 255 for an alpha of 0 that was put. */
static void flush_put(JSContext *ctx, CanvasFlush *f, const CanvasOp *o, CanvasRegion r, bool opaque)
{
    size_t len = 0;
    const uint8_t *src = JS_GetArrayBuffer(ctx, &len, o->pixels);
    int x, y;

    CHECK(src != NULL && len == (size_t)o->width * (size_t)o->height * 4, "putImageData's pixels are not its size");
    for (y = r.y0; y < r.y1; y++) {
        for (x = r.x0; x < r.x1; x++) {
            uint8_t *q = f->out.px + ((size_t)y * (size_t)f->out.width + (size_t)x) * 4;
            const uint8_t *p = src + ((size_t)(y - o->y) * (size_t)o->width + (size_t)(x - o->x)) * 4;

            if (opaque) memcpy(q, p, 4);   /* the caller makes the fourth 255 */
            else composite_premultiply(q, p);
        }
    }
}

static void flush_run(JSContext *ctx, CanvasFlush *f, bool opaque)
{
    const CanvasOp *o = f->ops[f->at];
    const CanvasState *s = o->kind == CANVAS_OP_PUT ? NULL : canvas_state_of(o->state);
    int sw = f->shadow.x1 - f->shadow.x0, sh = f->shadow.y1 - f->shadow.y0;
    CanvasRegion r;
    size_t i, at, n;

    if (f->stage != FLUSH_CLIP && f->stage != FLUSH_SHAPE && f->stage != FLUSH_NEXT && s != NULL &&
        o->kind != CANVAS_OP_CLEAR && f->mark.paint.kind == CANVAS_PAINT_IMAGE)
        f->mark.paint.image = flush_image(ctx, o->kind == CANVAS_OP_IMAGE ? o->pixels
                                                                          : canvas_pattern_value_of(o->paint)->pixels,
                                          f->mark.paint.image.width, f->mark.paint.image.height);
    switch (f->stage) {
    case FLUSH_CLIP:
        flush_clip(f);
        return;
    case FLUSH_SHAPE:
        flush_shape(ctx, f);
        return;
    case FLUSH_SHADOW_ALPHA: {
        CanvasMark m = flush_shadow_mark(f, s);

        r = flush_band(f, f->shadow, 1);
        canvas_raster_alpha(f->alpha + (size_t)(r.y0 - f->shadow.y0) * (size_t)sw, &m, r);
        if (f->line < f->shadow.y1) return;
        f->line = 0;
        f->stage = f->radius > 0 ? FLUSH_BLUR_ROWS : FLUSH_SHADOW;
        if (f->radius == 0) f->line = 0;
        break;
    }
    case FLUSH_BLUR_ROWS:
        filter_effect_blur_line(f->other, f->alpha, sw, sh, 1, f->kernel, f->radius, false, f->line++);
        if (f->line < sh) return;
        f->line = 0;
        f->stage = FLUSH_BLUR_COLUMNS;
        return;
    case FLUSH_BLUR_COLUMNS:
        filter_effect_blur_line(f->alpha, f->other, sw, sh, 1, f->kernel, f->radius, true, f->line++);
        if (f->line < sw) return;
        f->line = 0;
        f->stage = FLUSH_SHADOW;
        return;
    case FLUSH_SHADOW: {
        CanvasRegion to = { 0, 0, f->out.width, f->out.height };

        if (!composite_operator_is_unbounded(f->mark.op)) {
            to.x0 = f->shadow.x0 > 0 ? f->shadow.x0 : 0;
            to.y0 = f->shadow.y0 > 0 ? f->shadow.y0 : 0;
            to.x1 = f->shadow.x1 < to.x1 ? f->shadow.x1 : to.x1;
            to.y1 = f->shadow.y1 < to.y1 ? f->shadow.y1 : to.y1;
        }
        if (f->line < to.y0) f->line = to.y0;
        if (to.x0 < to.x1 && to.y0 < to.y1) {
            CssColor c = s->shadow_color;

            css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
            canvas_raster_shadow(&f->out, f->alpha, f->shadow, &c, f->clip, f->mark.op, flush_band(f, to, 1));
            if (f->line < to.y1) return;
        }
        /* The shape itself, over its shadow: its edges back where they were. */
        for (i = 0; i < f->edges.n; i++) {
            f->edges.v[i].x0 -= s->shadow_x;
            f->edges.v[i].x1 -= s->shadow_x;
            f->edges.v[i].y0 -= s->shadow_y;
            f->edges.v[i].y1 -= s->shadow_y;
        }
        f->line = f->region.y0;
        f->stage = f->region.x1 > f->region.x0 ? FLUSH_MARK : FLUSH_NEXT;
        return;
    }
    case FLUSH_LAYER:
    case FLUSH_EFFECT:
    case FLUSH_EFFECT_ROWS:
    case FLUSH_EFFECT_COLUMNS:
    case FLUSH_EFFECT_UNDER:
        flush_filter_run(f, s);
        return;
    case FLUSH_COMPOSITE:
    case FLUSH_MARK:
        r = flush_band(f, f->region, 1);
        if (f->stage == FLUSH_COMPOSITE) canvas_raster_layer(&f->out, f->layer, f->shadow, f->clip, f->mark.op, r);
        else if (o->kind == CANVAS_OP_PUT) flush_put(ctx, f, o, r, opaque);
        else if (o->kind == CANVAS_OP_CLEAR) canvas_raster_clear(&f->out, &f->edges, f->clip, r);
        else canvas_raster_mark(&f->out, &f->mark, r);
        /* §4.12.5.1.2 "The canvas settings": a context whose alpha is false keeps every pixel's at 1.0. */
        for (i = (size_t)r.y0; opaque && i < (size_t)r.y1; i++)
            for (at = (size_t)r.x0, n = (size_t)r.x1; at < n; at++)
                f->out.px[(i * (size_t)f->out.width + at) * 4 + 3] = 255;
        if (f->line < f->region.y1) return;
        f->stage = FLUSH_NEXT;
        return;
    case FLUSH_NEXT:
        flush_shape_end(f);
        f->at++;
        f->stage = FLUSH_CLIP;
        return;
    }
}

bool canvas_flush_step(JSContext *ctx, const CanvasRecording *r, CanvasFlush **cache, uint8_t **px)
{
    CanvasFlush *f = *cache;

    DCHECK(r->width > 0 && r->height > 0, "a bitmap with no pixels was painted");
    if (f == NULL) f = *cache = flush_begin(r);
    DCHECK(f->newest == canvas_op_of(r->ops) && f->out.width == r->width && f->out.height == r->height,
           "a canvas's walk went on over another recording; what records on a canvas drops its reader's walk");
    if (f->at < f->n) {
        flush_run(ctx, f, r->opaque);
        return false;
    }
    *px = f->out.px;
    f->out.px = NULL;
    canvas_flush_destroy(ctx, f);
    *cache = NULL;
    return true;
}
