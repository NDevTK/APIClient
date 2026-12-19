#include "test_forced_rows.h"

/* The rows of the `fragbase` document. */
static void probes_fragbase(const char *js, Probe *tab, int *n) {
    /* A link placed in front of a base element by one innerHTML: its insertion steps run inside insert's per-node
       loop, before the base is in the tree, so the preload resolves against the document's own address. */
    const char *fragbase_why = NULL;
 int fragbase_tt = 1;
    fold_row(&fragbase_tt, &fragbase_why, !!strstr(js, "\"/api/fragbase\"") && !!strstr(js, "fragbase.js"),
             "NOT REACHED: there is no /api/fragbase record or no request for fragbase.js, so the setter or the "
             "link's insertion steps never ran");
    fold_row(&fragbase_tt, &fragbase_why, !!strstr(js, "fbsub") && !strstr(js, "/fbsub/fragbase.js"),
             "the preload was resolved against the base element placed after it — DOM §4.2.3 insert runs the "
             "link's insertion steps before the next node is inserted, so the base was not yet in the tree");
    /* The same order inside one body call that inserts several nodes: `head.append(link, base)` and a
       DocumentFragment's two children, each link resolved before the base after it is in the tree. */
    const char *fragbasem_why = NULL;
 int fragbasem_tt = 1;
    fold_row(&fragbasem_tt, &fragbasem_why, !!strstr(js, "fragbase2.js") && !!strstr(js, "fragbase3.js"),
             "NOT REACHED: there is no request for fragbase2.js or fragbase3.js, so a link's insertion steps "
             "never ran");
    fold_row(&fragbasem_tt, &fragbasem_why,
             !!strstr(js, "/fbsub/fragbase2.js") && !strstr(js, "/fbsub2/fragbase2.js") &&
             !!strstr(js, "/fbsub2/fragbase3.js") && !strstr(js, "/fbsub3/fragbase3.js"),
             "a link inserted with a base after it in one append or one DocumentFragment was resolved against "
             "that base — DOM §4.2.3 insert runs each node's insertion steps before the next node is inserted");
    const Probe rows[] = {
        { "frag-base", fragbase_tt, "/api/fragbase", SESS_EXPLORE, fragbase_why },
        { "frag-base-multi", fragbasem_tt, "/api/fragbase", SESS_EXPLORE, fragbasem_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragbase);
