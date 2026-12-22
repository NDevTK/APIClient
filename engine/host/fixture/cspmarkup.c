#include "test_forced_rows.h"
#include "core/frame/location_source.h"

#define CSPMARKUP_SRC "{" LOCATION_HASH_SRC "}.slice(1)"

/* The row of a markup search a policy refuses every breakout of (fixture/cspmarkup.h). */
static void cspmarkup_row(const char *js, Probe *tab, int *n, const char *name, const char *key, const char *directive) {
    const char *why = NULL;
    int st = 1;

    fold_row(&st, &why, s_field(js, "innerHTML", CSPMARKUP_SRC, "\"search\":\"parked\""),
             "NOT REACHED, or no parked search of the fragment at innerHTML: it fired, or was never detected");
    fold_row(&st, &why, s_field(js, "innerHTML", CSPMARKUP_SRC, directive),
             "the search does not state the directive that refused its breakout");
    const Probe rows[] = { { name, st, key, SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void probes_ttmarkup(const char *js, Probe *tab, int *n) {
    cspmarkup_row(js, tab, n, "ttmarkup-search", "/api/tm-done", "{\"directive\":\"require-trusted-types-for\"");
}

TF_ROWS(probes_ttmarkup);

static void probes_cspmarkup(const char *js, Probe *tab, int *n) {
    cspmarkup_row(js, tab, n, "cspmarkup-search", "/api/km-done", "{\"directive\":\"script-src-attr\"");
}

TF_ROWS(probes_cspmarkup);
