/* Work the thread does outside the interpreter's dispatch. See thread_work.h. */
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/timing/event_loop.h"
#include "core/layout/layout_cost.h"
#include "core/timing/thread_work.h"
#include "solver/quantum.h"
#include "solver/rest_unit.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* Lifetime counts over the process, never reset, like the clock asks they are read beside. */
STATIC_INSTRUMENT static long     g_spans[THREAD_WORK_N];
STATIC_INSTRUMENT static uint64_t g_bytes[THREAD_WORK_N];
STATIC_INSTRUMENT static int64_t  g_cpu_us[THREAD_WORK_N];
STATIC_INSTRUMENT static uint64_t g_discarded;
STATIC_INSTRUMENT static uint64_t g_banked;
STATIC_INSTRUMENT static uint64_t g_charged;
STATIC_INSTRUMENT static uint64_t g_charged_input[THREAD_WORK_N];
STATIC_INSTRUMENT static uint64_t g_charged_units[THREAD_WORK_N];
/* The units charged inside residency spans (thread_work_residency_begin), whose depth quickjs keeps, since a
   compile's charges are made there (JS_FlowResidencyBegin). */
STATIC_INSTRUMENT static uint64_t g_residency_units;
/* The open analysis spans (thread_work_analysis_begin). */
STATIC_ACTIVATION static int g_analysis_depth;
/* The open spans' inner time: `g_inner[d]` is the thread CPU the spans nested directly inside the open span at
   depth `d` took, which that span subtracts from its own. */
static int64_t *g_inner;
static int      g_inner_cap;
STATIC_ACTIVATION static int g_depth;
#if APICLIENT_DEV
/* `g_inner_input[d]`: the input-byte kinds (thread_work_kind_is_input) whose spans ended inside the open span at
   depth `d`, at any nesting. A span of one of those kinds that ends over one of its own kind counts the same
   bytes twice, once per seam. */
static uint32_t *g_inner_input;
_Static_assert(THREAD_WORK_N <= 32, "the input-kind mask is one bit per kind");

static bool thread_work_kind_is_input(ThreadWorkKind kind)
{
    return kind == THREAD_WORK_DECODE || kind == THREAD_WORK_HTML_PARSE || kind == THREAD_WORK_CSS_PARSE ||
           kind == THREAD_WORK_XML_PARSE;
}
#endif

void thread_work_begin(ThreadWorkSpan *s)
{
    DCHECK(g_depth >= 0, "a thread-work span ended that never began");
    if (g_depth == g_inner_cap) {
        int cap = g_inner_cap ? 2 * g_inner_cap : 64;
        int64_t *grown = lexbor_realloc(g_inner, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "thread_work: OOM growing the span stack");
        g_inner = grown;
#if APICLIENT_DEV
        {
            uint32_t *kinds = lexbor_realloc(g_inner_input, (size_t)cap * sizeof *kinds);

            CHECK(kinds != NULL, "thread_work: OOM growing the span stack");
            g_inner_input = kinds;
        }
#endif
        g_inner_cap = cap;
    }
    s->depth = g_depth;
#if APICLIENT_DEV
    g_inner_input[g_depth] = 0;
#endif
    g_inner[g_depth++] = 0;
    s->t0 = quantum_thread_us();
}

void thread_work_end(ThreadWorkSpan *s, ThreadWorkKind kind, uint64_t bytes)
{
    int64_t took;

    DCHECK(kind < THREAD_WORK_N, "a thread-work span ended under a kind this census has no row for");
    DCHECK(g_depth > 0, "a thread-work span ended with none open");
    DCHECKF(s->depth == g_depth - 1, "a thread-work span begun at depth %d ended at depth %d, so an inner span is "
            "still open", s->depth, g_depth - 1);
    took = quantum_thread_us() - s->t0;
    g_depth--;
    if (g_depth > 0) g_inner[g_depth - 1] += took;
#if APICLIENT_DEV
    if (thread_work_kind_is_input(kind)) {
        DCHECKF(bytes == 0 || !(g_inner_input[g_depth] & (1u << kind)),
                "a thread-work span of input kind %d ended over an inner span of the same kind, so its bytes are "
                "counted and charged once per seam: charge input at the innermost seam that parses it and drop "
                "the outer span", (int)kind);
        if (g_depth > 0 && bytes > 0) g_inner_input[g_depth - 1] |= 1u << kind;
    }
    if (g_depth > 0) g_inner_input[g_depth - 1] |= g_inner_input[g_depth];
#endif
    if (JS_FlowResidencyOpen() || APICLIENT_UNPRICED_OPEN()) return;
    g_spans[kind]++;
    g_bytes[kind] += bytes;
    g_cpu_us[kind] += took - g_inner[g_depth];
}

