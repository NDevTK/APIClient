/* Work the thread does outside the interpreter's dispatch, which retires no opcode: decoding bytes, tokenizing
 * HTML, parsing CSS, and parsing script (the last counted and charged inside quickjs, JS_FlowParseBytesLife).
 *
 * A census: each span is counted with the bytes it consumed and the thread CPU it took (quantum_thread_us,
 * the pricing clock), beside all the work the clock (event_loop.h's work mover) banked, the host charges
 * retired, and the work discarded, so a rate can be re-read against `stepUs`. CPU prices a kind here and is
 * never an input: the clock, the slice and the aging are functions of the flow's path.
 *
 * The charge. Each kind's bytes move the clock in the opcode unit, at a fixed rate: what one byte of the kind
 * costs this engine's thread, over what one retired opcode costs it, both read off this census at one build
 * (6a224bbe, dev): an opcode loop page retired 66,000,021 units in 14,663,592 us of `stepUs` (0.222 us each),
 * and grafana's census gave script parse 1,415,828 bytes in 296,358 us, decode 1,450,457 in 13,032, HTML
 * 15,069 in 260, CSS 29,841 in 3,156. A rate is a calibration like EVENT_LOOP_WORK_PER_MS, not a measurement
 * the clock takes: the clock stays a function of the bytes a flow's path consumed. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_THREAD_WORK_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_THREAD_WORK_H

/* Named residual. Not covered: a fork's snapshot and C builtins over their input (JSON, codecs, sorts without a
   callback) charge nothing, so the slice and the aging do not see them. Next diff builds: a kind per such
   component, charged by its input at a rate read off this census, as the kinds below are. Absence shows as: a
   step whose `stepUs` is large against its `stepWork` beside the census's per-opcode price. */
#define THREAD_WORK_UNITS_PER_BYTE_SCRIPT 1   /* 0.209 us per byte over 0.222 us per opcode */
#define THREAD_WORK_UNITS_PER_KIB_DECODE 41
#define THREAD_WORK_UNITS_PER_KIB_HTML 78
#define THREAD_WORK_UNITS_PER_KIB_CSS 490
#define THREAD_WORK_UNITS_PER_KIB_XML 364  /* HTML's rate times XML's CPU per byte over HTML's, one sample */
/* The orphan take marks the running flow's world and tests each closure it marks (quickjs.c's JS_OrphanWalkStep)
   in an analysis span, so this rate sets only how often the take offers the host its turn and spends the slice,
   per 1024 objects marked and constants read. The `orphanrest` fixture (2211ec3e, dev, load ~5.5) read 3,000,234
   index entries in 107,231 us of its stints' spans (twOrphanWalkUs), 35.7 ns each, against 137.6 ns a unit of
   stepUs over stepWork with the spans and the charged units taken out, so 266 units. A placeholder: an index entry
   of a timeline list, not a marked object, over one fixture's uniform closures, until the same reading of the
   reach from a real site whose takes run. */
#define THREAD_WORK_UNITS_PER_KI_ORPHAN_ENTRIES 266
/* The cycle collector, per 1024 units of its work (quickjs.h's JS_GCStep: an object or edge visited, an object
   freed): what solver/engine.c's engine_collect_slice counts a slice's quantum and residency's collections in.
   The `gcchurn` fixture (bff7adf2, dev, load ~20) spent 122,291 us of collector slices on 8,139,551 units, 15.0 ns
   each, against 64.6 ns a unit of stepUs over stepWork in the same census, so 0.233 units. */
#define THREAD_WORK_UNITS_PER_KI_GC 238
/* A member's sale and a written stub's restore (solver/engine.c's engine_sale_charge), per 1024 items their passes
   read: the census's heap and DOM entries and the things its reach walk counted, and each flow graph pass's roots,
   objects and anchors. Residency work, never a flow's. A placeholder, not a value: the orphan walk's price per
   entry, since both are a hash-set probe per item. What sets it is a sale's own CPU over its items, read on real
   sites under RAM pressure. */
