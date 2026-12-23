/* One decorating box's line over one stretch of text (text_decoration.h). */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/font_metrics.h"
#include "core/graphics/raster_path.h"
#include "core/paint/text_decoration.h"

typedef enum { TD_SOLID = 1, TD_DOUBLE, TD_DOTTED, TD_DASHED, TD_WAVY } TdStyle;

typedef struct { double l, r; } TdPiece;

/* What one line is drawn from. `y` and `second` are the tops of the line and of a double one's other line, in client pixels
   before they are rounded to one. */
typedef struct {
    DisplayList *out;
    TdStyle style;
    double thickness, y, second;
    double x0, x1;
    CssEnvSet env;
    CssColor color;
    const CssShadow *shadow;
    TdPiece *piece;     /* the parts of [x0, x1) no ink cuts, from the left; owned */
    size_t pieces;
} TdPen;

static TdStyle td_style(lxb_dom_element_t *box)
{
    static const char *const NAME[] = { "solid", "double", "dotted", "dashed", "wavy" };
    char *v = css_computed_value(box, "text-decoration-style");
    TdStyle s = TD_SOLID;

    DCHECK(v != NULL, "text-decoration-style came back as no value; css-text-decor-4 §2.2 gives it an initial one");
    for (int i = 0; i < 5; i++)
        if (strcmp(v, NAME[i]) == 0) s = (TdStyle)(TD_SOLID + i);
    free(v);
    return s;
}

/* css-text-decor-4 §2.4: a percentage is of 1em. A length is rounded and at least a pixel; `auto` is a tenth of the font. */
static double td_thickness(lxb_dom_element_t *box, double em)
{
    CssLength t = css_computed_length(box, "text-decoration-thickness");
    double off, th;

    if (t.kind != CSS_LENGTH_KEYWORD) {
        double px = t.kind == CSS_LENGTH_ABSOLUTE ? t.px.px : css_length_resolve_pct(t, css_font_size_px(box)).px;

        return fmax(1.0, floor(px + 0.5));
    }
    if (t.keyword == CSS_KEYWORD_FROM_FONT && font_metrics_underline_em(css_first_available_font(box), &off, &th))
        return fmax(1.0, th * em);
    return fmax(1.0, em / 10.0);
}

/* How far below the baseline an underline starts: css-text-decor-4 §2.8's length, or the gap Blink's
   ComputeUnderlineOffsetAuto leaves, half the thickness rounded up. */
static double td_underline_offset(lxb_dom_element_t *box, double thickness)
{
    CssLength o = css_computed_length(box, "text-underline-offset");

    if (o.kind == CSS_LENGTH_KEYWORD) return fmax(1.0, ceil(thickness / 2.0));
    return floor((o.kind == CSS_LENGTH_ABSOLUTE ? o.px.px : css_length_resolve_pct(o, css_font_size_px(box)).px) + 0.5);
}

static double td_round(double v) { return floor(v + 0.5); }

/* The extent along x of glyph `g`'s outline between the rows `top` and `bottom`; false where it has no ink there. */
static bool td_ink_between(const TextDecorationSpan *s, const LineBoxGlyph *g, double top, double bottom, TdPiece *out)
{
    RasterPath p;
    RasterEdges e;
    double b[4];
    bool any = false;

    raster_path_init(&p);
    raster_edges_init(&e);
    font_metrics_glyph_outline(g->face, g->glyph, g->font_size.px, s->origin_x.px + g->origin_x.px,
                               s->origin_y.px + g->baseline_y.px, g->synthetic_bold, &p);
    if (raster_path_control_bounds(&p, b) && b[1] < bottom && b[3] > top) raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    for (size_t i = 0; i < e.n; i++) {
        const RasterEdge *d = &e.v[i];
        double y0 = fmin(d->y0, d->y1), y1 = fmax(d->y0, d->y1);

        if (y0 >= bottom || y1 <= top) continue;
        for (int k = 0; k < 2; k++) {
            double y = k ? fmin(y1, bottom) : fmax(y0, top);
            double x = y1 == y0 ? (k ? d->x1 : d->x0) : d->x0 + (d->x1 - d->x0) * (y - d->y0) / (d->y1 - d->y0);

            out->l = any ? fmin(out->l, x) : x;
            out->r = any ? fmax(out->r, x) : x;
            any = true;
        }
    }
    raster_edges_free(&e);
    raster_path_free(&p);
    return any;
}

