/* See paint_layer_scrollable_area.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_scrollbar.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/document.h"
#include "core/frame/viewport.h"
#include "core/input/scrollbar_press.h"
#include "core/layout/box_resizer.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/used_value.h"
#include "core/paint/paint_layer_scrollable_area.h"

static int pl_round(double v) { return (int)floor(v + 0.5); }

/* A border width in whole device pixels, which the computed one is (css-backgrounds-3 §3.3 "Line Thickness: the border-width
   properties"). */
static int pl_border(lxb_dom_element_t *el, const char *name, double ratio)
{
    return pl_round(css_computed_length(el, name).px.px * ratio);
}

/* A theme's colour. */
static CssColor pl_theme_color(uint32_t rgb)
{
    return css_color_make(CSS_COLOR_SPACE_SRGB, (rgb >> 16 & 0xff) / 255.0, (rgb >> 8 & 0xff) / 255.0, (rgb & 0xff) / 255.0, 1.0,
                          0, true);
}

static uint32_t pl_rgb(const CssColor *c)
{
    uint32_t rgb = 0;

    for (int k = 0; k < 3; k++) rgb = rgb << 8 | (uint32_t)pl_round(fmin(fmax(c->c[k], 0.0), 1.0) * 255.0);
    return rgb;
}

/* css-scrollbars-1 §2 "Scrollbar Colors: the scrollbar-color property" of `of`, whose `auto` is the theme's under its colour
   scheme, and the theme's for a thumb of that colour under the pointer. */
static void pl_colors(lxb_dom_element_t *of, CssColor out[3])
{
    const bool dark = css_element_color_scheme(of) == CSS_COLOR_SCHEME_DARK;
    char *value = css_computed_value(of, "scrollbar-color");
    CssColor current;

    out[0] = pl_theme_color(scrollbar_theme_thumb_color(dark, false));
    out[1] = pl_theme_color(scrollbar_theme_track_color(dark));
    DCHECK(value != NULL, "scrollbar-color came back as no value; css-scrollbars-1 §2 gives it an initial one");
    out[2] = pl_theme_color(scrollbar_theme_thumb_color(dark, true));
    if (strcmp(value, "auto") != 0 && css_used_color(of, "color", &current) &&
        css_scrollbar_color_used(value, &current, out)) {
        for (int k = 0; k < 2; k++) css_color_convert(&out[k], CSS_COLOR_SPACE_SRGB);
        out[2] = out[0].a > 0.0 ? pl_theme_color(scrollbar_theme_contrasting_color(pl_rgb(&out[0]), pl_rgb(&out[1]))) : out[0];
    }
    free(value);
}

