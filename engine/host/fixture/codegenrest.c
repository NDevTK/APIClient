#include "test_forced_rows.h"
#include "solver/engine.h"

/* The row of the `codegenrest` document (fixture/codegenrest.h): the code generation after the parse is charged
   the instructions its passes process as host work and rests between them, read from the census quickjs.c's
   passes raise and from `sliceOverrunGapWork`, and both bodies still compute what they state. */
static void probes_codegenrest(const char *js, Probe *tab, int *n) {
    long input = tf_result_long(js, "twScriptCodegenInput"), rests = tf_result_long(js, "twScriptCodegenRests");
    long gap = tf_result_long(js, "sliceOverrunGapWork");
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/cgr-done", "a", "20000") && param_value_is(js, "/api/cgr-done", "n", "3000"),
             "NOT REACHED: no /api/cgr-done?a=20000&n=3000 record, so the program did not run both bodies to "
             "what they state");
    fold_row(&tt, &why, input >= 0 && rests >= 0,
             "the result document carries no `twScriptCodegenInput`/`twScriptCodegenRests` row from "
             "solver/metrics/cold.def");
    fold_row(&tt, &why, input >= 60000,
             "the code generation was not charged the 60000 instructions three passes over 20,000 statements "
             "process at the least");
    fold_row(&tt, &why, rests >= 2,
             "a code generation several work quanta long took no rest, so it held the thread from its first "
             "instruction to its last");
    /* An offer is made where the budget, asked every ENGINE_QUANTUM_ASK_EVERY polls of a unit each, is spent, so a
       turn that offers only there reaches it one quantum plus at most one period after the last. */
    fold_row(&tt, &why, gap >= 0 && gap <= ENGINE_QUANTUM_WORK + ENGINE_QUANTUM_ASK_EVERY,
             "a turn held the thread for more than a quantum and one ask period between two offers: a pass over "
             "a function's input ran to completion");
    const Probe rows[] = {
        { "codegen-rests", tt, "/api/cgr-done", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_codegenrest);
