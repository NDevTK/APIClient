#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the four documents of fixture/urlsinks.h: the address is a finding of the class its element's algorithm has. */
static void probes_urlsinks(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *key, *sink; } ROW[] = {
        { "url-base", "ubScript", "request" },
        { "url-frame", "ufFrame", "location" },
        { "url-svg-a", "uaLink", "location" },
        { "url-svg-script", "usScript", "request" },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        char src[1024] = "";
        int has = s_rooted_source(js, ROW[i].sink, LOCATION_HASH_SRC, src, sizeof src);
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, has, "NOT REACHED: the element's address opened no search");
        fold_row(&tt, &why, has && s_stage(js, ROW[i].sink, src) == S_FIRED, "the address is not proven");
        rows[i] = (Probe){ ROW[i].row, tt, ROW[i].key, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_urlsinks);
