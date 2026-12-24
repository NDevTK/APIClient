/* The stretch census. See stretch_census.h. */
#include "solver/stretch_census.h"

#include <stdio.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/json_buf.h"
#include "core/css/css_style_declaration.h"   /* cssom_rules_parse_units_life */
#include "core/timing/thread_work.h"
#include "solver/engine.h"   /* ENGINE_QUANTUM_WORK */

/* The passes: the ledger's shares, then the host's kinds after THREAD_WORK_SCRIPT_PARSE, whose bytes quickjs's
   tokenizer charges as `script-tokenize` (a parse that can rest) and `script-tokenize-whole` (one that cannot).
   THREAD_WORK_CSS_PARSE is split into `css-parse-cssom`, a sheet build's parse, and `css-parse-cascade`, the
   rest: the author match's parse of a sheet's emission. */
enum {
    PASS_OPCODE, PASS_STEP_MACHINE, PASS_REGEXP_MATCH, PASS_SCRIPT_TOKENIZE, PASS_SCRIPT_TOKENIZE_WHOLE,
    PASS_JSON_TOKENIZE, PASS_REGEXP_COMPILE, PASS_CODEGEN, PASS_COMPILE_PAID, PASS_COLLECTOR_BIRTHS, PASS_HOST_OTHER,
    PASS_CSS_PARSE_CSSOM,
    PASS_THREAD_WORK0,
    PASS_N = PASS_THREAD_WORK0 + THREAD_WORK_N - 1
};
static const char *const PASS_NAMES[PASS_N] = {
    "opcode", "step-machine", "regexp-match", "script-tokenize", "script-tokenize-whole", "json-tokenize",
    "regexp-compile", "codegen", "compile-paid", "collector-births", "host-other", "css-parse-cssom",
    "decode", "html-parse", "css-parse-cascade", "xml-parse", "orphan-walk", "intl", "layout-box",
    "layout-line", "selector-match", "dom-walk", "cssom-build", "style-ask", "image-decode",
    "image-made", "text-shape", "string-domain", "canvas-raster", "layout-paid", "box-read", "header-read", "sheet-emit",
};
_Static_assert(THREAD_WORK_SCRIPT_PARSE == 0 && THREAD_WORK_SHEET_EMIT == THREAD_WORK_N - 1 && PASS_N == 33,
               "PASS_NAMES spells core/timing/thread_work.h's kinds after script parse in their order");

#define STRETCH_ATTRIBUTE_WORK (ENGINE_QUANTUM_WORK / 100)

/* Lifetime folds per arm and pass. */
static int64_t g_widest[STEP_UNIT_N][PASS_N];
static long g_over_quantum[STEP_UNIT_N][PASS_N], g_over_tenth[STEP_UNIT_N][PASS_N];
/* The open turn's stretches per pass, folded at its close, when its arm is known. */
static int64_t g_turn_widest[PASS_N];
static long g_turn_over_quantum[PASS_N], g_turn_over_tenth[PASS_N];
static int g_turn_open;
/* Each pass's lifetime work at the last stretch's close. */
static uint64_t g_at[PASS_N];

static void ledger_read(uint64_t out[PASS_N])
{
    JSFlowWorkLedger l;
    uint64_t kinds[THREAD_WORK_N], hosted = 0;

    JS_FlowWorkLedgerRead(&l);
    thread_work_units_read(kinds);
    DCHECKF(l.dispatch >= l.machine_steps + l.regexp_backedges,
            "the ledger's dispatch count (%llu) is below its machine-step and regexp back-edge shares (%llu, %llu) "
            "— each of those is raised beside a dispatch count", (unsigned long long)l.dispatch,
            (unsigned long long)l.machine_steps, (unsigned long long)l.regexp_backedges);
    out[PASS_OPCODE] = l.dispatch - l.machine_steps - l.regexp_backedges;
    out[PASS_STEP_MACHINE] = l.machine_steps;
    out[PASS_REGEXP_MATCH] = l.regexp_backedges;
    out[PASS_SCRIPT_TOKENIZE] = l.script_tokenize;
    out[PASS_SCRIPT_TOKENIZE_WHOLE] = l.tokenize_unrested;
    out[PASS_JSON_TOKENIZE] = l.json_tokenize;
    out[PASS_REGEXP_COMPILE] = l.regexp_compile;
    out[PASS_CODEGEN] = l.codegen;
    out[PASS_COMPILE_PAID] = l.compile_paid;
    out[PASS_COLLECTOR_BIRTHS] = l.births;
    for (int k = THREAD_WORK_SCRIPT_PARSE + 1; k < THREAD_WORK_N; k++) {
        out[PASS_THREAD_WORK0 + k - 1] = kinds[k];
        hosted += kinds[k];
    }
    DCHECKF(kinds[THREAD_WORK_SCRIPT_PARSE] == 0 && l.host >= hosted,
            "the host retired %llu units and thread_work_charge %llu of them (script parse %llu) — every charge "
            "retires through JS_FlowRetireWork and none is script parse's", (unsigned long long)l.host,
            (unsigned long long)hosted, (unsigned long long)kinds[THREAD_WORK_SCRIPT_PARSE]);
    out[PASS_HOST_OTHER] = l.host - hosted;
    /* A sheet build's parse (a `<style>`, replaceSync, insertRule, a linked sheet) apart from the cascade's. */
    {
        uint64_t cssom = cssom_rules_parse_units_life();

        DCHECKF(cssom <= out[PASS_THREAD_WORK0 + THREAD_WORK_CSS_PARSE - 1],
                "the CSSOM builds' CSS parse units (%llu) exceed every CSS parse unit charged (%llu) — the first "
                "is a share of the second", (unsigned long long)cssom,
                (unsigned long long)out[PASS_THREAD_WORK0 + THREAD_WORK_CSS_PARSE - 1]);
        out[PASS_CSS_PARSE_CSSOM] = cssom;
        out[PASS_THREAD_WORK0 + THREAD_WORK_CSS_PARSE - 1] -= cssom;
    }
}

