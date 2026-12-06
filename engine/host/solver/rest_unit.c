/* The rest-point granularity policy (see solver/rest_unit.h): one number per kind and the reason for it.
   Components ask; none keeps its own copy, so two components filling the same stream cannot disagree about
   the unit — core/loader/html_document.c and core/loader/text_document.c both read REST_UNIT_INPUT_BYTES. */
#include "solver/rest_unit.h"

#include "solver/engine.h"     /* ENGINE_QUANTUM_WORK and the work counter: the ceiling is the scheduler's slice */
#include "check.h"
#include "core/timing/thread_work.h"   /* the host work an overrun reports, by kind */

/* HTML §7.5.2 "Loading HTML documents" / §7.5.4 "Loading text documents": one networking task's bytes. The
   standard names the unit but cannot size it, and this engine's transport hands the loader a whole decoded
   entity, so the policy states one. The floor is the cost of asking (a yield, a re-rank, possibly a delta
   swap), paid once per 16 KiB and invisible beside the parse. The ceiling is bound (2): 16 KiB of
   tokenization and tree construction is far under one slice, and the bracket asserts it. Between the two
   the value is free. */
#define REST_UNIT_INPUT_BYTES_N   16384u

/* HTML §7.5.3 "Loading XML documents": one construct. A construct's size is the document's choice ([14]
   `CharData` is unbounded), so a multiplier would multiply a quantity the page picks and break bound (1).
   One construct already amortizes the cost of asking. A construct that overruns the slice means core/xml/'s
   [14] scan must become a pull itself, not that this number is wrong. */
#define REST_UNIT_XML_CONSTRUCTS_N   1u

/* Boxes a resting drive lays out per rest point, 4. The floor is the cost of resting, which a body pays as one
   staged walk. The ceiling is bound (2), measured by the scrolling-area bracket the drive runs inside: a box's
   own work between its asks, with the fill of an inline formatting context it holds counted apart
   (REST_UNIT_LAYOUT_LINE_ITEMS). */
#define REST_UNIT_LAYOUT_BOXES_N   4u

/* Elements a resting drive's scans examine per rest point, 32. The floor is the rest's own cost, which a
   scan pays as one held place; the ceiling is bound (2): an element whose cascaded style is built
   by its first read costs a few hundred microseconds. */
#define REST_UNIT_LAYOUT_ELEMENT_SCAN_N   32u

/* Items a resting drive's line box fill takes per rest point, 256. The floor is the rest's own cost: the body
   holding the fill is replayed, which one item does not amortize. The ceiling is bound (2): with box metrics
   counted apart (REST_UNIT_LAYOUT_LINE_METRICS), an item costs at most a few advance measures; 256 measured
   70-700 us of CPU in a dev build at load ~20. */
#define REST_UNIT_LAYOUT_LINE_ITEMS_N   256u

/* Box metrics a resting drive's line box walks derive per rest point, 32. The floor is the rest's cost, as for
   the items. The ceiling is bound (2), measured on a 333-word paragraph under scrollIntoView at load ~20 in a dev
   build: 256 items that each derived a strut cost 8.6-12.1 ms of CPU, about 40 us apiece, so 32 stay near
   1.3 ms. */
#define REST_UNIT_LAYOUT_LINE_METRICS_N   32u

/* Style rules a resting build of one element's author match tests per rest point, 4096. The floor is the rest's
   cost: a re-entry re-reads the held matches of the box tests' ancestors and finds the sheet's parse by its
   text. The ceiling is bound (2): a test is 0.67 units by core/timing/thread_work.h's selector rate, so 4096
   charge under 3000 of the quantum's 54000, and the drive's work allowance stops an activation whose tests
   cost more. */
#define REST_UNIT_CASCADE_RULES_N   4096u

/* Rules a resting emission of the author origin writes per rest point, 1024. The floor is the rest's cost: a
   re-entry re-reads the root's sheet list and the held matches of the ancestors already asked. The ceiling is
   bound (2): a rule is copied from its stored text, and a conditional group rule evaluates its condition; the
   drive's work allowance stops an activation whose rules cost more. */
#define REST_UNIT_CASCADE_EMITS_N   1024u

/* §E.2 offers step 22 paints per rest point, 16. The floor is a rest's cost, a yield and a re-entry of
   update the rendering, which one box's marks do not amortize; most offers lay one or two rectangles. The
   ceiling, bound (2), is not yet asserted: an offer's own layout reads run whole inside it. */
