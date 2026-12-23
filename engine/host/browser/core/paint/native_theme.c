/* The web theme's control parts. See native_theme.h. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/canvas/canvas_path.h"
#include "core/graphics/raster_stroke.h"
#include "core/graphics/rasterizer.h"
#include "core/layout/box_resizer.h"
#include "core/paint/native_theme.h"

void native_theme_part_size(NativeThemePart part, CssPx *width, CssPx *height)
{
    DCHECK(width != NULL && height != NULL, "a theme part's size was asked with nowhere to put it");
    switch (part) {
    case NATIVE_THEME_PART_CHECKBOX:
    case NATIVE_THEME_PART_RADIO:
        /* kCheckboxSize. */
        *width = css_px(13.0);
        *height = css_px(13.0);
        return;
    case NATIVE_THEME_PART_SCROLLBAR_UP_ARROW:
        /* GetVerticalScrollbarButtonSize's 15x14. */
        *width = css_px(15.0);
        *height = css_px(14.0);
        return;
    }
    DFAILF("theme part %d is not a NativeThemePart", (int)part);
    *width = css_px(0.0);
    *height = css_px(0.0);
}

/* ---- the colours ---------------------------------------------------------------------------------------------- */

/* ui/color/color_provider_utils.cc's CompleteDefaultWebNativeRendererColorIdsDefinition, 0xAARRGGBB, light then dark:
   the resting colour of each id and its disabled one. */
typedef enum { NT_BORDER, NT_ACCENT, NT_CHECKBOX_BACKGROUND, NT_BUTTON_BORDER, NT_BUTTON_FILL, NT_LIGHTEN_LAYER,
               NT_SLIDER_BORDER, NT_SLIDER_FILL, NT_SLIDER } NtColor;
static const uint32_t NT_COLORS[][2][2] = {
    [NT_BORDER]              = { { 0xff767676, 0xff858585 }, { 0x4d767676, 0xff626262 } },
    [NT_ACCENT]              = { { 0xff0075ff, 0xff99c8ff }, { 0x4d767676, 0xff757575 } },
    [NT_CHECKBOX_BACKGROUND] = { { 0xffffffff, 0xff3b3b3b }, { 0x99ffffff, 0xff3b3b3b } },
    [NT_BUTTON_BORDER]       = { { 0xff767676, 0xff6b6b6b }, { 0x4d767676, 0xff363636 } },
    [NT_BUTTON_FILL]         = { { 0xffefefef, 0xff6b6b6b }, { 0x4defefef, 0xff363636 } },
    [NT_LIGHTEN_LAYER]       = { { 0x33a9a9a9, 0xff3b3b3b }, { 0x33a9a9a9, 0xff3b3b3b } },
    [NT_SLIDER_BORDER]       = { { 0x80767676, 0xff858585 }, { 0x4d767676, 0xff626262 } },
    [NT_SLIDER_FILL]         = { { 0xffefefef, 0xff3b3b3b }, { 0x4defefef, 0xff363636 } },
    [NT_SLIDER]              = { { 0xff0075ff, 0xff99c8ff }, { 0xffcbcbcb, 0xff757575 } },
};

static CssColor nt_color(NtColor id, const NativeThemeState *s)
{
    uint32_t v = NT_COLORS[id][s->disabled][s->dark];

    return css_color_make(CSS_COLOR_SPACE_SRGB, (v >> 16 & 0xff) / 255.0, (v >> 8 & 0xff) / 255.0, (v & 0xff) / 255.0,
                          (v >> 24) / 255.0, 0, true);
}

/* ---- the shapes ------------------------------------------------------------------------------------------------ */

typedef struct { double x0, y0, x1, y1; } NtRect;
typedef struct { double v[64]; uint32_t n; } NtPath;

static void nt_op(NtPath *p, CanvasPathOp op, const double *a, int n)
{
    int i;

    DCHECK(p->n + (uint32_t)n < sizeof p->v / sizeof p->v[0], "a theme part's path is longer than any part draws");
    p->v[p->n++] = op;
    for (i = 0; i < n; i++) p->v[p->n++] = a[i];
}

static NtRect nt_inset(NtRect r, double by)
{
    return (NtRect){ r.x0 + by, r.y0 + by, r.x1 - by, r.y1 - by };
}

/* The border box with its edges at the nearest whole pixels (ToPixelSnappedRect). */
static NtRect nt_snapped(const CssPx rect[4])
{
    return (NtRect){ round(rect[0].px), round(rect[1].px), round(rect[0].px + rect[2].px), round(rect[1].px + rect[3].px) };
}

