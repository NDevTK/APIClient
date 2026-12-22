/* css-flexbox-1 §9.4 "Cross Size Determination"' steps 7, 8, 9 and 11 and §9.6 "Cross-Axis Alignment"'s container
 * cross-size step: a flex container's content-based cross size, and a flex item's used cross size. CSS 2.1
 * §10.6.3 stacks children; items on one line do not stack, and the line is as tall as the largest of them.
 *
 * §9.6's step reads §9.4's: "Determine the flex container's used cross size using the rules of the formatting
 * context in which it participates. If a content-based cross size is needed, use the sum of the flex lines'
 * cross sizes." The lines are §9.3's step 5 (core/layout/flex_line.h's `flex_line_members`); each is step 8's
 * maximum over its items' step 7 sizes. Step 11 is the second entry because it shares the item walk, cross
 * edges, §8.3 alignment and line size; step 9 (`align-content: stretch` on a "definite cross size") enters only
 * there, since a content-based size is asked exactly when there is none. The cross axis is whichever one §5.1
 * makes it; the physical axis comes from `flex_container_axis_is_vertical` (core/layout/flex_item.h).
 * §9 numbers steps globally, so §9.6 holds steps 13 to 16; 13, 14 and 16 place items and are not here.
 * The content-based cross size is held in the layout job's memo, whose lifetime sees no DOM write; nothing else
 * is stored (per-flow state, solver/dom_cow.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_CROSS_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_CROSS_SIZE_H

/* Cost: `flex_line_used_main_size` resolves the whole line per ask. An anonymous item asks it directly; an
   element item reaches it inside `used_value_block_level_content_px` (its `auto` height lays out line boxes at
   its used width, which routes through `uv_flex_item_main_size`). So N items cost N line resolutions plus
   this walk's own, and publishing a line from core/layout/flex_line.h would not retire the element items'
   asks; a stated main size on `used_value_block_level_content_px` would.
   Release arms: with the DFAILs compiled out, a `column` container answers a cross size where a main size was
   asked, and a stretched item of a multi-line `column` container is sized against its line's block-axis walk.
   Both are defined numbers, never a negative extent. */

#include <lexbor/dom/dom.h>

#include "core/css/css_align.h"
#include "core/css/css_length.h"
#include "core/layout/flex_line.h"
#include "core/layout/layout_question.h"

/* css-flexbox-1 §9.6 "Cross-Axis Alignment"' "If a content-based cross size is needed, use the sum of the flex
   lines' cross sizes" for `container`, as a content-box extent in CSS pixels on its cross axis. `container`
   must be a flex container (`flex_item_display_is_flex_container`) and `horizontal-tb`, and its
   cross axis must be its block axis (`row` or `row-reverse`); asserted here, since §5, §8 and §9's properties
   read off another box answer their initial values.
   The block-axis precondition is about who asks: a `column` container's cross size is a width whose formatting
   context rule, CSS 2.1 §10.3.3 "Block-level, non-replaced elements in normal flow", needs no content; a
   shrink-to-fit `column` container asks §9.9.2 "Flex Container Intrinsic Cross Sizes" instead
   (core/layout/flex_intrinsic_size.c).
   The answer is a content box (a flex line sits inside the content box); css-sizing-3 §3.3's conversion is the
   exposing caller's. Whether one is needed is the caller's reading of §9.6's conditional, not a test of the
   declaration: css-sizing-3 §3.2's `min-content`/`max-content` block size is "equivalent to its automatic
   size", so `min-height: max-content` on a container with a declared `height` asks for this number with a
   definite cross size in hand, and is right to.
   It is a layout job question (core/layout/layout_job.h's LAYOUT_Q_FLEX_CROSS), answered once per job: true
   with `*out` written when the memo holds it, else false ("not yet") with the question suspended for the
   caller's drive. */
bool flex_cross_size_content_based_ask(lxb_dom_element_t *container, CssPx *out);
/* The body of LAYOUT_Q_FLEX_CROSS (core/layout/layout_job.h's LayoutBody): each in-flow child's intrinsic inline sizes
   (its flex base size), each element item's content-based height, the baselines of the items step 8.1 collects and
   each anonymous item's line boxes asked, then the sum. */
bool flex_cross_size_question_run(LayoutQuestion q, LayoutAnswer *a);