#define THREAD_WORK_UNITS_PER_KI_SALE_ITEMS 266
/* The whole-frontier park (solver/engine.c's engine_park_step), per 1024 bytes of the document it writes, and per
   member a pass visits without writing. Residency work, which decides where the park rests and nothing else. The
   first is one booking park's 52 us per KiB over 0.222 us per opcode; the second a placeholder, not measured. */
#define THREAD_WORK_UNITS_PER_KI_PARK_BYTES 235
#define THREAD_WORK_UNITS_PER_PARK_VISIT 32
/* What 1024 JS object births retire on their flow's clock (quickjs.h's JSFlowControlHooks.birth_units_per_ki): their
   share of the whole-heap collections the heap's growth owes (quickjs.c's js_trigger_gc). A placeholder, not a
   value: on gitpod's recorded replay (8ac4dbdb, release) a collection did 9.08 units of collector work per live JS
   object at its begin, and that run's heap, taken at the begins of its 671 collections, reaches its thresholds of
   half again eight times over 31,257,720 births, 5,594,297 objects of input: 386 units per 1024 births at this
   collector rate. What sets it is the census's gcWork over gcBirths on real sites run with this trigger. */
#define THREAD_WORK_UNITS_PER_KI_BIRTHS 386
/* An Intl host question (core/intl/intl_host.h), priced by the bytes it asks with, which both hosts are asked
   with alike: 20,000 time zone offset questions asked with 220,000 bytes took 20,314 us at load ~16 (1d05ecec,
   dev), against 0.13 us a unit of stepUs over stepWork in the same census, so 727 units per KiB. */
#define THREAD_WORK_UNITS_PER_KIB_INTL 727
/* Layout, per 1024 items of each kind's input: a CSS 2.1 §9.4.1 question answered (core/layout/layout_job.h's
   BF_BOX and BF_WALK memo entries), a line box item taken (a character collected with its advance measured, so
   a glyph run is priced by its characters, a css-sizing-3 §2.1 walk position or a §9.4.2 fill position, with a
   box's §10.8.1 metrics counted as THREAD_WORK_LINE_ITEMS_PER_METRIC items). A relative least-squares fit of each
   kind's own span CPU over its inputs on five fixture documents (5c3814b1, dev) gave 42.4 us a question with
   0.236 us an item, each document within a factor of 1.7 of the fit; over 0.222 us an opcode that is 191 and 1.06
   units. A line item is one unit, which a charge of one item rounds to at any rate up to 1024. */
#define THREAD_WORK_UNITS_PER_KI_LAYOUT_BOXES (191 * 1024)
#define THREAD_WORK_UNITS_PER_KI_LINE_ITEMS 1024
/* An author match, per 1024 steps, a step being one name of an element looked up in one sheet's rule set
   (core/css/element_rule_collector.h): 0.13 us, and 0.15 us with the element's own names, over 0.222 us an opcode. An
   element, a selector matched against it and a declaration taken from a rule that matched count as so many steps: 0.7,
   0.9 to 1.3 and 0.24 us over two saved sites' sheets, 48,128 elements (release, load 7). */
#define THREAD_WORK_UNITS_PER_KI_SELECTOR_STEPS 686
#define THREAD_WORK_SELECTOR_STEPS_PER_ELEMENT 5
#define THREAD_WORK_SELECTOR_STEPS_PER_TEST 7
#define THREAD_WORK_SELECTOR_STEPS_PER_DECLARATION 2
/* What one box metric derivation is in line items: a strut's three font metric derivations, or an atomic
   inline's split margin box, cost what a hundred items do. */
#define THREAD_WORK_LINE_ITEMS_PER_METRIC 100
/* A CSSOM build, per KiB of the serialized rule text its rule objects are made from (core/css/css_rule.c's
   build_top: a rule's selector or prelude and its block, serialized by the parse and built into an object),
   a rule itself counting as THREAD_WORK_CSSOM_BYTES_PER_RULE bytes. Both numbers are placeholders, not
   values: a two-term fit over two fixture documents (`linkrest`, `sheetrest`), whose sheets are uniform rules
   no real site writes. What sets them is the same fit over real sites' stylesheets: the census's
   twCssomBuildSpans/Input/Us rows read from runs on several JS-heavy app pages, against each run's CPU per unit
   of its other work, with every site's sheets within a stated factor of the fit. */
