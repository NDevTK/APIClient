/* css-sizing-3 §5.1 "Intrinsic Sizes": a box's min-content and max-content inline sizes, CSS 2.2 §10.3.5
 * "Floating, non-replaced elements"' preferred minimum width and preferred width.
 *
 * §5.1 defines them through a float ("the size it would have if it was a float given an auto preferred size in
 * that axis … and if its containing block was zero-sized", max-content "infinitely-sized") and defers: "this
 * specification does not define how to determine the sizes of floats. Please refer to [CSS2]." CSS 2.2 §10.3.5
 * is the operation: "calculate the preferred width by formatting the content without breaking lines other than
 * where explicit line breaks occur, and also calculate the preferred minimum width, e.g., by trying all possible
 * line breaks." css-sizing-3 §2.1 "Auto Box Sizes" pins the names ("this is called the 'preferred width' in
 * CSS2.1§10.3.5") and states the walk implemented: sizes "if none"/"if all" "of the soft wrap opportunities
 * within the box were taken".
 *
 * core/layout/text_run.h owns the characters (css-text-3 §4.1, §5, [UAX14]); this owns the box tree and how
 * css-sizing-3 §5.2 "Intrinsic Contributions" combines children. Answers are content-box widths; css-sizing-3
 * §3.3 "Box Edges for Sizing: the box-sizing property"' conversion is the caller's, as for §10.3.3. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_INTRINSIC_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_INTRINSIC_SIZE_H

/* Which of CSS 2.2 §9.4's formatting contexts the box establishes is asked once, over the whole child list,
   through core/layout/block_flow.h's predicate ("A block container box either contains only block-level boxes
   or establishes an inline formatting context and thus contains only inline-level boxes"): §9.4.2 sums along a
   line, §9.4.1 takes the maximum down a column, and the two share no step. The §9.4.1 arm maximises over the
   box list §9.2.1.1 "Anonymous block boxes" forces (block-level children plus one anonymous box per inline run),
   each operand css-sizing-3 §2.2 "Intrinsic Size Contributions"' outer size, using block_flow.h's
   classification and run delimitation, not `block_flow_anonymous_boxes` (which places, needing a used width
   that is a shrink-to-fit over this entry).
   A child's declared inline size applies (`is_declared_inline_sizes`, with CSS 2.1 §10.4's clamp and §3.3's
   conversion): §5.2's contribution is a float containing the child, so `width: 500px` contributes 500px.
   §5.2.1 substitutes a cyclic percentage away. §5.1's own sizes assume "an auto preferred size in that axis and
   no minimum or maximum size", so the box's own declarations are applied only in §5.2's child contribution,
   not in `intrinsic_inline_sizes`. Nothing is stored (per-flow state solver/dom_cow.h does not swap). */

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/block_flow.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_question.h"
#include "core/layout/sizing_context.h"
#include "core/layout/table_box.h"

/* CSS 2.2 §9.4.2 "Inline formatting contexts"' outer size at one side of an inline box, as used values in CSS
   pixels (the trailing side for `trailing` true): "horizontal margins, borders, and padding are respected
   between these boxes", at the box's boundaries since "inline box boundaries do not introduce a forced line
   break or soft wrap opportunity in the flow" (css-text-3 §5.5 "Line Breaking Details"). core/layout/line_box.c
   hands it to core/layout/text_run.h as an edge item at a position, never into a total.
   It is the used-value half of one property triple. css-sizing-3 §5.2.1 "Intrinsic Contributions of
   Percentage-Sized Boxes" answers a percentage two ways: "a cyclic percentage is resolved against zero for
   determining intrinsic size contributions", but "Otherwise, the percentage is resolved against the containing
   block's size", which is a line's case (its width is determined). So two entries over one triple; the
   intrinsic one is `static` in intrinsic_size.c, unreachable from a used-value site where its zero would be
   silently wrong. */
CssPx used_inline_box_edge_px(lxb_dom_element_t *el, bool trailing);

