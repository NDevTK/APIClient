#include "test_forced_rows.h"

/* The rows of the `objectposition` document (fixture/objectposition.h), one a statement of the page's. */
static void probes_objectposition(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "g0", "true%7Cleft%20center%7C0%25%2050%25" },
        { "g1", "true%7Cright%2010px%20bottom%2020%25%7Ccalc(100%25%20-%2010px)%2080%25" },
        { "g2", "true%7Ccenter%20top%7C50%25%200%25" },
        { "g3", "true%7Cright%20bottom%7C100%25%20100%25" },
        { "g4", "true%7C0px%20center%7C0px%2050%25" },
        { "g5", "true%7C10px%20center%7C10px%2050%25" },
        { "g6", "true%7C25%25%2075%25%7C25%25%2075%25" },
        { "g7", "true%7Ccalc(5%25%20%2B%2010px)%20top%7Ccalc(5%25%20%2B%2010px)%200%25" },
        { "g8", "false%7C%7C50%25%2050%25" },
        { "g9", "false%7C%7C50%25%2050%25" },
        { "g10", "false%7C%7C50%25%2050%25" },
        { "g11", "false%7C%7C50%25%2050%25" },
        { "g12", "false%7C%7C50%25%2050%25" },
        { "g13", "true%7Ccenter%20center%7C50%25%2050%25" },
        { "g14", "true%7Cright%20-5px%20top%202em%7Ccalc(100%25%20%2B%205px)%2032px" },
        { "g15", "true%7Cinherit%7C50%25%2050%25" },
        { "g16", "true%7Cvar(--n%2Cleft%20top)%7C0%25%200%25" },
        { "g17", "true%7Cright%20top%7C100%25%200%25" },
        { "p0", "rmmbyyrmmbyyrmmbyyrmmbyyrmmbyyrmmbyy" },
        { "p1", "rmmbyyrmmbyyrmmbyy.................." },
        { "p2", "..................rmmbyyrmmbyyrmmbyy" },
        { "p3", "rrrmmmrrrmmmrrrmmmrrrmmmrrrmmmrrrmmm" },
        { "p4", "bbbyyybbbyyybbbyyybbbyyybbbyyybbbyyy" },
        { "p5", ".............rrmmb.rrmmb.rrmmb.rrmmb" },
        { "p6", "......mbbyy.mbbyy.mbbyy.mbbyy......." },
        { "p7", "rrmmmbrrmmmbrrmmmbrrmmmbrrmmmbrrmmmb" },
        { "p8", "mmbbyymmbbyymmbbyymmbbyy............" },
        { "p9", "......rmmbyyrmmbyyrmmbyy............" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "objectposition-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/opos/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "object-position is read, computed or painted otherwise than Chrome does: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/opos/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_objectposition);
