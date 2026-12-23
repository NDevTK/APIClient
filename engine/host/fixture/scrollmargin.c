#include "test_forced_rows.h"

/* The rows of the `scrollmargin` document (fixture/scrollmargin.h), one a statement of the page's. */
static void probes_scrollmargin(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "c0", "scroll-margin%3A%201px%3B%7C1px%201px%201px%201px%7C1px" },
        { "c1", "scroll-margin%3A%201px%202em%3B%7C1px%2020px%201px%2020px%7C1px%2020px" },
        { "c2", "scroll-margin%3A%201px%202px%203px%3B%7C1px%202px%203px%202px%7C1px%202px%203px" },
        { "c3", "scroll-margin%3A%20-1px%202px%203px%204px%3B%7C-1px%202px%203px%204px%7C-1px%202px%203px%204px" },
        { "c4", "scroll-margin%3A%20calc(1em%20%2B%201px)%200px%3B%7C11px%200px%2011px%200px%7C11px%200px" },
        { "c5", "%7C0px%200px%200px%200px%7C0px" },
        { "c6", "%7C0px%200px%200px%200px%7C0px" },
        { "c7", "%7C0px%200px%200px%200px%7C0px" },
        { "c8", "%7C0px%200px%200px%200px%7C0px" },
        { "c9", "scroll-margin-top%3A%207vw%3B%7C89.6px%200px%200px%200px%7C89.6px" },
        { "c10", "%7C0px%200px%200px%200px%7C0px" },
        { "c11", "scroll-margin-block%3A%201px%202px%3B%7C1px%200px%202px%200px%7C1px%202px" },
        { "c12", "scroll-margin-block%3A%203px%3B%7C3px%200px%203px%200px%7C3px" },
        { "c13", "scroll-margin-inline%3A%201px%3B%7C0px%201px%200px%201px%7C1px" },
        { "c14", "%7C0px%200px%200px%200px%7C0px" },
        { "c15", "scroll-padding%3A%20auto%3B%7Cauto%20auto%20auto%20auto%7Cauto" },
        { "c16", "scroll-padding%3A%201px%20auto%205%25%3B%7C1px%20auto%205%25%20auto%7C1px%20auto%205%25" },
        { "c17", "%7Cauto%20auto%20auto%20auto%7Cauto" },
        { "c18", "scroll-padding%3A%20calc(-8px)%3B%7C0px%200px%200px%200px%7C0px" },
        { "c19", "scroll-padding%3A%20calc(1%25%20%2B%201px)%203px%3B%7Ccalc(1%25%20%2B%201px)%203px%20calc(1%25%2"
          "0%2B%201px)%203px%7Ccalc(1%25%20%2B%201px)%203px" },
        { "c20", "scroll-padding-left%3A%20auto%3B%7Cauto%20auto%20auto%20auto%7Cauto" },
        { "c21", "scroll-padding-left%3A%2010%25%3B%7Cauto%20auto%20auto%2010%25%7C10%25" },
        { "c22", "scroll-padding-inline%3A%20auto%204px%3B%7Cauto%204px%20auto%20auto%7Cauto%204px" },
        { "c23", "scroll-padding-block%3A%200px%3B%7C0px%20auto%200px%20auto%7C0px" },
        { "c24", "scroll-padding%3A%20inherit%3B%7Cauto%20auto%20auto%20auto%7Cauto" },
        { "c25", "scroll-padding%3A%20var(--none%2C4px)%201px%3B%7C4px%201px%204px%201px%7C4px%201px" },
        { "c26", "%7C0px%200px%200px%200px%7C0px" },
        { "c27", "scroll-padding%3A%20calc(78px)%20auto%3B%7C78px%20auto%2078px%20auto%7C78px%20auto" },
        { "sh", "10px%202px%7C10px%205%25%7C10px%7C5%25%7C2px" },
        { "lg", "10px%2C10px%7C10px%2C10px%7C2px%2C5%25%7C2px%2C5%25" },
        { "rtl", "9px%7C2px%7C8px%7C5%25" },
        { "sup", "true%2Cfalse%2Ctrue%2Cfalse%2Ctrue%2Ctrue" },
        { "v0", "300%2C400" },
        { "v1", "260%2C390" },
        { "v2", "170%2C350" },
        { "v3", "215%2C370" },
        { "v4", "170%2C350" },
        { "v5", "260%2C390" },
        { "v6", "260%2C390" },
        { "v7", "170%2C350" },
        { "v8", "215%2C370" },
        { "v9", "170%2C350" },
        { "v10", "260%2C390" },
        { "v11", "250%2C390" },
        { "v12", "200%2C330" },
        { "v13", "289%2C389" },
        { "v14", "151%2C321" },
        { "v15", "300%2C340" },
        { "v16", "300%2C360" },
        { "v17", "300%2C350" },
        { "v18", "300%2C340" },
        { "v19", "200%2C350" },
        { "v20", "315%2C415" },
        { "v21", "315%2C360" },
        { "v22", "315%2C305" },
        { "v23", "315%2C305" },
        { "v24", "300%2C310" },
        { "v25", "290%2C395" },
        { "v26", "290%2C390" },
        { "v27", "280%2C380" },
        { "w0", "0%2C2958" },
        { "w1", "0" },
        { "w2", "1" },
        { "w3", "2958" },
        { "w4", "2958" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "scrollmargin-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/smg/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "scroll-margin or scroll-padding is read or applied otherwise than Chrome applies it: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/smg/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollmargin);
