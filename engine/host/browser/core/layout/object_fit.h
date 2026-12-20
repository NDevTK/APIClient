/* css-images-3 §4.5 "Sizing Objects: the object-fit property": where a replaced element's content is drawn inside
 * its content box. Blink's LayoutReplaced::ComputeObjectFitAndPositionRect under a descriptive name. The object
 * is sized by §4.3 "Concrete Object Size Resolution" from the content's own natural dimensions (before
 * css-contain-2 §3.1, as Chrome 155 sizes it under size containment) and placed by §4.6 "Positioning Objects:
 * the object-position property". The rectangle may exceed the content box (`cover`, `none`); the caller clips
 * the content to the box, as §4.5 states ("replaced elements always clip their contents to the content box").
 *
 * Nothing is stored: the rectangle is derived per ask from the running flow's cascade and layout. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_OBJECT_FIT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_OBJECT_FIT_H

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* The concrete object rectangle of replaced element `el` (x, y, width, height) into `out`, in the coordinates of
   `box`, its content box. `own_w` and `own_h` are the object's own size before any density correction (an
   `img`'s image pixels, oriented), which Chrome 155's `scale-down` compares against where §4.5 states the
   density-corrected natural size (measured: a `2x` image in a larger box paints at its pixel size). Asserts
   `el` is a replaced element. */
void object_fit_rect(lxb_dom_element_t *el, const CssPx box[4], CssPx own_w, CssPx own_h, CssPx out[4]);

#endif
