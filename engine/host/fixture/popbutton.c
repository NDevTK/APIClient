#include "test_forced_rows.h"

/* The rows of the `popbutton` document (fixture/popbutton.h): each request states its part's log as Chrome does. */
static void probes_popbutton(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *key, *at, *want; } R[] = {
        { "popbutton-target", "pbSay('target')", "/api/pb/target", "PoT_1_PcT_0_PoS_PcH_PoI_1_Pc-" },
        { "popbutton-command", "pbSay('command')", "/api/pb/command",
          "show-popoverCtruefalsetrue_PoC_10_Pc-_show-popoverCtruefalsetrue_0_--mineUtruefalsetrue_QoBad_1" },
        { "popbutton-dialog", "pbSay('dialog')", "/api/pb/dialog",
          "show-modalDtruefalsetrue_DlgoD_truetrue_closeXtruefalsetrue_DlgcX_falsedone" },
        { "popbutton-idl", "pbSay('idl')", "/api/pb/idl", "pbPtoggleshow-popover_[]pbQ_pbP_false" },
        { "popbutton-shadow", "pbSay('shadow')", "/api/pb/shadow", "truetrue" },
        { "popbutton-gone", "pbSay('gone')", "/api/pb/gone", "1_Po-_Pc-_0_Po-_false_0" },
    };
    static char said[COUNTOF(R)][1200];

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this log was not made");
        fold_row(&tt, &why, param_value_is(js, R[i].at, "l", R[i].want),
                 rr_why(js, R[i].at, "the log is not Chrome's", said[i], sizeof said[i]));
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

/* The rows of the `popdismiss` document: what each click listener reads after the person's press and release. */
static void probes_popdismiss(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *want, *act, *not_reached; } R[] = {
        { "popdismiss-outside", "/api/pd/pdOut", "00t", "\"kind\":\"click\",\"target\":\"#pdOut\"",
          "NOT REACHED: no person's click ran the listener outside the popovers" },
        { "popdismiss-inside", "/api/pd/pdA", "10t", "\"kind\":\"click\",\"target\":\"#pdA\"",
          "NOT REACHED: no person's click ran the listener on the outer popover" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, sq_witness_has(js, R[i].at, R[i].act, NULL), R[i].not_reached);
        fold_row(&tt, &why, param_value_is(js, R[i].at, "s", R[i].want),
                 "the listener found other popovers open than Chrome leaves after the press and the release");
        const Probe row[] = { { R[i].row, tt, "function pdClick", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_popbutton);
TF_ROWS(probes_popdismiss);
