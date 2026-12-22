#include "test_forced_rows.h"

/* The rows of the `domforms` document (fixture/domforms.h). */
static void probes_domforms(const char *js, Probe *tab, int *n) {
    int form_tt = 1;
    const char *form_why = NULL;
    int scrign_tt = 1;
    const char *scrign_why = NULL;
    fold_row(&scrign_tt, &scrign_why, strstr(js, "\"/api/scrign\"") != NULL,
             "NOT REACHED: there is no /api/scrign record, so the enumeration setter statement did not run");
    fold_row(&scrign_tt, &scrign_why, !emitted_record_has(js, "/api/scrign", "threw"),
             "Web IDL §3.7.6's setter THREW on a string outside the enumeration; an attribute setter ignores "
             "it and only an operation argument throws");
    fold_row(&scrign_tt, &scrign_why, !emitted_record_has(js, "/api/scrign", "changed"),
             "Web IDL §3.7.6's setter STORED a string outside the enumeration; the attribute must keep 'manual'");
    fold_row(&scrign_tt, &scrign_why, emitted_record_has(js, "/api/scrign", "isignored"),
             "the /api/scrign record carries no `isignored` value");
    fold_row(&form_tt, &form_why, !strstr(js, "wrong"), "a statement of the document recorded its `wrong` token");
    fold_row(&form_tt, &form_why, emitted_record_has(js, "/api/formstate", "isform"), "/api/formstate");
    fold_row(&form_tt, &form_why, strstr(js, "\"https://x.test/api/search\"") != NULL,
             "§4.10 submit() derived the GET at all — NO /api/search record exists, so the form was never "
             "submitted and nothing below this is about the entry list");
    fold_row(&form_tt, &form_why, param_value_is(js, "https://x.test/api/search", "q", "{state}.q"),
             "§4.10 the record EXISTS and its `q` does not carry `{state}.q` as a whole value — the named "
             "field lost its SOURCE in the entry list, or an invented value stands where the source belongs");
    fold_row(&form_tt, &form_why, !strstr(js, "\"off\""),
             "§4.10 a DISABLED control contributed nothing");
    fold_row(&form_tt, &form_why, !emitted_record_has(js, "https://x.test/api/search", "\"agree\""),
             "§4.10 the UNCHECKED box contributed to the first submission");
    fold_row(&form_tt, &form_why, emitted_record_has(js, "https://x.test/api/consent", "\"agree\""),
             "§4.10 the box CHECKED before the second submit did not contribute to it");
    fold_row(&form_tt, &form_why, !strstr(js, "/api/never"),
             "§4.10 requestSubmit()'s CANCELLED form never reached its action");
    fold_row(&form_tt, &form_why, !!strstr(js, "\"https://x.test/api/didsubmit\""),
             "§4.10 requestSubmit()'s uncancelled form reached its action");
    fold_row(&form_tt, &form_why, param_value_is(js, "https://x.test/api/didsubmit", "ok", "rs"),
             "§4.10 the uncancelled form's entry list carried the control's VALUE: /api/didsubmit's `ok` is "
             "not `rs`. Asked of this record's own param because `\"rs\"` unscoped was two bytes any other "
             "statement could answer, and the form reaching its action is the clause above it");
    const Probe rows[] = {
        { "form-algo", form_tt, "/api/formstate", SESS_EXPLORE, form_why },
        { "idl-enum-setter-ignores", scrign_tt, "/api/scrign", SESS_EXPLORE, scrign_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_domforms);