void thread_work_residency_begin(void) { JS_FlowResidencyBegin(); }

void thread_work_residency_end(void) { JS_FlowResidencyEnd(); }

bool thread_work_residency_open(void) { return JS_FlowResidencyOpen(); }

uint64_t thread_work_residency_units(void) { return g_residency_units + JS_FlowResidencyWorkLife(); }

/* Every unit the thread retired on a flow's clock: the dispatch with its compile shares, the host charges and the
   births (quickjs.h's JSFlowWorkLedger, whose `dispatch` already holds its two non-opcode shares). */
static uint64_t thread_work_retired_life(void)
{
    JSFlowWorkLedger l;

    JS_FlowWorkLedgerRead(&l);
    return l.dispatch + l.script_tokenize + l.tokenize_unrested + l.json_tokenize + l.regexp_compile + l.codegen +
           l.compile_paid + l.host + l.births;
}

bool thread_work_analysis_open(void) { return g_analysis_depth > 0; }

void thread_work_analysis_begin(ThreadWorkAnalysis *a)
{
    DCHECK(a != NULL, "an analysis span was begun with no record to hold it");
    a->depth = g_analysis_depth++;
    a->retired = a->depth == 0 ? thread_work_retired_life() : 0;
    JS_FlowAnalysisBegin();
}

void thread_work_analysis_end(ThreadWorkAnalysis *a)
{
    DCHECKF(a != NULL && g_analysis_depth == a->depth + 1, "an analysis span begun at depth %d ended at depth %d",
            a ? a->depth : -1, g_analysis_depth - 1);
    g_analysis_depth--;
    JS_FlowAnalysisEnd();
    DCHECKF(g_analysis_depth > 0 || thread_work_retired_life() == a->retired,
            "an analysis span retired %llu units on the flow's clock (%llu at its begin) — the span runs the "
            "solver's bookkeeping and no page code, and a charge or a birth inside it retires nothing, so a unit "
            "here is an opcode or a compile that reads other flows' solver state",
            (unsigned long long)(thread_work_retired_life() - a->retired), (unsigned long long)a->retired);
}

/* Each kind's rate in the opcode unit per 1024 of its input. */
static const uint64_t PER_KIB[THREAD_WORK_N] = {
    [THREAD_WORK_DECODE] = THREAD_WORK_UNITS_PER_KIB_DECODE,
    [THREAD_WORK_HTML_PARSE] = THREAD_WORK_UNITS_PER_KIB_HTML,
    [THREAD_WORK_CSS_PARSE] = THREAD_WORK_UNITS_PER_KIB_CSS,
    [THREAD_WORK_XML_PARSE] = THREAD_WORK_UNITS_PER_KIB_XML,
    [THREAD_WORK_ORPHAN_WALK] = THREAD_WORK_UNITS_PER_KI_ORPHAN_ENTRIES,
    [THREAD_WORK_INTL] = THREAD_WORK_UNITS_PER_KIB_INTL,
    [THREAD_WORK_LAYOUT_BOX] = THREAD_WORK_UNITS_PER_KI_LAYOUT_BOXES,
    [THREAD_WORK_LAYOUT_LINE] = THREAD_WORK_UNITS_PER_KI_LINE_ITEMS,
    [THREAD_WORK_SELECTOR_MATCH] = THREAD_WORK_UNITS_PER_KI_SELECTOR_STEPS,
    [THREAD_WORK_DOM_WALK] = THREAD_WORK_UNITS_PER_KI_DOM_ELEMENTS,
    [THREAD_WORK_CSSOM_BUILD] = THREAD_WORK_UNITS_PER_KIB_CSSOM,
    [THREAD_WORK_STYLE_ASK] = THREAD_WORK_UNITS_PER_KI_STYLE_ASKS,
    [THREAD_WORK_IMAGE_DECODE] = THREAD_WORK_UNITS_PER_KIB_IMAGE_DECODE,
    [THREAD_WORK_IMAGE_MADE] = THREAD_WORK_UNITS_PER_KIB_IMAGE_MADE,
    [THREAD_WORK_TEXT_SHAPE] = THREAD_WORK_UNITS_PER_KI_TEXT_SHAPE,
    [THREAD_WORK_STRING_DOMAIN] = THREAD_WORK_UNITS_PER_KI_DOMAIN_WORDS,
    [THREAD_WORK_CANVAS_RASTER] = THREAD_WORK_UNITS_PER_KI_CANVAS_PIXELS,
    [THREAD_WORK_LAYOUT] = THREAD_WORK_UNITS_PER_KI_LAYOUT_UNITS,
    [THREAD_WORK_BOX_READ] = THREAD_WORK_UNITS_PER_KI_BOXES_READ,
    [THREAD_WORK_HEADER_READ] = THREAD_WORK_UNITS_PER_KI_HEADERS_READ,
    [THREAD_WORK_SHEET_EMIT] = THREAD_WORK_UNITS_PER_KI_EMITTED_RULES,
};

