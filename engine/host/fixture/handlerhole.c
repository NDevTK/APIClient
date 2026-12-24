#include "test_forced_rows.h"

/* The rows of the `handlerhole` document (fixture/handlerhole.h). */
static void probes_handlerhole(const char *js, Probe *tab, int *n) {
    static const char WHY[] = "NOT REACHED, or no program in the handler attribute ran";
    const Probe rows[] = {
        { "handler-program", s_fired_with(js, "innerHTML", (const char *const[]){ ".slice(1)" }, 1), "hhOne.innerHTML",
          SESS_EXPLORE, WHY },
        { "handler-string", s_fired_with(js, "innerHTML", (const char *const[]){ ".substring(1)" }, 1), "hhTwo.innerHTML",
          SESS_EXPLORE, WHY },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_handlerhole);
