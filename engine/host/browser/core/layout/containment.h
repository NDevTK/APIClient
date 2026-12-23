/* css-contain-2 §3 "Types of Containment": which containment types are in effect on an element's principal
 * box. The computed `contain` (core/css/css_computed_value.h's `css_computed_contain`) and the containment a
 * computed `container-type` applies name the types the author asked for; each type's section then lists the boxes on which it "has no effect", and this component
 * applies those lists, so every reader asks whether a type is in effect rather than what was declared.
 *
 * Style containment (§3.4) is not answered here: it scopes counters and quote depth, and
 * core/layout/counters_attachment_context.c crashes on it where it would scope a counter. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_CONTAINMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_CONTAINMENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

/* §3.1 "Size Containment": `el`'s box is a size containment box, whose intrinsic sizes in both axes are
   "determined as if the element had no content". */
bool containment_size(lxb_dom_element_t *el);

/* §3.2 "Inline-Size Containment" or §3.1: `el`'s inline-axis intrinsic sizes are determined as if it had no
   content. True wherever `containment_size` is. */
bool containment_inline_size(lxb_dom_element_t *el);

/* CSS Conditional 5 §5.1: a `size` or `inline-size` query container "establishes an independent formatting
   context", on a principal box that can establish one (not where §3's shared exclusions put it out of reach). */
bool containment_query_container_formatting_context(lxb_dom_element_t *el);

/* §3.3 "Layout Containment": `el`'s box is a layout containment box. It establishes an independent formatting
   context and both positioning containing blocks, creates a stacking context, has no baseline for anything
   outside it, and its overflow is ink overflow where `overflow` is `visible` or `clip`. */
bool containment_layout(lxb_dom_element_t *el);

/* §3.5 "Paint Containment": `el`'s box is a paint containment box. Its contents are clipped to its overflow
   clip edge, and it establishes an independent formatting context and both positioning containing blocks and
   creates a stacking context. */
bool containment_paint(lxb_dom_element_t *el);
/* Whether §3.3's and §3.5's containment would take effect on `el` were it declared: neither "has an effect"
   on the boxes those sections exclude. */
bool containment_layout_paint_applies(lxb_dom_element_t *el);

/* §2 "Strong Containment: the contain property": "when any containments are active on either the HTML html or
   body elements, propagation of properties from the body element to the initial containing block, the
   viewport, or the canvas background, is disabled." Whether that holds for document `doc`. */
bool containment_disables_body_propagation(const lxb_dom_node_t *doc);
/* Whether the root element alone settles it: no style of the body is read then, which where the root is a query container
   waits for the root's size, and so for the window's bars that the body's `overflow` would be asked for. */
bool containment_root_disables_body_propagation(const lxb_dom_node_t *doc);
/* The body element of `doc` whose properties are propagated, NULL where there is none, it has no box, or containment disables
   it: the one door to the body for a question of the window. */
lxb_dom_node_t *containment_propagating_body(const lxb_dom_node_t *doc);

#endif