#define REST_UNIT_PAINT_OFFERS_N   16u

/* Bytes a style sheet parse tokenizes per suspension, 8192. The floor is a suspension's cost, a return out of
   lexbor's parse and a resume, which a few KiB amortize. The ceiling is bound (2): at core/timing/thread_work.h's
   490 units per KiB, 8 KiB charge 3920, under a tenth of the quantum and under the drive's work allowance. */
#define REST_UNIT_CSS_PARSE_BYTES_N   8192u

/* Engine work a resting drive spends per activation, a quarter of the quantum. The ceiling is bound (2) less one
   body's work past the last pick, which the drive cannot interrupt, and the unit's work outside the drive (its
   target's box tests and the reads that follow the last answer); a quarter leaves the other three quarters of
   the slice for those, so the unit stays under the quantum the bracket asserts. The floor is the rest's cost, a
   yield and a re-entry per activation. */
#define REST_UNIT_LAYOUT_WORK_N   (ENGINE_QUANTUM_WORK / 4)

/* Descendants folded into a scrolling area per rest point. The floor is the cost of asking, which one
   node's edge does not amortize; the ceiling is bound (2), asserted around each unit. A node whose
   derivation overruns the slice rests mid-node through its job's resting drive (core/layout/layout_job.h). */
#define REST_UNIT_LAYOUT_DESCENDANTS_N   32u

/* Collector work per step, 4096. The floor is the step's own cost (a stats read and the quantum's two questions),
   which a few thousand loads amortize. The ceiling is bound (2): at the collector's rate
   (THREAD_WORK_UNITS_PER_KI_GC) a step is about 950 units of engine work, under 2% of the quantum.
   The step is the rest point, and the trial is not: while a collection stands, the slices are the collector's
   and no flow runs. A trial counts only if nothing changed the graph between its first step and its last, so a
   flow between two steps would restart it, and a page that never stops allocating would restart every trial.
   Holding the slices is that policy, charged in work: each step banks its work in the instance's currency, so
   the collection is paid for in quanta the scheduler counts, and the host still gets its thread back between
   two steps. */
#define REST_UNIT_GC_WORK_N   4096u

/* CSSOM build input a sheet's build makes per rest point, 16 KiB: a rule's text plus its fixed per-rule bytes
   (core/timing/thread_work.h's CSSOM build), so a unit's cost follows its rules' size and not their count. The
   floor is a rest's cost, a yield and a re-entry of the process steps, which one rule's few objects do not
   amortize. The ceiling is bound (2): at the CSSOM build rate 16 KiB charges about 5800 of the quantum's 54000,
   and a unit ends at the rule, or the declaration of a style rule's block, that crosses it, so only an at-rule
   whose own block is longer than the rest of the quantum overruns, and the bracket asserts it. */
#define REST_UNIT_CSSOM_INPUT_N   16384u

/* Bytes a hook's decode reads per rest point, 16 KiB, the HTML loaders' unit for the same response bytes one
   stage earlier. The floor is the cost of asking. The ceiling is bound (2): at the decode rate 16 KiB charges
   656 of the quantum's 54000, and a byte's cost does not depend on the document. */
#define REST_UNIT_DECODE_BYTES_N   16384u

/* Entries and lists an orphan take reads per rest point, 16384. The floor is the cost of asking, which a few
   thousand candidate tests amortize. The walk retires no work (an analysis span), so bound (2) holds for any unit,
   and an entry's cost does not depend on the document. */
#define REST_UNIT_ORPHAN_ENTRIES_N   16384u

/* Nodes a scheduler walk of the document reads per rest point, 4096. The floor is the cost of asking. The
   ceiling is bound (2): at the DOM walk's rate 4096 nodes charge 4096 units of the quantum's 54000, a node's
   listener entries add one unit each, and a node's cost does not depend on the document. */
#define REST_UNIT_DOM_NODES_N   4096u

/* Encoded image bytes revealed to a decoder per rest point, 16 KiB, the decode's unit for the same reply bytes.
   The floor is the cost of asking, a return out of the decoder's coroutine and a resume. The ceiling is bound (2):
   at core/timing/thread_work.h's image decode rate 16 KiB charges 1472 of the quantum's 54000. */
#define REST_UNIT_IMAGE_DECODE_BYTES_N   16384u

