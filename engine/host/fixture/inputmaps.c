#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `inputmaps` document (fixture/inputmaps.h): each write's proof opens the page with a query its
   test passes, and the last states the test it found none for. */
static void probes_inputmaps(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *by; } ROW[] = {
        { "imA-reverse", "'imAO0'", "slice(" },
        { "imA-table", "'imAO1'", "substring(" },
        { "imA-number", "'imAO2'", "substr(" },
        { "imA-unmapped", "'imAO3'", "replace(" },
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
        if (i + 1 < COUNTOF(ROW))
            fold_row(&tt, &why, poc && (!end || poc < end),
                     "the write is not proven: no candidate delivered a query that the test passes");
        else fold_row(&tt, &why, (!poc || (end && poc > end)) && e && strstr(e, "\"kind\":\"input-arm\",\"name\":\"{location.search}.slice(1).btoa()"),
                      "a test no text was found for is not stated as what the attack lacks");
        rows[i] = (Probe){ ROW[i].row, tt, ROW[i].at, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inputmaps);
