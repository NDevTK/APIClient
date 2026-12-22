#include "test_forced_rows.h"

/* The rows of the `ttattr` document (fixture/ttattr.h). */
static void probes_ttattr(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *log; } PATHS[] = {
        { "/api/ta-done-none",
          "src_ta.jsta.js.srcstr_a.srchtml_4.doc_4.docstr_a.docurl_20.img_ta.js.attrsrc_ta.js.a"
          "ttrdoc_4.attron_s=1function.attronstr_a.attronhtml_4.attrtitle_4.ns_ta.js.svg_ta.js."
          "forged_4.lone_65533" },
        { "/api/ta-done-enforce",
          "src_ta.jsta.js.srcstr_TypeError.srchtml_TypeError.doc_4.docstr_TypeError.docurl_Type"
          "Error.img_ta.js.attrsrc_ta.js.attrdoc_4.attron_s=1function.attronstr_TypeError.attro"
          "nhtml_TypeError.attrtitle_4.ns_ta.js.svg_ta.js.forged_4.lone_65533" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(PATHS); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, PATHS[i].url, "l", PATHS[i].log),
                 "NOT REACHED, or a sink refuses what Chrome takes, or takes what it refuses");
    const Probe rows[] = { { "trusted-attribute-sinks", tt, "/api/ta-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ttattr);
