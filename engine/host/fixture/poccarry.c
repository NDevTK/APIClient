#include "test_forced_rows.h"

/* The rows of the `poccarry` document (fixture/poccarry.h): the arm behind each fragment test ran, its sink's PoC is
   stated, and the PoC carries a fragment. `#` stands in an attack address only as the fragment's delimiter, and
   neither the payload nor the source's name spells one. */
static void probes_poccarry(const char *js, Probe *tab, int *n) {
    static const struct { const char *sink, *root, *api; } CASE[2] = {
        { "innerHTML", "[yt]", "\"/api/yc-truthy\"" },
        { "innerHTML", "[yn]", "\"/api/yc-notempty\"" },
    };
    const char *ran_why[2] = { NULL, NULL }, *carry_why[2] = { NULL, NULL };
    int ran[2] = { 1, 1 }, carry[2] = { 1, 1 };

    for (int i = 0; i < 2; i++) {
        char src[1024] = "";
        int has = s_rooted_source(js, CASE[i].sink, CASE[i].root, src, sizeof src);
        int fired = has && s_stage(js, CASE[i].sink, src) == S_FIRED;

        fold_row(&ran[i], &ran_why[i], !!strstr(js, CASE[i].api),
                 "NOT REACHED: the arm where the address has a fragment never ran");
        fold_row(&carry[i], &carry_why[i], !!strstr(js, CASE[i].api),
                 "NOT REACHED: the arm where the address has a fragment never ran");
        fold_row(&carry[i], &carry_why[i], has, "NOT REACHED: the sink behind the test has no @S record");
        fold_row(&carry[i], &carry_why[i], fired, "the sink's payload fired and no PoC is stated for it");
        fold_row(&carry[i], &carry_why[i], !fired || s_field(js, CASE[i].sink, src, "#"),
                 "the PoC's address carries no fragment, so the browser that opens it never reaches the sink");
    }
    const Probe rows[] = {
        { "poc-carry-truthy-ran", ran[0], "/api/yc-truthy", SESS_EXPLORE, ran_why[0] },
        { "poc-carry-truthy", carry[0], "'ycTruthy'", SESS_EXPLORE, carry_why[0] },
        { "poc-carry-notempty-ran", ran[1], "/api/yc-notempty", SESS_EXPLORE, ran_why[1] },
        { "poc-carry-notempty", carry[1], "'ycNotEmpty'", SESS_EXPLORE, carry_why[1] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_poccarry);
