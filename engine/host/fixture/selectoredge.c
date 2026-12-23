#include "test_forced_rows.h"

/* The rows of the `selectoredge` document (fixture/selectoredge.h), one a statement of the page's. */
static void probes_selectoredge(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "nth", "2468.1357.1357.2468.123.12345678.12345678.3.3.-.-.2.-.135.1357.1357.1357.1357.E.E.E.12345678.1.1"
          "2345678.12345678.12345678.-.-.E.E.E.E.E.135.3.14.47.E.E.E.E.34.E.1357.E.E.-.12345678_7.35.3.2.E."
          "1.8.-.1.6.2.2.2.E" },
        { "lists", "1345.-.-.135.135.E.E.2678.E.E.E.E.135.24678.135.24678.34.23.123.-.8.135.12345678.135.E.E.-.E.-.-"
          ".-.1345.E.1345.E.-.-.E.E.E.E.E.E.E.E.E.E.135" },
        { "names", "1.0.1.1.E.1.1.0.0.0.1.1.0.1.1.1.0.1.1.E.0.E.E.1.E.1.1.1.1.E.2.0.E.11.E.1.1.1.1.2.1.1.1.1.1.1.0.1"
          ".1.E.1.1.0.2.0.0.2.2.0.2.1.0.0.E.1.1.1.E.1.1.1.1.1.2.0.1.1.0.E.E.0.E.2.0.2.0.1.1.2.2.E.E.1.1.0.E"
          "_7.8.8.E.8" },
        { "open", "2.9.2.1.1.0.11.2.E.0.0.2.2.1.0.0.E.E" },
        { "weight", "1.0.0.1.0.0.0.0.0.0.1.1.0.0.1.1.1.1.0.1.0.1.1.0.1.1.0.1.1.0.1.0.1.1.0.1.1.1" },
        { "text", "li%3Anth-child(2n%2B1)%09li%3Anth-child(2n%2B1)%09li%3Anth-child(2n)%09li%3Anth-child(3)%09li%3A"
          "nth-child(-n)%09li%3Anth-child(n)%09li%3Anth-child(3)%09li%3Anth-child(-3)%09li%3Anth-child(2n%2"
          "0of%20.a%2C%20.b)%09li%3Ais(.a%2C%20.b)%09li%3Ais()%09li%3Anot(.a%2C%20.b)%09.a%20%3E%20.b%09.a%"
          "20.b%09.a%20%2B%20.b%20~%20.c%09a%2C%20b%09.a%09*%09a%09%3Ahover%09a%3A%3Abefore%09a%3A%3Abefore"
          "%09a%3A%3Aafter%09%5Btitle%3D%22x%22%5D%09%5Btitle%3D%22x%22%20i%5D%09%5Btitle%3D%22q%5C%22r%22%"
          "5D%09E%09.%5C31%20a%09%23%5C-%09.a%5C.b%09.%C3%A9q%09%3Ahover%09%3Alang(EN)%09.%EF%BF%BD%09.%EF%"
          "BF%BD%09E%09%3A%3A-webkit-foo%09a%3A%3Afirst-letter%09a%3Ais(b%2C%20c)%09a%3Ahas(%3E%20b)%09a%3A"
          "has(b%2C%20%2B%20c)%09.%5Ca%20b%09.a%5C%2Fb%09.-a%09.-%5C31%20%09.--x%09%5B*%7Ct%5D%09%5Bt%5D%09"
          "a%3Awhere()%09a%3A-webkit-any(b%2C%20c)%09%3Alang(en)%09lineargradient%09%7Cp%09p%09%5Bt%3D%22x%"
          "22%5D%09E%09%7C*%09%3Adir(LTR)%09input%5Btype%3D%22Text%22%5D%09li%3Anth-last-child(-2n-1)%09.%E"
          "2%98%83%09E" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "seledge-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/seledge/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the selectors do not select or read as Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/seledge/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_selectoredge);