/* Reclaims a pressure batch makes per rest point, 64. The floor is a rest's cost: the slice's return to the host and
   the next slice's read of the episode's live bytes and target, which a few reclaims amortize. The ceiling is the
   host's wait: a park request or a reply reaches the engine only between slices, and a reclaim that banks no
   residency work (a shed, a disk-tier move) is held by no other bound of the batch. A placeholder, not a value:
   excalidraw at 9ef52883 took 448 reclaims in one batch, 433 of them banking no residency work; what sets it is a
   batch's thread time per reclaim, read on real sites under pressure. */
#define REST_UNIT_PRESSURE_RECLAIMS_N   64u

size_t rest_unit_items(RestUnitKind kind)
{
    size_t n = 0;

    switch (kind) {
    case REST_UNIT_INPUT_BYTES:      n = REST_UNIT_INPUT_BYTES_N;      break;
    case REST_UNIT_XML_CONSTRUCTS:   n = REST_UNIT_XML_CONSTRUCTS_N;   break;
    case REST_UNIT_LAYOUT_BOXES:     n = REST_UNIT_LAYOUT_BOXES_N;     break;
    case REST_UNIT_LAYOUT_ELEMENT_SCAN: n = REST_UNIT_LAYOUT_ELEMENT_SCAN_N; break;
    case REST_UNIT_LAYOUT_DESCENDANTS: n = REST_UNIT_LAYOUT_DESCENDANTS_N; break;
    case REST_UNIT_LAYOUT_LINE_ITEMS: n = REST_UNIT_LAYOUT_LINE_ITEMS_N; break;
    case REST_UNIT_LAYOUT_LINE_METRICS: n = REST_UNIT_LAYOUT_LINE_METRICS_N; break;
    case REST_UNIT_CASCADE_RULES: n = REST_UNIT_CASCADE_RULES_N; break;
    case REST_UNIT_CASCADE_EMITS: n = REST_UNIT_CASCADE_EMITS_N; break;
    case REST_UNIT_CSS_PARSE_BYTES: n = REST_UNIT_CSS_PARSE_BYTES_N; break;
    case REST_UNIT_LAYOUT_WORK: n = (size_t)REST_UNIT_LAYOUT_WORK_N; break;
    case REST_UNIT_GC_WORK:     n = REST_UNIT_GC_WORK_N;     break;
    case REST_UNIT_PAINT_OFFERS: n = REST_UNIT_PAINT_OFFERS_N; break;
    case REST_UNIT_CSSOM_INPUT: n = REST_UNIT_CSSOM_INPUT_N; break;
    case REST_UNIT_DECODE_BYTES: n = REST_UNIT_DECODE_BYTES_N; break;
    case REST_UNIT_ORPHAN_ENTRIES: n = REST_UNIT_ORPHAN_ENTRIES_N; break;
    case REST_UNIT_DOM_NODES: n = REST_UNIT_DOM_NODES_N; break;
    case REST_UNIT_IMAGE_DECODE_BYTES: n = REST_UNIT_IMAGE_DECODE_BYTES_N; break;
    case REST_UNIT_PRESSURE_RECLAIMS: n = REST_UNIT_PRESSURE_RECLAIMS_N; break;
    }
    /* No `default:` arm, so clang's -Wswitch (on by default) warns about a kind with no case here; such a
       kind, or an integer cast into the enum, leaves `n` at zero and fails the check below. */
    DCHECKF(n >= 1,
            "the rest-point granularity for kind %d is %zu — a unit of zero items is a step that performs no "
            "work and a driver that never ends, and a unit is at least one BY ARCHITECTURE: what this policy "
            "may tune is how often a span offers to rest, never whether it can rest at all. Either this kind has no entry in rest_unit.c's switch or something cast an integer that "
            "is not a RestUnitKind",
            (int)kind, n);
    return n;
}

/* Bound (2), measured. Everything below is dev-only and observes: it drops, truncates and reorders nothing. */

#if APICLIENT_DEV
/* The open bracket: a flag plus the kind, since every enum value is a real kind with a number. One copy
   per process is correct because an engine instance's flows all run on its own thread and this reading is
   that thread's (as solver/quantum.c's slice state is); run-test262, the one multi-threaded host, links no
   engine/host file. A host driving two engines on two threads needs this per thread, and the bracket's
   pairing DCHECKs would fire first. */
