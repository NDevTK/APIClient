#include "test_forced_rows.h"
#include "fixture/csstransition.h"

/* The rows of the `csstransition` document (fixture/csstransition.h). css-transition-properties: the transition
   longhands' and shorthand's grammar, specified serialization and computed values matched Chrome 155's for every
   value the page tries. css-transition-fork: after a fork, each world reads the transition its own style change
   set. css-legacy-name-alias: Compat §3.4.1's aliases of the engine's own properties declare and read back as
   Chrome 155's do. transition-event: TransitionEvent's constructor and attributes as Chrome 155's. */
static void probes_csstransition(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/csstransitionfork", "r", "R"),
             "no world where the storage read pinned `r` read its own color transition after its style change");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/csstransitionfork", "r", "X"),
             "no world on the other arm read its own opacity transition");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/csstransitionfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one");
    const Probe rows[] = {
        { "css-transition-properties", strstr(js, "CSSTRANSITIONOK") != NULL, "/api/csstransition", SESS_EXPLORE },
        { "css-transition-fork", fk_tt, "/api/csstransitionfork", SESS_EXPLORE, fk_why },
        { "css-legacy-name-alias", strstr(js, "CSSALIASOK") != NULL, "/api/csslegacyalias", SESS_EXPLORE },
        { "transition-event", strstr(js, "TRANSITIONEVENTOK") != NULL, "/api/transitionevent", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csstransition);
