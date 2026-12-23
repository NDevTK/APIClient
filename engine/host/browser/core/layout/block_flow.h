/* CSS 2 §9.4.1 "Block formatting contexts" and CSS 2.1 §8.3.1 "Collapsing margins" — THE BOX TREE, which is
 * the one walk two members of this directory were each waiting on separately.
 *
 * ONE SUBPROBLEM, TWO ANSWERS, WHICH IS WHY THIS IS ONE COMPONENT AND NOT TWO. core/layout/flow_position.c's
 * non-root crash and core/layout/used_value.c's `height: auto` crash both named the SAME missing thing in the
 * same words — "the distance from its top content edge to the bottom margin edge of the last in-flow child"
 * (§10.6.3) and "boxes are laid out one after the other, vertically, beginning at the top of a containing
 * block" (§9.4.1) — because a box's y IS the running offset the height walk already computes and the height IS
 * where that offset ends up. Building them apart would be two walks over one child list that can disagree
 * about where a margin collapsed, so there is one walk and it answers both.
 *
 * §8.3.1 IS THE ALGORITHM, NOT A CORRECTION TO IT. "The vertical distance between two sibling boxes is
 * determined by the margin properties" is §9.4.1's whole placement rule, and the very next sentence is
 * "vertical margins between adjacent block-level boxes in a block formatting context collapse" — so a walk
 * that adds margins and then subtracts a collapse is a walk that had the rule wrong. What travels through the
 * walk is therefore not a number but §8.3.1's ADJOINING RUN: the set of margins that have met without a line
 * box, clearance, padding or border between them, whose collapsed width is "the maximum of the collapsing
 * margins' widths" with, "in the case of negative margins, the maximum of the absolute values of the negative
 * adjoining margins deducted from the maximum of the positive adjoining margins". That reduction is two
 * running maxima, so a run is two lengths and nothing else and it merges associatively — which is what lets the
 * SAME structure carry a run upward out of a child, downward out of a child, and through a child that
 * collapses through entirely.
 *
 * A RUN LEAVING THE BOX IS THE ONLY DIFFERENCE BETWEEN §10.6.3 AND §10.6.7, AND IT IS THE SPEC'S OWN.
 * §8.3.1's third and first adjoining pairs make a box's top margin adjoin its FIRST in-flow child's, and its
 * bottom margin adjoin its LAST in-flow child's — but only when nothing separates them, which is "no line
 * boxes, no clearance, no padding and no border", and only when the box does not establish a new block
 * formatting context (§8.3.1's own note: "margins of elements that establish new block formatting contexts …
 * do not collapse with their in-flow children"). When the run DOES escape, the child's top border edge is at
 * the box's own top content edge and the margin contributes nothing INSIDE the box — which is exactly
 * §10.6.3's "the bottom border edge of the last in-flow child whose top margin doesn't collapse with the
 * element's bottom margin" read from the other end. When it does NOT escape, the same walk measures from the
 * child's top MARGIN edge to the last child's bottom MARGIN edge, which is §10.6.7's rule verbatim. So the two
 * sections are one walk under two boolean flags, and the flags are a fact about the box (§9.4.1's list of
 * what establishes a formatting context, §8.3.1's list of what separates two margins), never a mode this
 * component picks.
 *
 * WHAT IS DELIBERATELY NOT BUILT, AND WHY EACH IS A CRASH AND NOT A ZERO. The smallest box model that answers
 * CSSOM VIEW §6 and §7 for the documents this engine parses is BLOCK FLOW: a block container whose in-flow
 * children are all block-level, over the used values core/layout/used_value.h already computes. Everything
 * else names its own section and aborts, because a zero from an unimplemented box passes a presence test and
 * is indistinguishable from a real one:
 *   - INLINE-LEVEL CONTENT is §9.4.2's inline formatting context and core/layout/line_box.h's, which this
 *     walk ROUTES TO rather than measures: §9.2.1 makes the two exclusive ("either contains only block-level
 *     boxes or establishes an inline formatting context"), so the choice is made once over the whole child
 *     list and each algorithm then sees only its own boxes. A container holding BOTH is not a third case and
 *     not an absence: §9.2.1.1 "Anonymous block boxes" says "if a block container box … has a block-level box
 *     inside it …, then we force it to have only block-level boxes inside it", so this walk iterates the BOX
 *     list that forcing produces — each maximal run of inline-level children wrapped in one anonymous block
 *     box whose height is §10.6.3's over line_box.h's line boxes and whose every other property is a constant
 *     the section fixes ("the margins will be 0"). That generation is a box-tree step and lives at the top of
 *     this walk, where the same list css-display-3 §2.5 "Box Generation: the none and contents keywords"'
 *     `contents` flattening will one day be spliced into.
 *   - A FLOAT in the formatting context does NOT stop this walk, and the sentence that stood here said it did.
 *     It read that `it is not enough to note that §10.6.3 ignores floats`, which is the right caution and the
 *     wrong conclusion: CSS 2.2 §9.5 "Floats" states this stack's answer in its own words — "Since a float
 *     is not in the flow, non-positioned block boxes created before and after the float box flow vertically
 *     as if the float did not exist" — so a float changes NEITHER a position on this stack NOR §10.6.3's
 *     height, which ignores it by name. It is rewritten rather than dropped because the two things it named
 *     as consequences are exactly the two that survive, and a reader who re-derives
 *     `one float invalidates every collapse below it` from them will re-propose the blanket refusal:
 *     §9.5.2's `clear` on a box of this stack introduces
 *     CLEARANCE, which §8.3.1 makes non-adjoining and which is measured from the float's bottom outer edge; and
 *     §10.6.7's own rule reaches a floating descendant's bottom margin edge for a container that ESTABLISHES a
 *     formatting context and whose height is `auto`. Both read core/layout/float_placement.h in block_flow.c,
 *     and the THIRD — §9.4.2's line boxes shortened beside the float — is
 *     refused in core/layout/line_box.c over the CONTEXT rather than here over a child list.
 *   - A FLEX or GRID container's height is its own spec's, not §10.6.3's walk, and a container whose children
 *     this walk placed would be a wrong number rather than an absent one.
 *   - A TABLE is CLASSIFIED and not measured, and the two halves are deliberately in different places. CSS 2.1
 *     §17.4 Tables in the visual formatting model puts a TABLE WRAPPER BOX on this stack — "the table
 *     generates a principal block box called the table wrapper box that contains the table box itself and any
 *     caption boxes" — and that box is block-level, establishes a block formatting context, and carries the
 *     table element's `margin-*`, so the CHILD CLASSIFICATION is answered here like any other block-level box
 *     (core/layout/table_wrapper.h owns §17.4's declaration split). Its HEIGHT is §10.6.3's over the caption
 *     boxes and the table box, and it is MEASURED in `bf_box` rather than walked, because with no caption that
 *     walk has a closed form: §17.4 gives the wrapper the INITIAL value of every non-inherited property and
 *     gives the table box the initial `margin-*`, so there is nothing to collapse and the wrapper's height is
 *     the table box's border-box height. A caption makes it a real walk and `bf_box` refuses it, naming the one
 *     number that walk still lacks. Read the site rather than this line — it is a header nothing re-checks, and
 *     it said the walk simply stopped here until the day §17.5.3 was built.
 *   - An OUT-OF-FLOW child is not a gap at all: §10.6.3 states outright that "absolutely positioned boxes are
 *     ignored", so skipping one is the rule running, and the box's own position is §9.3.2's over a STATIC
 *     POSITION THIS WALK NOW PROVIDES — `block_flow_static_child_top` below, which reads the running position
 *     out at the skipped child's content position and puts nothing on the stack. The two facts are not in
 *     tension and the entry is what keeps them from becoming so: the child contributes nothing to this box's
 *     height, AND where it would have gone is a reading of the very walk that decided to skip it.
 *
 * WHAT IS HELD, AND FOR HOW LONG. A layout is per-flow state, so nothing here outlives a layout job
 * (core/layout/layout_job.h): §9.4.1's contribution of a box is a question the job memoizes for its own
 * lifetime, and the job is one member call's (it rests only inside that flow's own call, where the flow writes
 * nothing). Every other
 * answer is derived per read from the running flow's own tree and cascade.
 *
 * A HEIGHT IS A `CssPx` FOR used_value.h's REASON AND THE PROPAGATION IS FREE. Every operand of the walk is
 * already a used value carrying the set of environment facts it derives from — a percentage margin resolves
 * against the containing block's WIDTH (§8.3, and "note that this is true for 'margin-top' and 'margin-bottom'
 * as well"), which bottoms out in the initial containing block; a border width carries the device pixel ratio.
 * So an auto height computed here is a joint function of whatever its children's margins and borders were
 * functions of, and css_length.h's arithmetic unions those sets without this file deciding anything. A box
 * whose whole subtree is author-pinned comes out with the empty set and is CONCRETE, which is the correct
 * answer and not a lost domain: viewport.h's test is whether the model PICKED a value out of a range the
 * environment leaves free, and a stack of declared heights is not that. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_BLOCK_FLOW_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_BLOCK_FLOW_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_display.h"
#include "core/css/css_length.h"
#include "core/layout/layout_question.h"
#include "core/layout/box_tree.h"
#include "core/layout/table_box.h"

/* CSS 2.1 §9.2.1's BLOCK CONTAINER BOX, decided from a computed `display` and from nothing else — the box
   §9.4.1's formatting context is stated over, and the box §10.1's second case looks for when it walks for a
   containing block. It is exported because BOTH of those callers ask it and the list is not "everything
   block-level": an `inline-block` is a block container and is not block-level, and a TABLE box is block-level
   and is not a block container (§17.4 makes the CELL and the CAPTION the block containers inside one). */
