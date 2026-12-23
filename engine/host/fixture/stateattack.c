#include "test_forced_rows.h"

/* The rows of the `stateattack` document (fixture/stateattack.h). */
static void probes_stateattack(const char *js, Probe *tab, int *n) {
    static const struct { const char *sink, *src, *row, *key, *want[2]; } ROW[] = {
        { "eval", ".match(", "sa-match-stated", "saMatch",
          { "\"step\":\"state\",\"source\":\"document.cookie\",\"value\":\"saMatch=void(", "\"assumes\":[]" } },
        { "eval", ".indexOf(\\\"saSlice=\\\")", "sa-slice-stated", "saSlice",
          { "\"step\":\"state\",\"source\":\"document.cookie\",\"value\":\"saSlice=void(", "\"assumes\":[]" } },
        { "eval", ".substr(", "sa-cookie-stated", "saCookie",
          { "\"step\":\"state\",\"source\":\"document.cookie\",\"value\":\"saTheme=void(",
            "\"by\":[\"sibling-subdomain\",\"plain-http\"]" } },
        { "innerHTML", "localStorage[\\\"saItem\\\"]", "sa-item-stated", "saItem",
          { "\"step\":\"state\",\"source\":\"localStorage[\\\"saItem\\\"]\",\"value\":\"<", "\"by\":[]" } },
        { "eval", "localStorage[\\\"saJson\\\"]", "sa-json-stated", "saJson",
          { "\"value\":\"{\\\"run\\\":\\\"void(", "\"by\":[]" } },
    };
    char src[256];
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, ROW[i].sink, ROW[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the state the sink takes");
        fold_row(&ok, &why, src[0] && s_stage(js, ROW[i].sink, src) == S_FIRED,
                 "the state's bytes did not run with every check of the page's asked of them");
        for (int k = 0; k < 2; k++)
            fold_row(&ok, &why, src[0] && s_field(js, ROW[i].sink, src, ROW[i].want[k]),
                     "the entry does not state the state its run rests on, or who can set it");
        rows[i] = (Probe){ ROW[i].row, ok, ROW[i].key, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_stateattack);
