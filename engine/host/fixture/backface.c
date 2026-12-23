#include "test_forced_rows.h"

/* The rows of the `backface` document (fixture/backface.h), one a statement of the page's. */
static void probes_backface(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "p0", "00cc00B%2000cc00B%2000cc00B%2000cc00B%2000cc00B" },
        { "p1", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p2", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p3", "ffffffc3%20ffffffc3%20ffffffc3%20ffffffc3%20ffffffc3" },
        { "p4", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p5", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p6", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p7", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p8", "ffffffDIV%2000cc00G%2000cc00G%20ffffffDIV%2000cc00G" },
        { "p9", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p10", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p11", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p12", "ffffffM%20ffffffM%20ffffffM%20ffffffM%20ffffffM" },
        { "p13", "ff0303F%20ff0303F%20ff0303F%20ff0303F%20ff0303F" },
        { "p14", "ffffffDIV%20ffffffDIV%20ffffffDIV%2000cc00M%20ffffffDIV" },
        { "p15", "ff0000F%20ffffffDIV%20ff0000F%20ff0000F%20ffffffDIV" },
        { "p16", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p17", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p18", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p19", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p20", "ff0000F%2000cc00G%20ff0000F%20ff0000F%20ff0000G" },
        { "p21", "0000ffDIV%200000ffDIV%200000ffDIV%200000ffDIV%200000ffDIV" },
        { "p22", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p23", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p24", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p25", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p26", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p27", "ffffffDIV%20ffffffDIV%20ffffffDIV%20ffffffDIV%20ffffffDIV" },
        { "p28", "0000ffB%200000ffB%200000ffB%200000ffB%200000ffB" },
        { "p29", "0000ffB%200000ffB%200000ffB%200000ffB%200000ffB" },
        { "p30", "0300fcB%200300fcB%200300fcB%200300fcB%200300fcB" },
        { "p31", "0300fcB%200300fcB%200300fcB%200300fcB%200300fcB" },
        { "p32", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p33", "0000ffC%200000ffC%200000ffC%200000ffC%200000ffC" },
        { "p34", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p35", "ff0000F%20ff0000F%20ffffffc35%20ffffffc35%20ffffffc35" },
        { "p36", "ff0000F%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p37", "ff0000F%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "p38", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p39", "ff0000DIV%2000cc00DIV%2000cc00DIV%2000cc00DIV%2000cc00DIV" },
        { "p40", "ff0000F%20ff0000F%20ff0000F%20ff0000F%20ff0000F" },
        { "p41", "00cc00G%20ff0000F%20ffffffDIV%20ffffffDIV%20ff0000G" },
        { "p42", "ffffffDIV%20ffffffDIV%20ff0000F%200000ffB%20ff0000F" },
        { "p43", "ff0000F%20ff0000F%20ffffffDIV%200000ffB%20ff0000F" },
        { "p44", "ffffffDIV%20ffffffDIV%2000cc00G%20ffffffc44%20ffffffDIV" },
        { "p45", "00cc00P%20ff0000K%20ff0000K%20ff0000K%20ff0000K" },
        { "p46", "7f0080K%207f0080K%2000cc00G%2000cc00G%2000cc00G" },
        { "p47", "7f6600K%20ff8080K%20ff8080K%20ff8080K%20ff8080K" },
        { "p48", "00cc00G%2000cc00G%2000cc00G%2000cc00G%2000cc00G" },
        { "v", "backface-visibility%3A%20hidden%3Bhiddenhidden%7Cbackface-visibility%3A%20visible%3Bvisiblevisib"
          "le%7Cbackface-visibility%3A%20initial%3Bvisiblevisible%7Cvisiblevisible%7Cbackface-visibility%3A"
          "%20inherit%3Bvisiblevisible%7Cbackface-visibility%3A%20hidden%3B%20position%3A%20relative%3B%20w"
          "idth%3A%20100px%3B%7C640" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "backface-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/backface/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/backface/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_backface);