/* Which physical axis a sizing property or box edge is read on. Physical because css-writing-modes-4 §7.2
   "Dimensional Mapping" pins the sizing properties physically ("The height properties (height, min-height, and
   max-height) refer to the physical height, and the width properties (width, min-width, and max-width) refer
   to the physical width") and every edge read here is physical; a caller with a flow-relative question composes
   css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings" first (core/css/css_logical.h's
   `css_logical_axis_is_vertical`, or core/layout/flex_item.h's `flex_container_axis_is_vertical`).
   It is a required parameter of `intrinsic_declared_sizing_px` so a declared `height` cannot have the left and
   right edges subtracted. §2.2's outer size has two entries instead, since its floor applies only to a pair.
   The vertical value selects edges; `intrinsic_inline_sizes` is still the horizontal walk only
   (core/layout/intrinsic_block_size.h is the other). */
typedef enum {
    INTRINSIC_AXIS_HORIZONTAL = 0,
    INTRINSIC_AXIS_VERTICAL   = 1
} IntrinsicAxis;

/* css-sizing-3 §5.1's pair, returned together: §2.1 defines them over the same content with only soft wrap
   opportunities differing, so one walk produces both, and `min_content <= max_content` is a fact about the
   pair. */
typedef struct {
    CssPx min_content;   /* §2.1's min-content inline size — CSS 2.2 §10.3.5's "preferred minimum width" */
    CssPx max_content;   /* §2.1's max-content inline size — CSS 2.2 §10.3.5's "preferred width" */
} IntrinsicInlineSizes;

/* The intrinsic inline sizes of `el`'s box, as content-box widths in CSS pixels. The caller establishes
   nothing: every box type this walk cannot size crashes naming its section. */
IntrinsicInlineSizes intrinsic_inline_sizes(lxb_dom_element_t *el);

/* css-sizing-3 §3.2 "Sizing Values: the <length-percentage>, auto | none, stretch, min-content, max-content, and
   fit-content values"' three intrinsic keywords. In the INLINE axis each is a size of `el`'s own §5.1 pair:
   `min-content` and `max-content` its min-content and max-content size, and `fit-content` "min(max-content,
   max(min-content, stretch))". For a BLOCK size each "is equivalent to its automatic size", so the block axis
   reads them as `auto`. */
bool intrinsic_size_keyword(CssKeyword k);
/* Keyword `k`'s inline size of `el` under §2.3's two intrinsic size constraints, as content-box widths: the
   pair a §5.2 contribution takes (`fit-content` is the min-content size under a min-content constraint and the
   max-content size under a max-content one). */
IntrinsicInlineSizes intrinsic_keyword_inline_sizes(lxb_dom_element_t *el, CssKeyword k);
/* Keyword `k`'s inline size of `el` as a used content-box width, `available` being the stretch-fit content width
   `fit-content` clamps (css-sizing-3 §4.2 "Stretch-fit Sizing: filling the containing block"). */
CssPx intrinsic_keyword_inline_px(lxb_dom_element_t *el, CssKeyword k, CssPx available);

/* One of `el`'s three sizing properties on `axis`, as a content-box extent in CSS pixels for an intrinsic
   pass: true when it states a size to apply, false when it states none. `name` is `width`, `min-width` or
   `max-width` (or the `height` triple vertically) and `initial` its initial value (`auto`, `auto`, `none`), the
   only keyword admitted. `axis` is not derived from `name`: it chooses which edges css-sizing-3 §3.3 "Box Edges
   for Sizing: the box-sizing property" subtracts, and a second name table could disagree with the edges'.
   Callers compose it differently: css-sizing-3 §5.2 "Intrinsic Contributions" replaces the measurement, while
   css-flexbox-1 §9.9.3 "Flex Item Intrinsic Size Contributions" takes "the larger of its outer min-content size
   and outer preferred size".
   False is a real answer: §3.2's initial keywords state no size, and §5.2.1 "Intrinsic Contributions of
   Percentage-Sized Boxes" drops a cyclic percentage (always cyclic in an intrinsic pass). §3.2's used 0 for
   `min-width: auto` is the caller's, since css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items" overrides
   it for flex items. §3.3's conversion is applied here over the intrinsic surround. An intrinsic keyword states
   a size only where it is one number independent of the available space: `min-content` and `max-content` in the
   inline axis. `fit-content` there depends on the constraint, which is why §5.2's composition reads
   intrinsic_keyword_inline_sizes instead; in the block axis all three are `auto`. */
bool intrinsic_declared_sizing_px(lxb_dom_element_t *el, IntrinsicAxis axis, const char *name,
                                 CssKeyword initial, CssPx *out);

