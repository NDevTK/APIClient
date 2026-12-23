/* Scroll bars of a page's own drawing, by `::-webkit-scrollbar` and the pseudo-elements of its parts: Blink's CustomScrollbar,
 * CustomScrollbarTheme and LayoutCustomScrollbarPart at 159.0.8154.112, which no specification states. A part is a style
 * subject (core/dom/pseudo_element.h) for each state its pseudo-classes tell apart; it is there where a rule names it and its
 * `display` is not `none`. Sizes are whole device pixels, `ratio` of them to a CSS one.
 * Named residual. Not covered: `::-webkit-scrollbar-track-piece` as two pieces that meet under the thumb, which is painted as
 * one with the first's style; `::-webkit-resizer`; and the thickness of a bar whose `:hover` rule states another. Next diff
 * builds: the two pieces' edge as a rule of the thumb's, and a layout for the thickness that changes. Absence shows as: a
 * track the same above its thumb and below, where Chrome's differ. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_CUSTOM_SCROLLBAR_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_CUSTOM_SCROLLBAR_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/paint/scrollbar_theme.h"

/* The element whose rules draw the bars of `el`, or with NULL those of the window over `root`, `body` before the root (NULL for
   none); NULL where they are the platform's, as they are under a `scrollbar-width` or `scrollbar-color` that is not `auto`. Their
   styles are asked by the caller. */
lxb_dom_element_t *custom_scrollbar_source(lxb_dom_element_t *el, lxb_dom_element_t *root, lxb_dom_element_t *body);

/* How thick `source`'s bar down the side is, or with `side` false the one along the bottom: `width` or `height` of
   ::-webkit-scrollbar within its limits, a percentage of nothing, and the platform's where that is `auto`. */
bool custom_scrollbar_thickness_ask(lxb_dom_element_t *source, bool side, double ratio, int *out);

/* A part as it is painted: its style, and its rectangle along the bar and across it, from the bar's own corner. */
typedef struct { lxb_dom_element_t *style; int along, length; } CustomScrollbarPart;

/* A bar `length` long and `thickness` across over a box that shows `visible` pixels of `total`: its parts in the order they are
   painted, the thumb last, and how it is divided for a press: the buttons before and after, and the track the thumb is in,
   which the margins of ::-webkit-scrollbar-track and of its pieces shorten. `button` holds the lengths of the four that make up
   `before` and `after`, by their ScrollbarPart less one. `thumb` is 0 where there is none. `over` and `held` are the parts of
   the bar `:hover` and `:active` hold of. */
enum { CUSTOM_SCROLLBAR_PARTS = 8 };
typedef struct {
    CustomScrollbarPart part[CUSTOM_SCROLLBAR_PARTS];
    int                 n;
    lxb_dom_element_t  *thumb_style;   /* NULL where no rule draws one */
    int                 button[4], before, after, track_at, track, thumb;
} CustomScrollbar;
bool custom_scrollbar_ask(lxb_dom_element_t *source, bool side, double ratio, int length, int visible, int total, bool corner,
                          ScrollbarPart over, ScrollbarPart held, CustomScrollbar *out);

/* The style of ::-webkit-scrollbar-corner, NULL where no rule draws it. */
bool custom_scrollbar_corner_ask(lxb_dom_element_t *source, lxb_dom_element_t **out);

/* The styles `el`'s own rules give the parts of its bars and their corner with no pointer over them, `*n` of them into `out`,
   whose images are fetched before any is painted (core/css/style_image.h); none where it has no such rule. */
enum { CUSTOM_SCROLLBAR_STYLES = 2 * 9 + 1 };
bool custom_scrollbar_styles_ask(lxb_dom_element_t *el, lxb_dom_element_t *out[CUSTOM_SCROLLBAR_STYLES], int *n);

#endif
