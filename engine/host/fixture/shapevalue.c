#include "test_forced_rows.h"

/* The rows of the `shapevalue` document (fixture/shapevalue.h), one a statement of the page's. */
static void probes_shapevalue(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "inset(0px)" },
        { "1", "inset(1px%202px)" },
        { "2", "inset(10px)" },
        { "3", "inset(0px%20round%2010px%20%2F%202px%203px)" },
        { "4", "inset(5%25%201px)" },
        { "5", "circle()" },
        { "6", "circle(at%200%25%200%25)" },
        { "7", "circle(20px%20at%2050%25%2050%25)" },
        { "8", "circle(at%20calc(100%25%20-%2010px)%2095%25)" },
        { "9", "circle(5px%20at%2010%25%200px)" },
        { "10", "ellipse()" },
        { "11", "ellipse(10px%2050%25%20at%2050%25%200%25)" },
        { "12", "ellipse(farthest-side%20closest-side%20at%2020px%2050%25)" },
        { "13", "polygon(0px%200px%2C%2010px%200px%2C%20calc(50%25%20%2B%2010px)%2010px)" },
        { "14", "polygon(evenodd%2C%200px%200px%2C%201px%200px%2C%202px%202px)" },
        { "15", "polygon(0px%200px%2C%201px%200px%2C%202px%202px)" },
        { "16", "inset(0px%20calc(100%25%20-%2010px)%200%25%2010%25)" },
        { "17", "inset(1px%20calc(100%25%20-%202px)%20calc(100%25%20-%203px)%204px%20round%205px)" },
        { "18", "inset(10px%20calc(100%25%20-%2010px)%20calc(80%25%20-%2010px)%200px)" },
        { "19", "inset(0px)%20padding-box" },
        { "20", "circle(1px)" },
        { "21", "inset(0px)" },
        { "22", "content-box" },
        { "23", "inset(2px)" },
        { "24", "circle(at%2010px%2050%25)" },
        { "25", "circle(at%20calc(100%25%20-%205px)%20calc(100%25%20-%2010px))" },
        { "26", "circle(at%20calc(2%25%20%2B%201px)%200px)" },
        { "27", "inset(0px%20round%205px)" },
        { "28", "none" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "shapevalue-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/shv/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a basic shape's computed value is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/shv/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shapevalue);
