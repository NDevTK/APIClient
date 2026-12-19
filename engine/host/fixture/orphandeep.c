#include "test_forced_rows.h"

/* The rows of the `orphandeep` document (fixture/orphandeep.h). orphan-deep-ancestry: the looping arm reached its
   end 256 fork edges deep and an orphan drive ran, and no ancestry question the document asked took more chain
   steps than 3 ceil(log2(D + 1)), D the deepest world minted (world.h's WorldAncestryCensus). A question that
   walks the parent chain costs the distance to the root, so the orphan take's walk over closures built along a
   deep lineage costs entries times depth, counted as entries. orphan-walk-charged: every entry an orphan walk
   visited is one the running timeline can see, the input the walk's host turns are counted in. */
static void probes_orphandeep(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;
    const char *aat = strstr(js, "\"_worldAncestryAsks\":"), *sat = strstr(js, "\"_worldAncestrySteps\":");
    const char *mat = strstr(js, "\"_worldAncestryStepsMax\":"), *dat = strstr(js, "\"_worldDepthMax\":");
    long long asks = aat ? strtoll(aat + strlen("\"_worldAncestryAsks\":"), NULL, 10) : -1;
    long long steps = sat ? strtoll(sat + strlen("\"_worldAncestrySteps\":"), NULL, 10) : -1;
    long long smax = mat ? strtoll(mat + strlen("\"_worldAncestryStepsMax\":"), NULL, 10) : -1;
    long long depth = dat ? strtoll(dat + strlen("\"_worldDepthMax\":"), NULL, 10) : -1;
    long long lg = 0;

    while (depth >= 0 && (1LL << lg) < depth + 1) lg++;
    fold_row(&tt, &why, param_value_is(js, "/api/od/end", "n", "256"),
             "NOT REACHED: no /api/od/end?n=256 record, so the arm that took every iteration's other branch did not "
             "finish the loop");
    fold_row(&tt, &why, !!strstr(js, "\"/api/od/drive\""),
             "NOT REACHED: no /api/od/drive record, so no orphan take handed over the loop's uncalled body");
    fold_row(&tt, &why, asks > 0 && steps >= 0 && smax >= 0 && depth >= 256,
             "the result document carries no `_worldAncestryAsks`, `_worldAncestrySteps`, "
             "`_worldAncestryStepsMax` or `_worldDepthMax`, or no world was minted 256 fork edges deep");
    fold_row(&tt, &why, smax >= 0 && smax <= 3 * lg && steps <= asks * 3 * lg,
             "an ancestry question walked more chain steps than 3 ceil(log2(D + 1)): the question is answered by "
             "the parent chain, so its cost grows with the depth of the world it is asked at and the orphan walk "
             "asking it per closure holds the thread for entries times depth");
    const char *eat = strstr(js, "\"_orphanWalkEntries\":"), *vat = strstr(js, "\"_orphanWalkVisible\":");
    long long entries = eat ? strtoll(eat + strlen("\"_orphanWalkEntries\":"), NULL, 10) : -1;
    long long visible = vat ? strtoll(vat + strlen("\"_orphanWalkVisible\":"), NULL, 10) : -1;
    const char *cwhy = NULL;
    int ct = 1;

    fold_row(&ct, &cwhy, !!strstr(js, "\"/api/od/drive\""),
             "NOT REACHED: no /api/od/drive record, so no orphan take handed over the loop's uncalled body");
    fold_row(&ct, &cwhy, entries > 0 && visible >= 0,
             "the result document carries no `_orphanWalkEntries` or `_orphanWalkVisible`, or no walk visited one");
    fold_row(&ct, &cwhy, entries > 0 && entries == visible,
             "the orphan walk's reach marked closures the running timeline cannot see: they are other timelines' "
             "closures, whose number is the schedule's, so the walk's thread cost is not the input it counts");
    const Probe row[] = { { "orphan-deep-ancestry", tt, "odDeep", SESS_EXPLORE, why },
                          { "orphan-walk-charged", ct, "odDeep", SESS_EXPLORE, cwhy } };
    probes_append(tab, n, row, 2);
}

TF_ROWS(probes_orphandeep);
