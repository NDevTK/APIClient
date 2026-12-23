/* See scrollable_area_painter.h. */
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/paint/scrollable_area_painter.h"
#include "core/paint/scrollbar_theme.h"

/* `x`, `y`, `w`, `h` device pixels from where the box of `set` begins, `radius` round at the corners. */
static void sp_fill(DisplayList *out, const ScrollbarSet *set, int x, int y, int w, int h, double radius, uint32_t rgb)
{
    DisplayMark mark;
    const double at[4] = { set->at[0] + x, set->at[1] + y, w, h };

    if (w <= 0 || h <= 0) return;
    memset(&mark, 0, sizeof mark);
    mark.kind = DISPLAY_MARK_FILL_RECT;
    for (int k = 0; k < 4; k++) mark.rect[k] = display_px(css_px(at[k] / set->ratio));
    for (int k = 0; radius > 0.0 && k < 4; k++) mark.radii[k][0] = mark.radii[k][1] = display_px(css_px(radius / set->ratio));
    mark.color = css_color_make(CSS_COLOR_SPACE_SRGB, (rgb >> 16 & 0xff) / 255.0, (rgb >> 8 & 0xff) / 255.0, (rgb & 0xff) / 255.0,
                                1.0, 0, true);
    display_list_append(out, &mark);
}

/* A rectangle of a bar, given along it and across it. */
static void sp_part(DisplayList *out, const ScrollbarSet *set, const Scrollbar *b, bool vertical, int along, int across,
                    int length, int breadth,
                    double radius, uint32_t rgb)
{
    sp_fill(out, set, b->frame[0] + (vertical ? across : along), b->frame[1] + (vertical ? along : across),
            vertical ? breadth : length, vertical ? length : breadth, radius, rgb);
}

static void sp_arrow(DisplayList *out, const ScrollbarSet *set, const Scrollbar *b, bool vertical, bool forward, uint32_t rgb)
{
    ScrollbarArrow a;

    scrollbar_theme_arrow(b->parts.thickness, b->parts.button, forward, &a);
    for (int k = 0; k < a.rows; k++)
        sp_part(out, set, b, vertical, forward ? b->parts.length - 1 - a.first - k : a.first + k, a.at[k][0], 1,
                a.at[k][1], 0.0, rgb);
}

static void sp_bar(DisplayList *out, const ScrollbarSet *set, bool vertical, DisplayState s, uint32_t scroller,
                   double scroll, bool dark)
{
    const uint32_t track = scrollbar_theme_track_color(dark), ink = scrollbar_theme_thumb_color(dark);
    const Scrollbar *b = &set->bar[vertical];
    const ScrollbarParts *p = &b->parts;
    DisplayThumb thumb;
    DisplayPlace place;
    DisplayState moved = s;
    int at;

    sp_part(out, set, b, vertical, 0, 0, p->length, p->thickness, 0.0, track);
    sp_arrow(out, set, b, vertical, false, ink);
    sp_arrow(out, set, b, vertical, true, ink);
    if (p->thumb == 0) return;
    memset(&thumb, 0, sizeof thumb);
    memset(&place, 0, sizeof place);
    thumb.rule = b->thumb;
    thumb.scroller = scroller;
    thumb.vertical = vertical;
    at = scrollbar_thumb_offset(&b->thumb, scroll);
    place.parent = s.place;
    place.thumb = display_list_add_thumb(out, &thumb);
    place.at[vertical] = -(at / set->ratio);
    moved.place = display_list_add_place(out, &place);
    (void)display_list_set_state(out, moved);
    sp_part(out, set, b, vertical, p->button + at, (p->thickness - p->thumb_thickness) / 2, p->thumb, p->thumb_thickness,
            (p->thumb < p->thumb_thickness ? p->thumb : p->thumb_thickness) / 2.0, ink);
    (void)display_list_set_state(out, s);
}

void scrollable_area_paint(DisplayList *out, const ScrollbarSet *set, DisplayState s, uint32_t scroller, const double scroll[2],
                           bool dark)
{
    DCHECK(set->ratio > 0.0, "a scroll container's bars were painted at no scale");
    (void)display_list_set_state(out, s);
    for (int k = 0; k < 2; k++)
        if (set->bar[k].shown) sp_bar(out, set, k == 1, s, scroller, scroll[k], dark);
    if (set->bar[0].shown || set->bar[1].shown)
        sp_fill(out, set, set->corner[0], set->corner[1], set->corner[2], set->corner[3], 0.0, scrollbar_theme_track_color(dark));
}
