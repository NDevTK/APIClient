/* The clips a box's painting and hit testing are subject to, intersected, as Blink's clip property nodes state them:
 *   - css-masking-1 "Appendix A: The deprecated clip property"'s clipping region of each absolutely positioned
 *     flat-tree ancestor, the element itself included. It applies to every descendant, a `position: fixed` one whose
 *     containing block is the viewport too, as Chrome paints and hits such a box (fixture/cssclip.h).
 *   - css-overflow-3 §3.1 "Managing Overflow: the overflow-x, overflow-y, and overflow properties"'s clip of each
 *     box on the containing block chain, to its padding edge, on each axis it clips
 *     (core/layout/scroll_container.h), and to that edge's curve where it clips both (css-backgrounds-3 §4.3
 *     "Corner Clipping"). A box whose containing block is above the clipping box escapes it.
 * The region is in client coordinates, as core/dom/element_view.h answers a border box. Nothing is stored: a chain
 * is derived per ask from the running flow's cascade and layout. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_CHAIN_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_CLIP_CHAIN_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/dom/element_view.h"

struct LayoutJobDrive;

/* Which clips over an element are asked. */
typedef enum {
    CLIP_CHAIN_CSS,        /* the `clip` regions alone, which nothing below the element escapes: a stacking context's group */
    CLIP_CHAIN_BOX,        /* and the overflow clips above the element: its own backgrounds, borders and outline */
    CLIP_CHAIN_CONTENTS    /* and the element's own overflow clip: what is laid out inside it */
} ClipChain;

/* Asks the layout of every clipping box on `el`'s chain under the caller's resting drive `d` on its entered
   job: false ("not yet") when the activation must rest. */
bool clip_chain_ask(lxb_dom_element_t *el, ClipChain which, struct LayoutJobDrive *d);

/* A rectangle with rounded corners in client coordinates: x, y, width and height, and each corner's horizontal and
   vertical radius from the top left clockwise. */
typedef struct {
    CssPx rect[4];
    CssPx radii[4][2];
} ClipRRect;

/* What a chain leaves: `rect` (x, y, width, height; an empty one has a zero extent), and inside it every one of
   `rounded`, owned. An axis no box clips spans CLIP_CHAIN_UNBOUNDED on each side. */
#define CLIP_CHAIN_UNBOUNDED 33554431.0   /* LayoutUnit::Max, in whole CSS pixels */
typedef struct {
    CssPx rect[4];
    ClipRRect *rounded;
    size_t rounded_n;
    bool       parts;     /* it is cut by a box that a scroll of the window moves and `el` is not moved by, or the reverse */
} ClipRegion;

/* After clip_chain_ask answered true in this activation: the intersection of the chain's clipping regions into `out`,
   which the caller frees (clip_region_free), read for `asker` (the caller's site, as core/dom/element_view.h's served
   read names it), in the coordinates of `frame`, where the clips above the frame's root are not `el`'s: they clip the frame's
   own image. False, with nothing to free, where no box on the chain clips. */
bool clip_chain_region(const ElementViewFrame *frame, lxb_dom_element_t *el, ClipChain which, ClipRegion *out,
                       const char *asker);
void clip_region_free(ClipRegion *region);

/* Whether the client point (x, y) is inside `r`: a rectangle holds its top and left edges and not its bottom and right
   ones, so two abutting boxes do not both contain a point on their shared edge; a corner holds its curve. Decided on
   the lengths' examples. */
bool clip_rrect_contains(const ClipRRect *r, double x, double y);
/* Whether `r`'s rectangle, within `clip`'s where one is given, has an area; the corners' curves take none away. */
bool clip_rrect_has_area(const ClipRRect *r, const ClipRRect *clip);

#endif
