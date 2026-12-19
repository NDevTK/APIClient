#include "test_forced_rows.h"

/* The rows of the `numberform` document (fixture/numberform.h): each box's border box in the viewport, WxH@X_Y,
   and four values read back; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_numberform(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "20x10.015625@0_0", "Chrome: a `style` attribute's 10.015625px height is not laid out exactly" },
        { "c", "1234567.5x1@0_10.015625", "Chrome: a 1234567.5px width is not laid out at its declared value" },
        { "s", "20x10.015625@0_11.015625", "Chrome: a style rule's 10.015625px height is not laid out exactly" },
        { "f", "20x10.015625@0_21.03125", "Chrome: a lone math function's specified value lost digits" },
        { "g", "20x10@0_51.0625", "Chrome: the `gap` shorthand's row-gap lost digits" },
        { "sa", "10.0156px", "Chrome: a specified length does not read back in six significant digits" },
        { "sf", "calc(10.0156px)", "Chrome: a math function's specified value does not read back in six digits" },
        { "ss", "10.0156px", "Chrome: a style rule's length does not read back in six significant digits" },
        { "sg", "10.0156px", "Chrome: a shorthand's longhand does not read back in six significant digits" },
        { "ca", "10.0156px", "Chrome: a resolved height does not read back in six significant digits" },
    };
    const char *nf_why = NULL; int nf_tt = !!strstr(js, "\"/api/numberform\"");
    unsigned i;

    fold_row(&nf_tt, &nf_why, nf_tt,
             "NOT REACHED: there is no /api/numberform record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&nf_tt, &nf_why, param_value_is(js, "/api/numberform", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    /* Blink converts a specified length to a LayoutUnit, truncating it to 1/64 px. */
    int lu_tt = param_value_is(js, "/api/numberform", "b", "20x123.453125@0_61.0625");
    const Probe rows[] = {
        { "number-form", nf_tt, "/api/numberform", SESS_EXPLORE, nf_why },
        { "layout-unit-length", lu_tt, "/api/numberform", SESS_EXPLORE,
          lu_tt ? NULL : "Chrome: a 123.456789px height is not laid out at the 1/64 px floor of its double" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_numberform);
