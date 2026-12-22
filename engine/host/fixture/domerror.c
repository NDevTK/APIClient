#include "test_forced_rows.h"

/* The rows of the `domerror` document (fixture/domerror.h). */
static void probes_domerror(const char *js, Probe *tab, int *n) {
    /* Each statement's own token, by its address. */
    int tt = 1;
    const char *why = NULL;
    const TfErrEdges *e_remode = tf_err_edges("reentrant");
    const char *remodereport_why = NULL;
    int remodereport_tt = 1;

    fold_row(&remodereport_tt, &remodereport_why, e_remode->stands > 0,
             "NOT REACHED: the stream never announced `reentrant`, so the exception the INNER `reportError` "
             "was handed went unreported — HTML §8.1.4.6 \"Runtime script errors\" encloses the whole fire in "
             "\"if global is not in error reporting mode\", so a call made from inside an `error` listener "
             "offers no listener the chance to cancel and reaches the report with notHandled still true. An "
             "absent announcement is therefore either the inner call not running at all — which "
             "`/api/reporterrormode`'s own rung would also fail — or this engine swallowing an exception the "
             "standard reports");
    fold_row(&remodereport_tt, &remodereport_why, e_remode->retracted == 0,
             "the stream printed a CORRECTION for `reentrant` — a reported exception is not a rejection and "
             "has no handler that could arrive later, so a retraction here is this engine withdrawing a "
             "report §8.1.4.6 requires it to make");
    fold_row(&remodereport_tt, &remodereport_why, e_remode->stands_here == e_remode->stands,
             "`reentrant` was announced from an address that is NOT this document's own — the value is "
             "constructed and reported by a listener this document installs, so §8.1.4.6's throw site is this "
             "document and a different one means the position was derived from something other than the "
             "reported value's own backtrace");
    fold_row(&remodereport_tt, &remodereport_why, tf_err_listed(js, "pageErrors", "reentrant"),
             "the stream announced `reentrant` and the result document does not carry it in `pageErrors` — "
             "the two routes disagree about an error that stands, and a consumer reading only the document "
             "would be told this page reported nothing");
    {
        static const char *const TOKENS[][2] = {
            { "/api/csscontainer", "CQOK" }, { "/api/csscontainerText", "CQTEXTOK" }, { "/api/csscontainerConds", "CQCONDOK" },
            { "/api/csscontainerText2", "CQCSSTEXTOK" }, { "/api/reporterrordesc", "isREDESC" },
            { "/api/reporterrorfire", "isREFIRE" }, { "/api/reporterrorinfo", "isREINFO" }, { "/api/reporterrormode", "isREMODE" },
            { "/api/reporterrorthis", "isRETHIS" }, { "/api/reporterrorany", "isREANY" },
        };

        for (size_t i = 0; i < COUNTOF(TOKENS); i++)
            fold_row(&tt, &why, emitted_record_has(js, TOKENS[i][0], TOKENS[i][1]), TOKENS[i][0]);
    }
    const Probe rows[] = {
        { "report-error", tt, "/api/reporterrordesc", SESS_EXPLORE, why },
        { "remode-report", remodereport_tt, "/api/reporterrormode", SESS_EXPLORE, remodereport_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_domerror);
