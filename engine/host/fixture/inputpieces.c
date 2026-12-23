#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `inputpieces` document (fixture/inputpieces.h): each write's proof opens the page with a query its test passes. */
static void probes_inputpieces(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *by; } ROW[] = {
        { "ipA-pattern", "'ipAO0'", "slice(" },
        { "ipA-search", "'ipAO1'", "substring(" },
        { "ipA-part", "'ipAO2'", "substr(" },
        { "ipA-param", "'ipAO3'", "replace(" },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL; int tt = 1;
        char src[128];

        snprintf(src, sizeof src, "\"source\":\"{%s}.%s", LOCATION_HASH_SRC, ROW[i].by);
        const char *e = strstr(js, src);
        const char *end = e ? strstr(e, "{\"sink\":") : NULL;
        const char *poc = e ? strstr(e, "\"poc\":") : NULL;

        fold_row(&tt, &why, e != NULL, "NOT REACHED: no record of the write behind this test");
        fold_row(&tt, &why, poc && (!end || poc < end),
                 "the write is not proven: no candidate delivered a query that the test passes");
        rows[i] = (Probe){ ROW[i].row, tt, ROW[i].at, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inputpieces);