/* CSS 2.2 §9.4.2 "Inline formatting contexts" over one run of `el`'s content (core/layout/block_flow.h's
   `BlockFlowRun`), as content-box inline sizes in CSS pixels, styled by `el`, which an anonymous box around
   the run inherits from. Exported because CSS 2.2 §9.2.1.1 "Anonymous block boxes" (this file's §9.4.1 arm) and
   css-flexbox-1 §4 "Flex Items" (a child text sequence) both wrap a run in an anonymous box; the delimiters
   differ, the inline formatting context inside does not. A `BlockFlowRun` is `after`'s next box-tree sibling
   onward, so either caller states `[first, end)` with it.
   The run's own edges are not added: an anonymous box has initial non-inherited values ("the margins will be
   0"; §4: "the anonymous item's box is unstyleable"), so its outer size is its inner size. */
IntrinsicInlineSizes intrinsic_inline_run_sizes(lxb_dom_element_t *el, BlockFlowRun run);

/* Whether `el`'s intrinsic inline sizes, or one run's, are ready to read: false ("not yet") when the element's
   question was pushed onto the job's stack for the drive loop to compute (core/layout/layout_job.h), or when a
   resting drive's allowance ran out first, with the measurement held for the next ask. The two readers
   above are drives over these asks, so a body that can propagate "not yet" asks first and the read is served. */
bool intrinsic_inline_sizes_ask(lxb_dom_element_t *el);
bool intrinsic_inline_run_sizes_ask(lxb_dom_element_t *el, BlockFlowRun run);

/* The body of LAYOUT_Q_INTRINSIC_INLINE (core/layout/layout_job.h's LayoutBody). */
bool intrinsic_size_question_run(LayoutQuestion q, LayoutAnswer *a);

/* The pair for table box `table`, an element's (intrinsic_inline_sizes of the element) or CSS 2.1 §17.2.1's
   anonymous one, whose initial properties leave table_width.h's pair as it is; and its ask. */
IntrinsicInlineSizes intrinsic_table_inline_sizes(TableRef table);
bool intrinsic_table_inline_sizes_ask(TableRef table);

/* The max-content inline size of supplied label characters set in `el`'s box on one line: CSS 2.2 §9.4.2's line
   box over one anonymous inline of `len` UTF-8 bytes at `text`, borrowed for the life of the current job, which
   sees no DOM write (an attribute value of `el`). Held in the job's record keyed by `el`. `ask` answers false
   when a resting drive's line items are spent, and is asked ahead of a read; the plain form is the read. */
bool intrinsic_label_width_ask(lxb_dom_element_t *el, const lxb_char_t *text, size_t len, CssPx *out);
CssPx intrinsic_label_width(lxb_dom_element_t *el, const lxb_char_t *text, size_t len);

/* MenuListIntrinsicInlineSize's widest option label of drop-down box `select` (an HTML `select` that
   layout_theme_select_uses_menu_list answers), unrounded: each option's label and, for a multiple-selection box,
   its "N selected" text, measured on one line in the select's style. Held in the job's record keyed by the
   select. `ask` answers false when a resting drive's line items are spent; the plain form is the read. */
bool intrinsic_menu_list_label_width_ask(lxb_dom_element_t *select, CssPx *out);
CssPx intrinsic_menu_list_label_width(lxb_dom_element_t *select);

/* The place of a flex container's walk over its items (core/layout/flex_intrinsic_size.h's ask), held by the
   job's record below between activations: whether it began, the next member to ask, and whether every member
   is answered; and the container's pair once its read computed it (`sized`), so the job computes it once.
   Created zeroed on the first call for `el`; the record owns it. */
typedef struct {
    bool begun, answered, sized;
    LayoutCostNode ask_cost, sized_cost;   /* the walk's and the pair's nodes */
    bool again;                  /* it had a pair a write moved, `was` its digest */
    uint64_t was;
    SizingReads reads;           /* what both asked of the sizing context (core/layout/sizing_context.h) */
    lxb_dom_node_t *at;
    IntrinsicInlineSizes sizes;
} IntrinsicSizeWalk;
/* NULL ("not yet") when a question that decides whether it stands after a write was deferred. */
IntrinsicSizeWalk *intrinsic_size_walk_of(lxb_dom_element_t *el);
static inline uint64_t intrinsic_sizes_digest(IntrinsicInlineSizes s)
{
    return layout_digest_px(layout_digest_px(1, s.min_content), s.max_content);
}