static int td_by_left(const void *a, const void *b)
{
    double l = ((const TdPiece *)a)->l, r = ((const TdPiece *)b)->l;

    return (l > r) - (l < r);
}

/* css-text-decor-4 §2.10.4 "Skipping Over Glyph Ink"'s `auto` and `all`: the parts of the line left when each glyph's ink in
   the rows it covers is cut out, with a gap as wide as the line is thick and 13 pixels at most on either side. `auto` leaves
   the line whole under a character of a script that is written in squares. A gap ends on a whole pixel, as Blink's clip does.
   Named residual. Not covered: a device pixel ratio other than 1, where Chrome's gap ends on a device pixel. Next diff builds:
   the clip in the display list. Absence shows as: a gap half a pixel off beside a letter at a ratio of 2. */
static void td_cut(TdPen *p, lxb_dom_element_t *box, const TextDecorationSpan *s, double top, double bottom)
{
    CssKeyword skip = css_computed_keyword(box, "text-decoration-skip-ink");
    const double reach = fmin(p->thickness, 13.0);
    TdPiece *gap = malloc((s->n + 1) * sizeof *gap);
    size_t gaps = 0;
    double at = p->x0;

    p->piece = malloc((s->n + 1) * sizeof *p->piece);
    p->pieces = 0;
    CHECK(gap != NULL && p->piece != NULL, "out of memory cutting a line at the ink it crosses");
    for (size_t i = 0; i < s->n && skip != CSS_KEYWORD_NONE; i++)
        if ((s->g[i].line_skips_ink || skip == CSS_KEYWORD_ALL) && td_ink_between(s, &s->g[i], top, bottom, &gap[gaps])) {
            gap[gaps].l = ceil(gap[gaps].l - reach - 0.5);
            gap[gaps].r = ceil(gap[gaps].r + reach - 0.5);
            gaps++;
        }
    qsort(gap, gaps, sizeof *gap, td_by_left);
    for (size_t i = 0; i <= gaps; i++) {
        double to = i < gaps ? fmin(gap[i].l, p->x1) : p->x1;

        if (to > at) p->piece[p->pieces++] = (TdPiece){ at, to };
        if (i < gaps) at = fmax(at, gap[i].r);
    }
    free(gap);
}

/* Lays `path`, whose ink lies in `rect` and is cut by it, in the line's colour or as its shadow; frees the path. */
static void td_lay(const TdPen *p, RasterPath *path, const double rect[4], uint8_t stroke)
{
    DisplayPath dp;
    DisplayMark m;
    double dx = p->shadow ? p->shadow->x : 0.0, dy = p->shadow ? p->shadow->y : 0.0;

    if (path->n > 0 && rect[2] > 0.0 && rect[3] > 0.0) {
        memset(&dp, 0, sizeof dp);
        memset(&m, 0, sizeof m);   /* a published frame writes its marks by value, padding included */
        dp.v = path->v;
        CHECK(path->n <= UINT32_MAX, "a decoration line's path is past what a display path counts");
        dp.ops = (uint32_t)path->n;
        dp.m[0] = dp.m[3] = 1.0;
        dp.m[4] = dx;
        dp.m[5] = dy;
        dp.stroke = stroke;
        dp.width = stroke ? p->thickness : 0.0;
        dp.miter_limit = 4.0;
        m.kind = DISPLAY_MARK_PATH;
        m.rect[0] = (DisplayPx){ rect[0] + dx, p->env };
        m.rect[1] = (DisplayPx){ rect[1] + dy, p->env };
        m.rect[2] = (DisplayPx){ rect[2], p->env };
        m.rect[3] = (DisplayPx){ rect[3], p->env };
        m.color = p->shadow ? p->shadow->color : p->color;
        m.blur = (DisplayPx){ p->shadow ? p->shadow->blur : 0.0, p->env };
        m.path = display_list_add_path(p->out, &dp);
        display_list_append(p->out, &m);
    }
    raster_path_free(path);
}

/* The parts of rectangle `l` to `r` the ink leaves, onto `path`. */
static void td_rect(const TdPen *p, RasterPath *path, double l, double r, double top, double height)
{
    for (size_t i = 0; i < p->pieces; i++) {
        double a = fmax(l, p->piece[i].l), b = fmin(r, p->piece[i].r);

        if (b > a) raster_path_rect(path, a, top, b - a, height);
    }
}

