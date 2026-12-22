#include "test_forced_rows.h"

/* The first site of `url`'s first record into `out`, 0 where it states none. */
static int requestsite_of(const char *js, const char *url, char out[17]) {
    static const char KEY[] = "\"sites\":[{\"path\":\"";
    EmittedRec r[8];
    const char *p;

    if (emitted_records(js, url, r, (int)COUNTOF(r)) < 1) return 0;
    p = strstr(r[0].b, KEY);
    if (!p || p >= r[0].b + r[0].n) return 0;
    memcpy(out, p + sizeof KEY - 1, 16);
    out[16] = 0;
    return 1;
}

/* The rows of the `requestsite` document (fixture/requestsite.h). */
static void probes_requestsite(const char *js, Probe *tab, int *n) {
    static const char *const URL[] = { "/rs/users", "/rs/orders", "/rs/item1", "/rs/item2", "/rs/ta", "/rs/tb", "/rs/loop" };
    char s[COUNTOF(URL)][17];
    const char *why = NULL;
    int ok = 1;

    memset(s, 0, sizeof s);
    for (size_t i = 0; i < COUNTOF(URL); i++)
        fold_row(&ok, &why, requestsite_of(js, URL[i], s[i]), "a fetch() states no site, or was not reached");
    fold_row(&ok, &why, strcmp(s[0], s[1]) != 0, "two callers of one async wrapper are one site");
    fold_row(&ok, &why, strcmp(s[2], s[3]) == 0, "one call that sends two values is two sites");
    fold_row(&ok, &why, strcmp(s[0], s[2]) != 0, "a loop's call and another caller's are one site");
    fold_row(&ok, &why, strcmp(s[4], s[5]) != 0, "two reactions on one wrapper's promise are one site");
    const Probe rows[] = { { "request-site", ok, "/rs/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_requestsite);