bool block_flow_display_is_block_container(CssDisplay display);

/* CSS 2.2 §9.2.2.1 "Anonymous inline boxes"'s white-space rule for one text child of a block container: "White
   space content that would subsequently be collapsed away according to the 'white-space' property does not
   generate any anonymous inline boxes". False is a run its element's `white-space` collapses away; true is a run
   that generates an anonymous inline box. It classifies and measures nothing.
   It is exact between block-level boxes, where no line holds the run: §9.2.1.1's run enumeration, css-tables-3's
   table children and CSSOM View §2's scrolling area ask it. A walk inside an inline formatting context
   (core/layout/line_box.c, core/layout/intrinsic_size.c) does not, because there css-text-3 §4.1.1's collapsing
   and §4.1.2's trimming decide over the whole context, and a space between two inline-blocks survives.
   It takes no element: the `white-space` it reads is the text node's flat-tree parent's, which css-display-3 §2.5
   "Box Generation: the none and contents keywords" makes differ from the box-tree container a walk enumerates
   when a `display: contents` element stands between them ("property inheritance [is] not affected"). */
bool block_flow_text_child_generates_box(const lxb_dom_node_t *text);

/* The same rule over the text sequence of `el` (core/layout/box_tree.h's `box_tree_text`: an input button's
   label or a generated box's `content` text), whose characters are `el`'s contents and whose `white-space` is
   `el`'s own. */
bool block_flow_text_sequence_generates_box(lxb_dom_element_t *el);

/* THE CHARACTER HALF OF THE RULE ABOVE, ON ITS OWN: is every character of this text node one css-text-3 §4
   "White Space Processing Rules" gives to the `white-space` property — a space, a tab, a line feed or a
   carriage return — and therefore NOT U+000C FORM FEED, which that section makes a visible glyph and [UAX14]
   makes a forced break.
   IT IS SPLIT OUT BECAUSE TWO SECTIONS ASK IT AND ONLY ONE OF THEM READS A DECLARATION. CSS 2.2 §9.2.2.1
   "Anonymous inline boxes" removes such a run only where the `white-space` property "would subsequently"
   collapse it away, which is the predicate above; css-flexbox-1 §4 "Flex Items" removes a text sequence made
   only of these characters UNCONDITIONALLY — "if the entire text sequences contains only document white space
   characters (i.e. characters that can be affected by the white-space property) it is instead not rendered" —
   and its parenthesis is a definition of the CHARACTER SET rather than a condition on the property. So the two
   consumers share the set and disagree about the declaration, which is exactly the shape that must be one
   function and two callers: a second copy of the set is one document with two ideas of what its white space
   is, and the FORM FEED line above is the derivation that would drift. */
bool block_flow_text_is_all_document_white_space(const lxb_dom_node_t *text);

/* The same character question over a box-tree member that holds characters: a text node, or a text sequence
   (core/layout/box_tree.h's `box_tree_text`). */
bool block_flow_member_is_all_document_white_space(BoxTreeChild member);

/* ---- ONE CHILD NODE'S BOX, CLASSIFIED --------------------------------------------------------------------
   CSS 2 §9.2 "Controlling box generation" decides whether a child of a block container generates a box at all,
   §9.3.1 "Choosing a positioning scheme: 'position' property" and §9.5 "Floats" decide whether that box is in
   the container's NORMAL FLOW, and §9.2.1 "Block-level elements and block boxes" / §9.2.2 "Inline-level
   elements and inline boxes" decide its LEVEL. This is those three questions' ONE answer for one child, and
   every walk over a block container's children needs it before it can do anything else.
   IT ANSWERS AND IT NEVER REFUSES, which is the whole of why it can be shared. A value here is a FACT about
   the child — the four are exhaustive over §9.2's box types — and what each caller DOES with a fact is the
   caller's own section: §10.6.3's height walk, css-sizing-3 §5.2 "Intrinsic Contributions"' maximum and CSSOM
   VIEW §2's scrolling area each meet a FLOAT with a different missing capability and a different sentence to
   say about it. A classification that crashed for one of them would report ITS line and ITS remedy for every
   caller, which is a crash whose reader has nowhere to apply the instruction: a `DCHECK` stamps the line it is
   WRITTEN at, so a refusal inside a shared helper names the helper for callers it has never heard of.
   THE CRASHES THAT REMAIN INSIDE IT ARE ABOUT BOX GENERATION AND ARE THEREFORE EVERY CALLER'S, and that is the
   line: a `display: contents` splice, a misparented table-internal box and an unmodelled `display` are each a
   BOX TREE this list is not yet, so the thing to build is this enumeration and the site is this entry.
   NO_BOX FOLDS TWO FACTS AND THE FOLD IS THE ANSWER'S OWN QUESTION. A comment generates no box at all; an
   absolutely positioned element generates one that is not in this container's flow — §9.3.1: "Absolutely
   positioned boxes are taken out of the normal flow. This means they have no impact on the layout of later
   siblings." Both are "not a member of this box's in-flow child box list AND contributing nothing to it", which
   is the question every caller asks. A FLOAT is not folded in with them because it fails only the first half:
   §9.5 "Floats" takes it out of the flow — "since a float is not in the flow, non-positioned block boxes
   created before and after the float box flow vertically as if the float did not exist" — and then the SAME
   sentence goes on to say it still changes the result, "however, the current and subsequent line boxes created
   next to the float are shortened as necessary to make room for the margin box of the float". A caller that
   treated it as a NO_BOX would silently drop a box every one of its sections still counts. */
