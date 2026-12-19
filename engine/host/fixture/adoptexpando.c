#include "test_forced_rows.h"
#include "core/frame/navigable.h"

/* The rows of the `adoptexpando` document: an element adopted out of a popup that is then closed keeps the wrapper,
   and so the expando, a browser keeps. The popup's realm stays live here for as long as any world that adopted the
   element (the creating flow's own captures name its Document), so the RealmWraps residual in core/dom/node.c is
   not what this read meets; the row guards against a change that frees the realm under a surviving element. */
static void probes_adoptexpando(const char *js, Probe *tab, int *n) {
    const char *axp_why = NULL;
    int axp_tt = 1;
    fold_row(&axp_tt, &axp_why, !!strstr(js, "\"/api/adoptexp\""),
             "NOT REACHED: there is no /api/adoptexp record, so the element was never read back");
    fold_row(&axp_tt, &axp_why, navigable_realm_made() >= 1,
             "NOT REACHED: no child realm was made, so the element was not created in a popup's document");
    fold_row(&axp_tt, &axp_why, param_value_is(js, "/api/adoptexp", "v", "kept"),
             "an element adopted out of a closed popup lost its expando: the read minted a new wrapper, so the "
             "identity map's entry was released while the element lived (core/dom/node.c's RealmWraps residual: "
             "the creation realm's teardown forgot it; report the edge from the node's tree owner)");
    const Probe rows[] = {
        { "adopt-expando", axp_tt, "/api/adoptexp", SESS_EXPLORE, axp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_adoptexpando);
