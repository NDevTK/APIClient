#include "test_forced_rows.h"

/* The rows of the `srcreach` document (fixture/srcreach.h). */
static void probes_srcreach(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr1-search-params", "/api/sr1-arm", "{location.search}[sra]", 1, "srRow('sr1'" },
        { "sr2-url-href", "/api/sr2-arm", "{location.search}[srb]", 1, "srRow('sr2'" },
        { "sr15-document-url", "/api/sr15-arm", "{location.search}[srn]", 1, "srRow('sr15'" },
        { "sr16-url-parts", "/api/sr16-arm", "[sro]", 0, "srRow('sr16'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
    {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, sr_census(js, "_sinkReached") > 0,
                 "NOT REACHED: the constant markup write never reached the sink");
        fold_row(&tt, &why, sr_census(js, "_sinkTainted") == 0,
                 "a constant markup write after two source reads counted as tainted");
        const Probe rows[] = {
            { "srn-untainted", tt, "srn-constant", SESS_EXPLORE, why },
        };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_srcreach);
