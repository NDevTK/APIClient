/* css-position-3 §3.4 "Sticky positioning": how far each scroll position shifts a sticky box from its place in the layout.
 *
 * Layout places a sticky box as a static one, and this shift is never part of a layout answer: it is read with the scroll
 * position beside it, where a place in the layout becomes a client coordinate (core/dom/element_scroll_position.h) and in §7's
 * offsetTop and offsetLeft. A box moves what is in it, so a box's shift here is the sum of its own and those of the sticky boxes
 * around it, each worked out from where the ones around it already stand.
 *
 * On each axis the sticky view rectangle is the scrollport of the nearest scroll container that scrolls it, the viewport where
 * none does, less that container's padding and cut by the insets. §3.4 takes the whole scrollport; Chrome 159.0.8154.112 takes
 * the padding off, so `top: 0` in a container with `padding: 15px` stands 15px under its edge. The box's margin box stays in its
 * containing block: for a box of a table its table with the captions, for a grid item the grid container rather than its area, and in the scroll
 * container itself the scrolling area less the padding, each as the same Chrome does. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_STICKY_POSITION_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_STICKY_POSITION_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* §3.4's rule for one box on one axis with the scroll position left out: from the box's place in the layout to where the start and
   the end inset would push it while the container is not scrolled, infinitely far back or on for an `auto` inset, and the most
   either may push it, back and on, within its containing block. */
typedef struct { double start, end, back, on; } StickyAxis;

/* The box's shift where its container is scrolled to `scroll` and the sticky boxes around it inside that container have shifted
   it by `base`. The end inset pushes first and the start inset has the last word. */
double sticky_axis_shift(const StickyAxis *a, double scroll, double base);

/* `el`'s rule on one axis in `scroller`, the nearest scroll container of that axis or NULL for the window, as the layout stands. */
void sticky_position_axis(lxb_dom_element_t *el, lxb_dom_element_t *scroller, bool vertical, StickyAxis *out);

/* Whether `el` generates a sticky box. */
bool sticky_position_is(lxb_dom_element_t *el);

/* The sum, on x and y, of the shifts of `el` and of the sticky boxes around it, at the scroll positions as they are. The ask is
   false ("not yet") while a layout answer it reads is deferred, with `out` unwritten; the other is it inside a drive. */
bool sticky_position_shift_ask(lxb_dom_element_t *el, CssPx out[2]);
void sticky_position_shift(lxb_dom_element_t *el, CssPx out[2]);

#endif
