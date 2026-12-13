/* rest_unit.h — how many of a substrate's own items one rest point covers, decided in one place for every
 * pull-shaped component and owned by the scheduler rather than by the component that rests.
 *
 * A rest unit is a granularity, not a bound: it decides how often a flow offers to rest, never whether work
 * happens. Choosing it trades the cost of asking the scheduler (a step-machine yield, a frontier re-rank,
 * possibly a COW delta swap) against the delay before a due suspension is taken. Both belong to the
 * scheduler, so the answer lives here beside ENGINE_QUANTUM_WORK and components ask for it. The finest unit a
 * substrate offers is also a choice, and the expensive one: one scheduler round trip per item.
 *
 * HTML §7.5.2 "Loading HTML documents" and §7.5.4 "Loading text documents" name the loaders' unit in the
 * same sentence:
 *
 *     "Each task that the networking task source places on the task queue while fetching runs must then fill
 *      the parser's input byte stream with the fetched bytes and cause the HTML parser to perform the
 *      appropriate processing of the input stream."
 *
 * The unit is one task's bytes, and the rest point is between two tasks. §7.5.3 "Loading XML documents"
 * names none, so its unit is the XML grammar's own: one construct of XML §2.1 "Well-Formed XML Documents"'
 * [1] `document`, which is core/xml/xml_parse.h's step.
 *
 * Every unit satisfies two bounds.
 * (1) It does not grow with the response. A fraction of the response ("rest sixteen times per document") is
 *     drive-to-completion under another name. `rest_unit_items` takes only a kind — no length, document or
 *     handle — so such a unit is not expressible.
 * (2) One unit's work is small against ENGINE_QUANTUM_WORK. A coarser unit never misses a due suspension; it
 *     delays the offer by at most one unit, which cannot change which flow runs next while the unit is small
 *     against the slice. `rest_unit_begin`/`rest_unit_end` assert this on the engine work the unit retired in a
 *     dev build, and only for kinds whose answer is above 1: at 1 there is no smaller number, so an overrun is
 *     a fact about the document and the fix is to make that item a pull one layer down. A kind whose items
 *     charge no work is measured by nothing (core/timing/thread_work.h names which).
 *
 * Every answer is at least 1 (asserted), so no value of this policy turns a pull back into a call. */
#ifndef ENGINE_HOST_SOLVER_REST_UNIT_H
#define ENGINE_HOST_SOLVER_REST_UNIT_H

#include <stddef.h>

/* The item a rest unit is counted in. Each name says what one item is, because the cost differs per kind:
   four are items whose size the document chooses, where a multiplier multiplies a quantity the page picks.
   A new kind needs its number and its reason in rest_unit.c, whose switch warns (-Wswitch) and whose check
   fails at run time without it. */
