#include "test_forced_rows.h"

/* The rows of the `errorstack` document (fixture/errorstack.h), each Chrome for Testing 155.0.8059.84's answer to
   the same script (headless, fresh profile): the two statics' shapes, when the hook is read, how the limit is
   read, and that a thrown non-Error has no stack. */
static void probes_errorstack(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *want, *why; } want[] = {
        { "es-desc", "/api/es-desc", "10-true-true-true-absent",
          "Error.stackTraceLimit is not a writable, enumerable, configurable data property holding 10, or "
          "Error.prepareStackTrace exists before a page assigns it" },
        { "es-hook", "/api/es-hook", "LATE-B",
          "the stack accessor did not run the hook installed when the stack was first read" },
        { "es-getter", "/api/es-getter", "0-1-1",
          "an Error.prepareStackTrace getter did not run once, at the first stack read and not at construction" },
        { "es-limit", "/api/es-limit", "u.1.u0.u.0.0.0.1",
          "Error.stackTraceLimit was not read as a data property along %Error%'s chain, capturing no stack for a "
          "non-Number and calling no getter" },
        { "es-prim", "/api/es-prim", "undefined-false", "a thrown non-Error answered a stack" },
        { "es-head", "/api/es-head", "Error__m.Error.Error__a.N__a.Error__c.Error.Sub__s.TypeError__t.e",
          "the stack text's first line is not V8's header: the name read at the first stack read, then the message "
          "the constructor made" },
        { "es-head-read", "/api/es-head-read", "0-1-1-GN__g-_error__Error__boom_-_error_",
          "the header did not read the name once at the first stack read, or a throw from that read was not "
          "rendered as <error: ...> or <error>" },
        { "es-head-lines", "/api/es-head-lines", "Error__z-1",
          "a stack with no frames is not the header alone, or the header is not one line above the frames" },
        { "es-frames", "/api/es-frames", "esLn.U",
          "a function called from a script's top level did not answer V8's two frames, the function and the "
          "script's anonymous top level" },
        { "es-frames-map", "/api/es-frames-map", "cb.Array_map.U-at_Array_map___anonymous__-U.U",
          "a map callback's stack is not V8's callback, `at Array.map (<anonymous>)` and the top level, or a "
          "nameless function's frame is not its location alone" },
    };
    Probe rows[COUNTOF(want)];

    for (size_t i = 0; i < COUNTOF(want); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, param_value_is(js, want[i].url, "v", want[i].want), want[i].why);
        rows[i] = (Probe){ want[i].row, tt, want[i].url, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_errorstack);