typedef enum {
    BLOCK_FLOW_CHILD_NO_BOX = 0,  /* §9.2 generates none, or §9.3.1 takes it out of flow: contributes nothing */
    BLOCK_FLOW_CHILD_BLOCK,       /* §9.2.1's in-flow BLOCK-LEVEL box */
    BLOCK_FLOW_CHILD_INLINE,      /* §9.2.2's in-flow INLINE-LEVEL content */
    BLOCK_FLOW_CHILD_FLOAT,       /* §9.5's float: out of flow, and still counted by every caller's section */
    BLOCK_FLOW_CHILD_OUTSIDE_MARKER /* css-lists-3 §3.5's `outside` marker box: see below */
} BlockFlowChildKind;

/* THE OUTSIDE MARKER IS A FIFTH KIND AND NOT A NO_BOX, because it HAS a box — css-lists-3 §3.5's `outside`
   arm: "the marker box is a block container and is placed outside the principal block box". So it is neither
   block-level nor inline-level content of the principal box and contributes nothing to its in-flow layout,
   while a painter still owes it marks. §3.5 leaves the rest undefined ("The size or contents of the marker box
   may affect the height of the principal block box and/or the height of its first line box … this
   interaction is also not defined"). An `inside` marker is §3.5's "inline element at the start of the list
   item’s contents", a member like a ::before box. `child` is a member of `parent`'s core/layout/box_tree.h sequence. */
BlockFlowChildKind block_flow_child_kind(lxb_dom_element_t *parent, BoxTreeChild child);

/* ---- CSS 2.2 §9.5 "Floats"' population, asked by a box that is not the float -------------------------------
   Every float of the block formatting context `el`'s contents are laid out in, in document order: a newly
   allocated array at `*v` (the caller frees with `layout_job_scratch_free`; NULL with `*n` 0 for none). The context is a fact about a formatting
   context, not a child list: §9.5.1 scopes its rules to "other elements in the same block formatting context as
   the float", and §10.6.7 counts "only floats that participate in this block formatting context". It is `el`'s
   contents' context (`block_flow_context_root`), and the walk down skips every subtree that establishes its own,
   so a float inside an absolutely positioned box, another float, an `inline-block` or a `table-cell` is in that
   box's context. It walks the whole context once per job, held per context root in the current job's placement
   record (core/layout/flow_placement.h). False ("not yet") when a resting drive spent its allowance
   (core/layout/layout_job.h's layout_job_allowance_spent), with its place held for the next ask. */
bool block_flow_context_floats_ask(lxb_dom_element_t *el, lxb_dom_element_t ***v, size_t *n);

/* Whether node `a` precedes node `b` in tree order (an ancestor precedes its descendants): the order §9.5.1's
   "earlier in the source document" reads. */
bool block_flow_node_precedes(const lxb_dom_node_t *a, const lxb_dom_node_t *b);
/* How many of the `n` floats `v`, in tree order as the ask above gives them, precede node `of`: the first ones. */
size_t block_flow_floats_before(lxb_dom_element_t *const *v, size_t n, const lxb_dom_node_t *of);

/* The box whose block formatting context `el`'s contents are in: `el` itself where it establishes one (CSS 2.2
   §9.4.1's list), else its nearest ancestor that does, else the root element. */
lxb_dom_element_t *block_flow_context_root(lxb_dom_element_t *el);

/* ---- CSS 2.2 §9.2.1.1 "Anonymous block boxes"' BOX LIST, IN CONTENT ORDER --------------------------------
   A block container's box list is not a partition of its child nodes and the section says so outright: an
   inline box holding an in-flow block-level box "is broken around the block-level box …, splitting the inline
   box into two boxes (even if either side is empty)", and "the block-level box becomes a sibling of those
   anonymous boxes" — so ONE child node can yield THREE boxes on §9.4.1's stack. Its own worked example spells
   them: "a block box representing the BODY, containing an anonymous block box around C1, the SPAN block box,
   and another anonymous block box around C2".
   SO THE LIST IS ENUMERATED OVER THE CONTAINER'S CONTENT: its descendants in document order, with an in-flow
   INLINE BOX transparent — §9.2.2 "Inline-level elements and inline boxes"' own distinction, since "a
   non-replaced element with a 'display' value of 'inline' generates an inline box" while an ATOMIC
   inline-level box "participate[s] in [its] inline formatting context as a single opaque box" and keeps its
   block-level children to itself. The two entries below are the whole enumeration: the BLOCK-LEVEL boxes in
   order, and the step between content positions. Everything strictly between two consecutive block-level
   boxes is one ANONYMOUS BLOCK BOX, and the range before the first and after the last are the same shape.
   THE STEP DESCENDS ONLY INTO AN INLINE BOX THAT BREAKS, which is an equivalence and not an optimisation: the
   walk exists to find the positions at which the box LIST changes, and an inline box with no in-flow
   block-level box inside it changes it nowhere. A consumer that must reach the CONTENT of such a box descends
   on its own — what it must not do is delimit on its own, which is the one document with two box trees this
   header keeps warning about. That step is therefore NOT exported: a caller holding it would be holding half
   a delimitation, and the one entry below is the whole of what a box list is.
   The next block-level box strictly after `after`, as its position node (box_tree.h's box_tree_member_at), or
   NULL; `after == NULL` starts at the beginning of `el`'s content. Seeding each call with the last answer
   enumerates §9.2.1.1's block-level boxes in order, and each range between two answers, before the first and
   after the last, is one anonymous block box. `after` is exclusive so the loop cannot stand still, and each call
   scans only forward, so the enumeration costs one pass over the content. */
lxb_dom_node_t *block_flow_next_block_box(lxb_dom_element_t *el, lxb_dom_node_t *after);


