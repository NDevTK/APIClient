#include "test_forced_rows.h"

/* The rows of the `flexshorthand` document (fixture/flexshorthand.h), one a statement of the page's. */
static void probes_flexshorthand(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "s0", "flex%3A%201%201%200%25%3B%7C0%25%7C1%201%200%25" },
        { "s1", "flex%3A%202%201%200px%3B%7C0px%7C2%201%200px" },
        { "s2", "flex%3A%202%201%200%25%3B%7C0%25%7C2%201%200%25" },
        { "s3", "flex%3A%201%201%20auto%3B%7Cauto%7C1%201%20auto" },
        { "s4", "flex%3A%200%201%20auto%3B%7Cauto%7C0%201%20auto" },
        { "s5", "flex%3A%200%200%20auto%3B%7Cauto%7C0%200%20auto" },
        { "s6", "flex%3A%201%201%20auto%3B%7Cauto%7C1%201%20auto" },
        { "s7", "flex%3A%201%200%200%25%3B%7C0%25%7C1%200%200%25" },
        { "s8", "flex%3A%201%201%200%25%3B%7C0%25%7C1%201%200%25" },
        { "s9", "flex%3A%200%200%2010px%3B%7C10px%7C0%200%2010px" },
        { "s10", "flex%3A%20calc(2)%201%200%25%3B%7C0%25%7C2%201%200%25" },
        { "s11", "flex%3A%20calc(2)%201%200px%3B%7C0px%7C2%201%200px" },
        { "s12", "flex%3A%201%201%200px%3B%7C0px%7C1%201%200px" },
        { "s13", "flex%3A%201%201%2010px%3B%7C10px%7C1%201%2010px" },
        { "s14", "flex%3A%20initial%3B%7Cinitial%7C0%201%20auto" },
        { "s15", "flex%3A%201%201%20calc(1%25%20%2B%2010px)%3B%7Ccalc(1%25%20%2B%2010px)%7C1%201%20calc(1%25%20%2B"
          "%2010px)" },
        { "s16", "flex%3A%200%201%200%25%3B%7C0%25%7C0%201%200%25" },
        { "s17", "flex%3A%201%201%200px%3B%7C0px%7C1%201%200px" },
        { "s18", "flex%3A%201%201%200px%3B%7C0px%7C1%201%200px" },
        { "s19", "flex%3A%202%203%200%25%3B%7C0%25%7C2%203%200%25" },
        { "s20", "flex%3A%200%201%20auto%3B%7Cauto%7C0%201%20auto" },
        { "s21", "flex%3A%201%201%20content%3B%7Ccontent%7C1%201%20content" },
        { "s22", "flex%3A%20calc(-1)%201%200%25%3B%7C0%25%7C0%201%200%25" },
        { "s23", "flex%3A%200%201%200%25%3B%7C0%25%7C0%201%200%25" },
        { "s24", "%7C%7C0%201%20auto" },
        { "s25", "%7C%7C0%201%20auto" },
        { "s26", "flex%3A%202%201%20max-content%3B%7Cmax-content%7C2%201%20max-content" },
        { "s27", "flex%3A%20var(--n%2C3)%3B%7C%7C3%201%200%25" },
        { "l0", "24,12,30,30,50,50" },
        { "l1", "0,0,30,30,50,50" },
        { "l2", "0,0,30,30,50,50" },
        { "l3", "24,12,30,30,50,50" },
        { "l4", "24,12,0,0,0,0" },
        { "l5", "5,5,30,30,50,50" },
        { "l6", "24,12,36,24,60,40" },
        { "l7", "24,12,24,12,30,10" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "flexshorthand-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/fls/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a basis the flex shorthand omits is 0%, and its value has three components");
        rows[i] = (Probe){ name[i], t, "/api/fls/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexshorthand);