bool paint_layer_scrollbars_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const CssPx box[4], bool on_plane, ScrollbarSet *out)
{
    JSContext *dctx = document_active_realm_of(doc);
    BoxResizerAxes resizer = { false, false };
    bool x, y;
    CssPx area[2], room[2];
    int in[4], thick[2];
    bool thin, corner, ends_low, left;
    lxb_dom_element_t *of, *source;

    memset(out, 0, sizeof *out);
    out->ratio = viewport_device_pixel_ratio(dctx);
    if (el != NULL ? !scroll_bar_ask(el, false, &x) || !scroll_bar_ask(el, true, &y)
                   : !scroll_bar_window_ask(doc, false, &x) || !scroll_bar_window_ask(doc, true, &y))
        return false;
    if (!x && !y) return true;
    for (int k = 0; k < 2; k++)
        if (el != NULL ? !scrolling_area_element_ask(el, k == 1, &area[k]) || !used_value_padding_edge_ask(el, k == 1, &room[k])
                       : !scrolling_area_viewport_ask(doc, k == 1, &area[k]) ||
                             !scroll_bars_window_extent_ask(doc, k == 1, &room[k]))
            return false;
    if (el == NULL && !scrolling_area_viewport_ending_edge_ask(doc)) return false;
    ends_low = el != NULL ? !scrolling_area_ending_edge_at_higher_coordinate(el, false)
                          : !scrolling_area_viewport_ending_edge_at_higher_coordinate(doc, false);
    of = scroll_bars_style_of(el, doc);
    DCHECK(of != NULL, "a window with a scroll bar has no box to have it for");
    thin = css_computed_keyword_is(of, "scrollbar-width", CSS_KEYWORD_THIN);
    pl_colors(of, out->color);
    source = scroll_bars_custom_source(el, doc);
    out->custom = source != NULL;
    for (int k = 0; k < 2; k++) {
        thick[k] = scrollbar_theme_thickness(out->ratio, thin);
        if (source != NULL && !custom_scrollbar_thickness_ask(source, k == 1, out->ratio, &thick[k])) return false;
    }
    /* PaintLayerScrollableArea::CornerRect: as wide as the one is thick and as high as the other, or a square beside one. */
    if (!x) thick[0] = thick[1];
    if (!y) thick[1] = thick[0];
    /* The rectangle inside the borders, which the bars are at the edges of. */
    for (int k = 0; k < 2; k++) {
        const double from = box[k].px * out->ratio;

        out->at[k] = on_plane ? from : floor(from + 0.5);
        in[k] = 0;
        in[k + 2] = pl_round(on_plane ? box[k + 2].px * out->ratio : from + box[k + 2].px * out->ratio - out->at[k]);
    }
    if (el != NULL) {
        in[0] += pl_border(el, "border-left-width", out->ratio);
        in[1] += pl_border(el, "border-top-width", out->ratio);
        in[2] -= pl_border(el, "border-right-width", out->ratio);
        in[3] -= pl_border(el, "border-bottom-width", out->ratio);
        resizer = box_resizer_axes(el);
    }
    left = el != NULL && css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL);
    corner = (x && y) || resizer.horizontal || resizer.vertical;
    if (corner) {
        out->corner[0] = left ? in[0] : in[2] - thick[1];
        out->corner[1] = in[3] - thick[0];
        out->corner[2] = thick[1];
        out->corner[3] = thick[0];
        if (source != NULL && !custom_scrollbar_corner_ask(source, &out->corner_style)) return false;
    }
    for (int k = 0; k < 2; k++) {
        Scrollbar *b = &out->bar[k];
        const int visible = pl_round(room[k].px * out->ratio), total = pl_round(area[k].px * out->ratio);
        int length;

        if (!(k == 1 ? y : x)) continue;
        scrollbar_press_parts(el, doc, k == 1, &b->over, &b->held);
        length = (k == 1 ? in[3] - in[1] : in[2] - in[0]) - (corner ? thick[1 - k] : 0);
        if (length <= 0 || thick[k] <= 0) continue;
        if (source != NULL) {
            CustomScrollbar *c = &out->drawn[k];

            if (!custom_scrollbar_ask(source, k == 1, out->ratio, length, visible, total, corner, b->over, b->held, c))
                return false;
            b->parts = (ScrollbarParts){ length, thick[k], c->before, c->after, c->track_at, c->track, c->thumb, thick[k] };
        } else {
            b->parts = scrollbar_theme_parts(length, out->ratio, thin, visible, total);
        }
        b->shown = true;
        b->frame[0] = k == 1 ? (left ? in[0] : in[2] - thick[1]) : in[0] + (left && corner ? thick[1] : 0);
        b->frame[1] = k == 1 ? in[1] : in[3] - thick[0];
        b->frame[2] = k == 1 ? thick[1] : length;
        b->frame[3] = k == 1 ? length : thick[0];
        b->visible = room[k].px;
        if (b->parts.thumb > 0)
            b->thumb = (ScrollbarThumb){ out->ratio, k == 0 && ends_low ? visible - total : 0, total - visible,
                                         b->parts.track - b->parts.thumb };
    }
    return true;
}
