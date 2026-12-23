/* The corner a person drags to resize a box: css-ui-4 §4.1 "Changing an Element's Size: the resize property", as Chrome
 * 159.0.8154.112 places it (Blink's PaintLayerScrollableArea::CornerRect). It is 15 pixels a side inside the borders, at the
 * bottom right, or the bottom left of a box whose text runs right to left. core/paint/native_theme.h draws it and
 * core/input/element_resize.h drags it. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_BOX_RESIZER_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_BOX_RESIZER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

#define BOX_RESIZER_SIZE 15.0

/* The axes a person may resize `el` along: none unless it is a scroll container, or an `iframe`, that `resize` names one for. */
typedef struct { bool horizontal, vertical; } BoxResizerAxes;
BoxResizerAxes box_resizer_axes(lxb_dom_element_t *el);

/* Whether the corner is on the left. */
bool box_resizer_on_left(lxb_dom_element_t *el);
/* The corner's left and top edges within the border box `rect` (x, y, width, height), on whole pixels. */
void box_resizer_corner(lxb_dom_element_t *el, const CssPx rect[4], double *left, double *top);

#endif