/* SkRRect::MakeRectXY: a rectangle whose corners are quarter circles of `radius`, each at most half a side. */
static NtPath nt_rounded(NtRect r, double radius)
{
    const double k = 0.5522847498307936;   /* a quarter circle's cubic */
    double c, a[6];
    NtPath p = { { 0 }, 0 };

    radius = fmin(radius, fmin(r.x1 - r.x0, r.y1 - r.y0) / 2);
    c = radius * (1 - k);
    nt_op(&p, CANVAS_PATH_OP_MOVE, (const double[]){ r.x0 + radius, r.y0 }, 2);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x1 - radius, r.y0 }, 2);
    a[0] = r.x1 - c; a[1] = r.y0; a[2] = r.x1; a[3] = r.y0 + c; a[4] = r.x1; a[5] = r.y0 + radius;
    nt_op(&p, CANVAS_PATH_OP_CUBIC, a, 6);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x1, r.y1 - radius }, 2);
    a[0] = r.x1; a[1] = r.y1 - c; a[2] = r.x1 - c; a[3] = r.y1; a[4] = r.x1 - radius; a[5] = r.y1;
    nt_op(&p, CANVAS_PATH_OP_CUBIC, a, 6);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x0 + radius, r.y1 }, 2);
    a[0] = r.x0 + c; a[1] = r.y1; a[2] = r.x0; a[3] = r.y1 - c; a[4] = r.x0; a[5] = r.y1 - radius;
    nt_op(&p, CANVAS_PATH_OP_CUBIC, a, 6);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x0, r.y0 + radius }, 2);
    a[0] = r.x0; a[1] = r.y0 + c; a[2] = r.x0 + c; a[3] = r.y0; a[4] = r.x0 + radius; a[5] = r.y0;
    nt_op(&p, CANVAS_PATH_OP_CUBIC, a, 6);
    nt_op(&p, CANVAS_PATH_OP_CLOSE, NULL, 0);
    return p;
}

/* One path in `color`, filled, or stroked where `width` is not 0. The mark's rectangle is the part's snapped box, which
   keeps the environment facts of the border box it came from. */
static void nt_mark(DisplayList *out, const CssPx rect[4], NtPath *p, double width, const CssColor *color)
{
    NtRect box = nt_snapped(rect);
    const double edge[4] = { box.x0, box.y0, box.x1 - box.x0, box.y1 - box.y0 };
    DisplayPath path;
    DisplayMark m;
    int i;

    if (color->a == 0 || edge[2] <= 0 || edge[3] <= 0) return;
    memset(&path, 0, sizeof path);
    path.v = p->v;
    path.ops = p->n;
    path.m[0] = path.m[3] = 1;
    path.stroke = width != 0;
    path.fill_rule = RASTER_FILL_NONZERO;
    path.cap = RASTER_LINE_CAP_BUTT;
    path.join = RASTER_LINE_JOIN_MITER;
    path.width = width != 0 ? width : 1;
    path.miter_limit = 4;
    memset(&m, 0, sizeof m);   /* a published frame writes its marks by value, padding included */
    m.kind = DISPLAY_MARK_PATH;
    for (i = 0; i < 4; i++) {
        m.rect[i] = display_px(rect[i]);
        m.rect[i].px = edge[i];
    }
    m.color = *color;
    m.path = display_list_add_path(out, &path);
    display_list_append(out, &m);
}

static void nt_rounded_mark(DisplayList *out, const CssPx rect[4], NtRect r, double radius, double width, CssColor color)
{
    NtPath p = nt_rounded(r, radius);

    nt_mark(out, rect, &p, width, &color);
}

/* NativeTheme::AdjustBorderWidthByZoom, which AdjustBorderRadiusByZoom answers for a button and a text field. */
static double nt_zoomed_border(double width, const NativeThemeState *s)
{
    return fmax(floor(width * s->zoom), 1.0);
}

/* ---- the parts ------------------------------------------------------------------------------------------------- */

/* PaintCheckboxRadioCommon: the largest square in the box, its background and, where it is not a filled checkbox, its
   border. False for a square too small to hold more than its colour. ThemePainterDefault::ApplyZoomToRect draws the box
   without its zoom, in whole pixels, and enlarges the drawing. */
