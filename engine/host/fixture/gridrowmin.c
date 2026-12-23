#include "test_forced_rows.h"

/* The rows of the `gridrowmin` document (fixture/gridrowmin.h), one a statement of the page's. */
static void probes_gridrowmin(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "r0", "120,10,110,200,200,210,10px_110px" },
        { "r1", "120,10,110,185,200,120,10px_110px" },
        { "r2", "120,10,110,185,200,120,10px_110px" },
        { "r3", "120,10,110,200,200,120,10px_110px" },
        { "r4", "120,10,200,200,200,210,10px_200px" },
        { "r5", "120,10,110,200,200,210,10px_110px" },
        { "r6", "120,10,150,200,200,160,10px_150px" },
        { "r7", "120,10,110,185,55,120,10px_110px" },
        { "r8", "120,10,110,200,55,265,10px_110px" },
        { "r9", "120,10,40,200,200,120,10px_40px" },
        { "r10", "120,10,40,200,200,210,10px_40px" },
        { "r11", "120,14,32,190,200,218,10px_40px" },
        { "r12", "120,14,102,190,200,120,10px_110px" },
        { "r13", "120,10,60,185,200,120,10px_110px" },
        { "r14", "120,10,55,185,200,120,10px_110px" },
        { "r15", "210,10,200,200,200,210,10px_200px" },
        { "r16", "90,10,80,185,200,90,10px_80px" },
        { "r17", "120,0,120,85,200,120,60px_60px_0px" },
        { "r18", "120,0,120,100,200,200,10px_110px" },
        { "r19", "120,10,110,185,200,120,10px_110px" },
        { "r20", "120,10,200,200,200,210,10px_110px" },
        { "r21", "120,10,110,200,110,120,10px_110px" },
        { "r22", "120,10,50,200,200,210,10px_110px" },
        { "r23", "120,10,110,200,200,210,10px_110px" },
        { "r24", "120,10,110,200,200,210,10px_110px" },
        { "r25", "120,10,200,200,200,210,10px_200px" },
        { "r26", "90,10,200,200,200,210,10px_200px" },
        { "r27", "90,10,200,200,200,210,10px_200px" },
        { "r28", "90,19,66,175,200,90,10px_66px" },
        { "r29", "100,10,90,185,200,100,10px_90px" },
        { "r30", "210,10,200,200,200,210,10px_200px" },
        { "r31", "90,0,10,200,0,90,80px_200px" },
        { "r32", "40,0,10,200,0,40,10px_30px" },
        { "r33", "60,10,50,185,200,60,10px_50px" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "gridrowmin-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/grm/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/grm/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridrowmin);