void stretch_turn_open(void)
{
    DCHECK(!g_turn_open, "a turn's stretch census opened inside an open turn");
    g_turn_open = 1;
    ledger_read(g_at);
    for (int p = 0; p < PASS_N; p++) g_turn_widest[p] = 0, g_turn_over_quantum[p] = 0, g_turn_over_tenth[p] = 0;
}

void stretch_close(int64_t work)
{
    uint64_t now[PASS_N];
    int top = 0;

    DCHECK(g_turn_open, "a stretch closed with no turn open — every offer is inside a scheduler step");
    DCHECKF(work >= 0, "a stretch of %lld units — its two readings are of one monotone counter", (long long)work);
    ledger_read(now);
    if (work >= STRETCH_ATTRIBUTE_WORK) {
        for (int p = 1; p < PASS_N; p++)
            if (now[p] - g_at[p] > now[top] - g_at[top]) top = p;
        if (work > g_turn_widest[top]) g_turn_widest[top] = work;
        if (work > ENGINE_QUANTUM_WORK) g_turn_over_quantum[top]++;
        if (work > ENGINE_QUANTUM_WORK / 10) g_turn_over_tenth[top]++;
    }
    for (int p = 0; p < PASS_N; p++) g_at[p] = now[p];
}

void stretch_turn_close(int64_t tail, StepUnit arm)
{
    DCHECKF(arm < STEP_UNIT_N, "a turn closed in arm %d, which solver/step_unit.h does not list", (int)arm);
    stretch_close(tail);
    g_turn_open = 0;
    for (int p = 0; p < PASS_N; p++) {
        if (g_turn_widest[p] > g_widest[arm][p]) g_widest[arm][p] = g_turn_widest[p];
        g_over_quantum[arm][p] += g_turn_over_quantum[p];
        g_over_tenth[arm][p] += g_turn_over_tenth[p];
    }
}

/* Composes one of the two rows: `pair` selects the overrun counts over the widest stretch. Measured, then
   written, as solver/compose.h does. */
static char *stretch_json(int pair)
{
    char *out = NULL;
    int need = 0;

    for (int write = 0; write < 2; write++) {
        int hi = 0, arms = 0;

#define EMIT(...) hi += snprintf(out ? out + hi : NULL, out ? (size_t)(need + 1 - hi) : 0, __VA_ARGS__)
        EMIT("{");
        for (int a = 0; a < STEP_UNIT_N; a++) {
            int cells = 0;

            for (int p = 0; p < PASS_N; p++) {
                if (g_widest[a][p] == 0) continue;
                if (!cells++) EMIT("%s\"%s\":{", arms++ ? "," : "", step_unit_name((StepUnit)a));
                else EMIT(",");
                if (pair) EMIT("\"%s\":[%ld,%ld]", PASS_NAMES[p], g_over_quantum[a][p], g_over_tenth[a][p]);
                else EMIT("\"%s\":%lld", PASS_NAMES[p], (long long)g_widest[a][p]);
            }
            if (cells) EMIT("}");
        }
        EMIT("}");
#undef EMIT
        if (!out) {
            need = hi;
            out = json_buf_block((size_t)need + 1);
            if (!out) return NULL;
        } else {
            DCHECKF(hi == need, "the stretch census was written to %d bytes and measured for %d — both passes read "
                    "one table", hi, need);
        }
    }
    return out;
}

char *stretch_widest_json(void) { return stretch_json(0); }
char *stretch_overruns_json(void) { return stretch_json(1); }
