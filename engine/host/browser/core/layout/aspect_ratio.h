/* css-sizing-4 §4 "Aspect Ratios"' intrinsic sizes of a non-replaced box with a preferred aspect ratio (§4.1
 * "Preferred Aspect Ratios: the aspect-ratio property"): its inline sizes through a definite height (§4.2 "Effects of
 * Preferred Aspect Ratio on Automatic Sizes") or under the block-axis limits (§4.4 "Min/Max Size Transfers"), and a
 * flex item's block sizes through its cross size. core/layout/used_value.c holds the used sizes' own transfers. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_ASPECT_RATIO_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_ASPECT_RATIO_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/intrinsic_size.h"

/* Which pass reads the sizes. In a containing block's own intrinsic sizing (ASPECT_RATIO_CONTRIBUTION) a percentage
   padding resolves against zero (css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes") and no
   height is definite through a width; in the box's own sizing (ASPECT_RATIO_USED) the containing block is sized. */
typedef enum { ASPECT_RATIO_USED = 1, ASPECT_RATIO_CONTRIBUTION } AspectRatioPass;

/* `el`'s min-content and max-content inline sizes, content boxes, from `measured`, css-sizing-3 §5.1's pair over its
   content: both the definite height through the ratio, with `*through` true, where the height is definite before
   layout; else `measured` clamped by the transferred `min-height` and `max-height`. `measured` itself for a box
   without a preferred aspect ratio. §4.3's automatic minimum is the caller's, over `measured`, where `*through`.
   Named residual. Not covered: ASPECT_RATIO_CONTRIBUTION's percentage height in a grid area whose rows are definite
   lengths. Next: the area's extent over fixed tracks (core/layout/grid_track.h) as that basis. Absence shows as a
   grid column sized to such an item's content instead of its transferred height. */
IntrinsicInlineSizes aspect_ratio_inline_sizes(lxb_dom_element_t *el, AspectRatioPass pass,
                                               IntrinsicInlineSizes measured, bool *through);

/* The content-box block size `inline_size`, a used content-box inline size of `el`, has through `el`'s preferred aspect
   ratio, which it must have. The used paddings of both axes are read. */
CssPx aspect_ratio_block_size(lxb_dom_element_t *el, CssPx inline_size);

/* Flex item `item`'s block sizes on a `column` container's main axis, content boxes, from `content`, its content's
   height, and `inline_size`, its content-box cross size before flexing (css-flexbox-1 §9.2 "Line Length
   Determination" step 3): `*base` the inline size through the ratio, and `*floor` the larger of that and `content`
   clamped by the transferred `min-width` and `max-width`, css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items"'
   content-based minimum before its caps. A percentage `min-width` or `max-width` transfers nothing in
   ASPECT_RATIO_CONTRIBUTION. False, writing neither, without a preferred aspect ratio. */
bool aspect_ratio_item_block_sizes(lxb_dom_element_t *item, AspectRatioPass pass, CssPx inline_size, CssPx content,
                                   CssPx *base, CssPx *floor);

#endif
