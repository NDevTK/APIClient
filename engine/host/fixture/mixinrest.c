#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `mixinrest` document (fixture/mixinrest.h). mixin-<k>-rests, for append (ap), replaceWith (rw)
   and replaceChildren (rc): the arm's call with the box of 100,002 elements and a string rests inside itself
   (`sliceOverrunGapWork` under one quantum, a fact of the whole document), and the arm then reads the box in the
   target whole, the span where the member leaves it, the target's child count and both names present.
   mixin-sibling-tree: the '#keep' arm reads the box detached and both names absent. */
static void probes_mixinrest(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *s, *l, *what; } R[] = {
        { "mixin-append-rests", "/api/mx-ap", "1", "3", "an append(box, string)" },
        { "mixin-replacewith-rests", "/api/mx-rw", "0", "2", "a replaceWith(box, string)" },
        { "mixin-replacechildren-rests", "/api/mx-rc", "0", "2", "a replaceChildren(box, string)" },
    };
    const char *at = strstr(js, "\"sliceOverrunGapWork\":"), *kwhy = NULL;
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int i, kt = 1;

    for (i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, param_value_is(js, R[i].url, "p", "1") && param_value_is(js, R[i].url, "c", "100002"),
                 "NOT REACHED: the arm's record has no p=1&c=100002, so the member did not finish with the box "
                 "whole in the target");
        fold_row(&tt, &why, param_value_is(js, R[i].url, "s", R[i].s) && param_value_is(js, R[i].url, "l", R[i].l),
                 "the member left the span or the target's child count where DOM §4.2.6 and §4.2.8 do not");
        fold_row(&tt, &why, param_value_is(js, R[i].url, "n", "1") && param_value_is(js, R[i].url, "w", "1"),
                 "the arm did not find the inserted box's named elements: the name index missed an element the "
                 "insert put in the document tree");
        fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
        fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
                 "a turn held the thread for a quantum or more between two offers: a mixin member inserting "
                 "100,002 elements ran a walk of the subtree inside the call instead of resting per node");
        const Probe row[] = { { R[i].row, tt, "mxBox", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    fold_row(&kt, &kwhy, param_value_is(js, "/api/mx-kept", "p", "1") && param_value_is(js, "/api/mx-kept", "c", "100002"),
             "NOT REACHED: no /api/mx-kept?p=1&c=100002 record, so the sibling arm did not read the box detached "
             "with its children");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/mx-kept", "n", "1") && param_value_is(js, "/api/mx-kept", "w", "1"),
             "the sibling arm found the detached box's named elements: an inserting arm's name-index upkeep reached "
             "a flow whose tree does not hold them");
    const Probe rows[] = { { "mixin-sibling-tree", kt, "mxBox", SESS_EXPLORE, kwhy } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_mixinrest);
