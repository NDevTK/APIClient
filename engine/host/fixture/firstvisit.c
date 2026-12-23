#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `firstvisit` document (fixture/firstvisit.h). */
static void probes_firstvisit(const char *js, Probe *tab, int *n) {
    const char *split = strstr(js, "\"_observedSplits\":{"), *end = split ? strchr(split, '}') : NULL, *why = NULL, *ewhy = NULL;
    const char *over = split ? strstr(split, "Storage[") : NULL;
    int tt = 1, et = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/fvs-none\"") != NULL && strstr(js, "\"/api/fvl-none\"") != NULL,
             "NOT REACHED: no request names an item no page stored");
    fold_row(&tt, &why, split != NULL && (over == NULL || over > end),
             "the page's own run split over an item no page stored, which reads as null on a first visit");
    fold_row(&et, &ewhy, strstr(js, "\"/api/fvs-held\"") != NULL && strstr(js, "\"/api/fvl-held\"") != NULL,
             "no world takes the item as present and walks what it holds");
    const Probe rows[] = { { "first-visit-own", tt, "/api/fvs-", SESS_EXPLORE, why },
                           { "first-visit-held", et, "/api/fvl-", SESS_EXPLORE, ewhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_firstvisit);
