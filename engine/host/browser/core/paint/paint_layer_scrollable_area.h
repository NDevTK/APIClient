/* Where a scroll container's bars are and what each shows: Blink's PaintLayerScrollableArea. Its painter
 * (core/paint/scrollable_area_painter.h) and a person's press on a bar (core/input/scrollbar_press.h) read the same answer. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_PAINT_LAYER_SCROLLABLE_AREA_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_PAINT_LAYER_SCROLLABLE_AREA_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_color.h"
#include "core/css/css_length.h"
#include "core/layout/custom_scrollbar.h"
#include "core/paint/scrollbar_theme.h"

/* One bar: its rectangle (x, y, width, height) in whole device pixels from the set's `at`; its parts, along it; and what
   moves its thumb. `visible` is what the box shows, in CSS pixels, and `over` and `held` the parts the pointer is over and
   holds. Without `shown` there is none. */
typedef struct {
    bool           shown;
    int            frame[4];
    ScrollbarParts parts;
    ScrollbarThumb thumb;
    double         visible;
    ScrollbarPart  over, held;
} Scrollbar;

/* `ratio` is the device pixels of a CSS one, and `at` where the border box begins in those of the coordinates it was given
   in; `color` the thumb's, which the arrows have too, the track's, and the thumb's or an arrow's under the pointer. `bar` holds the one along the bottom, then the one down
   the side; `corner` is what is between two of them, or beside
   one of a box that is resized by it, with no width where there is none. */
typedef struct {
    double    ratio, at[2];
    CssColor  color[3];
    Scrollbar bar[2];
    int       corner[4];
    /* Where the page's own rules draw them (core/layout/custom_scrollbar.h), whose styles are the entered layout job's: what each
       is made of, and the corner's style or NULL. */
    bool               custom;
    CustomScrollbar    drawn[2];
    lxb_dom_element_t *corner_style;
} ScrollbarSet;

/* The bars of scroll container `el`, whose border box is `box` in CSS pixels, or with NULL those of the window over `doc`, whose
   coordinates are the client's. The box is put on whole device pixels as its background is, or `on_plane`, where the
   coordinates are a transformed box's own, has whole ones of its own wherever it begins. False ("not yet") while a layout
   they read is deferred. */
bool paint_layer_scrollbars_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const CssPx box[4], bool on_plane, ScrollbarSet *out);

#endif
