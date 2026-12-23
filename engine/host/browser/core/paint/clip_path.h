/* css-masking-1 §5.1 "Clipping Shape: the clip-path property" of a CSS box: the region its basic shape or reference box leaves
 * of the box, its descendants included. Blink's ClipPathClipper. The painter cuts the box's group with it
 * (core/paint/box_paint.c) and the hit test misses outside it (css-masking-1 §1.1 "Clipping").
 *
 * Named residual. Not covered: a `clipPath` element's reference, an SVG element's own `clip-path`, and the corners of a
 * `margin-box`. Next diff builds: the clipPath element's shapes as the path. Absence shows as: a box under `clip-path: url(#c)`
 * drawn whole, which a run reports as a gap. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_PATH_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_PATH_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_basic_shape.h"
#include "core/dom/element_view.h"

/* The clipping region of `el`'s computed `clip-path` in the coordinates of `frame` into `out`, which the caller frees
   (clip_path_free). False, with nothing to free, where it clips nothing. `el`'s client rects are asked already, for `asker` (the
   caller's site, as core/dom/element_view.h's served read names it). */
bool clip_path_used(const ElementViewFrame *frame, lxb_dom_element_t *el, CssBasicShapeUsed *out, const char *asker);
void clip_path_free(CssBasicShapeUsed *shape);

/* Whether the client point (x, y) is inside `shape`. */
bool clip_path_contains(const CssBasicShapeUsed *shape, double x, double y);

#endif
