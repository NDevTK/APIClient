#include "test_forced_rows.h"

/* The rows of the `stateattack` document (fixture/stateattack.h). */
static void probes_stateattack(const char *js, Probe *tab, int *n) {
#define SA_COOKIE "[{\"kind\":\"state\",\"name\":\"document.cookie\",\"by\":[\"sibling-subdomain\",\"plain-http\"]}]"
#define SA_ITEM(k) "[{\"kind\":\"state\",\"name\":\"localStorage[\\\"" k "\\\"]\"}]"
    static const struct { const char *sink, *src, *row, *key, *poc, *missing; } ROW[] = {
        { "eval", ".match(", "sa-match-stated", "saMatch", "void(", SA_COOKIE },
        { "eval", ".indexOf(\\\"saSlice=\\\")", "sa-slice-stated", "saSlice", "void(", SA_COOKIE },
        { "eval", ".substr(", "sa-cookie-stated", "saCookie", "void(", SA_COOKIE },
        { "innerHTML", "localStorage[\\\"saItem\\\"]", "sa-item-stated", "saItem", "<", SA_ITEM("saItem") },
        { "eval", "localStorage[\\\"saJson\\\"]", "sa-json-stated", "saJson", "void(", SA_ITEM("saJson") },
    };
#undef SA_COOKIE
#undef SA_ITEM
    char src[256];
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, ROW[i].sink, ROW[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the state the sink takes");
        fold_row(&ok, &why, src[0] && s_forced(js, ROW[i].sink, src, ROW[i].poc, ROW[i].missing),
                 "the state's bytes did not run, or the search does not state the state no attacker writes, or who "
                 "else could");
        rows[i] = (Probe){ ROW[i].row, ok, ROW[i].key, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_stateattack);