#define THREAD_WORK_UNITS_PER_KIB_CSSOM 361
/* The author origin's emission, per 1024 rules visited: 1 us a rule over 0.222 us an opcode, over a saved site's 52 sheets. */
#define THREAD_WORK_UNITS_PER_KI_EMITTED_RULES 4608
#define THREAD_WORK_CSSOM_BYTES_PER_RULE 48
/* A resting tree walk (a named-property lookup, a live collection) rests at every node and is charged one node per
   rest, so the per-call floor above (rounded up) prices a node at one unit whatever the rate; the rate states that
   floor. */
#define THREAD_WORK_UNITS_PER_KI_DOM_ELEMENTS 1024
/* A style ask, charged once per element and job when the cascade record first holds its closed match
   (core/css/css_cascade_pass.c): its input is the one ask, priced at the per-call floor of one unit, which the
   rate states. The record's later serves charge nothing, as a layout memo hit does. */
#define THREAD_WORK_UNITS_PER_KI_STYLE_ASKS 1024
/* An image decode, per KiB of the encoded bytes revealed to its decoder (core/image/image_decoder.c). A placeholder,
   not a value: five synthetic images (an 800x600 plasma as JPEG, PNG, lossless WebP and GIF, and a 300x200 PNG)
   took 41,375 us of thread CPU over 2,032 KiB natively at load ~12 (Wuffs at -O2), 20.4 us a KiB, over 0.222 us an
   opcode. Named residual. Not covered: the decoder's work follows the pixels it writes as well as the bytes it
   reads, so a small datastream naming a large image is undercharged. Next diff builds: a second term charged per
   row written, fitted with this one on real sites' images. Absence shows as: a step whose `stepUs` is large
   against its `stepWork` while twImageDecodeBytes moved by little. */
#define THREAD_WORK_UNITS_PER_KIB_IMAGE_DECODE 92
/* A text shape, per Ki code points handed to HarfBuzz or segmented for it (core/layout/text_run.c's shape
   phases). A placeholder, not a value: one unit a code point, a line item's price, fitted to nothing. What sets
   it is a fit of twTextShapeUs over twTextShapeCodePoints on real sites' text against each run's CPU per unit of
   its other work. */
#define THREAD_WORK_UNITS_PER_KI_TEXT_SHAPE 1024
/* A string domain's search (libregexp.h's lre_domain_step, solver/concolic.c's composition), per 1024 words of its
   work (lre_domain_work: configurations visited, state words written, hashed and compared). A placeholder, not a
   value: the `strdomrest` fixture's composition (ad6e1245, dev, load ~10) took 21,497 us of its spans for
   3,694,100 words, 5.8 ns a word, over 0.222 us an opcode; one fixture's modular programs. What sets it is
   twStringDomainUs over twStringDomainWords on real sites' compositions. */
#define THREAD_WORK_UNITS_PER_KI_DOMAIN_WORDS 27
/* A box read off a layout that stands: its box tests, rectangles and clips, which are answers held and count nothing.
   39.9 us a box over 0.222 us an opcode, from 176 boxes of one fixture document in the dev build. A placeholder: what sets
   it is twBoxReadUs over twBoxReadInput on real sites. */
#define THREAD_WORK_UNITS_PER_KI_BOXES_READ (180 * 1024)
/* A pair of a page's header list read (core/fetch/headers.c's pairs_at): a property read twice and a String's bytes copied.
   A placeholder, not a value: what sets it is a profile's share of these reads over twHeaderReadInput on real sites. */
#define THREAD_WORK_UNITS_PER_KI_HEADERS_READ (4 * 1024)
/* What a path pays for an answer of layout's, in units already. */
#define THREAD_WORK_UNITS_PER_KI_LAYOUT_UNITS 1024
/* A canvas's painting, per Ki pixels a stage of an operation passes over. A placeholder, not a value: 20 ns a pixel over
   0.222 us an opcode, from the operators' unit test alone. What sets it is a fit on real sites' canvases of the host's
   `canvas-raster` stretches against their CPU. */