static int          g_rest_open;
static RestUnitKind g_rest_kind;
static int64_t      g_rest_mark_work;
static ThreadWorkCensus g_rest_mark_tw;   /* the host work counters at the bracket's begin */
#endif

void rest_unit_begin(RestUnitKind kind)
{
#if APICLIENT_DEV
    DCHECK(!g_rest_open,
           "a rest unit was opened inside another one — the bracket measures ONE unit's work against the "
           "scheduler's slice, so a nested pair measures a span that is not a unit and the inner end would "
           "close the outer reading. A driver holds one unit at a time by construction: it performs the unit "
           "and returns to the frontier");
    g_rest_open    = 1;
    g_rest_kind    = kind;
    g_rest_mark_work = engine_work_retired();
    thread_work_census(&g_rest_mark_tw);
#else
    (void)kind;
#endif
}

#if APICLIENT_DEV
/* Bound (2) over the open unit's work so far. The unit must be a choice (more than one item): at one item there
   is no smaller number to name, so an overrun is fixed one layer down. The reading is work, a function of the
   unit's input, so no load moves it. */
static void ru_overrun_check(void)
{
    int64_t spent = engine_work_retired() - g_rest_mark_work;
    ThreadWorkCensus tw;

    if (spent < ENGINE_QUANTUM_WORK || rest_unit_items(g_rest_kind) <= 1)
        return;
    /* What the unit's work was, for the message: the host charges and each kind's input over the unit. The
       remainder of `spent` is retired opcodes and script parse. */
    thread_work_census(&tw);
#define RU_IN(k) (unsigned long long)(tw.charged_input[k] - g_rest_mark_tw.charged_input[k])
    DFAILF("one rest unit of kind %d (%zu items) retired %lld units of work — a whole cooperative quantum is "
           "%lld, and the entire argument for resting at a chosen granularity rather than at the substrate's "
           "finest item is that a coarser unit DELAYS a due suspension by at most one unit's work, which is "
           "acceptable only while that work is small against the slice the scheduler already lets a flow hold. "
           "At this size it is not: a higher-value sibling that became runnable at the start of this unit "
           "waited longer than the scheduler's own decision interval to be picked. Fired from a host charge, "
           "the backtrace is the code that overran: work a resting drive's allowance does not count (a "
           "computation run to completion under it) is made an ask, and the number is not what to change. "
           "Fired from the unit's end, LOWER THE NUMBER FOR THIS KIND IN rest_unit.c unless the per-item cost "
           "itself has grown. Of it, "
           "host charges are %llu units over %llu box questions, %llu line items, %llu rule tests, %llu served "
           "style asks, %llu CSS bytes, %llu decoded bytes, %llu HTML bytes, %llu constraint bytes and %llu orphan entries; %llu "
           "script bytes were parsed; the rest is retired opcodes",
           (int)g_rest_kind, rest_unit_items(g_rest_kind), (long long)spent, (long long)ENGINE_QUANTUM_WORK,
           (unsigned long long)(tw.charged_units - g_rest_mark_tw.charged_units), RU_IN(THREAD_WORK_LAYOUT_BOX),
           RU_IN(THREAD_WORK_LAYOUT_LINE), RU_IN(THREAD_WORK_SELECTOR_MATCH), RU_IN(THREAD_WORK_STYLE_ASK),
           RU_IN(THREAD_WORK_CSS_PARSE),
           RU_IN(THREAD_WORK_DECODE), RU_IN(THREAD_WORK_HTML_PARSE), RU_IN(THREAD_WORK_CONSTRAINT),
           RU_IN(THREAD_WORK_ORPHAN_WALK),
           (unsigned long long)(tw.script_parse_bytes_all - g_rest_mark_tw.script_parse_bytes_all));
#undef RU_IN
}
#endif

void rest_unit_charged(void)
{
#if APICLIENT_DEV
    if (g_rest_open) ru_overrun_check();
#endif
}

void rest_unit_end(void)
{
#if APICLIENT_DEV
    DCHECK(g_rest_open,
           "a rest unit was closed with none open — rest_unit_begin and rest_unit_end are a pair around the "
           "work of exactly one unit, and an unmatched end is a driver that returned to the frontier from "
           "somewhere its own bracket does not cover");
    ru_overrun_check();
    g_rest_open = 0;
#endif
}
