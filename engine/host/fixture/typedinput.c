#include "test_forced_rows.h"

/* The rows of the `typedinput` document (fixture/typedinput.h). The document has one markup write, so its
   record is located by sink alone and its source is whatever the run says the field's value is. */
static void probes_typedinput(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", "", src, sizeof src);
    size_t span = 0;
    const char *rec = has ? s_record(js, "innerHTML", src, &span) : NULL;
    const char *td_why = NULL; int td_tt = 1;
    fold_row(&td_tt, &td_why, !!strstr(js, "\"/api/ti-input\""),
             "NOT REACHED: there is no /api/ti-input record, so the `input` handler was never driven");
    const char *ts_why = NULL; int ts_tt = 1;
    fold_row(&ts_tt, &ts_why, has,
             "NOT REACHED: there is no innerHTML @S record, so the field's value was not treated as input at the "
             "write");
    const char *tp_why = NULL; int tp_tt = 1;
    fold_row(&tp_tt, &tp_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the innerHTML search over the field's value did not fire a PoC");
    fold_row(&tp_tt, &tp_why, rec && memmem(rec, span, "{\"kind\":\"input\",\"target\":\"#tiField\"", 35) != NULL,
             "the PoC does not state typing into `#tiField` as its act");
    fold_row(&tp_tt, &tp_why, has && s_field(js, "innerHTML", src, "\"delivery\":\"user-input\""),
             "the record does not state the user-input delivery the typed text declares");
    const Probe rows[] = {
        { "ti-driven", td_tt, "/api/ti-input", SESS_EXPLORE, td_why },
        { "ti-sink", ts_tt, "'tiPreview'", SESS_EXPLORE, ts_why },
        { "ti-poc", tp_tt, "function tiOnInput", SESS_EXPLORE, tp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_typedinput);
