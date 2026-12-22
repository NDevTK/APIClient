#include "test_forced_rows.h"

/* Of the `n` marks of `marks`, every subset spelled in order after `stem`: requested where `sets` lists it, and only there.
   `sets` is each set followed by a space. */
static int subsets_are(const char *js, const char *stem, const char *marks, int n, const char *sets) {
    for (unsigned b = 0; b < 1u << n; b++) {
        char set[16], at[64], listed[20];
        int k = 0;

        for (int i = 0; i < n; i++) if (b >> i & 1) set[k++] = marks[i];
        set[k] = 0;
        snprintf(at, sizeof at, "\"%s%s\"", stem, set);
        snprintf(listed, sizeof listed, " %s ", set);
        if ((strstr(js, at) != NULL) != (strstr(sets, listed) != NULL)) return 0;
    }
    return 1;
}

/* The rows of the `affixgate` document (fixture/affixgate.h). */
static void probes_affixgate(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "affix-prefix", subsets_are(js, "/api/ag-p", "01234", 5, "  0 1 12 34 4 "), "/api/ag-p", SESS_EXPLORE,
          "the routes a String matched together are not the six sets some String matches: none, bits/, store/, store/new/ "
          "with store/, subs/ with su, and su" },
        { "affix-suffix", subsets_are(js, "/api/ag-s", "jci", 3, "  ji c ci i "), "/api/ag-s", SESS_EXPLORE,
          "the extension tests a String answered together are not the five sets some String answers: `.js` holds `js`, and "
          "no String ends with both extensions" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_affixgate);