/* css-flexbox-1 §9.4 "Cross Size Determination"' step 11: one flex item's used cross size, as a content-box
   extent in CSS pixels on `container`'s cross axis, for an item whose cross size property computes to `auto` or
   behaves as if it did. `item` is an element: the only caller, core/layout/used_value.c, is asked for
   elements; §4's anonymous item needs a used cross size only when §9.6 places it, which is unbuilt.
   A declared cross size takes step 11's "Otherwise, the used cross size is the item's hypothetical cross size",
   which is step 7 laying out "as if it were an in-flow block-level box": CSS 2.1 §10.5 "Content height: the
   'height' property" and §10.2 "Content width: the 'width' property" make the declaration the size (§10.6.3 and
   §10.3.3 solve only for `auto`). used_value.c's declared arm computes that and does not ask here.
   No clamp here: §8.3's "while still respecting the constraints imposed by min-height/min-width/max-height/
   max-width" is CSS 2.1 §10.7, run by the caller (`uv_sized` re-runs the pass with the limit).
   `container` must be `item`'s flex container in the box tree and `horizontal-tb`; either axis may be the cross
   one, but a stretched item of a multi-line container needs the block one. `horizontal-tb` keeps the one
   `vertical` bit naming both the physical edge pair (css-writing-modes-4 §7.2 "Dimensional Mapping") and the
   sizing dimension (CSS 2.1 §10.6 versus css-sizing-3 §5.1 "Intrinsic Sizes"). */
/* §9.4's steps 8 and 9 for every line of a multi-line `container`, on its cross axis: one cross size per line,
   in order, to an allocated `*sizes` the caller frees (layout_job_scratch_free); returns the line count. */
size_t flex_cross_size_lines(lxb_dom_element_t *container, CssPx **sizes);
/* What step 8 measures every line over, the LAYOUT_Q_FLEX_CROSS body's operands, asked so a caller under a
   resting drive can then read `flex_cross_size_lines` or step 11's stretched arm of a multi-line container:
   false ("not yet") with the deferred questions suspended on the current job for the caller's drive. */
bool flex_cross_size_lines_ask(lxb_dom_element_t *container);

CssPx flex_cross_size_used_item_cross(lxb_dom_element_t *container, lxb_dom_element_t *item);
/* The operands `flex_cross_size_used_item_cross` reads, asked so a caller under a resting drive can then read
   it: for a stretched item the container's inner cross size and a multi-line container's lines; for an item
   sized by step 7, nothing of the container's on a block cross axis, and on an inline one the container's
   content width and the item's css-sizing-3 §5.1 intrinsic sizes. False ("not yet") with the deferred
   questions suspended on the current job. */
bool flex_cross_size_used_item_cross_ask(lxb_dom_element_t *container, lxb_dom_element_t *item);

/* css-align-3 §6.2 "Block-Axis (or Cross-Axis) Self-Alignment: the align-self property"' resolved alignment of
   `item` in `container`: the item's computed `align-self`, or the container's `align-items` where that is
   `auto`. §4's anonymous item is `item == NULL`: "align-items sets the default alignment for all of the flex
   container's items, including anonymous flex items". */
CssAlign flex_cross_size_resolved_align(lxb_dom_element_t *container, lxb_dom_element_t *item);

/* Whether `container` stretches element item `item` (css-flexbox-1 §8.3 "Cross-axis Alignment: the align-items and
   align-self properties"): its cross size computes to `auto`, neither cross margin does, and it aligns `stretch`. */
bool flex_cross_size_item_stretches(lxb_dom_element_t *container, lxb_dom_element_t *item);
/* The single-line flex container that stretches box `el`'s `auto` height, or NULL: where that container's height is
   definite, §9.8 "Definite and Indefinite Sizes" makes `el`'s definite too. */
lxb_dom_element_t *flex_cross_size_stretching_container(lxb_dom_element_t *el);

/* The width the line boxes of §4's anonymous item `m` of `container` are laid out at: its used main size in a `row`
   container, and in a `column` one step 7's hypothetical cross size, which for its `auto` width is css-sizing-3
   §5.1 "Intrinsic Sizes"' fit-content size in the container's inner width. False ("not yet") as below. */
bool flex_cross_size_anonymous_width_ask(lxb_dom_element_t *container, const FlexLineMember *m, CssPx *out);

/* §9.4's step 7 for §4's anonymous item `m` of `container`: its line boxes laid out at that width,
   as the content height CSS 2.1 §10.6.3's first bullet gives, with `*first_baseline` and `*last_baseline` the
   distances from its top to its first and last line box's baseline (core/layout/line_box.h). The item always
   holds a line box: §4 drops a sequence of document white space. */
CssPx flex_cross_size_anonymous_lines(lxb_dom_element_t *container, const FlexLineMember *m,
                                      CssPx *first_baseline, CssPx *last_baseline);
/* The line boxes the entry above reduces, asked under a resting drive (core/layout/layout_job.h): false ("not
   yet") with the deferred questions suspended on the current job for the caller's drive. */
bool flex_cross_size_anonymous_lines_ask(lxb_dom_element_t *container, const FlexLineMember *m);

#endif