/* A layout job's intrinsic size record: one held measurement per run of a container and one held walk per
   container's §9.4.1 stack, owned by the job and released with its memo, whose lifetime sees no DOM write.
   An ask finds its entry answered (`served`), creates it (`built`) or continues it (`resumed`); `release`
   asserts the three sum to `asks` and frees every entry. */
struct IsEntry;
typedef struct {
    struct IsEntry *tab;   /* a power-of-two table, NULL with `cap` 0 before the first entry */
    size_t          cap, used;
    long long       asks, served, built, resumed;
} IntrinsicSizeRecord;
void intrinsic_size_record_release(IntrinsicSizeRecord *r);
/* Releases every answered run and label entry, whose answer is two numbers, and keeps its key paid with the
   context reads its activations made; walk entries (a stack's, a flex container's, a table's) and measurements in
   progress stay. The ask of a paid key is served, as the job's no-pressure twin's was, and re-derives the answer
   in a residency span on a drive nested at the ask. */
void intrinsic_size_record_shed(IntrinsicSizeRecord *r);

/* The outer size of `el`'s box over inner sizes the caller computed. css-sizing-3 §2 "Terminology": an outer
   size is "the margin-box size of a box", an inner size "the content-box size of a box"; §2.2 "Intrinsic Size
   Contributions" makes it every contribution's operand, "auto margins are treated as zero". css-sizing-3 §5.2.1
   resolves a cyclic percentage on the six edge properties against zero.
   The inner sizes are an argument because css-flexbox-1 §9.9.3 caps, floors and clamps before the outer step;
   that commutes because every operand is one item's size taking the same edge sum.
   §2.2's floor is applied here ("if the ideal max-content contribution would be smaller than the min-content
   contribution (e.g. due to the use of negative margins), the effective max-content contribution is floored by
   the min-content contribution"), so neither inner size is asserted ordered.
   `el` is NULL for an anonymous box, whose edges are zero (CSS 2.2 §9.2.1.1: "the margins will be 0";
   css-flexbox-1 §4: "the anonymous item's box is unstyleable, since there is no element to assign style rules
   to"), so callers cannot substitute the container's edges. */
IntrinsicInlineSizes intrinsic_outer_contribution(lxb_dom_element_t *el, IntrinsicInlineSizes inner);
/* Whether `el` is css-sizing-3 §5.1's "undefined case of a replaced element whose height and width both behave as
   auto" with a preferred aspect ratio and no natural size. */
bool intrinsic_is_ratio_only(lxb_dom_element_t *el);
/* `intrinsic_inline_sizes` as a contribution to a containing block being sized reads them: with no definite available
   space, a replaced box with a preferred aspect ratio, no natural size and no <length> minimum takes zero, as Chrome
   155 does (a float around `<video style="aspect-ratio: 2">` is 0px wide), where css-sizing-3 §5.1 "Intrinsic Sizes"
   says "an inline size matching the corresponding dimension of the initial containing block". */
IntrinsicInlineSizes intrinsic_contribution_inline_sizes(lxb_dom_element_t *el);
/* `el`'s border and padding on `axis` at css-sizing-3 §5.2.1's zero basis, which is wrong at any used-value site. */
CssPx intrinsic_border_padding(lxb_dom_element_t *el, IntrinsicAxis axis);

/* css-sizing-3 §5.2 "Intrinsic Contributions" of `el`'s box: its min-content and max-content contributions,
   §5.1's measurement with the box's own `width`, `min-width` and `max-width` applied and then §2.2's outer
   size. A body that can propagate "not yet" asks `intrinsic_inline_sizes_ask(el)` first. */
IntrinsicInlineSizes intrinsic_inline_contributions(lxb_dom_element_t *el);

/* css-sizing-3 §2.2's outer size of `el`'s box in the vertical axis over an inner size the caller computed: top
   and bottom margin, border and padding, each at §5.2.1's zero basis. One number because a block size has one
   intrinsic size (css-sizing-3 §3.2: "for a box's block size, unless otherwise specified, this is equivalent to
   its automatic size"; core/layout/intrinsic_block_size.h measures it). A separate entry, not an axis parameter
   on the pair: §2.2's floor would compare a number with itself. The edge arithmetic is shared (`IS_EDGE`'s two
   rows). `el` is NULL for an anonymous box, with zero edges as above. */
CssPx intrinsic_outer_block_contribution(lxb_dom_element_t *el, CssPx inner);

#endif