/* ONE OF §9.2.1.1's ANONYMOUS BLOCK BOXES, AS A RANGE OF ITS CONTAINER'S CONTENT — the two consecutive answers
   of the enumeration above that bracket it, either of which may be NULL for the start or the end of the
   content. It is a TYPE and not two arguments for one reason: every entry that measures, fills or places such
   a box takes exactly this pair, so a caller that hands one of them a SIBLING range — which is what every one
   of them used to take — must fail to COMPILE rather than start one node late and answer a plausible number.
   `after` IS EXCLUSIVE AND IS NOT "the run's first node", and the difference is §9.2.1.1's own "even if either
   side is empty". A run that follows a break inside an inline box may contain NOTHING — `<div><a>t<div>x</div>
   </a>tail</div>` gives the `<a>` a second fragment with no content — and that fragment still carries the
   box's closing edge, under "the border would be drawn around C1 (open at the end of the line) and C2 (open at
   the start of the line)". There is no node at that position, so only the break can name it. Naming the break
   also names the OPEN ANCESTORS the run inherits, whose opening edges belong to an earlier box.
   A SIBLING RANGE IS THE DEGENERATE CASE AND NEEDS NO SECOND SHAPE: `{ first->prev, end }` is the half-open
   range `[first, end)` whenever `first` is a member of the container's own box-tree child sequence, because
   this pair is read as `after`'s next BOX-TREE sibling inside `after`'s BOX parent. css-flexbox-1 §4 "Flex
   Items"' child text sequence is delimited that way and is expressed like that at its own call site.
   THAT SENTENCE READ `next sibling inside after's parent` AND IS REWRITTEN RATHER THAN DELETED, because the
   DOM reading is the one a caller composing `first->prev` re-derives and the two agree for every tree
   css-display-3 §2.5 "Box Generation: the none and contents keywords" has not spliced. Where it has, `->prev`
   names a node in a different box's sequence and the composed range is a range in no box's content: a caller
   delimiting one that way must take the member BEFORE `first` in the sequence core/layout/box_tree.h answers,
   which is why that composition belongs at a site that can state which box it is enumerating. */
typedef struct {
    lxb_dom_node_t *after;   /* the in-flow block-level box this run FOLLOWS; NULL is the start of the content */
    lxb_dom_node_t *end;     /* the one it ENDS BEFORE; NULL is the end of the content */
} BlockFlowRun;

/* WHERE ONE OF THOSE RUNS BEGINS, AS THE PAIR `after` NAMES THAT A FIRST NODE CANNOT: the first position of the
   run's content, and the ELEMENT whose fragment the run continues. §9.2.1.1 breaks an inline box around an
   in-flow block-level box, "splitting the inline box into two boxes (even if either side is empty), one on each
   side of the block-level box(es)", so a run that follows such a break BEGINS inside that box with no opening
   edge of its own — the edge belongs to the fragment on an earlier anonymous block box — and may hold NO NODE
   at all while still carrying the box's closing edge. `open` is what says which box that is; it is the
   CONTAINER itself for a run that follows no break, which is the same answer read off `after == NULL`.
   IT IS ONE ENTRY BECAUSE THE QUESTION WAS SPELLED FOUR TIMES AND THE SPELLING IS THE DOOMED ONE. Every
   caller composed it as `run.after == NULL ? el->first_child : run.after->next` beside
   `run.after == NULL ? el : run.after->parent`, which reads `after` AS A SIBLING BOUND — and that is exactly
   what css-display-3 §2.5 "Box Generation: the none and contents keywords"' splice makes wrong, since "the
   element must be treated as if it had been replaced in the element tree by its contents" puts a run's first
   position inside an element that generates no box, whose DOM next sibling is a position in NO box's content.
   Four copies of that spelling are four places the splice has to be taught and four chances for two of them to
   disagree about where one box's content starts; one entry is one place. The CALLERS ARE THE FILL, THE TWO
   MEASUREMENTS AND THE PAINT of one formatting context — core/layout/line_box.c, core/layout/intrinsic_size.c,
   core/layout/block_flow.c's own box-generation test and core/paint/box_paint.c — which is exactly the set CSS
   2.1 §E.2's step 7.2.1 already asserts agreement between, so a fifth reading of where a run starts was a way
   for that assert to fire about a document rather than about a defect. The DCHECK two of them carried about
   `after`'s parent is here for the same reason — it was one precondition stated twice.
   THIS PAIR USED TO CARRY A RESIDUAL SAYING EACH WALK STILL STEPPED THROUGH THE RUN WITH `->next`, AND IT IS
   REWRITTEN RATHER THAN DELETED because the reading it warned against is the one a reader re-derives from the
   struct: `at` looks like a node whose successor is `at->next`, and it is not. The step is the ENTRY BELOW and
   the position it answers is a position in core/layout/box_tree.h's spliced sequence. */
typedef struct {
    BoxTreeChild at;          /* the run's first content position — a list item's marker member where the run
                                 opens its content; the end where the run holds no member at all */
    lxb_dom_element_t *open;  /* the box whose fragment it continues — the container where it follows no break */
} BlockFlowRunStart;

BlockFlowRunStart block_flow_run_start(lxb_dom_element_t *el, BlockFlowRun run);

/* THE NEXT POSITION IN THE RUN AFTER `at`, INSIDE THE FRAGMENT `open` — NULL at the end of that fragment's own
   content, which is where a walk over a run STEPS OUT of `open` and continues after it in ITS box parent.
   IT IS THE SECOND HALF OF THE PAIR ABOVE AND EXISTS FOR THE SAME REASON: css-display-3 §2.5 "Box Generation:
   the none and contents keywords" makes "the element … be treated as if it had been replaced in the element
   tree by its contents", so the position after a node inside a `contents` element is OUTSIDE that element and
   `at->next` is a position in no box's content. Four walks step one run — the FILL, the two MEASUREMENTS and
   the PAINT — and a step spelled at each of them is four places §2.5 has to be taught and four chances for two
   of them to disagree about what one box's content holds, which is the very set CSS 2.1 §E.2's step 7.2.1
   already asserts agreement between.
   IT IS A NAMED ENTRY AND NOT A DIRECT CALL TO `box_tree_next_sibling` AT EACH WALK BECAUSE THE PRECONDITION
   IS THE RUN'S AND NOT THE BOX TREE'S: `open` is the fragment the run is currently inside, which the pair
   above answers and which a walk may not compose, and stepping the CONTAINER's sequence from a position inside
   an inline box is exactly the half-converted shape core/layout/box_tree.h refuses by name.
   `open` MUST GENERATE A BOX and `at` MUST BE A POSITION IN ITS CONTENT; both are asserted there. */
BoxTreeChild block_flow_run_next(lxb_dom_element_t *open, BoxTreeChild at);

/* §9.2.1.1's PRECONDITION about ONE CHILD: is it an INLINE BOX that the section BREAKS — "when an inline box
   contains an in-flow block-level box, the inline box (and its inline ancestors within the same line box) is
   broken around the block-level box"? A child that is not an element, or is not §9.2.2's inline box (a
   non-replaced `display: inline` element), or holds no in-flow block-level box at any inline depth, is FALSE.
   IT IS EXPORTED FOR THE ONE QUESTION THE ENUMERATION ABOVE CANNOT ANSWER: which BOX a caller is asking about
   when a child is in SEVERAL of them. The runs partition the container's content, not its child list, so a
   broken child sits in two or more of them and a lookup keyed by the child is ambiguous exactly here — a
   consumer that keys by one crashes on a TRUE rather than answering with whichever run it saw last. */
bool block_flow_child_breaks_inline_box(lxb_dom_element_t *parent, BoxTreeChild child);

/* DOES §9.2.1.1 GENERATE AN ANONYMOUS BLOCK BOX FOR THIS RUN? The section generates one only to wrap
   inline-level content — "we assume that there is an anonymous block box around 'Some text'" — so a run
   holding none is not a box at all, and `<div><p></p></div>` has ONE box on its stack rather than three.
   A RUN THAT OPENS OR CLOSES INSIDE AN INLINE BOX IS ALWAYS ONE, even with no node in it, because the split
   itself makes a box: "splitting the inline box into two boxes (even if either side is empty)". So
   `<div><a>text<div>x</div></a></div>` has three, the last of them holding nothing but the `<a>`'s closing
   edge.
   BOTH CONSUMERS ASK IT, which is why it is exported rather than each deciding for itself: §9.4.1's placement
   must not put an empty box on its stack, and css-sizing-3 §5.2's maximum would not notice one — so a walk
   that skipped the question there would be a second box list that happens to agree, and is free to stop. */
