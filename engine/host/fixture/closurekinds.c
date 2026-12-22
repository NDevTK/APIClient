#include <string.h>

#include "test_forced_rows.h"

/* Whether `js` states a URL beginning with `pat`, and every one it states is the same. */
static int ck_one(const char *js, const char *pat) {
    const char *first = strstr(js, pat);

    for (const char *p = first; p && (p = strstr(p + 1, pat)) != NULL;)
        if (strncmp(p, first, strcspn(first + strlen(pat), "\"") + strlen(pat) + 1)) return 0;
    return first != NULL;
}

/* The rows of the `closurekinds` document (fixture/closurekinds.h). */
static void probes_closurekinds(const char *js, Probe *tab, int *n) {
    static const char *const names[] = { "orders", "users", "invoices", "teams" };
    const char *each = NULL, *of = NULL, *same = NULL;
    int te = 1, to = 1, ts = 1;

    for (size_t i = 0; i < COUNTOF(names); i++) {
        char list[64], get[64];

        snprintf(list, sizeof list, "\"url\":\"/api/ck-list/%s\"", names[i]);
        snprintf(get, sizeof get, "\"url\":\"/api/ck-get/%s/", names[i]);
        fold_row(&te, &each, strstr(js, list) != NULL && strstr(js, get) != NULL,
                 "a method made in a loop over names was driven for some of the names and not for all: a further "
                 "closure of a body that ran or was driven is no candidate of the orphan take");
    }
    fold_row(&to, &of, strstr(js, "\"url\":\"/api/ck-of/alpha\"") && strstr(js, "\"url\":\"/api/ck-of/beta\""),
             "of two methods over two resource objects one was not driven: a captured object's property the body "
             "spells does not tell the closures apart");
    fold_row(&ts, &same, ck_one(js, "\"url\":\"/api/ck-same/"),
             "three closures that captured nothing their body reads apart are not one drive");
    const Probe rows[] = {
        { "ck-each-name", te, "/api/ck-get/", SESS_EXPLORE, each },
        { "ck-each-object", to, "/api/ck-of/", SESS_EXPLORE, of },
        { "ck-alike-once", ts, "/api/ck-same/", SESS_EXPLORE, same },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_closurekinds);
