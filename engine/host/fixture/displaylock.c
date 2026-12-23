#include "test_forced_rows.h"

/* The rows of the `displaylock` document (fixture/displaylock.h), one a statement of the page's. */
static void probes_displaylock(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "t0", "1280%2C0%2C0%2C0%200%2C0%2C1280%2C0%200%2C0%2C1280%2C20%20hidden%20block%20none%20none%20true%20"
          "false%200%2C20%2C100%2C30" },
        { "t1", "50%2C60%2C60%2C60%200%2C0%2C50%2C60%200%2C65%2C1280%2C20%20hidden%20inline-block%20none%2050px%2"
          "060px%20true%20false%200%2C20%2C100%2C30" },
        { "t2", "50%2C0%2C0%2C0%200%2C15%2C50%2C0%200%2C20%2C1280%2C20%20hidden%20inline-block%20none%20auto%2050"
          "px%20none%20true%20%20" },
        { "t3", "39%2C50%2C50%2C50%200%2C0%2C39%2C50%200%2C0%2C1280%2C20%20hidden%20block%20none%20auto%2033px%20"
          "44px%20true%20%20" },
        { "t4", "1280%2C70%2C70%2C70%200%2C0%2C1280%2C70%200%2C70%2C1280%2C20%20hidden%20grid%20none%20none%2070p"
          "x%20true%20%20" },
        { "t5", "1280%2C70%2C70%2C70%200%2C0%2C1280%2C70%200%2C70%2C1280%2C20%20hidden%20flex%20none%20none%2070p"
          "x%20true%20%20" },
        { "t6", "1280%2C30%2C30%2C30%200%2C0%2C1280%2C30%200%2C30%2C1280%2C20%20hidden%20grid%20none%20none%20tru"
          "e%20false%200%2C0%2C30%2C10" },
        { "t7", "106%2C19%2C0%2C0%200%2C0%2C106%2C19%200%2C20%2C1280%2C20%20hidden%20inline%20none%20none%20true%"
          "20true%2067.4%2C0%2C38.5%2C19" },
        { "t8", "45%2C26%2C26%2C26%200%2C0%2C44.5%2C26%200%2C26%2C1280%2C20%20hidden%20table%20none%20none%20true"
          "%20true%202%2C2%2C40.5%2C22" },
        { "t9", "2%2C2%2C2%2C2%202%2C2%2C2%2C2%200%2C6%2C1280%2C20%20hidden%20table-cell%20none%2020px%20true%20f"
          "alse%203%2C3%2C38.5%2C20" },
        { "t10", "100%2C40%2C40%2C40%200%2C0%2C100%2C40%200%2C40%2C1280%2C20%20hidden%20block%20none%20none%20true"
          "%20false%200%2C0%2C85%2C400" },
        { "t11", "1280%2C25%2C25%2C25%200%2C0%2C1280%2C25%200%2C25%2C1280%2C20%20hidden%20block%20size%205px%2025p"
          "x%20true%20%20" },
        { "t12", "1280%2C0%2C0%2C20%200%2C0%2C1280%2C0%200%2C0%2C1280%2C20%20visible%20block%20size%20auto%205px%2"
          "0auto%20none%20true%20%20" },
        { "t13", "5%2C16%2C16%2C20%200%2C0%2C5%2C16%200%2C16%2C1280%2C20%20visible%20block%20size%20auto%205px%201"
          "6px%20true%20%20" },
        { "t14", "1280%2C20%2C20%2C20%200%2C0%2C1280%2C20%200%2C20%2C1280%2C20%20visible%20block%20none%205px%2025"
          "px%20true%20%20" },
        { "t15", "1280%2C0%2C0%2C0%200%2C0%2C1280%2C0%200%2C0%2C1280%2C20%20hidden%20block%20none%20none%20true%20"
          "false%200%2C20%2C100%2C30" },
        { "t16", "58%2C19%2C0%2C0%200%2C0%2C57.8%2C19%200%2C20%2C1280%2C20%20hidden%20inline%20none%20none%20true%"
          "20true%2048.2%2C0%2C9.6%2C19" },
        { "t17", "30%2C0%2C0%2C0%200%2C0%2C30%2C0%200%2C0%2C1280%2C20%20hidden%20block%20none%2030px%20none%20true"
          "%20false%200%2C0%2C30%2C20" },
        { "t18", "33%2C19%2C17%2C17%200%2C0%2C33%2C19%200%2C0%2C1280%2C20%20hidden%20block%20none%2031px%2017px%20"
          "true%20false%201%2C1%2C31%2C20" },
        { "t19", "1280%2C0%2C0%2C0%200%2C0%2C1280%2C0%200%2C30%2C1280%2C20%20hidden%20block%20none%20none%20true%2"
          "0false%200%2C20%2C1280%2C20" },
        { "i0", "0%200" },
        { "i1", "12%2013" },
        { "i2", "30%2013" },
        { "s0", "true%2Cfalse%2Ctrue%2Cfalse%2Cfalse%2Cfalse%2Cfalse%2Cfalse%2Ctrue%2Cfalse" },
        { "v0", "contain-intrinsic-size%3A%201px%3B%7C1px%7C1px%7C1px%7C1px%7C1px" },
        { "v1", "contain-intrinsic-size%3A%201px%3B%7C1px%7C1px%7C1px%7C1px%7C1px" },
        { "v2", "contain-intrinsic-size%3A%20auto%201px%202px%3B%7Cauto%201px%202px%7Cauto%201px%7C2px%7Cauto%201"
          "px%7C2px" },
        { "v3", "contain-intrinsic-size%3A%20auto%201px%3B%7Cauto%201px%7Cauto%201px%7Cauto%201px%7Cauto%201px%7C"
          "auto%201px" },
        { "v4", "contain-intrinsic-size%3A%20none%3B%7Cnone%7Cnone%7Cnone%7Cnone%7Cnone" },
        { "v5", "contain-intrinsic-size%3A%20auto%20none%3B%7Cauto%20none%7Cauto%20none%7Cauto%20none%7Cauto%20no"
          "ne%7Cauto%20none" },
        { "v6", "contain-intrinsic-size%3A%20none%203em%3B%7Cnone%2048px%7Cnone%7C48px%7Cnone%7C48px" },
        { "v7", "contain-intrinsic-size%3A%20calc(1em%20%2B%201px)%20auto%202em%3B%7C17px%20auto%2032px%7C17px%7C"
          "auto%2032px%7C17px%7Cauto%2032px" },
        { "v8", "contain-intrinsic-size%3A%20inherit%3B%7Cnone%7Cnone%7Cnone%7Cnone%7Cnone" },
        { "v9", "%7Cnone%7Cnone%7Cnone%7Cnone%7Cnone" },
        { "v10", "contain-intrinsic-size%3A%20auto%201px%20none%3B%7Cauto%201px%20none%7Cauto%201px%7Cnone%7Cauto%"
          "201px%7Cnone" },
        { "l0", "contain-intrinsic-inline-size%3A%203px%3B%20contain-intrinsic-block-size%3A%20auto%204px%3B%7C3p"
          "x%20auto%204px" },
        { "x0", "%5B%22outerafter%22%2C%22%22%2C%22%22%2C%22inner%22%5D" },
        { "f0", "BODY%2CBODY%2Cf" },
        { "e0", "f%2CD%2CBODY%2CHTML" },
        { "z0", "40%2C0" },
        { "c0", "true%2Cfalse%2Cfalse%2Cfalse%2Cfalse%2Ctrue%2Cfalse%2Cfalse%2C0" },
        { "n0", "40%2C16%2C1240%2C20%200%2C52%2C1280%2C0" },
        { "y0", "true%2Ctrue%2Cfalse%2Ctrue%2Cfalse" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "displaylock-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/dlock/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/dlock/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_displaylock);