typedef enum {
    /* One byte into an HTML parser's input byte stream, §7.5.2/§7.5.4's fill quoted above. Cost: linear in
       the unit, with HTML §13.2.5 "Tokenization", §13.2.6 "Tree construction" and solver/dom_cow.h's
       announcement of each node as the per-byte constant. A fill runs no page code: a script the parser
       prepares and must execute stops the fill after its end tag and runs outside the bracket
       (core/html/html_parse.h's html_parse_document_write_to_script), and the bracket's work assert is what
       reports a unit that page code ran inside. */
    REST_UNIT_INPUT_BYTES = 0,
    /* One construct of XML §2.1 "Well-Formed XML Documents"' [1] `document`, core/xml/xml_parse.h's step,
       reached from HTML §7.5.3 "Loading XML documents". Cost: one production instance, whose size the document
       chooses ([14] `CharData` is as long as the response makes it). */
    REST_UNIT_XML_CONSTRUCTS,
    /* One box folded into a scrolling area, CSSOM View §2 "Terminology"'s extreme over "all of the element's
       descendants' boxes", walked by core/layout/scrolling_area.h's cursor: a descendant's margin edge, one
       inline formatting context, or one anonymous block box. core/dom/element_scrolling.c's scroll-into-view
       yields to the scheduler after each unit. Cost: one box's derivation, which lays out what it asks, so the
       document sizes it; bound (2) is asserted around each unit. */
    REST_UNIT_LAYOUT_DESCENDANTS,
    /* One box laid out under a resting drive in one activation (core/layout/layout_job.h): a question body
       opened, or an anonymous block box a body's stack walk lays out. Past this many an ask is deferred or the
       walk stages and suspends, and the step machine that owns the drive rests. Cost: one box's own work
       between its asks; bound (2) is asserted by the REST_UNIT_LAYOUT_DESCENDANTS bracket the drive runs
       inside. */
    REST_UNIT_LAYOUT_BOXES,
    /* One element classified under a resting drive by a scan of a box's descendants (core/layout/block_flow.h):
       CSS 2.2 §9.5's search of a block formatting context for its floats, §9.4.2's establishing condition
       over a block container's content, or the style ask over a box's child sequence (core/layout/box_tree.h).
       Each walks the whole population where it finds nothing. Past this many
       the scan holds its place and the drive rests. Cost: one element's `display`, `position` and `float`, the
       first read of which builds its cascaded style; bound (2) is asserted by the REST_UNIT_LAYOUT_DESCENDANTS
       bracket. */
    REST_UNIT_LAYOUT_ELEMENT_SCAN,
    /* One item of an inline formatting context's collection (core/layout/text_run.h: a character, a box edge,
       a forced break or an atomic inline) taken by a step of its fill under a resting drive
       (core/layout/line_box.h): css-sizing-3 §2.1's walk, CSS 2.2 §9.4.2's distribution or §10.8's line box
       extents. Past this many the fill is held and the drive rests. Cost: a few advance measures and one
       `white-space` read; bound (2) is asserted by the REST_UNIT_LAYOUT_DESCENDANTS bracket. */
    REST_UNIT_LAYOUT_LINE_ITEMS,
    /* One inline box's CSS 2.2 §10.8.1 metrics derived by a resting drive's line box walks (core/layout/
       line_box.h): a strut's `A'` and `D'` from the box's first available font and used `line-height`, or an
       atomic inline's split margin box. Counted apart from REST_UNIT_LAYOUT_LINE_ITEMS because one costs what a
       hundred of those do, and how many a line derives is the document's choice (a box per character).
       Cost: three font metric derivations or one memoized layout answer; bound (2) as above. */
    REST_UNIT_LAYOUT_LINE_METRICS,
    /* One style rule tested against one element by the author origin's match (core/css/css_match_result.h),
       built under a resting drive. Past this many the build parks its position in the job's cascade record and
       the drive rests. Cost: one selector match, whose compound and attribute tests the sheet chooses; bound
       (2) is asserted by the REST_UNIT_LAYOUT_DESCENDANTS bracket. */
    REST_UNIT_CASCADE_RULES,
    /* One rule of a style sheet's rule tree written into the author origin's emission (core/css/css_rule.h's
       cascade walk) under a resting drive. Past this many the walk parks its frames in the job's cascade record
       and the drive rests. Cost: one rule's serialization, and a conditional group rule's condition; bound (2)
       is asserted by the REST_UNIT_LAYOUT_DESCENDANTS bracket. */
    REST_UNIT_CASCADE_EMITS,
    /* One byte of a style sheet's text tokenized by its parse (core/css/css_sheet_parse.h): the run suspends
       after this many, and a resting drive's parse rests between two suspensions. Cost: CSS Syntax 3 §5.4.3's
       tokenization and the rules it builds, linear in the bytes; bound (2) is asserted by the
       REST_UNIT_LAYOUT_DESCENDANTS bracket. */
    REST_UNIT_CSS_PARSE_BYTES,
    /* One unit of engine work (opcodes and host charges, core/timing/thread_work.h) a resting drive spends in
       one activation, beside the six counts above: a body the drive takes, resumed or new, a cascade it
       reads and a walk step all spend it, so an activation whose work is in no counted item still stops at
       the drive's next pick. Cost: one unit, by definition; bound (2) is asserted by the
       REST_UNIT_LAYOUT_DESCENDANTS bracket. */
    REST_UNIT_LAYOUT_WORK,
    /* One unit of the cycle collector's work (quickjs.h's JS_GCStep: an object or an edge visited, or a slot a
       teardown releases) in one collector step, of the trial or of the freeing. The slice the collector holds
       (solver/engine.c's engine_collect_slice) asks for the quantum and the host's claim after each step.
       Cost: a few loads and a compare per unit. */
    REST_UNIT_GC_WORK,
    /* One offer of CSS 2.1 §E.2 "Painting order" painted by update the rendering step 22 (core/paint/
       document_paint.h): one (step, box) pair of core/paint/paint_order.h's cursor and the marks
       core/paint/box_paint.h lays for it. Past this many the step rests between two offers. Cost: one box's
       marks and the layout their geometry reads, which still runs whole inside the offer, so bound (2) is not
       asserted (document_paint.c's residual). */
    REST_UNIT_PAINT_OFFERS,
    /* A byte of CSSOM build input: a parsed style sheet's rules, at any depth, built into CSSOM §6.4 rule
       objects (core/css/css_rule.h's css_rule_build_sheet_step) by HTML §4.6.8.23's process steps
       (core/html/html_link.c), a unit ending at the rule, or the declaration of a style rule's block, whose
       input crosses it. Cost: the rules' serialization and their objects, charged as core/timing/thread_work.h's
       CSSOM build by the same input; an at-rule's own block is as long as the sheet chooses, so bound (2) is
       asserted around each unit. */
    REST_UNIT_CSSOM_INPUT,
    /* One byte of a queue an Encoding §6 or §6.1 hook reads in stints (core/encoding/encoding.h's EncHookRun):
       a script reply's decode, which solver/engine.c runs at the row before its compile. Cost: one byte through
       a decoder, charged as core/timing/thread_work.h's decode by the same input. */
    REST_UNIT_DECODE_BYTES,
    /* One object an orphan take's reach marks (quickjs.h's JS_OrphanWalkStep), which solver/engine.c's take marks
       in stints of this many. Cost: the object's edges, and for a closure a candidate test and a take-count read or
       a constant pool's descent, in an analysis span that retires no work, so bound (2) holds for any unit and no
       bracket measures it. */
    REST_UNIT_ORPHAN_ENTRIES,
    /* One node a tree walk reads in stints of this many: the scheduler's listener act walk
       (core/events/listener_act.h's ListenerActWalk, solver/engine.c), whose stints run in an analysis span that
       retires no work, and the svg walk of HTML §13.2.7 step 11's task (core/svg/svg_load_event.h). Cost: a
       wrapper peek and its listener entries or its element test, the svg walk's charged as
       core/timing/thread_work.h's DOM walk by the same input. */
    REST_UNIT_DOM_NODES,
    /* One byte of an encoded image revealed to its decoder (core/image/image_decoder.h), which resumes until it
       has read them and suspends. Cost: the decoder's work over those bytes, charged as core/timing/thread_work.h's
       image decode by the same input. */
    REST_UNIT_IMAGE_DECODE_BYTES,
    /* One reclaim a RAM pressure batch makes at rest (solver/engine.c's engine_relocate_under_pressure): a held
       snapshot's or a written stub's shed, a stub's bytes or a frozen segment moved to the disk tier, or a sale.
       The batch ends at the unit and the slice returns to the host; the episode goes on at the next slice. Cost:
       residency's own, which is no flow's work, so bound (2) holds for any unit and no bracket measures it. */
    REST_UNIT_PRESSURE_RECLAIMS
} RestUnitKind;

/* How many items of `kind` one rest point covers; at least 1 (asserted). It takes only the kind, which is
   how bound (1) is enforced: a caller cannot pass a length, so the answer cannot be a fraction of one. */
size_t rest_unit_items(RestUnitKind kind);

/* One unit's work, bracketed: bound (2), measured. `begin` latches the kind and the work counter's reading;
   `end` asserts the unit stayed under the scheduler's slice. Brackets do not nest, and an `end` needs an open
   `begin` (both asserted). They observe only: nothing branches on them, and both compile to nothing in
   release. A driver whose unit is fixed at 1 may leave its units unbracketed. */
void rest_unit_begin(RestUnitKind kind);
void rest_unit_end(void);
/* The same bound asked at a host charge (core/timing/thread_work.h) while a unit is open, so an overrun is
   reported from the code doing the work rather than from the driver's `end`. Nothing outside a unit or in
   release. */
void rest_unit_charged(void);

#endif
