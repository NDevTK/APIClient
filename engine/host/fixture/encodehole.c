#include "test_forced_rows.h"
#include "fixture/encodehole.h"

/* The row of the `encodehole` document (fixture/encodehole.h): an encoded query whose unknown lies past a long
   run of the page's bytes is recorded. */
static void probes_encodehole(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "encode-long-lead-hole", strstr(js, "\"/api/encodehole") != NULL, "/api/encodehole", SESS_EXPLORE,
          "NOT REACHED: there is no /api/encodehole record, so the run aborted before recording the request" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_encodehole);