bool block_flow_run_generates_box(lxb_dom_element_t *el, BlockFlowRun run);

/* Whether the run's first line is the first formatted line of a block container (css-pseudo-4 §2.1.1 "Finding the
   First Formatted Line"): the start of `el`'s content, or a flex or grid container's run, each of which is an anonymous
   block container of its own (css-flexbox-1 §4 "Flex Items").
   Named residual. Not covered: the run after a fieldset's rendered legend, which HTML §15.3.12 "The fieldset and legend
   elements" puts in an anonymous content box. Next diff builds: that box. Absence shows as: `text-indent` missing from
   text that follows a legend directly. */
bool block_flow_run_is_first(lxb_dom_element_t *el, BlockFlowRun run);

/* CSS 2.2 §9.4.2's condition over `el`'s whole content: "an inline formatting context is established by a block
   container box that contains no block-level boxes". It names the one shape of §9.4.2's context that has an
   element; a mixed container answers false, since its runs are §9.2.1.1's anonymous block boxes. It is exported
   so CSSOM VIEW §2's scrolling area, the intrinsic sizes and paint use this file's classification rather than
   a second copy that could disagree about §9.2.2.1's white space.
   The content, not the child list: CSS 2.2 §9.2.1.1's second paragraph makes an in-flow block-level box inside
   an inline box "a sibling of those anonymous boxes", so such a container answers false.
   The ask classifies one member per step (the container's sequence and, through each inline box, its
   descendants), asking each member's style first while a resting drive's allowance is unspent
   (core/layout/layout_job.h's layout_job_allowance_spent); the answer and a stopped scan's place are held per
   container in the job's placement record (core/layout/flow_placement.h). False ("not yet") with `*out`
   unwritten when a resting drive stopped it. The read drives the ask to its answer under a drive of its own. */
bool block_flow_establishes_inline_context_ask(lxb_dom_element_t *el, bool *out);
bool block_flow_establishes_inline_context(lxb_dom_element_t *el);
/* The answer an earlier ask in this job holds, for a reader whose `asker` (named in the crash) asks first under
   a resting drive; a reader that reaches it with nothing held crashes, and the release arm drives the ask. */
bool block_flow_establishes_inline_context_served(lxb_dom_element_t *el, const char *asker);

/* A stopped §9.4.2 scan's place: the member it classifies next and the box whose sequence holds it, which is
   the container or an inline box inside it, and whether an inline-level child of the container was met. */
typedef struct {
    lxb_dom_element_t *parent;
    BoxTreeChild       at;
    bool               inline_level;
} BlockFlowInlineScan;

/* CSS 2.2 §10.8.1 "Leading and half-leading"'s `inline-block` BASELINE, as the DISTANCE §9.4.1's OWN STACK
   REACHES IT AT. The section states the whole rule in one sentence with an exception in it: "The baseline of
   an 'inline-block' is the baseline of its last line box in the normal flow, unless it has either no in-flow
   line boxes or if its 'overflow' property has a computed value other than 'visible', in which case the
   baseline is the bottom margin edge." This entry answers the MAIN ARM and the FIRST DISJUNCT of that
   exception — it returns whether §9.4.1's stack met an in-flow line box at all, and stores at `*baseline` the
   offset from `el`'s TOP CONTENT EDGE to that last line box's baseline. The `overflow` disjunct is not asked
   here and must not be: it is a fact about the box's own declarations that its CALLER decides before it has
   any reason to look inside, and asking it twice would be one sentence with two readers.
   `*baseline` IS A DISTANCE ONLY WHEN THE ANSWER IS TRUE. Its zero otherwise is not a coordinate — there is no
   line box for a baseline to be inside — exactly as core/layout/line_box.h's height then measures no last line
   box. It is written on every path, so a caller that reads it after a false is reading a measurement of
   nothing rather than whatever it initialised.
   IT IS THE SAME WALK AS §10.6.3's HEIGHT AND A THIRD READING OF ITS RUNNING POSITION, WHICH IS WHY IT LIVES
   HERE AND NOT AT THE CALLER. §9.2.1 makes a block container one that "either contains only block-level boxes
   or establishes an inline formatting context", so this box's last line box is in one of exactly two places:
   in the ONE inline formatting context this element's own box establishes, or inside whichever box on §9.4.1's
   stack was placed last and has one — at THAT box's own offset down the stack, which is the running position
   §10.6.3's height walk already computes and nothing else can re-derive. §9.2.1.1 "Anonymous block boxes" puts
   a third kind of box on that stack ("if a block container box … has a block-level box inside it …, then we
   force it to have only block-level boxes inside it"), and it is a candidate like any other. Composing this at
   a call site out of a height and a descendant's line boxes would be a second walk over one child list, free
   to disagree with the first about where a margin collapsed.
   THE STACK IS WALKED WHATEVER `height` SAYS, for `block_flow_anonymous_boxes`' reason: `bf_height_needs_content`
   decides whether a box's own content decides ITS SIZE, and where its line boxes ARE is a different question —
   a box with a declared `height` is exactly the one whose last line box can sit below its own content edge, and
   §10.8.1 asks for that baseline and not for a clamped one.
   `el` MUST BE A BLOCK CONTAINER (§9.2.1), because §10.8.1's sentence and §9.2.1's alternative are both stated
   over that box; a caller has classified it first and a box that is not one crashes here. Every box on the
   stack whose own baseline belongs to another module — a `flex` or a `grid` container — crashes naming that
   module, because a bottom margin edge substituted for it would be a wrong number on a real line rather than
   an absent one. */
bool block_flow_last_line_box_baseline(lxb_dom_element_t *el, CssPx *baseline);

/* The same baseline asked without a drive of its own: false ("not yet") when the walk deferred a question,
   with nothing written; true with `*baseline` and `*has` (the return value above) written. */
bool block_flow_last_line_box_baseline_ask(lxb_dom_element_t *el, CssPx *baseline, bool *has);

/* CSS 2.1 §17.5.3 "Table height algorithms"' CELL BASELINE, as far as §9.4.1's stack answers it: the offset
   from `el`'s TOP CONTENT EDGE to the baseline of the FIRST in-flow line box under it, and whether there is
   one at all. Same frame, same two answers and the same walk as the entry above — only the END of the stack it
   reads differs, which is why it is a second entry and not a second field: the first line box and the last are
   in DIFFERENT boxes on that stack, so one pass cannot report both without walking every box for a distance
   one caller throws away.
   §17.5.3's SENTENCE HAS THREE ARMS AND THIS ENTRY ANSWERS TWO. "The baseline of a cell is the baseline of the
   first in-flow line box in the cell, or the first in-flow table-row in the cell, whichever comes first. If
   there is no such line box or table-row, the baseline is the bottom of content edge of the cell box." The
   FIRST arm is the distance stored here; the THIRD is what a `false` return sends the caller to, and it is the
   caller's own arithmetic because a bottom content edge is a fact about the box's own height rather than about
   its lines. The SECOND — a nested table reached before any line box — CRASHES INSIDE the walk, naming itself,
   because a table's line boxes are in its cells' own formatting contexts and skipping past it would answer
   with a line box that is not the first in-flow thing in this cell at all.
   css-inline-3 §4.2.1 "Alignment Baseline Source: the baseline-source longhand"'s `first` KEYWORD WANTS THE
   SAME NUMBER and is the second caller this exists for; that longhand selects between this entry and the one
   above, and nothing here reads it — the selection belongs where the box is measured.
   `el` MUST BE A BLOCK CONTAINER (§9.2.1), which a non-replaced table cell is by that section's own sentence. */
