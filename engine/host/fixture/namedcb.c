#include "test_forced_rows.h"

/* The rows of the `namedcb` document (fixture/namedcb.h). */
static void probes_namedcb(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *kind, *why; } KIND[] = {
        { "https://x.test/nc/rows", "\"kind\":\"call\"", "a script that hands data to the function its address names is a file" },
        { "https://x.test/nc/more", "\"kind\":\"call\"", "a script that hands data to the member its address names is a file" },
        { "https://x.test/nc/lib", "\"kind\":\"asset\"", "a library that calls the function it was given from its own is a call" },
        { "https://x.test/nc/plain", "\"kind\":\"asset\"", "a script whose address names no function it calls is a call" },
    };
    const char *why = NULL;
    int ok = 1;

    for (size_t i = 0; i < COUNTOF(KIND); i++)
        fold_row(&ok, &why, emitted_record_has(js, KIND[i].url, KIND[i].kind), KIND[i].why);
    fold_row(&ok, &why, strstr(js, "/nc/sum/9") != NULL, "one of the four scripts did not call its function");
    const Probe rows[] = { { "named-callback", ok, "/nc/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_namedcb);