uint64_t thread_work_price(ThreadWorkKind kind, uint64_t bytes)
{
    DCHECK(kind != THREAD_WORK_SCRIPT_PARSE && kind < THREAD_WORK_N,
           "a price was asked for script parse or no kind — quickjs's tokenizer prices script parse itself");
    /* Rounded up per call: a step over a non-empty input costs at least the one unit an opcode does, and a
       remainder carried between calls would make one flow's charge depend on the flow that ran before it. */
    return (bytes * PER_KIB[kind] + 1023) / 1024;
}

void thread_work_charge(ThreadWorkKind kind, uint64_t bytes)
{
    uint64_t units;

    units = thread_work_price(kind, bytes);
    /* Work of an answer a layout job holds is that answer's, and a path pays for it when it reads one. The flow is served all
       the same, and the host is offered its turn. */
    if (layout_cost_take(units)) {
        if (APICLIENT_UNPRICED_OPEN()) return;
        g_charged_input[kind] += bytes;
        rest_unit_charged();
        quantum_step_turn_point(QUANTUM_TURN_HOST_WORK, units);
        return;
    }
    if (APICLIENT_UNPRICED_OPEN()) return;
    /* Each charge offers the host its turn after the work it charges (solver/quantum.h): a residency span retires
       nothing on the flow's clock, so the slice's budget never ends it and only the turn hands the thread back. */
    if (JS_FlowResidencyOpen()) {
        g_residency_units += units;
        quantum_step_turn_point(QUANTUM_TURN_RESIDENCY, units);
        return;
    }
    if (g_analysis_depth > 0) {
        quantum_step_turn_point(QUANTUM_TURN_ANALYSIS, units);
        return;
    }
    g_charged += units;
    g_charged_input[kind] += bytes;
    g_charged_units[kind] += units;
    if (units != 0) JS_FlowRetireWork(units);
    rest_unit_charged();
    quantum_step_turn_point(QUANTUM_TURN_HOST_WORK, units);
}

void thread_work_pay(uint64_t units)
{
    DCHECK_PRICED("a path paid for a layout answer inside an assert's condition or a dev build's second derivation");
    if (units == 0) return;
    g_charged += units;
    g_charged_input[THREAD_WORK_LAYOUT] += units;
    g_charged_units[THREAD_WORK_LAYOUT] += units;
    JS_FlowRetireWork(units);
}

void thread_work_note_discarded(uint64_t units) { g_discarded += units; }

void thread_work_note_banked(uint64_t units) { g_banked += units; }

uint64_t thread_work_units_of(ThreadWorkKind kind)
{
    DCHECK(kind < THREAD_WORK_N, "a charged-unit count was asked of a kind this census has no row for");
    return g_charged_units[kind];
}

void thread_work_units_read(uint64_t out[THREAD_WORK_N])
{
    for (int k = 0; k < THREAD_WORK_N; k++) out[k] = g_charged_units[k];
}

void thread_work_census(ThreadWorkCensus *out)
{
    int k;

    DCHECK(out != NULL, "the thread-work census was asked into nowhere");
    out->banked_units = g_banked;
    out->charged_units = g_charged;
    out->discarded_units = g_discarded;
    out->script_parse_bytes_all = JS_FlowParseBytesLife();
    for (k = 0; k < THREAD_WORK_N; k++) {
        out->spans[k] = g_spans[k];
        out->bytes[k] = g_bytes[k];
        out->cpu_us[k] = g_cpu_us[k];
        out->charged_input[k] = g_charged_input[k];
    }
}
