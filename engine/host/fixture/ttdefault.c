#include "test_forced_rows.h"

/* The rows of the `ttdefault` document (fixture/ttdefault.h). `%` is the path's own word. */
static void probes_ttdefault(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *value, *why; } WANT[] = {
        { "inner", "%", "NOT REACHED, or innerHTML did not take the default policy's string" },
        { "drop", "TypeError", "a policy that answered null did not refuse the string" },
        { "outer", "%", "outerHTML did not take the policy's string" },
        { "adj", "%%", "insertAdjacentHTML did not take the policy's string" },
        { "unsafe", "%", "setHTMLUnsafe did not take the policy's string" },
        { "frag", "%", "createContextualFragment did not take the policy's string" },
        { "parse", "%", "parseFromString did not take the policy's string" },
        { "attr", "%", "setAttribute did not take the policy's string" },
        { "attrns", "%", "setAttributeNS did not take the policy's string" },
        { "node", "%", "setAttributeNode did not take the policy's string" },
        { "srcdoc", "%", "the srcdoc setter did not take the policy's string" },
        { "text", "%", "a script's text setter did not take the policy's string" },
        { "itext", "%2", "a script's innerText setter did not take the policy's string" },
        { "src", "/td-%.js", "a script's src setter did not take the policy's URL" },
        { "write", "%", "document.write did not take the policy's string" },
        { "worker", "made", "the Worker constructor threw" },
    };
    static const char *const PATHS[] = { "one", "two" };
    const char *why = NULL;
    int tt = 1;

    for (size_t k = 0; k < COUNTOF(PATHS); k++) {
        char url[64], want[64];

        snprintf(url, sizeof url, "/api/td-done-%s", PATHS[k]);
        for (size_t i = 0; i < COUNTOF(WANT); i++) {
            size_t w = 0;

            for (const char *c = WANT[i].value; *c; c++) {
                if (*c == '%') w += (size_t)snprintf(want + w, sizeof want - w, "%s", PATHS[k]);
                else w += (size_t)snprintf(want + w, sizeof want - w, "%c", *c);
            }
            fold_row(&tt, &why, param_value_only_undriven(js, url, WANT[i].param, want), WANT[i].why);
        }
        snprintf(url, sizeof url, "/api/td-sinks-%s", PATHS[k]);
        fold_row(&tt, &why, param_value_only_undriven(js, url, "k",
                     "Element_innerHTML,Element_innerHTML,Element_outerHTML,Element_insertAdjacentHTML,"
                     "Element_setHTMLUnsafe,Range_createContextualFragment,DOMParser_parseFromString,Element_onclick,"
                     "Element_onfocus,Element_onblur,HTMLIFrameElement_srcdoc,HTMLScriptElement_text,"
                     "HTMLScriptElement_innerText,HTMLScriptElement_src,Document_write,Worker_constructor"),
                 "the callback was not given each sink's name, once, in order");
    }
    const Probe rows[] = { { "default-policy-at-every-sink", tt, "/api/td-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ttdefault);
