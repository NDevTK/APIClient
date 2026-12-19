#include "test_forced_rows.h"

/* The rows of the `envsink` document (fixture/envsink.h): an environment unknown and an attacker source each reach
   the markup sink, and only the attacker source opens a search; the other arrival is counted, not searched. */
static void probes_envsink(const char *js, Probe *tab, int *n) {
    static const char fragment[] = "\"sink\":\"innerHTML\",\"source\":\"{location.hash}";
    const char *es_why = NULL, *key = NULL, *und = strstr(js, "\"_sinkUndeclared\":");
    int es_tt = 1, searches = 0, atk = 0;

    while (s_entry(js, key ? key + 1 : NULL, "innerHTML", "", 0, &key)) {
        searches++;
        atk += !strncmp(key, fragment, strlen(fragment));
    }
    fold_row(&es_tt, &es_why, !!strstr(js, "\"/api/es-env\"") && !!strstr(js, "\"/api/es-atk\""),
             "NOT REACHED: there is no /api/es-env or /api/es-atk record, so the run did not pass both writes");
    fold_row(&es_tt, &es_why, searches == 1 && atk == 1,
             "the markup sink's @S records are not exactly one search over the fragment: a value whose root "
             "declares no source opened a search no candidate can be delivered to, or the attacker's did not open");
    fold_row(&es_tt, &es_why, und != NULL && strtol(und + strlen("\"_sinkUndeclared\":"), NULL, 10) >= 1,
             "the Math.random write reached the sink and `_sinkUndeclared` does not count it, so the census reads "
             "as though no undeclared value arrived");
    const Probe rows[] = {
        { "es-attacker-only", es_tt, "var esTag", SESS_EXPLORE, es_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envsink);
