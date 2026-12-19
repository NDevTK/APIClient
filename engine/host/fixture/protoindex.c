#include "test_forced_rows.h"

/* The rows of the `protoindex` document (fixture/protoindex.h), each Chrome for Testing 155.0.8059.84's answer to
   the same script (headless, fresh profile): an array append through an index accessor or read-only slot on
   %Object.prototype% or %Array.prototype%, through a replaced prototype of %Array.prototype%, and in another
   same-origin realm whose %Object.prototype% this realm wrote. */
static void probes_protoindex(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *want, *why; } want[] = {
        { "pi-objset", "/api/pi-objset", "S7S8-1-false-false",
          "an append did not run %Object.prototype%'s index setter, or made an own element" },
        { "pi-objro", "/api/pi-objro", "TypeError-0-false",
          "an append over a read-only %Object.prototype% index was not refused" },
        { "pi-arrset", "/api/pi-arrset", "A9-1-false",
          "push did not run %Array.prototype%'s index setter, or made an own element" },
        { "pi-arrproto", "/api/pi-arrproto", "P4-1-false",
          "push did not reach the index setter of %Array.prototype%'s replaced prototype" },
        { "pi-xrealm", "/api/pi-xrealm", "X3X2-1-false-1-false",
          "an append in a child realm did not run the setter this realm put on the child's %Object.prototype%" },
    };
    Probe rows[COUNTOF(want)];

    for (size_t i = 0; i < COUNTOF(want); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, param_value_is(js, want[i].url, "v", want[i].want), want[i].why);
        rows[i] = (Probe){ want[i].row, tt, want[i].url, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_protoindex);
