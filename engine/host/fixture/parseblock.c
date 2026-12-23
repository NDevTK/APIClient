#include "test_forced_rows.h"

/* The rows of the `parseblock` document (fixture/parseblock.h): what its scripts reported on the page's own run,
   every value Chrome 153.0.8010.12's. `key` is in the root document; the XML page is its iframe's. */
static void probes_parseblock(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *quoted, *key, *param, *want, *why; } R[] = {
        { "parseblock-order", "/api/pborder", "\"/api/pborder\"", "/api/pborder", "seq", "I1.T.B.I2.F.I3.E.I4.D.L",
          "HTML §13.2.7's execute the pending parsing-blocking scripts spins the event loop (T) and runs each "
          "blocking script (B, F, the failed one's `error` E) before the parser reads on, and execute the deferred "
          "scripts runs D after the parse and before DOMContentLoaded" },
        { "parseblock-spin", "/api/pbspin", "\"/api/pbspin\"", "/api/pbspin", "g", "undefined",
          "a timer an inline script queued did not run while the parse spun on the parsing-blocking script after it" },
        { "parseblock-spin-markup", "/api/pbspin", "\"/api/pbspin\"", "/api/pbspin", "after", "absent",
          "a task the spin ran saw markup the parser had not reached" },
        { "parseblock-global", "/api/pbglobal", "\"/api/pbglobal\"", "/api/pbglobal", "g", "number",
          "the inline script after a parsing-blocking script did not see the global that script defined" },
        { "parseblock-current-script", "/api/pbglobal", "\"/api/pbglobal\"", "/api/pbglobal", "cs", "/chunk/pbslow.js",
          "HTML §4.12.1.1's execute the script element did not set currentScript to the parsing-blocking script" },
        { "parseblock-readiness", "/api/pbglobal", "\"/api/pbglobal\"", "/api/pbglobal", "rs", "loading",
          "the parsing-blocking script ran after HTML §13.2.7 step 4 made the readiness interactive" },
        { "parseblock-later-markup", "/api/pbglobal", "\"/api/pbglobal\"", "/api/pbglobal", "after", "absent",
          "the markup after a parsing-blocking script was parsed before that script ran" },
        { "parseblock-scheme-fetch", "/api/pbfast", "\"/api/pbfast\"", "/api/pbfast", "g", "fast",
          "a `data:` parsing-blocking script answered at its park did not run before the next inline script" },
        { "parseblock-xml", "/api/pbxml", "\"/api/pbxml\"", "/xmlparseblock", "after", "absent",
          "HTML §14.2: the XML parser read the markup after its pending parsing-blocking script before running it" },
        { "parseblock-idl-handler", "/api/pbhandler", "\"/api/pbhandler\"", "/api/pbhandler", "w", "idl",
          "HTML §8.1.8.1's attribute change steps for the body's markup `onload` ran again after the parse, replacing "
          "the handler a script set while it ran" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, R[i].quoted), "NOT REACHED: the script that reports this made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/pblate\""), "NOT REACHED: the script that reports this made no request");
        fold_row(&tt, &why, param_unforced_is(js, "/api/pblate", "w", "after"),
                 "on the page's own run a chain of parsing-blocking scripts in one response's markup cost a round trip "
                 "each: HTML §13.2.8's speculative parser sends for them together");
        const Probe row[] = { { "parseblock-speculative", tt, "/api/pblate", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_parseblock);