/* Blink's SelectBestDashGap: the gap nearest `gap` that ends a line `length` long on a whole dash. */
static double td_gap(double length, double dash, double gap)
{
    double few = floor((length + gap) / (dash + gap)), many = few + 1.0;
    double wide = few > 1.0 ? (length - few * dash) / (few - 1.0) : INFINITY, narrow = (length - many * dash) / (many - 1.0);

    if (few < 1.0) return gap;
    return narrow <= 0.0 || fabs(wide - gap) < fabs(narrow - gap) ? wide : narrow;
}

/* A line of dashes or dots, stroked along its middle row: a dash two widths long, or three where a width is under 3, and a gap
   of one or two; a dot a width across, round where the width is over 3 and else square and never spread to fit. The line
   runs from one whole pixel to another. */
static void td_broken(const TdPen *p)
{
    const double whole = td_round(p->thickness), from = floor(p->x0), to = floor(p->x1), length = to - from;
    const double mid = td_round(p->y) + floor(floor(p->thickness) / 2.0) + (fmod(whole, 2.0) != 0.0 ? 0.5 : 0.0);
    const bool dotted = p->style == TD_DOTTED, round = dotted && whole > 3.0;
    const double dash = dotted ? whole : whole < 3.0 ? 3.0 * whole : 2.0 * whole;
    const double wanted = dotted || whole >= 3.0 ? whole : 2.0 * whole;
    const double step = dash + (dotted && !round ? wanted : td_gap(length, dash, wanted));
    /* Skia covers a row in quarters. */
    const double top = ceil((mid - p->thickness / 2.0) * 4.0 - 0.5) / 4.0, bottom = 2.0 * mid - top;
    const double r = p->thickness / 2.0;
    RasterPath path;

    if (!round) {
        raster_path_init(&path);
        for (double x = from; x < to; x += step) td_rect(p, &path, x, fmin(x + dash, to), top, bottom - top);
        td_lay(p, &path, (double[4]){ from - 1.0, top - 1.0, length + 2.0, bottom - top + 2.0 }, 0);
        return;
    }
    for (size_t i = 0; i < p->pieces; i++) {
        const TdPiece *c = &p->piece[i];

        raster_path_init(&path);
        for (double x = from + whole / 2.0; x - r < c->r && x - whole / 2.0 < to; x += step) {
            const double k = r * 0.5522847498307936;

            if (x + r <= c->l) continue;
            raster_path_move_to(&path, x + r, mid);
            raster_path_bezier_curve_to(&path, x + r, mid + k, x + k, mid + r, x, mid + r);
            raster_path_bezier_curve_to(&path, x - k, mid + r, x - r, mid + k, x - r, mid);
            raster_path_bezier_curve_to(&path, x - r, mid - k, x - k, mid - r, x, mid - r);
            raster_path_bezier_curve_to(&path, x + k, mid - r, x + r, mid - k, x + r, mid);
            raster_path_close_path(&path);
        }
        td_lay(p, &path, (double[4]){ c->l, mid - r - 1.0, c->r - c->l, 2.0 * r + 2.0 }, 0);
    }
}

/* The half wave's control distance and the wave's length. */
static double td_wave_height(const TdPen *p) { return 0.5 + td_round(3.0 * p->thickness + 0.5); }
static double td_wave_length(const TdPen *p) { return 1.0 + 2.0 * td_round(2.0 * p->thickness + 0.5); }

/* A cubic per wave, down and then up, that starts on the line's middle. Named residual. Not covered: Chrome draws the wave as a
   tile on whole pixels, which moves one on a fractional baseline by under half a pixel. Next diff builds: that tile. Absence
   shows as: a wavy line at another grey level than Chrome's under text at a fractional place. */
static void td_wave(const TdPen *p, double mid)
{
    const double w = td_wave_length(p), h = td_wave_height(p), reach = h * 0.2886751345948129 + p->thickness;

    for (size_t i = 0; i < p->pieces; i++) {
        const TdPiece *c = &p->piece[i];
        double x = p->x0 + floor((c->l - p->x0) / w - 1.0) * w;
        RasterPath path;

        raster_path_init(&path);
        raster_path_move_to(&path, x, mid);
        for (; x < c->r + w; x += w) raster_path_bezier_curve_to(&path, x + w / 2.0, mid + h, x + w / 2.0, mid - h, x + w, mid);
        td_lay(p, &path, (double[4]){ c->l, mid - reach, c->r - c->l, 2.0 * reach }, 1);
    }
}

