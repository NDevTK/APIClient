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
    CLIP_CHAIN_CONTENTS,   /* and the element's own overflow clip: what is laid out inside it */
    CLIP_CHAIN_PLANE       /* the same as for its own box, but for its own `clip`: the image of the plane its transform lays it on */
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
} ClipRegion;

/* After clip_chain_ask answered true in this activation: the intersection of the chain's clipping regions into `out`,
   which the caller frees (clip_region_free), read for `asker` (the caller's site, as core/dom/element_view.h's served
   read names it). False, with nothing to free, where no box on the chain clips. */
bool clip_chain_region(lxb_dom_element_t *el, ClipChain which, ClipRegion *out, const char *asker);
void clip_region_free(ClipRegion *region);

/* The chain's links and what each cuts, by which core/paint/paint_property_tree_builder.h keeps the clips apart.
   The next box of `el`'s containing block chain (css-overflow-3 §2.3 "Scrolling Overflow"), NULL at the initial containing
   block and at the viewport. */
lxb_dom_element_t *clip_chain_containing_block(lxb_dom_element_t *el);
/* What `c`'s overflow leaves of its contents in the coordinates of `frame` (core/dom/element_view.h), a corner square where it has no curve; false where it clips neither axis. */
bool clip_chain_overflow_edge(const ElementViewFrame *frame, lxb_dom_element_t *c, ClipRRect *out, const char *asker);
/* Whether `el` is a box css-masking-1 Appendix A's `clip` clips: absolutely positioned, with a box, and a computed value other
   than `auto`. */
bool clip_chain_clips(lxb_dom_element_t *el);
/* What css-masking-1 Appendix A's `clip` leaves of `c` and of everything below it in the flat tree; false for none. */
bool clip_chain_clip_edge(const ElementViewFrame *frame, lxb_dom_element_t *c, ClipRRect *out, const char *asker);

/* Whether the client point (x, y) is inside `r`: a rectangle holds its top and left edges and not its bottom and right
   ones, so two abutting boxes do not both contain a point on their shared edge; a corner holds its curve. Decided on
   the lengths' examples. */
bool clip_rrect_contains(const ClipRRect *r, double x, double y);
/* Whether `r`'s rectangle, within `clip`'s where one is given, has an area; the corners' curves take none away. */
bool clip_rrect_has_area(const ClipRRect *r, const ClipRRect *clip);

#endif