bool block_flow_first_line_box_baseline(lxb_dom_element_t *el, CssPx *baseline);

/* The same baseline asked without a drive of its own: false ("not yet") when the walk deferred a question,
   with nothing written; true with `*baseline` and `*has` (the return value above) written. */
bool block_flow_first_line_box_baseline_ask(lxb_dom_element_t *el, CssPx *baseline, bool *has);

/* CSS 2.2 §9.2.1.1 "Anonymous block boxes"' OTHER SHAPE OF §9.4.2's CONTEXT — the one with no element to name
   it. §9.2.1.1: "if a block container box (such as that generated for the DIV above) has a block-level box
   inside it (such as the P above), then we force it to have only block-level boxes inside it", and the boxes
   that forcing generates are one per MAXIMAL RUN of inline-level children, each holding an inline formatting
   context of its own.
   ONE BOX, AND EVERY FIELD OF IT IS THE SECTION'S OWN CONSTANT OR THE STACK'S OWN NUMBER. "The properties of
   anonymous boxes are inherited from the enclosing non-anonymous box …. Non-inherited properties have their
   initial value. For example, the font of the anonymous box is inherited from the DIV, but the margins will be
   0." So there is no margin, no border and no padding on it: its content box, its border box and its MARGIN
   box are ONE rectangle, which is why a single origin and a single extent describe all three.
   ITS INLINE-AXIS EDGES ARE NOT REPORTED, and that is a derivation rather than an omission. `width` has the
   initial value `auto` and both margins are zero, so CSS 2.1 §10.3.3's constraint equation leaves the whole of
   the containing block's content width to `width` — the anonymous box's two inline margin edges are exactly its
   container's two CONTENT edges, and CSS 2 §8.1 "Box dimensions" nests those inside the padding edge every
   caller of this entry has already folded. A number for them would be one an extreme cannot see. */
typedef struct {
    BlockFlowRun run;        /* the content this box wraps — core/layout/line_box.h takes exactly this */
    CssPx content_x;         /* its content box origin as an OFFSET from the container's own content box
                                origin — zero on the inline axis, by the derivation above */
    CssPx content_y;         /* … and on the block axis, which is where §9.4.1's stack put it */
    CssPx height;            /* its border-box height — §10.6.3's first bullet over its own line boxes */
} BlockFlowAnonBox;

/* `el`'s ANONYMOUS BLOCK BOXES, in tree order. Answers the count and stores a newly allocated array of that
   many at `*out`, WHICH THE CALLER OWNS AND MUST FREE; a count of zero stores NULL.
   ZERO IS A POSITIVE ANSWER AT EVERY ELEMENT THAT GETS IT, never a shrug. §9.2.1.1 generates a box only where
   a BLOCK CONTAINER holds a block-level box AND inline-level content, so: a container with no block-level box
   establishes ONE inline formatting context with its OWN element to name it (the predicate above, and the run
   is then the whole child list); a container with no inline-level content has nothing to wrap; and an element
   that is not a block container at all is outside the section's sentence — an inline box's inline content is
   on its ANCESTOR's lines, and a flex or grid container's is the anonymous flex ITEM of
   css-flexbox-1 §4 "Flex Items", which is a different box this engine does not build. A caller that needs the
   difference asks the predicate above too.
   IT IS A SECOND ENTRY BESIDE THAT PREDICATE BECAUSE §9.2.1's TWO SHAPES OF ONE CONTEXT ARE REACHED
   DIFFERENTLY, and the header states why the predicate deliberately does not answer for this one: a MIXED
   container answers FALSE there, because the contexts inside it belong to boxes the ELEMENT TREE DOES NOT
   CONTAIN. So a caller that wants to reach every inline formatting context under an element — CSSOM VIEW §2
   "Terminology"'s scrolling area is the one that must, since §9.2.2.1's anonymous inline boxes around a text
   run are "descendants' boxes" wherever they sit — asks the predicate for the shape that has an element and
   this entry for the shape that does not.
   THE POSITION COMES OUT OF §9.4.1's OWN STACK AND IS NOT RE-DERIVED, which is the whole reason this lives
   here: the offset reported is the same running position the walk reads out for an ELEMENT that asks
   `block_flow_child_top_ask`, taken at the same point, so an anonymous box and its block-level siblings cannot
   come to disagree about where a margin collapsed. */
size_t block_flow_anonymous_boxes(lxb_dom_element_t *el, BlockFlowAnonBox **out);

/* Whether `el`'s box is floated: CSS 2 §9.5.1 "Positioning the float: the float property" "only applies to
   elements that generate boxes that are not absolutely positioned", and this engine's cascade does not apply
   §9.7's computed `float: none` for those. A flex or grid item does not float (css-flexbox-1 §3, css-grid-1
   §5.1). The root is floated like any element: §9.5.1 permits treating `float` as `none` on it, and Chrome
   floats it. Every layout reader of the question asks here. */
bool block_flow_is_floated(lxb_dom_element_t *el);
/* Whether float `f` sits in one of §9.2.1.1's runs that generates line boxes, where core/layout/line_box.c's fill
   places it at the line it falls on; otherwise it starts where §9.4.1's stack stands (`block_flow_float_top_ask`). */
bool block_flow_float_on_line(lxb_dom_element_t *f);
/* Whether `el`'s CSS 2.1 §10.3.7 hypothetical box is block-level: §10.3.7's Note ("this hypothetical
   calculation might require also assuming a different computed value for `display`") over §9.2.1's level. */
bool block_flow_hypothetical_is_block_level(lxb_dom_element_t *el);
/* Whether absolutely positioned `el`'s CSS 2.1 §10.3.7 hypothetical box is inline-level and sits in one of
   §9.2.1.1's runs that generates line boxes, where core/layout/line_box.c's fill holds its placeholder and
   states its static position (`line_box_static_position_ask`). */
bool block_flow_static_box_on_line(lxb_dom_element_t *el);
/* Whether floated `f` floats to the right: CSS 2.2 §9.5.1's `left | right`, or css-logical-1 §2.2
   "Flow-Relative Values for the float and clear Properties"' `inline-start | inline-end`, which map through the
   writing mode of `f`'s containing block. */
bool block_flow_float_is_right(lxb_dom_element_t *f);
/* CSS 2.2 §9.5.2's sides `el`'s computed `clear` clears, physical: whether it clears any. */
bool block_flow_clear_sides(lxb_dom_element_t *el, bool *left, bool *right);
/* CSS 2.2 §8.3.1 "Collapsing margins" at a run of line boxes in `el` that holds an existing line box (§9.4.2): the
   margins escaping through the top edges of `el` and its ancestors in its block formatting context resolve at the
   top border edge of the in-flow box holding that line box, which does not collapse through. Records the top
   content edge of each such box that has none yet: `el`'s own as `run_top` when its walk still escapes at the run
   (the run's anonymous box has no margins), and each escaping ancestor's at its child's top border edge on the
   path, which that ancestor's walk records again once the child is placed. False where a box whose margin is in
   the run has a `clear` other than `none`: §9.5.2's clearance, decided after that box's walk, can separate its
   margin from its parent's. */
