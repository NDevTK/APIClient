#include "test_forced_rows.h"

/* The rows of the `framing` document (fixture/framing.h). */
static void probes_framing(const char *js, Probe *tab, int *n) {
    static const char ONE[] = "/api/fr-done-one", TWO[] = "/api/fr-done-two";
    const char *why = NULL;
    int tt = 1;

    /* A frame's response and a peer's document are arrivals, so a forced world may ask before them. */
    fold_row(&tt, &why, param_value_only_observed(js, ONE, "d", "pathnull,reportran1,bothran1,pairnull,sameran1"),
             "NOT REACHED, or a frame shows a response that refuses it, or not one that admits it");
    fold_row(&tt, &why, param_value_only_observed(js, ONE, "p", "null"), "the first path's frame shows a refused response");
    fold_row(&tt, &why, param_value_only_observed(js, ONE, "r", "both,report,same"),
             "a refused response ran its script, or an admitted one did not");
    fold_row(&tt, &why, param_value_only_observed(js, ONE, "v", "0"),
             "the embedder saw a violation event for a response's own framing policy");
    fold_row(&tt, &why, param_undriven_count(js, TWO, "p", "ran") > 0 &&
                            param_undriven_count(js, TWO, "r", "both,report,same,self") > 0,
             "the second path's frame does not show the response that admits it");
    const Probe rows[] = { { "response-framing", tt, "/api/fr-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framing);
