#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `drivenname` document (fixture/drivenname.h). */
static void probes_drivenname(const char *js, Probe *tab, int *n) {
    const char *list = strstr(js, "\"drivenFunctions\":["), *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, list != NULL, "the result states no driven functions");
    fold_row(&tt, &why, strstr(js, "/api/dn/save") != NULL && strstr(js, "/api/dn/pair") != NULL,
             "NOT REACHED: a function the page never called was not driven to its request");
    fold_row(&tt, &why,
             list && strstr(list, "\"name\":\"saveOrder\",\"parameters\":[\"order\",\"options\"],\"script\":\"https://x.test/") &&
                 strstr(list, "\"line\":2,"),
             "the named function's row lacks its name, its parameters or its place");
    fold_row(&tt, &why, list && strstr(list, "\"parameters\":[null,\"second\"]") && strstr(list, "\"line\":3,"),
             "the function without a name lacks its second parameter's or its place");
    fold_row(&tt, &why, list && !strstr(list, "dnSilent"), "a driven function no record names is listed");
    const Probe rows[] = { { "driven-name", tt, "drivenFunctions", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_drivenname);
