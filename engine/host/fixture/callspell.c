#include "test_forced_rows.h"

/* The rows of the `callspell` and `callleave` documents (fixture/callspell.h). */
static void probes_callspell(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *name; int proven; } ROW[] = {
        { "spell-call", "splCall", 1 },     { "spell-nested", "splNested", 1 }, { "spell-list", "splList", 1 },
        { "spell-test", "splTest", 1 },     { "spell-key", "splKey", 1 },       { "spell-template", "splTemplate", 1 },
        { "spell-throws", "splThrows", 1 }, { "leave-idle", "splIdle", 1 },     { "leave-arm", "splArm", 1 },
        { "leave-broken", "splBroken", 1 }, { "leave-quote", "splQuote", 1 },   { "leave-both", "splBoth", 0 },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const int fired = s_fired_with(js, "eval", (const char *const[]){ ROW[i].name }, 1);

        rows[i] = (Probe){ ROW[i].row, fired == ROW[i].proven, ROW[i].name, SESS_EXPLORE,
                           ROW[i].proven ? "NOT REACHED, or no breakout of the program ran"
                                         : "an attack was stated that Chrome does not run" };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_callspell);
