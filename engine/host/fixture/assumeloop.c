#include <string.h>

#include "test_forced_rows.h"

/* How many worlds the document waits for: far more than any constant part of the statement could hide. */
#define AL_WORLDS 60

static int al_count(const char *b, const char *end, const char *pat) {
    int n = 0;

    while ((b = memmem(b, (size_t)(end - b), pat, strlen(pat))) != NULL) { n++; b++; }
    return n;
}

/* The rows of the `assumeloop` document (fixture/assumeloop.h). */
static void probes_assumeloop(const char *js, Probe *tab, int *n) {
    const char *rec = strstr(js, "\"url\":\"/api/al-walk\""), *why = NULL;
    const char *sets = strstr(js, "\"sets\":["), *calls = strstr(js, "\"fetchCallSites\":[");
    int tt = 1, worlds = 0;

    if (rec) worlds = al_count(rec, emitted_rec_end(rec, "endpoint", ",\"securitySinks\":"), "\"verification\":");
    fold_row(&tt, &why, worlds >= AL_WORLDS, "NOT REACHED: fewer worlds than the row waits for left the walk");
    /* One turn adds the two decisions it takes, and the world that leaves there one more. */
    fold_row(&tt, &why, sets && calls && al_count(sets, calls, "{\"set\":") <= 4 * worlds,
             "the worlds of one loop state more sets of assumptions than the turns the loop took: worlds that share "
             "their first turns do not share what they state of them");
    const Probe rows[] = { { "al-linear", tt, "/api/al-walk", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_assumeloop);
