#include "test_forced_rows.h"

/* The ordinals that name the page's Array literal in the decisions over the reply member, as a bit set: each
   `_forkAt` key over /api/foldsiterec ends in the literal's creation name `ar@<site>#<n>` (quickjs.c's
   js_creation_site). 0 where the document holds no such key. */
static unsigned long fs_literal_ordinals(const char *js) {
    const char *p = strstr(js, "\"_forkAt\":{");
    unsigned long set = 0;

    if (!p) return 0;
    p += strlen("\"_forkAt\":{");
    while (*p == '"') {
        const char *k = ++p, *ar = NULL, *h;

        while (*p != '"') p += *p == '\\' ? 2 : 1;
        if (memmem(k, (size_t)(p - k), "foldsiterec", 11))
            for (h = k; (h = memmem(h, (size_t)(p - h), "ar@", 3)) != NULL; h += 3) ar = h;
        if (ar && (h = memchr(ar, '#', (size_t)(p - ar))) != NULL) {
            unsigned long n = strtoul(h + 1, NULL, 10);

            if (n > 0 && n < 8 * sizeof set) set |= 1ul << n;
        }
        DCHECK(p[1] == ':', "a `_forkAt` member is not a key and a count");
        p += 2;
        p += strspn(p, "-0123456789");
        if (*p == ',') p++;
    }
    return set;
}

/* The row of the `foldsite` document (fixture/foldsite.h): the document runs to its end, and the decisions over
   the page's literal name it #1 and #3, the ordinals the page's own creations at that site give it (each turn's
   literal and then the outer literal), never #2 and #5, which composedPath()'s Array would take unfolded. */
static void probes_foldsite(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    unsigned long set = fs_literal_ordinals(js);

    fold_row(&tt, &why, !!strstr(js, "\"/api/fsdone"), "NOT REACHED: there is no /api/fsdone record");
    fold_row(&tt, &why, set != 0, "NOT REACHED: no decision over /api/foldsiterec names the page's Array literal");
    fold_row(&tt, &why, set == ((1ul << 1) | (1ul << 3)),
             "the page's Array literal is not named #1 and #3 at its site: a builtin's Array made in its own C "
             "frame took an ordinal of the page's creations there (quickjs.c's js_creation_site fold)");
    const Probe rows[] = { { "foldsite", tt, "/api/fsdone", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_foldsite);
