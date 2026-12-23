/* See scrollable_area_painter.h. */
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/paint/scrollable_area_painter.h"
#include "core/paint/scrollbar_theme.h"

/* `x`, `y`, `w`, `h` device pixels from where the box of `set` begins, `radius` round at the corners. */
static void sp_fill(DisplayList *out, const ScrollbarSet *set, int x, int y, int w, int h, double radius, CssColor color)
{
    DisplayMark mark;
    const double at[4] = { set->at[0] + x, set->at[1] + y, w, h };

    if (w <= 0 || h <= 0) return;
    memset(&mark, 0, sizeof mark);
    mark.kind = DISPLAY_MARK_FILL_RECT;
    for (int k = 0; k < 4; k++) mark.rect[k] = display_px(css_px(at[k] / set->ratio));
    for (int k = 0; radius > 0.0 && k < 4; k++) mark.radii[k][0] = mark.radii[k][1] = display_px(css_px(radius / set->ratio));
    mark.color = color;
    display_list_append(out, &mark);
}

/* A rectangle of a bar, given along it and across it. */
static void sp_part(DisplayList *out, const ScrollbarSet *set, const Scrollbar *b, bool vertical, int along, int across,
                    int length, int breadth, double radius, CssColor color)
{
    sp_fill(out, set, b->frame[0] + (vertical ? across : along), b->frame[1] + (vertical ? along : across),
            vertical ? breadth : length, vertical ? length : breadth, radius, color);
}

static void sp_arrow(DisplayList *out, const ScrollbarSet *set, const Scrollbar *b, bool vertical, bool forward, CssColor color)
{
    ScrollbarArrow a;

    scrollbar_theme_arrow(b->parts.thickness, forward ? b->parts.after : b->parts.before, forward, &a);
    for (int k = 0; k < a.rows; k++)
        sp_part(out, set, b, vertical, forward ? b->parts.length - 1 - a.first - k : a.first + k, a.at[k][0], 1,
                a.at[k][1], 0.0, color);
}

DisplayState scrollable_area_thumb_state(DisplayList *out, const ScrollbarSet *set, bool vertical, DisplayState s,
                                         uint32_t scroller, double scroll, int *at)
{
    DisplayThumb thumb;
    DisplayPlace place;

    memset(&thumb, 0, sizeof thumb);
    memset(&place, 0, sizeof place);
    thumb.rule = set->bar[vertical].thumb;
    thumb.scroller = scroller;
    thumb.vertical = vertical;
    *at = scrollbar_thumb_offset(&thumb.rule, scroll);
    place.parent = s.place;
    place.thumb = display_list_add_thumb(out, &thumb);
    place.at[vertical] = -(*at / set->ratio);
    s.place = display_list_add_place(out, &place);
    return s;
}

static bool sp_active(const Scrollbar *b, ScrollbarPart part) { return b->over == part || b->held == part; }

static void sp_bar(DisplayList *out, const ScrollbarSet *set, bool vertical, DisplayState s, uint32_t scroller,
                   double scroll)
{
    const CssColor track = set->color[1];
    const Scrollbar *b = &set->bar[vertical];
    const ScrollbarParts *p = &b->parts;
    const double from = scroll * b->thumb.ratio - b->thumb.start;
    /* An arrow the box cannot scroll towards is disabled, which looks as one the pointer is not on. */
    const bool back = from > 0.0 && sp_active(b, SCROLLBAR_PART_BACK_BUTTON_START),
               forward = from < b->thumb.range && sp_active(b, SCROLLBAR_PART_FORWARD_BUTTON_END);
    DisplayState moved;
    int at;

    sp_part(out, set, b, vertical, 0, 0, p->length, p->thickness, 0.0, track);
    sp_arrow(out, set, b, vertical, false, set->color[back ? 2 : 0]);
    sp_arrow(out, set, b, vertical, true, set->color[forward ? 2 : 0]);
    if (p->thumb == 0) return;
    moved = scrollable_area_thumb_state(out, set, vertical, s, scroller, scroll, &at);
    (void)display_list_set_state(out, moved);
    sp_part(out, set, b, vertical, p->track_at + at, (p->thickness - p->thumb_thickness) / 2, p->thumb, p->thumb_thickness,
            (p->thumb < p->thumb_thickness ? p->thumb : p->thumb_thickness) / 2.0, set->color[sp_active(b, SCROLLBAR_PART_THUMB) ? 2 : 0]);
    (void)display_list_set_state(out, s);
}

void scrollable_area_paint(DisplayList *out, const ScrollbarSet *set, DisplayState s, uint32_t scroller, const double scroll[2])
{
    DCHECK(set->ratio > 0.0 && !set->custom, "a scroll container's bars were painted at no scale, or are the page's to draw");
    (void)display_list_set_state(out, s);
    for (int k = 0; k < 2; k++)
        if (set->bar[k].shown) sp_bar(out, set, k == 1, s, scroller, scroll[k]);
    if (set->bar[0].shown || set->bar[1].shown)
        sp_fill(out, set, set->corner[0], set->corner[1], set->corner[2], set->corner[3], 0.0, set->color[1]);
}