#define THREAD_WORK_UNITS_PER_KI_CANVAS_PIXELS 92

#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>

typedef enum {
    THREAD_WORK_SCRIPT_PARSE,   /* a classic compile stint (solver/engine.c's start site) */
    THREAD_WORK_DECODE,         /* an Encoding §6 or §6.1 hook's bytes (encoding.c's hook_process_queue) */
    THREAD_WORK_HTML_PARSE,     /* bytes fed to an HTML parser (core/html/html_parse.c, fragment_parser.c) */
    THREAD_WORK_CSS_PARSE,      /* bytes a style sheet parse tokenized (core/css/css_style_declaration.c) */
    THREAD_WORK_XML_PARSE,      /* bytes an XML parse step consumed (core/xml/xml_parse.c's xml_parse_step) */
    THREAD_WORK_ORPHAN_WALK,    /* objects an orphan take's reach of its world marked and constants it read
                                   (solver/engine.c's engine_orphan_take), in an analysis span */
    THREAD_WORK_INTL,           /* an Intl host question's bytes (core/intl/intl_host.h) */
    THREAD_WORK_LAYOUT_BOX,     /* a §9.4.1 question body run, charged per question answered (layout_job.c) */
    THREAD_WORK_LAYOUT_LINE,    /* a line box fill or intrinsic run's items taken (layout_job.c's spends) */
    THREAD_WORK_SELECTOR_MATCH, /* an author match's steps (css_style_declaration.c) */
    THREAD_WORK_DOM_WALK,       /* nodes a tree walk visited (core/dom/named_walk.c, collections.c); a listener act walk's
                                   (core/events/listener_act.c) runs in an analysis span */
    THREAD_WORK_CSSOM_BUILD,    /* rule text a style sheet's CSSOM build made objects of (core/css/css_rule.c) */
    THREAD_WORK_STYLE_ASK,      /* a match the cascade record held (core/css/css_cascade_pass.c) */
    THREAD_WORK_IMAGE_DECODE,   /* encoded image bytes revealed to a decoder (core/image/image_decoder.c) */
    THREAD_WORK_TEXT_SHAPE,     /* code points segmented and shaped (core/layout/text_run.c's shape phases) */
    THREAD_WORK_STRING_DOMAIN,  /* a string domain's search words (solver/concolic.c's composition) */
    THREAD_WORK_CANVAS_RASTER,  /* pixels a canvas's operations are painted over (core/canvas/canvas_flush.h's
                                   price of each, charged where it is recorded) */
    THREAD_WORK_LAYOUT,         /* the units a path paid for layout's and style's answers when they reached it
                                   (core/layout/layout_cost.h); the kinds above that compute one count their input alone */
    THREAD_WORK_BOX_READ,       /* boxes the hit test and a scrolling area read (core/layout/hit_test.c,
                                   core/layout/scrolling_area.c) */
    THREAD_WORK_HEADER_READ,    /* pairs of a header list read (core/fetch/headers.c) */
    THREAD_WORK_SHEET_EMIT,     /* rules of a tree's sheets emitted for the cascade (core/css/css_author_sheets.c) */
    THREAD_WORK_N
} ThreadWorkKind;

/* One span, on the caller's stack. Spans nest (a decode inside an HTML load, a box inside its container's
   body); each counts its own time less its inner spans', so no thread time is counted twice and a kind's CPU is
   the work of its own input. */
typedef struct {
    int64_t t0;
    int depth;
} ThreadWorkSpan;

void thread_work_begin(ThreadWorkSpan *s);
/* Ends the span begun with `s`, counting `bytes` and its own CPU under `kind`. Spans end in reverse order. Inside
   a residency span or an unpriced span (an assert's condition) it counts nothing, so the census is the same in a
   dev and a release build. */
void thread_work_end(ThreadWorkSpan *s, ThreadWorkKind kind, uint64_t bytes);

