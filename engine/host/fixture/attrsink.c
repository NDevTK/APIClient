#include "test_forced_rows.h"

/* The rows of the `attrsink` document (fixture/attrsink.h). */
static void probes_attrsink(const char *js, Probe *tab, int *n) {
    static const struct { const char *sink, *src, *row, *key; int fires; } SINK[] = {
        { "eval", "[on]", "as-handler-fired", "asOn", 1 },   { "eval", "[no]", "as-handler-boxless", "asNo", 0 },
        { "location", "[to]", "as-link-fired", "asTo", 1 },  { "location", "[em]", "as-link-boxless", "asEm", 0 },
        { "location", "[ac]", "as-form-fired", "asAc", 1 },
    };
    const char *id_why = NULL;
    int id_tt = 1;
    char src[256];
    Probe rows[COUNTOF(SINK) + 1];

    for (size_t i = 0; i < COUNTOF(SINK); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, SINK[i].sink, SINK[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the query value the attribute holds");
        if (SINK[i].fires) {
            fold_row(&ok, &why, src[0] && s_stage(js, SINK[i].sink, src) == S_FIRED,
                     "the attribute's text did not run under a click on an element that has a box");
            fold_row(&ok, &why, src[0] && s_field(js, SINK[i].sink, src, "\"kind\":\"click\""),
                     "the finding does not state the click its proof needs");
        } else {
            fold_row(&ok, &why, src[0] && s_field(js, SINK[i].sink, src, "\"why\":\"not-clickable\""),
                     "the search of an attribute on an element without a box does not say nobody can click it");
        }
        rows[i] = (Probe){ SINK[i].row, ok, SINK[i].key, SESS_EXPLORE, why };
    }
    fold_row(&id_tt, &id_why, !s_rooted_source(js, "location", "[id]", src, sizeof src),
             "a link whose scheme the page writes was searched as a script's address");
    rows[COUNTOF(SINK)] = (Probe){ "as-item-silent", id_tt, "asId", SESS_EXPLORE, id_why };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_attrsink);