static bool nt_check_common(DisplayList *out, const CssPx rect[4], const NativeThemeState *s, bool checkbox, NtRect *r)
{
    CssColor border = nt_color(s->checked ? NT_ACCENT : NT_BORDER, s);
    double zoom = s->zoom, side, x, y, radius;

    DCHECK(zoom > 0, "a check was painted with no zoom");
    *r = nt_snapped(rect);
    r->x1 = r->x0 + trunc((r->x1 - r->x0) / zoom) * zoom;
    r->y1 = r->y0 + trunc((r->y1 - r->y0) / zoom) * zoom;
    side = fmin(r->x1 - r->x0, r->y1 - r->y0);
    if (side <= 0) return false;
    x = (r->x0 + r->x1 - side) / 2;
    y = (r->y0 + r->y1 - side) / 2;
    *r = (NtRect){ x, y, x + side, y + side };
    radius = checkbox ? 2 * zoom : side / 2;
    if (side <= 2 * zoom) {
        nt_rounded_mark(out, rect, *r, 0, 0, border);
        return false;
    }
    if (s->disabled) nt_rounded_mark(out, rect, nt_inset(*r, 0.2 * zoom), radius, 0, nt_color(NT_LIGHTEN_LAYER, s));
    nt_rounded_mark(out, rect, nt_inset(*r, 0.2 * zoom), radius, 0, nt_color(NT_CHECKBOX_BACKGROUND, s));
    if (!checkbox || (!s->checked && !s->indeterminate))
        nt_rounded_mark(out, rect, nt_inset(*r, 0.5 * zoom), radius, zoom, border);
    return true;
}

void native_theme_paint_checkbox(DisplayList *out, const CssPx rect[4], const NativeThemeState *s)
{
    CssColor mark = nt_color(NT_CHECKBOX_BACKGROUND, s);
    NtPath p = { { 0 }, 0 };
    double w;
    NtRect r;

    if (!nt_check_common(out, rect, s, true, &r) || (!s->checked && !s->indeterminate)) return;
    nt_rounded_mark(out, rect, r, 2 * s->zoom, 0, nt_color(NT_ACCENT, s));
    w = r.x1 - r.x0;
    if (s->indeterminate) {   /* an 8 by 2 dash in the 13 pixel box */
        r = (NtRect){ r.x0 + 2.5 / 13 * w, r.y0 + 5.5 / 13 * w, r.x1 - 2.5 / 13 * w, r.y1 - 5.5 / 13 * w };
        nt_rounded_mark(out, rect, r, 2 * s->zoom, 0, mark);
        return;
    }
    nt_op(&p, CANVAS_PATH_OP_MOVE, (const double[]){ r.x0 + w * 0.2, (r.y0 + r.y1) / 2 }, 2);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x0 + w * 0.4, (r.y0 + r.y1) / 2 + w * 0.2 }, 2);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ r.x1 - w * 0.2, r.y0 + w * 0.2 }, 2);
    nt_mark(out, rect, &p, w * 0.16, &mark);
}

void native_theme_paint_radio(DisplayList *out, const CssPx rect[4], const NativeThemeState *s)
{
    NtRect r;

    if (!nt_check_common(out, rect, s, false, &r) || !s->checked) return;
    nt_rounded_mark(out, rect, nt_inset(r, (r.x1 - r.x0) * 0.2), (r.x1 - r.x0) / 2, 0, nt_color(NT_ACCENT, s));
}

void native_theme_paint_button(DisplayList *out, const CssPx rect[4], const NativeThemeState *s)
{
    double width = nt_zoomed_border(1, s), radius = nt_zoomed_border(2, s);
    NtRect r = nt_snapped(rect);

    if (r.x1 - r.x0 < 5 || r.y1 - r.y0 < 5) {
        nt_rounded_mark(out, rect, r, 0, 0, nt_color(NT_BUTTON_FILL, s));
        return;
    }
    r = nt_inset(r, width / 2);
    if (s->disabled) nt_rounded_mark(out, rect, r, radius, 0, nt_color(NT_LIGHTEN_LAYER, s));
    nt_rounded_mark(out, rect, r, radius, 0, nt_color(NT_BUTTON_FILL, s));
    nt_rounded_mark(out, rect, r, radius, width, nt_color(NT_BUTTON_BORDER, s));
}

void native_theme_paint_text_field(DisplayList *out, const CssPx rect[4], const NativeThemeState *s)
{
    double width = nt_zoomed_border(1, s), radius = nt_zoomed_border(2, s);
    NtRect r = nt_inset(nt_snapped(rect), width / 2);

    if (r.x1 <= r.x0 || r.y1 <= r.y0) return;
    if (s->disabled) nt_rounded_mark(out, rect, r, radius, 0, nt_color(NT_LIGHTEN_LAYER, s));
    nt_rounded_mark(out, rect, r, radius, 0, nt_color(NT_CHECKBOX_BACKGROUND, s));
    nt_rounded_mark(out, rect, r, radius, width, nt_color(NT_BORDER, s));
}