static void td_solid(const TdPen *p, double y)
{
    const double top = td_round(y), height = floor(p->thickness);

    if (p->shadow != NULL && p->shadow->blur > 0.0) {
        RasterPath path;

        raster_path_init(&path);
        td_rect(p, &path, p->x0, p->x1, top, height);
        td_lay(p, &path, (double[4]){ p->x0 - 1.0, top - 1.0, p->x1 - p->x0 + 2.0, height + 2.0 }, 0);
        return;
    }
    for (size_t i = 0; i < p->pieces; i++) {
        DisplayMark m;

        memset(&m, 0, sizeof m);   /* a published frame writes its marks by value, padding included */
        m.kind = DISPLAY_MARK_FILL_RECT;
        m.rect[0] = (DisplayPx){ p->piece[i].l + (p->shadow ? p->shadow->x : 0.0), p->env };
        m.rect[1] = (DisplayPx){ top + (p->shadow ? p->shadow->y : 0.0), p->env };
        m.rect[2] = (DisplayPx){ p->piece[i].r - p->piece[i].l, p->env };
        m.rect[3] = (DisplayPx){ height, p->env };
        m.color = p->shadow ? p->shadow->color : p->color;
        display_list_append(p->out, &m);
    }
}

bool text_decoration_paint(DisplayList *out, lxb_dom_element_t *box, TextDecorationLine line, const TextDecorationSpan *span,
                           const CssShadow *shadow)
{
    const double em = css_font_size_px(box).px, ascent = td_round(font_metrics_ascent_em(css_first_available_font(box)) * em);
    CssStyleColor own = css_computed_color(box, "text-decoration-color");
    TdPen p = { .out = out, .style = td_style(box), .shadow = shadow, .x0 = span->x0.px, .x1 = span->x1.px };
    double apart;

    /* css-text-decor-4 §2.3's `currentcolor` is the colour Chrome fills the box's text with. */
    if (!css_used_color(box, own.currentcolor ? "-webkit-text-fill-color" : "text-decoration-color", &p.color)) return false;
    if (p.color.a == 0.0 || !(p.x1 > p.x0) || (shadow != NULL && shadow->color.a == 0.0)) return true;
    p.env = span->x0.env | span->x1.env | span->baseline.env | span->line_over.env | css_font_size_px(box).env;
    p.thickness = td_thickness(box, em);
    apart = p.thickness + 1.0;
    switch (line) {
    case TEXT_DECORATION_UNDERLINE:
        p.y = span->baseline.px + td_underline_offset(box, p.thickness);
        break;
    case TEXT_DECORATION_OVERLINE:
        p.y = span->baseline.px - ascent - floor(p.thickness);
        apart = -apart;
        break;
    case TEXT_DECORATION_LINE_THROUGH:
        p.y = span->line_over.px + 2.0 * ascent / 3.0 - p.thickness / 2.0;
        apart = floor(apart);
        break;
    }
    p.second = p.y + apart;
    if (line == TEXT_DECORATION_LINE_THROUGH) {
        p.piece = malloc(sizeof *p.piece);
        CHECK(p.piece != NULL, "out of memory laying a line through text");
        p.piece[0] = (TdPiece){ p.x0, p.x1 };
        p.pieces = 1;
    }
    if (p.style == TD_WAVY) {
        const double mid = (line == TEXT_DECORATION_LINE_THROUGH ? p.y : p.second) + 0.5;
        const double reach = td_wave_height(&p) * 0.2886751345948129 + p.thickness / 2.0;

        if (p.piece == NULL) td_cut(&p, box, span, mid - reach, mid + reach);
        td_wave(&p, mid);
    } else {
        if (p.piece == NULL) td_cut(&p, box, span, p.y, p.y + p.thickness);
        if (p.style == TD_DOTTED || p.style == TD_DASHED) td_broken(&p);
        else td_solid(&p, p.y);
        if (p.style == TD_DOUBLE) {
            if (line != TEXT_DECORATION_LINE_THROUGH) {
                free(p.piece);
                td_cut(&p, box, span, p.second, p.second + p.thickness);
            }
            td_solid(&p, p.second);
        }
    }
    free(p.piece);
    return true;
}
