#include "test_forced_rows.h"

/* The rows of the `pointercap` and `eventoffset` documents (fixture/pointercap.h). */
static void probes_pointercap(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *key, *at, *want, *mixed, *why; } R[] = {
        { "pointercap-one", "function pcDown", "/api/pc/one",
          "true_pdownOne_mdownOne_gotpcaptureOne_pupOne_mupOne_lostpcaptureOne_pcOne", "gotpcaptureTwo",
          "the click after a capture by the pressed element is not Chrome's" },
        { "pointercap-two", "pcTo = pcTwo", "/api/pc/two",
          "true_pdownOne_mdownOne_gotpcaptureTwo_pupTwo_mupTwo_lostpcaptureTwo_pcTwo", "gotpcaptureOne",
          "the click after a capture by another element is not Chrome's" },
    };
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/pc/none", "l", "_false_NotFoundError_NotFoundError_InvalidStateError"),
             "the members do not answer as Chrome's do with no button down");
    const Probe none[] = { { "pointercap-members", tt, "function pcTry", SESS_EXPLORE, why } };
    probes_append(tab, n, none, 1);

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        EmittedRec rec[EMITTED_REC_MAX];
        int found = emitted_records_prefixed(js, R[i].at, rec, EMITTED_REC_MAX);

        why = NULL; tt = 1;
        fold_row(&tt, &why, found > 0, "NOT REACHED: no person's click made this world's request");
        fold_row(&tt, &why, param_value_is(js, R[i].at, "l", R[i].want), R[i].why);
        for (int k = 0; k < found; k++)
            fold_row(&tt, &why, memmem(rec[k].b, rec[k].n, R[i].mixed, strlen(R[i].mixed)) == NULL,
                     "the pointer was captured by the other world's element");
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

static void probes_eventoffset(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/eo/at", "l", "22_72.27_27.35_35"),
             "offsetX and offsetY in a scrolled row, in its scroller or in a rotated box are not Chrome's");
    const Probe at[] = { { "eventoffset-mapped", tt, "function eoAt", SESS_EXPLORE, why } };
    probes_append(tab, n, at, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/eo/frac", "l",
                                       "-1_2_-4_2_3_-3_4.-0.6_2.9_-3.2_2.9_2.9_-3.2_4.-1_2_-4_2_3_-3_4"),
             "a coordinate's fraction is not kept by a pointer event alone");
    const Probe frac[] = { { "eventoffset-fraction", tt, "clientX: 2.9", SESS_EXPLORE, why } };
    probes_append(tab, n, frac, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/eo/world", "l", "the position a scrolled list gives an event", "22_72", "22_102");
    const Probe world[] = { { "eventoffset-world", tt, "eoList.scrollTop = 80", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_pointercap);
TF_ROWS(probes_eventoffset);