/* Charge `bytes` of `kind` (objects and constants for THREAD_WORK_ORPHAN_WALK) to the running flow's clock at the kind's
   rate per 1024 (rounded up), through the
   interpreter's retired-work count (quickjs.h's JS_FlowRetireWork). Script parse is charged by quickjs's
   tokenizer itself and is not a kind this takes. With no flow running the charge is discarded at the next
   switch-in, as the baseline's work is. Inside an unpriced span (quickjs-unpriced.h: an assert's condition, a
   dev build's second derivation) it charges and counts nothing, and an allowance metering the same input
   (core/layout/layout_job.c's line items) neither counts nor spends, so a dev build retires the work a release
   build does. While a layout answer is computed the units are the answer's (core/layout/layout_cost.h): the kind counts
   its input, the flow is served them and its clock does not move. */
void thread_work_charge(ThreadWorkKind kind, uint64_t bytes);
/* What thread_work_charge would retire for `bytes` of `kind`, charging nothing. */
uint64_t thread_work_price(ThreadWorkKind kind, uint64_t bytes);

/* The running path pays `units` for layout answers it reads (core/layout/layout_cost.h). */
void thread_work_pay(uint64_t units);

/* A residency span: work that re-derives what the running flow's path already paid for, after RAM pressure shed
   the record that held it (core/layout/layout_job.h's paid keys). While one is open a charge retires nothing on
   the flow's clock and counts in no census row of this file; its units are banked as residency work
   (`residency_units`, lifetime, read into solver/engine.h's engine_residency_work), so a run that shed nothing
   and a run that shed retire the same work; a JS object made inside is no birth of the path's either. A script compile's charges are made inside quickjs, so quickjs keeps
   the span's depth (JS_FlowResidencyBegin) and the compile work it withheld, which `residency_units` includes.
   Spans nest; `end` asserts one is open. */
void thread_work_residency_begin(void);
void thread_work_residency_end(void);
bool thread_work_residency_open(void);
uint64_t thread_work_residency_units(void);

/* An analysis span: the solver's own bookkeeping at a point the running flow reached (solver/solve.c's sink
   entries), whose amount reads solver state other flows wrote, such as which searches and candidates are open.
   That amount is no function of the flow's path, so while a span is open a charge retires nothing on the flow's
   clock and counts in no census row, and an object the bookkeeping births retires no collection share
   (quickjs.h's JS_FlowAnalysisBegin); it still offers the host its turn. A URL's parse (core/url/url.c) runs in
   one too, since residency decides how often a derived value parses its URL again. Spans nest. The outermost `end` asserts
   that nothing else retired on the clock inside it (opcodes, compile work), since the span runs no page code.
   `begin` fills the caller's record, which `end` reads. */
typedef struct {
    uint64_t retired;   /* the thread's retired work at the outermost begin (quickjs.h's JSFlowWorkLedger) */
    int depth;
} ThreadWorkAnalysis;
bool thread_work_analysis_open(void);
void thread_work_analysis_begin(ThreadWorkAnalysis *a);
void thread_work_analysis_end(ThreadWorkAnalysis *a);

/* Retired work the scheduler discarded where it switched a flow in (solver/engine.c's flow_switch_in). */
void thread_work_note_discarded(uint64_t units);
/* Retired work the scheduler banked on a running flow (solver/engine.c's engine_work_bank). */
void thread_work_note_banked(uint64_t units);

/* The census, copied out. */
typedef struct {
    uint64_t banked_units;      /* every retired unit banked on a running flow, compile and re-dispatch included */
    uint64_t charged_units;     /* units thread_work_charge retired, banked or later discarded */
    uint64_t discarded_units, script_parse_bytes_all;
    long spans[THREAD_WORK_N];
    uint64_t bytes[THREAD_WORK_N];
    int64_t cpu_us[THREAD_WORK_N];
    uint64_t charged_input[THREAD_WORK_N];   /* the input thread_work_charge priced, per kind */
} ThreadWorkCensus;
void thread_work_census(ThreadWorkCensus *out);
/* The units thread_work_charge retired per kind, lifetime: the host's shares of quickjs.h's JSFlowWorkLedger
   `host`, which the stretch census differences between two suspend-point offers. Script parse's row is 0. */
void thread_work_units_read(uint64_t out[THREAD_WORK_N]);
/* …the same count for one kind. */
uint64_t thread_work_units_of(ThreadWorkKind kind);

#endif
