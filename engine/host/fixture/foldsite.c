#include "test_forced_rows.h"

/* The ordinals that name the page's Array literal in the decisions over the reply member `member` (its read's
   spelling in a key, `parse1:k`), as a bit set: each such `_forkAt` key ends in the literal's creation name
   `ar@<site>#<n>` (quickjs.c's js_creation_site). 0 where the document holds no such key. */
static unsigned long fs_literal_ordinals(const char *js, const char *member) {
    const char *p = strstr(js, "\"_forkAt\":{");
    unsigned long set = 0;

    if (!p) return 0;
    p += strlen("\"_forkAt\":{");
    while (*p == '"') {
        const char *k = ++p, *ar = NULL, *h;

        while (*p != '"') p += *p == '\\' ? 2 : 1;
        if (memmem(k, (size_t)(p - k), "foldsiterec", 11) && memmem(k, (size_t)(p - k), member, strlen(member)))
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

/* The rows of the `foldsite` document (fixture/foldsite.h): the document runs to its end, and the decisions over
   each page literal name it #1 and #3, the ordinals the page's own creations at its site give it (each turn's
   inner literal, then the outer one), never #2 and #5, which the builtin's Array would take unfolded:
   composedPath()'s, made in its own C frame, and map()'s, made by a step machine on the page's frame. */
static void fs_row(const char *js, Probe *tab, int *n, const char *name, const char *member, const char *key,
                   const char *why_names) {
    const char *why = NULL; int tt = 1;
    unsigned long set = fs_literal_ordinals(js, member);

    fold_row(&tt, &why, !!strstr(js, "\"/api/fsdone"), "NOT REACHED: there is no /api/fsdone record");
    fold_row(&tt, &why, set != 0, "NOT REACHED: no decision over the member names the page's Array literal");
    fold_row(&tt, &why, set == ((1ul << 1) | (1ul << 3)), why_names);
    const Probe rows[] = { { name, tt, key, SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void probes_foldsite(const char *js, Probe *tab, int *n) {
    fs_row(js, tab, n, "foldsite", "parse1:k", "/api/fsdone",
           "the page's Array literal beside composedPath() is not named #1 and #3 at its site: the Array the builtin "
           "made in its own C frame took an ordinal of the page's creations there");
    fs_row(js, tab, n, "foldsite-step", "parse1:m", "/api/fsmap",
           "the page's Array literal beside map() is not named #1 and #3 at its site: the Array the step machine "
           "made on the page's frame took an ordinal of the page's creations there");
}

TF_ROWS(probes_foldsite);