bool block_flow_escape_resolve_at_line_box(lxb_dom_element_t *el, CssPx run_top);
/* Whether in-flow block-level `ce` must not overlap the floats of its block formatting context: CSS 2.2 §9.5's
   table, block-level replaced element and box establishing a formatting context, and a flex or grid container
   (css-flexbox-1 §3, css-grid-1 §5.1). */
bool block_flow_avoids_floats(lxb_dom_element_t *ce);
/* One horizontal margin `name` of `ce` as the band beside the floats is measured, resolved against its containing
   block's width: an `auto` one is zero, since CSS 2.1 §10.3.3 resolves it within the band
   (core/layout/flow_position.c), not before. */
CssPx block_flow_band_margin_px(lxb_dom_element_t *ce, const char *name);

/* The distance from `table`'s table wrapper box's top content edge to its table box's top border edge: CSS 2.1
   §17.4's wrapper stack, past the captions §17.4.1's `caption-side: top` puts above the table box. Zero with
   no such caption. `table` must generate a table wrapper box (asserted). */
CssPx block_flow_table_box_top(lxb_dom_element_t *table);

/* The same offset asked without a drive of its own: false ("not yet") when the wrapper walk deferred a
   question, with `*out` unwritten. */
bool block_flow_table_box_top_ask(lxb_dom_element_t *table, CssPx *out);

/* Where CSS 2.1 §17.2.1's anonymous table `table`'s wrapper box stands on its container's stack: the distance
   from the container's top content edge to its top border edge, which is the table box's while no caption is
   above it. False ("not yet") when the container's walk was deferred. */
bool block_flow_anon_table_top_ask(TableRef table, CssPx *out);

/* The height of `table`'s table wrapper box: its stack of top captions, table box and bottom captions (CSS 2.1
   §17.4, §17.4.1), whose margins stay inside it because the wrapper establishes a block formatting context.
   The wrapper has the initial border and padding, so this is also its border-box height. `table` must
   generate a table wrapper box (asserted). */
CssPx block_flow_table_wrapper_height(lxb_dom_element_t *table);
/* The same height without a drive of its own: false ("not yet") when the wrapper's walk deferred a question,
   with `*out` unwritten. */
bool block_flow_table_wrapper_height_ask(lxb_dom_element_t *table, CssPx *out);

/* The block-axis distances between `table`'s table wrapper box's edges and its table box's border edges: the
   captions css-tables-3 §3.11 "Positioning of cells, captions and other internal table boxes" stacks above
   (`*above`) and below (`*below`) the table box, margins included. They do not depend on the table box's
   height, so a flex or grid container can read them while it sizes that box (css-flexbox-1 §4 "Flex Items").
   `table` must generate a table wrapper box (asserted). */
void block_flow_table_caption_extents(lxb_dom_element_t *table, CssPx *above, CssPx *below);
/* What the captions of `el`, any box, add to its table box's height: zero for one with no table wrapper. Chrome
   159.0.8154.112 measures the wrapper where CSSOM View and CSSOM §9 name the table's own box, in `clientHeight`,
   `scrollHeight` and the resolved `height`. The ask is false ("not yet") as above. */
bool block_flow_table_captions_height_ask(lxb_dom_element_t *el, CssPx *out);
CssPx block_flow_table_captions_height(lxb_dom_element_t *el);
/* The same extents without a drive of its own: false ("not yet") when a caption's box deferred, with both
   unwritten. */
bool block_flow_table_caption_extents_ask(lxb_dom_element_t *table, CssPx *above, CssPx *below);

/* The same enumeration without a drive of its own: false ("not yet") when the walk deferred a contribution,
   with nothing stored; true with the boxes at `*out` (the caller's to free) and their number at `*count`. */
bool block_flow_anonymous_boxes_ask(lxb_dom_element_t *el, BlockFlowAnonBox **out, size_t *count);

/* Every style `cb`'s CSS 2.2 §9.2.1.1 content order reads (`bf_content_next`), which descends into an inline box
   that breaks, and whose break test (`block_flow_child_breaks_inline_box`) reads the inline box's own children
   at every inline depth: the children of `cb` and of each inline box below it through inline boxes, in tree
   order. False ("not yet") at the first that parked, each box's place held by box_tree_children_style_ask. */
bool block_flow_content_styles_ask(lxb_dom_element_t *cb);

/* Lays out block container `el`'s own content in the current job — its stack, or its inline formatting context —
   which writes what that walk records (core/layout/flow_placement.h). False ("not yet") when it was deferred. */
bool block_flow_walk_ask(lxb_dom_element_t *el);
/* LAYOUT_Q_BF_WALK `q` asked as every reader of that stack asks it: the walk that puts the box in its context first. */
bool block_flow_walk_question_ask(LayoutQuestion q);
#if APICLIENT_DEV
/* What the walks above `el` write before they ask a question about it, asked, for a job that is asked one alone: each block-level
   box's place beside the floats of its block formatting context, `el`'s and those of the boxes it is in; and, where `on_stack`, an
   `el` a stack holds, its own place in that context. */
bool block_flow_placed_ask(lxb_dom_element_t *el, bool on_stack);
#endif

/* CSS 2.1 §10.6.3's (and, for a box that establishes a block formatting context, §10.6.7's) CONTENT-BASED
   HEIGHT of `el`'s box, in CSS pixels — the used value of a `height` that BEHAVES AS AUTO (css-sizing-3
   §3.2.1, `used_value_height_behaves_as_auto`), which is a computed `auto` and also a percentage whose
   containing block's height is indefinite.
   THE CALLER HAS ALREADY ESTABLISHED that the box is one §10.6.3 or §10.6.6 covers; core/layout/used_value.c's
   `uv_size` is one caller and it has classified the box type first. Every case this component does not lay out
   crashes naming its own section — see the header.
   THAT IT BEHAVES AS AUTO IS THE CALLER'S CLAIM AND IS NOT ASKED HERE, WHICH ONE CALLER RELIES ON. This entry
   runs §10.6.3's walk over `el`'s children and returns its distance whatever `height` says — the property is
   read only for §8.3.1's collapsing conjuncts — and CSS 2.1 §17.5.3 "Table height algorithms" needs exactly
   that: "In CSS 2.1, the height of a cell box is the minimum height required by the content", and its next
   sentence says the declaration does not change it ("The table cell's 'height' property can influence the
   height of the row (see above), but it does not increase the height of the cell box"). So
   core/layout/table_height.c asks for a CELL's content height with a declared `height` on the box, and that is
   the section running rather than a contract being bent. An earlier form of this paragraph said the caller had
   established the property behaves as auto, which was true of the one caller there was. */
CssPx block_flow_auto_height(lxb_dom_element_t *el);

/* The same height asked without a drive of its own: false ("not yet") when the walk deferred a question, with
   `*out` unwritten and the question suspended on the current job. `block_flow_auto_height` is this ask inside
   a drive. */
bool block_flow_auto_height_ask(lxb_dom_element_t *el, CssPx *out);

