/* The CSS clips a box's paint and hit testing are subject to: css-masking-1 "Appendix A: The deprecated clip
 * property"'s clipping region of each absolutely positioned flat-tree ancestor of an element, the element itself
 * included, intersected. Blink's CssClip paint property node under a descriptive name: a clip applies to every
 * descendant, a `position: fixed` one whose containing block is the viewport too (Chrome for Testing
 * 155.0.8059.84 neither paints nor hits such a box outside its ancestor's clip; the reading is in the commit that
 * added this file), where an overflow clip is escaped by a box whose containing block is above it. The region is
 * in client coordinates, as core/dom/element_view.h answers a border box.
 *
 * Nothing is stored: a chain is derived per ask from the running flow's cascade and layout. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_CHAIN_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_CHAIN_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

struct LayoutJobDrive;

/* Asks the border box of every clipping box on `el`'s chain under the caller's resting drive `d` on its entered
   job: false ("not yet") when the activation must rest. */
bool clip_chain_ask(lxb_dom_element_t *el, struct LayoutJobDrive *d);

/* After clip_chain_ask answered true in this activation: the intersection of the chain's clipping regions
   (x, y, width, height; an empty one has a zero extent) into `out`, read for `asker` (the caller's site, as
   core/dom/element_view.h's served read names it). False where no box on the chain clips. */
bool clip_chain_region(lxb_dom_element_t *el, CssPx out[4], const char *asker);

#endif
