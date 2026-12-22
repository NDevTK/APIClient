#include "test_forced_rows.h"

/* The rows of the `cspsrc` and `cspmeta` documents (fixture/cspsrc.h). */
static void probes_cspsrc(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *value, *why; } WANT[] = {
        { "dup", "0", "NOT REACHED, or a script whose tag repeats an attribute ran by its nonce" },
        { "open", "0", "a script with `<script` in an attribute ran by its nonce" },
        { "hash", "1", "the hash source did not admit its script" },
        { "prop", "1", "the `nonce` attribute was asked where the property differs" },
        { "attr", "0", "an inserted script with `<STYLE` in an attribute ran by its nonce" },
        { "none", "0", "a script with neither a nonce nor a hash ran" },
        { "style", "11px-11px", "a style element's nonce did not admit it" },
        { "v", "script-src-elem,script-src-elem,script-src-elem,script-src-elem", "the violations are not the four" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/cs-done", WANT[i].param, WANT[i].value), WANT[i].why);
    const Probe rows[] = { { "csp-source-lists", tt, "/api/cs-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspsrc);

static void probes_cspmeta(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cm-done-plain", "ran", "2"),
             "NOT REACHED, or a handler was refused on the path that adds no policy");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cm-done-plain", "v", "style-src-elem|style-src 'none'"),
             "the policy before the comma is not the one the style's violation names");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cm-done-late", "ran", "2"),
             "the policy written into an inserted <meta> did not refuse the handler, or its insertion did");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cm-done-late", "v",
                                       "style-src-elem|style-src 'none',script-src-attr|script-src-attr 'none'"),
             "that path's violations are not the two");
    const Probe rows[] = { { "csp-meta-policies", tt, "/api/cm-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspmeta);
