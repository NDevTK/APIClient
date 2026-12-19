#include "test_forced_rows.h"

/* The rows of the `linkimage` document (fixture/linkimage.h). */
static void probes_linkimage(const char *js, Probe *tab, int *n) {
    /* HTML §4.6.8.20's "to preload" step 2 over a parser-inserted link and a script-inserted one: each link's
       candidates reach the surface, which they do only once the selection has run over its source set. */
    const char *li_why = NULL; int li_tt = 1;
    fold_row(&li_tt, &li_why, param_value_is(js, "/api/linkimage", "n", "2"),
             "NOT REACHED: there is no /api/linkimage record naming two links, so the document aborted before "
             "its fetch");
    fold_row(&li_tt, &li_why, !!strstr(js, "/lpre/p-400.png\"") && !!strstr(js, "/lpre/p-800.png\""),
             "HTML §4.6.8.20: the parser-inserted `as=image` link's width-descriptor candidates are not recorded, "
             "so its selection over §4.8.4.3.11's 300px source size did not run");
    fold_row(&li_tt, &li_why, !!strstr(js, "/lpre/d-1x.png\"") && !!strstr(js, "/lpre/d-2x.png\""),
             "HTML §4.6.8.20: the script-inserted `as=image` link's density candidates are not recorded, so its "
             "insertion steps did not select from its source set");
    const Probe rows[] = {
        { "link-image-select", li_tt, "/api/linkimage", SESS_EXPLORE, li_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linkimage);
