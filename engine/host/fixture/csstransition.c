#include "test_forced_rows.h"
#include "fixture/csstransition.h"

/* The rows of the `csstransition` document (fixture/csstransition.h). css-transition-properties: the transition
   longhands' and shorthand's grammar, specified serialization and computed values matched Chrome 155's for every
   value the page tries. css-transition-fork: after a fork, each world reads the transition its own style change
   set. css-legacy-name-alias: Compat §3.4.1's aliases of the engine's own properties declare and read back as
   Chrome 155's do. transition-event: TransitionEvent's constructor and attributes as Chrome 155's.
   css-declaration-store: what `el.style` and `rule.style` writes project into text and what the element computes
   from the block's value store, as Chrome 155's. css-declaration-store-fork: after a fork, each world computes the
   transition its own write stored. css-transition-model: CSS Transitions' running set and CSSTransition objects as
   getAnimations() reads them, as Chrome 155's. css-transition-model-fork: each world keeps or cancels its own.
   css-transition-interrupt: which pairs start a transition, and Level 1 §3's arms for an interrupted one, as
   Chrome 155's. css-transition-interrupt-fork: each world reverses or cancels its own. */
static void probes_csstransition(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/csstransitionfork", "r", "R"),
             "no world where the storage read pinned `r` read its own color transition after its style change");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/csstransitionfork", "r", "X"),
             "no world on the other arm read its own opacity transition");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/csstransitionfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one");
    const char *sf_why = NULL;
    int sf_tt = 1;

    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/cssstorefork", "r", "R"),
             "no world where the storage read pinned `r` computed the delay its own write stored");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/cssstorefork", "r", "X"),
             "no world on the other arm computed the delay its own write stored");
    fold_row(&sf_tt, &sf_why, param_value_count(js, "/api/cssstorefork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world computed another world's value or a stale one");
    const char *xm_why = NULL;
    int xm_tt = 1;

    fold_row(&xm_tt, &xm_why, param_value_is(js, "/api/csstransitionmodelfork", "r", "R"),
             "no world where the storage read pinned `r` canceled its own running transition");
    fold_row(&xm_tt, &xm_why, param_value_is(js, "/api/csstransitionmodelfork", "r", "X"),
             "no world on the other arm kept its own running transition");
    fold_row(&xm_tt, &xm_why, param_value_count(js, "/api/csstransitionmodelfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's transitions");
    const char *xr_why = NULL;
    int xr_tt = 1;

    fold_row(&xr_tt, &xr_why, param_value_is(js, "/api/csstransitionrevfork", "r", "R"),
             "no world where the storage read pinned `r` reversed its own interrupted transition");
    fold_row(&xr_tt, &xr_why, param_value_is(js, "/api/csstransitionrevfork", "r", "X"),
             "no world on the other arm cancelled its own interrupted transition at its current value");
    fold_row(&xr_tt, &xr_why, param_value_count(js, "/api/csstransitionrevfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's transitions");
    const char *xa_why = NULL;
    int xa_tt = 1;

    fold_row(&xa_tt, &xa_why, param_value_is(js, "/api/csstransitionapplyfork", "r", "R"),
             "no world where the storage read pinned `r` computed its own transition's value at its own seek");
    fold_row(&xa_tt, &xa_why, param_value_is(js, "/api/csstransitionapplyfork", "r", "X"),
             "no world on the other arm computed its own transition's value at its own seek");
    fold_row(&xa_tt, &xa_why, param_value_count(js, "/api/csstransitionapplyfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world computed another world's value or the end "
             "value");
    const Probe rows[] = {
        { "css-transition-properties", page_verdict(js, "/api/csstransition", "CSSTRANSITION"), "/api/csstransition", SESS_EXPLORE },
        { "css-transition-fork", fk_tt, "/api/csstransitionfork", SESS_EXPLORE, fk_why },
        { "css-legacy-name-alias", page_verdict(js, "/api/csslegacyalias", "CSSALIAS"), "/api/csslegacyalias", SESS_EXPLORE },
        { "transition-event", page_verdict(js, "/api/transitionevent", "TRANSITIONEVENT"), "/api/transitionevent", SESS_EXPLORE },
        { "css-declaration-store", page_verdict(js, "/api/cssstore", "CSSSTORE"), "/api/cssstore", SESS_EXPLORE },
        { "css-declaration-store-fork", sf_tt, "/api/cssstorefork", SESS_EXPLORE, sf_why },
        { "css-transition-model", page_verdict(js, "/api/csstransitionmodel", "CSSTRANSITIONMODEL"), "/api/csstransitionmodel", SESS_EXPLORE },
        { "css-transition-model-fork", xm_tt, "/api/csstransitionmodelfork", SESS_EXPLORE, xm_why },
        { "css-transition-interrupt", page_verdict(js, "/api/csstransitionrev", "CSSTRANSITIONREV"), "/api/csstransitionrev", SESS_EXPLORE },
        { "css-transition-interrupt-fork", xr_tt, "/api/csstransitionrevfork", SESS_EXPLORE, xr_why },
        { "css-transition-application", page_verdict(js, "/api/csstransitionapply", "CSSTRANSITIONAPPLY"), "/api/csstransitionapply",
          SESS_EXPLORE },
        { "css-transition-application-fork", xa_tt, "/api/csstransitionapplyfork", SESS_EXPLORE, xa_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csstransition);
