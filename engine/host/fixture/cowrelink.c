#include "test_forced_rows.h"

/* The rows of the `cowrelink` document (fixture/cowrelink.h): each arm of the hash fork reads the node in the
   fragment the flow appended it to, after the fork's switch unapplied and reapplied the delta. */
static void probes_cowrelink(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/crl-keep-ok\""),
             "NOT REACHED: there is no /api/crl-keep-ok record, so the `#keep` arm did not read the node as the "
             "fragment's only child and out of the body");
    fold_row(&tt, &why, !!strstr(js, "\"/api/crl-other-ok\""),
             "NOT REACHED: there is no /api/crl-other-ok record, so the other arm did not read the node as the "
             "fragment's only child and out of the body");
    fold_row(&tt, &why, !strstr(js, "\"/api/crl-keep-torn\"") && !strstr(js, "\"/api/crl-other-torn\""),
             "a world read the relinked node torn: its parent pointer and the fragment's child list disagree "
             "after the fork's context switch, so a later link of a node with captured links went uncaptured");
    const Probe rows[] = {
        { "cow-relink", tt, "/api/crl-keep-ok", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cowrelink);
