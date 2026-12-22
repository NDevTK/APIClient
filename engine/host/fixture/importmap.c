#include "test_forced_rows.h"

/* The rows of the `importmap` document (fixture/importmap.h). */
static void probes_importmap(const char *js, Probe *tab, int *n) {
    const char *im_ask_why = NULL;
    int im_ask = 1;
    fold_row(&im_ask, &im_ask_why, param_value_is(js, "/api/imask", "w", "imASK"),
             "NOT REACHED: there is no /api/imask record, so the import-map statement never ran");
    const char *im_map_why = NULL;
    int im_map = 1;
    fold_row(&im_map, &im_map_why, param_value_is(js, "/api/immap", "w", "imDEF"),
             "a bare specifier the first import map maps did not load its module — `TypeError` is either no map "
             "registered or the second map's conflicting rule (to the JSON-served `/chunk/mdbad.js`) having "
             "replaced the first's");
    const char *im_merge_why = NULL;
    int im_merge = 1;
    fold_row(&im_merge, &im_merge_why, param_value_is(js, "/api/immerge", "w", "imgDEF"),
             "a bare specifier only the second import map maps did not load — the merge did not add a new map's "
             "rule for a specifier the existing map lacks");
    const char *im_skip_why = NULL;
    int im_skip = 1;
    fold_row(&im_skip, &im_skip_why, param_value_is(js, "/api/imskip", "w", "isGOOD"),
             "an import map whose other entries are invalid did not register its valid one — an invalid address, "
             "an empty key or an unknown top-level key is skipped or nulled, never thrown");
    const char *im_null_why = NULL;
    int im_null = 1;
    fold_row(&im_null, &im_null_why, param_value_is(js, "/api/imnull", "w", "TypeError"),
             "a specifier whose import map address is invalid did not reject with TypeError — sort and normalize a"
             " module specifier map sets it to null, and resolve an imports match throws on a null entry");
    const char *im_scope_out_why = NULL;
    int im_scope_out = 1;
    fold_row(&im_scope_out, &im_scope_out_why, param_value_is(js, "/api/imscopeout", "w", "TypeError"),
             "a mapping scoped to `/chunk/` applied to the document's own referrer");
    const char *im_scope_in_why = NULL;
    int im_scope_in = 1;
    fold_row(&im_scope_in, &im_scope_in_why, param_value_is(js, "/api/imscopein", "w", "siLOADED"),
             "a mapping scoped to `/chunk/` did not apply to a module served from under `/chunk/`");
    const char *im_late1_why = NULL;
    int im_late1 = 1;
    fold_row(&im_late1, &im_late1_why, param_value_is(js, "/api/imlate1", "w", "TypeError"),
             "`/chunk/mdlate.js`, served as JSON, did not reject with TypeError — the reach witness for the resolved "
             "module set record the second import map is merged against");
    const char *im_late2_why = NULL;
    int im_late2 = 1;
    fold_row(&im_late2, &im_late2_why, param_value_is(js, "/api/imlate2", "w", "TypeError"),
             "a later import map's rule for a specifier already in the resolved module set was merged — `ilLOADED` "
             "is `/chunk/mdlate.js` remapped to `/chunk/mdmod.js`, where the merge removes rules that impact an "
             "already resolved module");
    const char *im_err_why = NULL;
    int im_err = 1;
    fold_row(&im_err, &im_err_why, param_value_is(js, "/api/imerr", "w", "imSYNTAX")
                                   && param_value_count_of(js, "/api/imerr", "w", "imNONE") == 0,
             "an import map that does not parse was not reported at the global as its SyntaxError (HTML §8.1.4.8's"
             " register an import map)");
    const Probe rows[] = {
        { "im-ask", im_ask, "/api/imask", SESS_EXPLORE, im_ask_why },
        { "im-map", im_map, "/api/imask", SESS_EXPLORE, im_map_why, .gate = "im-ask" },
        { "im-merge", im_merge, "/api/imask", SESS_EXPLORE, im_merge_why, .gate = "im-ask" },
        { "im-skip", im_skip, "/api/imask", SESS_EXPLORE, im_skip_why, .gate = "im-ask" },
        { "im-null", im_null, "/api/imask", SESS_EXPLORE, im_null_why, .gate = "im-ask" },
        { "im-scope-out", im_scope_out, "/api/imask", SESS_EXPLORE, im_scope_out_why, .gate = "im-ask" },
        { "im-scope-in", im_scope_in, "/api/imask", SESS_EXPLORE, im_scope_in_why, .gate = "im-ask" },
        { "im-late1", im_late1, "/api/imlate1", SESS_EXPLORE, im_late1_why },
        { "im-late2", im_late2, "/api/imask", SESS_EXPLORE, im_late2_why, .gate = "im-ask" },
        { "im-err", im_err, "/api/imerr", SESS_EXPLORE, im_err_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_importmap);
