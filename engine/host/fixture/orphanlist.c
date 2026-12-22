#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"

static long long ol_count(const char *js, const char *key) {
    const char *at = strstr(js, key);

    return at ? strtoll(at + strlen(key), NULL, 10) : -1;
}

/* The rows of the `orphanlist` document (fixture/orphanlist.h). */
static void probes_orphanlist(const char *js, Probe *tab, int *n) {
    const long long took = ol_count(js, "\"_orphanAskTook\":"), listed = ol_count(js, "\"_orphanListTakes\":"),
                    walks = ol_count(js, "\"_orphanWalks\":"), kept = ol_count(js, "\"_orphanWalkKept\":");
    const char *each = NULL, *cost = NULL;
    int te = 1, tc = 1;

    for (int i = 0; i < 8; i++) {
        char url[40];

        snprintf(url, sizeof url, "\"/api/ol/f%d\"", i);
        fold_row(&te, &each, strstr(js, url) != NULL, "a function the page declared and never called was not driven");
    }
    for (const char *t = "abcdef"; *t; t++) {
        char url[40];

        snprintf(url, sizeof url, "\"/api/ol-get/%c/", *t);
        fold_row(&te, &each, strstr(js, url) != NULL, "a method made in a loop was not driven");
    }
    fold_row(&tc, &cost, took >= 0 && listed >= 0 && walks >= 0 && kept >= 0,
             "the result document states no count of takes, listed takes, walks or kept walks");
    fold_row(&tc, &cost, listed >= 8,
             "the functions the path held at their birth were handed over by walks of the heap");
    fold_row(&tc, &cost, kept >= 5, "a walk that found several methods was thrown away after its first");
    const Probe rows[] = { { "orphan-list-each", te, "/api/ol/f7", SESS_EXPLORE, each },
                           { "orphan-list-cost", tc, "/api/ol-get/", SESS_EXPLORE, cost } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_orphanlist);
