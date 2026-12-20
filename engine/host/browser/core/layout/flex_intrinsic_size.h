/* css-flexbox-1 §9.9 "Intrinsic Sizes": a flex container's min-content and max-content inline sizes, which
 * core/layout/intrinsic_size.h cannot answer because neither CSS 2.2 §9.4 formatting context lays out a flex
 * container's content.
 *
 * §9.9.1 "Flex Container Intrinsic Main Sizes" and §9.9.2 "Flex Container Intrinsic Cross Sizes" are stated in
 * main/cross axes, so the inline size is §9.9.1 for a `row` container and §9.9.2 for a `column` one, per §5.1
 * "Flex Flow Direction: the flex-direction property". §9.9.2's "row multi-line flex container cross size" is a
 * block size and unreachable from this entry.
 *
 * No flex lines are needed: this runs §9.9.1.2 "Web-compatible Intrinsic Sizing Algorithm: Max-content Size and
 * Min-content Single-line Size" (a sum of contributions) and §9.9.1.3 "Multi-line Min-content Algorithm" (a
 * maximum), not §9.9.1.1's Ideal Algorithm, which "is not web compatible". The one arm needing lines,
 * §9.9.2's multi-line column max-content cross size ("the sum of the flex line cross sizes"), crashes there.
 *
 * A job's intrinsic size record (core/layout/intrinsic_size.h) holds a container's pair, so a job computes it once. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_INTRINSIC_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_INTRINSIC_SIZE_H

#include <lexbor/dom/dom.h>

#include "core/layout/intrinsic_size.h"
#include "core/layout/layout_question.h"

/* §9.9's intrinsic inline sizes of the flex container `el`, as content-box widths in CSS pixels: the same
   pair core/layout/intrinsic_size.h answers for a block container. `el`'s computed `display` must be `flex`
   or `inline-flex` (css-flexbox-1 §3 "Flex Containers: the flex and inline-flex display values"), asserted
   here because §5's properties read off any other box answer their initial value. */
IntrinsicInlineSizes flex_intrinsic_inline_sizes(lxb_dom_element_t *el);

/* core/layout/intrinsic_size.h's ask for that pair: every item's inline sizes, or its text sequence's run,
   asked in the read's order, false ("not yet") with the walk's place held when a resting drive's line box
   items ran out first. */
bool flex_intrinsic_inline_sizes_ask(lxb_dom_element_t *el);

/* The automatic block size of flex container `el`, whose main axis is its block axis (`column` or
   `column-reverse`, asserted), as a content-box extent before CSS 2.1 §10.7's limits. css-flexbox-1 §9.2's step
   4: "The automatic block size of a block-level flex container is its max-content size", §9.9.1 "Flex Container
   Intrinsic Main Sizes"' (no flex line: only a multi-line min-content size goes to §9.9.1.3), which answers a
   single-line container. For a multi-line one Chrome 155 differs where a page sees it: it breaks the items into
   §9.3's step 5 lines against the content-box `max-height` and takes the longest line, gaps included (an
   automatic-height `flex-flow: column wrap` with `max-height: 100px` and three 40px items is 80px tall, where
   the sum clamped gives 100; engine/host/fixture/colwrap.h holds the rows). Each in-flow element item's
   automatic block size is asked first, so false is "not yet" with `*out` unwritten. Its caller is
   core/layout/block_flow.c. A stacked question (LAYOUT_Q_FLEX_MAIN_BLOCK): the ask serves the memo or pushes, so
   a nested `column` container's size is the drive's to compute and never a frame of its container's. */
bool flex_intrinsic_automatic_block_size_ask(lxb_dom_element_t *el, CssPx *out);

/* The body of LAYOUT_Q_FLEX_MAIN_BLOCK at stack entry `at`, run only by core/layout/block_flow.h's drive loop:
   asks every item's block size and answers the container's, or suspends the entry when one was deferred. */
void flex_intrinsic_main_block_question_run(LayoutQuestion q, size_t at);

#endif
