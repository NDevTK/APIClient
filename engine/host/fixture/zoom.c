#include "test_forced_rows.h"

/* The rows of the `zoom` document (fixture/zoom.h), one a statement of the page's. */
static void probes_zoom(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "g0", "true%7C1%7C1" },
        { "g1", "true%7C2%7C2" },
        { "g2", "true%7C150%25%7C1.5" },
        { "g3", "true%7C0%7C1" },
        { "g4", "true%7C0%25%7C1" },
        { "g5", "false%7C%7C1" },
        { "g6", "true%7Cnormal%7C1" },
        { "g7", "true%7C0.5%7C0.5" },
        { "g8", "true%7Ccalc(2)%7C2" },
        { "g9", "true%7Ccalc(100%25)%7C1" },
        { "g10", "false%7C%7C1" },
        { "g11", "false%7C%7C1" },
        { "g12", "true%7Cinherit%7C1" },
        { "g13", "false%7C%7C1" },
        { "g14", "true%7Cvar(--n%2C3)%7C3" },
        { "g15", "true%7C10%7C10" },
        { "b0", "6%2C6%2C112%2C48%203%2C0%2C56%2C24%2C1%2C1%2C54%2C22%2C54%2C22" },
        { "b1", "50px%7C20px%7C1px%202px%7C1px%20solid%20rgb(0%2C%200%2C%200)%7C3px%7C16px%7C20px%7C2" },
        { "b2", "6%2C6%2C112%2C48%203%2C0%2C56%2C24%2C1%2C1%2C54%2C22%2C54%2C22" },
        { "b3", "50px%7C20px%7C1px%202px%7C16px%7C20px%7C1%7C1px" },
        { "b4", "12%2C12%2C224%2C96%203%2C0%2C56%2C24%2C1%2C1%2C54%2C22%2C54%2C22" },
        { "b5", "50px%7C16px%7C2" },
        { "b6", "3%2C3%2C56%2C24%203%2C0%2C56%2C24%2C1%2C1%2C54%2C22%2C54%2C22" },
        { "b7", "50px%7C16px%7C1px" },
        { "u0", "32%2C32%2C371.19%2C83.19%2016%2C0%2C186%2C42%2C0%2C0%2C186%2C42%2C186%2C42" },
        { "u1", "160px%7C16px%7C16px%7C12.8px" },
        { "u2", "60%2C60%2C114.52%2C75%2030px%7C30px%2057.26" },
        { "i0", "0%2C0%2C1280%2C60%2020px%7C1px%7C3px%7C30px%7Crgb(255%2C%200%2C%200)%201px%201px%200px%7C2px" },
        { "i1", "0%2C0%2C1280%2C60%2020px%7C1px%7C30px" },
        { "i2", "4%2C4%2C96%2C56%2040px%7C4px%7C16px" },
        { "i3", "0%2C0%2C1280%2C48%2019.2px" },
        { "r1", "0%2C0%2C60%2C24%2030px%7C12px" },
        { "r2", "0%2C0%2C60%2C24%2030px%7C12px%2030" },
        { "r3", "0%2C0%2C60%2C24%205px" },
        { "r4", "0%2C0%2C68%2C32" },
        { "f0", "8%2C6%2C26%2C26%2013px%7C3px%203px%203px%204px" },
        { "f1", "13.3333px%7C1px%206px%7C2px%7C21.5px" },
        { "f2", "13.3333px%7C1px%202px%7C2px%7C15.5px" },
        { "f3", "26%2C26x26%2C258x32%2C100x54%2C43%2C48%2C43%2074x19" },
        { "p0", "26%2C18%2C140%2C40%2010%2C5%2C70%2C20%2C0%2C0%2C70%2C20%2C70%2C20%2010px%7C20px%7C70px%7Cmatrix("
          "1%2C%200%2C%200%2C%201%2C%203%2C%204)%7C0px%200px%7C5px%7Crgb(255%2C%200%2C%200)%201px%202px%203"
          "px%200px" },
        { "s0", "0%2C0%2C50%2C20%2C0%2C0%2C50%2C20%2C80%2C60%2010%2C7%20-14%2C-20%2C160%2C120%200" },
        { "l0", "30%2C0%2C170%2C40%2085px" },
        { "l1", "48%2C0%2C152%2C40%2020px%2076px%7C4px" },
        { "l2", "0%2C0%2C660%2C40%20330px%7C30px%7Cblur(2px)%7Cinset(1px%202px)%7C10px%205px%7C3px%204px" },
        { "t0", "19.61%2C1%2C37.91%2C38%2019.61%2C1%2C37.91%2C38%2010%2C19" },
        { "a0", "2%7C100px%200%2C0%2C200%2C0" },
        { "c0", "1%2C1%2C6%2C2%2C6%2C2%201%201%200%2C120%2C100%2C80%202px%7C20px%7C10px%2050px%7C40px" },
        { "o0", "5%2C50%2C62%2C100%2C50" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "zoom-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/zom/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "zoom scales an element's lengths, and a page reads them unscaled: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/zom/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_zoom);