void native_theme_paint_slider(DisplayList *out, const CssPx rect[4], double position, bool rtl, const NativeThemeState *s)
{
    /* kSliderTrackHeight (8) and kSliderThumbWidth (16). */
    NtRect box = nt_snapped(rect), track = box, thumb = box, value;
    double w = box.x1 - box.x0, x, line = 8 * s->zoom, width = nt_zoomed_border(1, s);

    DCHECK(position >= 0 && position <= 1, "a slider's thumb stands outside its track");
    if (w <= 0 || box.y1 <= box.y0) return;
    track.y0 = box.y0 + floor((box.y1 - box.y0 - line) / 2);
    track.y1 = track.y0 + line;
    x = (w - 2 * line) * (rtl ? 1 - position : position);
    thumb.x0 = box.x0 + x;
    thumb.x1 = thumb.x0 + 2 * line;
    thumb.y0 = track.y0 - line / 2;
    thumb.y1 = thumb.y0 + 2 * line;
    value = track;
    if (rtl) value.x0 = thumb.x0; else value.x1 = thumb.x1;   /* its far end is under the thumb */
    nt_rounded_mark(out, rect, track, line / 2, 0, nt_color(NT_SLIDER_FILL, s));
    nt_rounded_mark(out, rect, value, line / 2, 0, nt_color(NT_SLIDER, s));
    nt_rounded_mark(out, rect, nt_inset(track, width / 2), line / 2, width, nt_color(NT_SLIDER_BORDER, s));
    nt_rounded_mark(out, rect, thumb, line, 0, nt_color(NT_SLIDER, s));
}

void native_theme_paint_menu_list_arrow(DisplayList *out, const CssPx rect[4], double border_left, double border_right,
                                        bool rtl, double zoom, const CssColor *color)
{
    /* SetupMenuListArrow: 8 pixels wide and centred in the 15 of the arrow's padding, both enlarged by the zoom, its origin
       and its size truncated to whole pixels; half as tall, about the box's middle. */
    NtRect r = nt_snapped(rect);
    double x = rtl ? trunc(r.x0 + floor(border_left) + (15 - 8) * zoom / 2.0)
                   : trunc(r.x1 - floor(border_right) - (15 + 8) * zoom / 2.0);
    double w = trunc(8 * zoom), h = floor(w / 2), y = r.y0 + floor((r.y1 - r.y0) / 2) - floor(h / 2);
    NtPath p = { { 0 }, 0 };

    if (r.x1 - r.x0 < w || r.y1 - r.y0 < h) return;
    nt_op(&p, CANVAS_PATH_OP_MOVE, (const double[]){ x, y }, 2);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ x + floor(w / 2), y + h }, 2);
    nt_op(&p, CANVAS_PATH_OP_LINE, (const double[]){ x + w, y }, 2);
    nt_mark(out, rect, &p, 2, color);
}

static void nt_pixel(DisplayList *out, double x, double y, double grey)
{
    DisplayMark m;

    memset(&m, 0, sizeof m);   /* a published frame writes its marks by value, padding included */
    m.kind = DISPLAY_MARK_FILL_RECT;
    m.rect[0] = display_px(css_px(x));
    m.rect[1] = display_px(css_px(y));
    m.rect[2] = m.rect[3] = display_px(css_px(1.0));
    m.color = css_color_make(CSS_COLOR_SPACE_SRGB, grey, grey, grey, 0.6, 0u, true);
    display_list_append(out, &m);
}

/* The pixels Chrome 159.0.8154.112's aliased one pixel strokes cover: lines 7 and 3 pixels long, 2 from the corner's edges.
   Named residual. Not covered: a device pixel ratio other than 1, whose strokes are drawn in device pixels there. Next diff
   builds: the strokes as paths with no antialiasing. Absence shows as: a coarser corner on a dense screen. */
void native_theme_paint_resizer(DisplayList *out, double left, double top, bool on_left)
{
    static const int LONG[] = { 7, 3 };
    const double bottom = top + BOX_RESIZER_SIZE;

    for (int light = 0; light < 2; light++)
        for (int k = 0; k < 2; k++)
            for (int i = 0; i < LONG[k] - light; i++)
                nt_pixel(out, on_left ? left + 2 + i : left + BOX_RESIZER_SIZE - 3 - i, bottom - 2 - LONG[k] + light + i,
                         light ? 1.0 : 0.0);
}
