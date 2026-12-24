/* Which elements an SVG document fragment renders: SVG 2 §5.5 "The ‘use’ element" and §5.6.3 "The ‘switch’ element". Read by the
 * painter (core/paint/svg_paint.c), by what a write may reach (core/css/css_property_consumer.c) and by the bounding boxes (core/layout/svg_bounding_box.c), so an element is drawn where it is
 * measured. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_STRUCTURE_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_STRUCTURE_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

/* Whether `n`, which may be NULL, is an element in the SVG namespace. */
bool svg_structure_is_element(const lxb_dom_node_t *n);

/* Whether SVG element `el` is one of those drawn where they stand: what is in a mask, a pattern, a gradient, a marker or a clipping
   path (SVG 2 §3.2.1 "Definitions"' never-rendered elements) is drawn where it is referenced. */
bool svg_structure_is_in_place(const lxb_dom_element_t *el);

/* The element `use` renders, NULL for none: §5.5 "If the referenced element that results from resolving the URL is not an SVG
   element, then the reference is invalid and the ‘use’ element is in error", as it is for an ancestor of the use element. A
   reference that is circular through another use element is for the walk that follows both. */
lxb_dom_element_t *svg_structure_use_target(lxb_dom_element_t *use);

/* The child `sw` renders, NULL for none: the first whose conditional processing attributes (§5.6) evaluate to true. */
lxb_dom_element_t *svg_structure_switch_child(lxb_dom_element_t *sw);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_STRUCTURE_H */
