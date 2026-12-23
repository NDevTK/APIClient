#include "test_forced_rows.h"

/* The rows of the `attrtext` document (fixture/attrtext.h). */
static void probes_attrtext(const char *js, Probe *tab, int *n) {
    static const char WHY[] = "NOT REACHED, or the breakout stayed in the text of the element whose tag it ended";
    const Probe rows[] = {
        { "attr-text-area", s_fired_with(js, "innerHTML", (const char *const[]){ "location.hash", "</textarea>" }, 2),
          "atBox.innerHTML", SESS_EXPLORE, WHY },
        { "attr-text-script", s_fired_with(js, "innerHTML", (const char *const[]){ ".atUrl" }, 1), "c.atUrl", SESS_EXPLORE, WHY },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_attrtext);
