/* SVG 2 §8.10 "Bounding boxes": the object bounding box of a graphics element or container in its user space, and the rectangle
 * of it in the outermost `svg` element, which CSSOM View §6 "Extensions to the Element Interface"'s getClientRects() answers with
 * for an element with an SVG layout box. Blink's ObjectBoundingBox and SVGContentContainer::UpdateBoundingBoxes.
 *
 * Named residual. Not covered: an `image` element whose `width` or `height` is `auto`, taken as empty, and a `textPath`. Next
 * diff builds: the image's natural size, with its painting. Absence shows as: `getBoundingClientRect()` of an `<image href>` with
 * no width a rectangle of no size at its `x` and `y`. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SVG_BOUNDING_BOX_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SVG_BOUNDING_BOX_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

/* The object bounding box of `el` in a viewport of `vw` by `vh` user units, `scale` device pixels to one, as (x0, y0, x1, y1), a stroke no part of it. False for
   an element that adds nothing to its container's (one with no geometry, or of no size), its place still in `out`. */
bool svg_object_bounding_box(lxb_dom_element_t *el, double vw, double vh, double scale, double out[4]);

/* Whether what a bounding box in the subtree of `el` reads can be read now: the styles there. */
bool svg_object_bounding_box_ask(lxb_dom_element_t *el);

/* Whether `el`, an SVG element in another, is one with a rectangle: rendered in its place, not through a `use` alone. Its style
   and its ancestors' are read. */
bool svg_bounding_box_is_rendered(lxb_dom_element_t *el);

/* The outermost `svg` element around `el`. */
lxb_dom_element_t *svg_bounding_box_root(lxb_dom_element_t *el);

/* The four corners of `el`'s object bounding box, as CSS pixels right of and below the top left of the content box of its
   outermost `svg`, which is `width` by `height` at a device pixel ratio of `ratio`. */
void svg_bounding_box_corners(lxb_dom_element_t *el, double width, double height, double ratio, double corner[4][2]);
/* Whether what they read can be read now; the root's box is the caller's to ask. */
bool svg_bounding_box_corners_ask(lxb_dom_element_t *el);

#endif /* ENGINE_HOST_BROWSER_CORE_LAYOUT_SVG_BOUNDING_BOX_H */
