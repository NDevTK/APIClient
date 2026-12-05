/* An outermost `svg` element's content as display list path marks: SVG 2's rendering model (§5 "Document
 * Structure", §8 "Coordinate Systems, Transformations and Units", §9 "Paths", §10 "Basic Shapes", §13 "Painting")
 * for the replaced content CSS 2.1 §E.2 "Painting order" asks of the element. Blink's SVGShapePainter and
 * SVGContainerPainter under one entry, since a display list mark is the only thing either produces here.
 *
 * Each shape becomes its equivalent path in user units with the matrix to client CSS pixels, filled then stroked
 * (§13.8's normal paint order), clipped to the outermost viewport (SVG 2 §6.8's `svg:not(:root) { overflow:
 * hidden }`). Group opacity is a display list group around the element's marks. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_H

#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

#include "core/css/css_length.h"
#include "core/paint/display_list.h"

/* Appends to `out` the marks of outermost `svg` element `el` whose content box is `box` (x, y, width, height in
   client CSS pixels), and answers how many it appended. */
size_t svg_paint_outermost(lxb_dom_element_t *el, const CssPx box[4], DisplayList *out);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_H */