/* §10.6.3's distance (§10.6.7's for a context root) over `el`'s laid-out content, as the walk above measures it
   and before css-contain-2 §3.1's sizing as if empty: where the content ends below the top content edge.
   `el` is a block container (asserted). False ("not yet") when the walk deferred, with `*out` unwritten. */
bool block_flow_laid_out_height_ask(lxb_dom_element_t *el, CssPx *out);

/* CSS 2 §9.4.1's vertical placement of `el`: the distance from the top content edge of `el`'s containing block
   to `el`'s top border edge, in CSS pixels; the caller adds the containing block's origin plus its top border
   and padding. `el` must be an in-flow block-level box whose containing block is §10.1's second case
   (core/layout/flow_position.c, the caller, takes every other scheme out first); a box the walk never places
   crashes. The walk places every child ("boxes are laid out one after the other, vertically, beginning at the
   top of a containing block"), so it reports each position to core/layout/flow_placement.h, which this entry
   asks first; the record is asserted equal to the walk at every miss.
   It answers false ("not yet") when the walk deferred a contribution: `*out` is unwritten, and the caller
   propagates to its drive (core/layout/layout_job.h), which asserts one is open beneath it. */
bool block_flow_child_top_ask(lxb_dom_element_t *el, CssPx *out);

/* Compute the questions suspended above drive `d`'s mark, topmost first, each by its kind's body (§9.4.1's here, a
   grid axis's in core/layout/grid_track.h, a flex container's cross size in core/layout/flex_cross_size.h), until
   none is left or a resting drive has spent its bodies. Answers false when it stopped because the drive is spent
   (questions may remain); a drive that is not resting always empties its stack. */
struct LayoutJobDrive;
bool block_flow_drive_deferred(struct LayoutJobDrive *d);

/* Reads what `asked`, an ask that answers false for "not yet", writes. Inside a body's run a miss unwinds to the
   drive loop, which computes the question and runs the body again (core/layout/layout_job.h). In any other frame the
   read drives its question in place. */
#define LAYOUT_READ(asked) do {                                                                              \
    if (layout_job_body_open()) {                                                                            \
        if (!(asked)) layout_job_miss();                                                                     \
    } else {                                                                                                 \
        LayoutJobDrive read_drive_;                                                                          \
                                                                                                             \
        layout_job_drive_begin(&read_drive_);                                                                \
        while (!(asked)) (void)block_flow_drive_deferred(&read_drive_);                                      \
        layout_job_drive_end(&read_drive_);                                                                  \
    }                                                                                                        \
} while (0)

/* ---- CSS 2.1 §10.3.7's and §10.6.4's STATIC POSITION -----------------------------------------------------
   The one thing §10.6.3 takes out of the walk above and the two constraint equations then ask for back.
   §10.6.3 says "only children in the normal flow are taken into account (i.e., floating boxes and absolutely
   positioned boxes are ignored)", and §10.3.7 and §10.6.4 each open by naming what that removal costs: "the
   term static position … refers, roughly, to the position an element would have had in the normal flow". So
   this is not a second walk beside §9.4.1's, it is a THIRD READING of the running position §9.4.1's walk
   already computes — the same reading `block_flow_child_top_ask` takes for a box that IS placed, taken at the
   content position of one that is not.
   IT COSTS THE WALK NOTHING AND CHANGES IT NOWHERE. The hypothetical box is never put on the stack, never
   merged into §8.3.1's run and never advances the running position, because §10.6.3's sentence is that the
   real box contributes nothing and the hypothetical one is not in this document at all. A height taken from
   the same walk with a static position asked for is byte-identical to one taken without. */

/* THE ELEMENT WHOSE CONTENT EDGE THE STATIC POSITION IS MEASURED DOWN FROM — §10.3.7's "static-position
   containing block", which is §10.1's SECOND case for the hypothetical box: "the content edge of the nearest
   block container ancestor box". A child of a flex or grid container has that container instead, the one
   css-position-3 §3.5.3 makes "the containing block the element would have had" as `position: static`, and
   core/layout/static_position.h derives its rectangle. NEVER NULL; an element with no block container ancestor crashes, because
   §10.1's first case cannot be reached from here (the root element is a block container in every document
   this engine parses) and answering the initial containing block for a detached subtree would be a rectangle
   no box of this document has.
   IT IS EXPORTED BECAUSE §10.3.7 READS A PROPERTY OFF THIS EXACT ELEMENT AND OFF NO OTHER. Its all-three-auto
   entry and its rule 2 both say "the `direction` property of the element establishing the STATIC-POSITION
   containing block", while its over-constrained arm says "the `direction` property of the containing block" —
   two different boxes, and core/layout/used_value.h answers only the second. A caller deriving this one from
   the element's parent would be right for a block-container parent and wrong for an inline one, which is the
   case §10.1's second case exists to state. */
lxb_dom_element_t *block_flow_static_position_containing_block(lxb_dom_element_t *el);

/* Whether `el` generates a flex container (css-flexbox-1 §3) or a grid container (css-grid-1 §5.1), decided
   from its computed `display`. */
bool block_flow_is_flex_or_grid_container(lxb_dom_element_t *el);

/* THE HYPOTHETICAL BOX'S TOP MARGIN EDGE, as a distance from that element's TOP CONTENT EDGE — the same frame
   `block_flow_child_top_ask` answers in, and the same frame §10.1's second case states.
   IT IS THE MARGIN EDGE AND NOT THE BORDER EDGE, which is §10.6.4's own words ("the static position for `top`
   is the distance from the top edge of the containing block to the top MARGIN EDGE of a hypothetical box")
   and which makes the round trip exact: §10.6.4 sets `top` to this number and its constraint equation then
   places the border edge at `top + margin-top`, so the box lands where the hypothetical one would have. A
   border edge reported here would put it one margin too low wherever a margin is declared.
   THE DISTANCE MAY BE NEGATIVE and §10.3.7 says so outright — "the value is negative if the hypothetical box
   is above the containing block" — which is what §8.3.1's collapse-through note produces when the box's own
   top margin would have escaped through its container's top edge.
   `el` IS THE OUT-OF-FLOW ELEMENT ITSELF and this entry does not ask whether it is out of flow, because the
   answer is the same for a box that is in flow: it is where §9.4.1's stack reaches that content position.
   An inline-level hypothetical box on a line is not asked here (`block_flow_static_box_on_line`). The walk
   crashes naming each case it cannot state: an element §9.2.1.1's content order does not reach, and a run
   with box-generating inline content before the element, whose anonymous box §9.2.1.1 splits in two. */
CssPx block_flow_static_child_top(lxb_dom_element_t *el);

/* The same distance asked without a drive of its own: false ("not yet") when the walk deferred a question,
   with `*out` unwritten and the question suspended on the current job. `block_flow_static_child_top` is this
   ask inside a drive. */
bool block_flow_static_child_top_ask(lxb_dom_element_t *el, CssPx *out);

/* CSS 2.2 §9.5.1's lower bound on float `f`'s outer top from the flow around it: where §9.4.1's stack stands at
   the float's place in its containing block's content, as a distance from that block's top content edge, with
   the margins already met resolved and the float's own margin not among them. A float with inline content
   ahead of it in its run sits on a line box and is refused by name. False ("not yet") as above. */
bool block_flow_float_top_ask(lxb_dom_element_t *f, CssPx *out);

#endif
