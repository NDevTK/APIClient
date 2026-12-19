#include "test_forced_rows.h"

/* The rows of the `custommedia` document. */
static void probes_custommedia(const char *js, Probe *tab, int *n) {
    /* CSS Syntax 3 §8 discards an at-rule the user agent does not recognize, and Chrome 155 does not recognize
       Media Queries 5's `@custom-media`, so the sheet holds two rules and `(--n)` is unknown
       (fixture/custommedia.h). */
    const char *cmedia_why = NULL; int cmedia_tt = 1;
    fold_row(&cmedia_tt, &cmedia_why, !!strstr(js, "\"/api/cmedia\""),
             "NOT REACHED: there is no /api/cmedia record at all — the document aborted before its script ran");
    fold_row(&cmedia_tt, &cmedia_why, param_value_is(js, "/api/cmedia", "n", "2"),
             "CSS Syntax 3 §8: the unrecognized `@custom-media` is not discarded, so `cssRules` is not 2 long");
    fold_row(&cmedia_tt, &cmedia_why, param_value_is(js, "/api/cmedia", "m", "false"),
             "Media Queries 4 §3.2: `(--n)` is general-enclosed and unknown, yet matchMedia matched it");
    fold_row(&cmedia_tt, &cmedia_why, param_value_is(js, "/api/cmedia", "c", "true"),
             "the `@media (--n)` block applied to `#a`, which an unknown condition leaves unstyled");
    fold_row(&cmedia_tt, &cmedia_why, param_value_is(js, "/api/cmedia", "i", "undefined"),
             "CSSCustomMediaRule is exposed, which Chrome 155 does not ship");
    /* And CSS Fonts 4 §6.9.1's `@historical-forms`, which Chrome 155 does not recognize either. */
    const char *hforms_why = NULL; int hforms_tt = 1;
    fold_row(&hforms_tt, &hforms_why, param_value_is(js, "/api/cmedia", "h", "false"),
             "CSSFontFeatureValuesRule has a `historicalForms` map, which Chrome 155's IDL does not declare");
    /* `(--n)` is unknown in every environment, so its answer reads no environment fact and is no source. */
    const char *mconst_why = NULL; int mconst_tt = 1;
    fold_row(&mconst_tt, &mconst_why,
             emitted_record_has(js, "/api/cmedia", "\"name\":\"m\",\"location\":\"query\",\"valueClass\":\"concrete\""),
             "no /api/cmedia record carries `m` as a concrete param");
    fold_row(&mconst_tt, &mconst_why,
             !emitted_record_has(js, "/api/cmedia", "\"name\":\"m\",\"location\":\"query\",\"valueClass\":\"unknown\""),
             "matchMedia('(--n)').matches reached the address as an environment source, though no environment "
             "can make an unknown query match");
    fold_row(&hforms_tt, &hforms_why, param_value_is(js, "/api/cmedia", "s", "1"),
             "the `@swash` block beside an ignored `@historical-forms` did not fill its map with one entry");
    const Probe rows[] = {
        { "custom-media-unrecognized", cmedia_tt, "/api/cmedia", SESS_EXPLORE, cmedia_why },
        { "historical-forms-unrecognized", hforms_tt, "/api/cmedia", SESS_EXPLORE, hforms_why },
        { "media-query-constant-not-a-source", mconst_tt, "/api/cmedia", SESS_EXPLORE, mconst_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_custommedia);
