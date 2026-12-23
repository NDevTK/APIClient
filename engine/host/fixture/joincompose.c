#include "test_forced_rows.h"

/* The rows of the `joincompose` document (fixture/joincompose.h). */
static void probes_joincompose(const char *js, Probe *tab, int *n) {
    /* each record's address after its route prefix, so join's composition is compared with `+`'s and not with a
       spelling written here */
    char addr[8][256];
    static const char *const routes[] = { "\"url\":\"/api/jc/join/", "\"url\":\"/api/jc/plus/",
                                          "\"url\":\"/api/jc/tostr/", "\"url\":\"/api/jc/tpl/",
                                          "\"url\":\"/api/jc/nest/", "\"url\":\"/api/jc/nestplus/",
                                          "\"url\":\"/api/jc/sep/", "\"url\":\"/api/jc/sepplus/" };
    for (int k = 0; k < 8; k++) {
        const char *at = strstr(js, routes[k]);
        size_t m = 0;
        addr[k][0] = '\0';
        if (at) {
            at += strlen(routes[k]);
            while (at[m] && at[m] != '"' && m + 1 < sizeof addr[k]) { addr[k][m] = at[m]; m++; }
            addr[k][m] = '\0';
        }
    }
    int cst = !!strstr(js, "\"/api/jc/const/aa&cc&bb\"");
    const char *jw = NULL; int jt = 1;
    fold_row(&jt, &jw, addr[0][0] && addr[1][0], "NOT REACHED: the join or the `+` record is missing");
    fold_row(&jt, &jw, strcmp(addr[0], addr[1]) == 0 && strstr(addr[0], "aa&") && strstr(addr[0], "&bb"),
             "join over the same pieces did not compose as `+` does, every known piece kept");
    const char *tw = NULL; int tt = 1;
    fold_row(&tt, &tw, addr[2][0] && addr[3][0], "NOT REACHED: the String(array) or template record is missing");
    fold_row(&tt, &tw, strstr(addr[2], "aa,") && strstr(addr[2], ",bb") && strstr(addr[3], "aa,") &&
                       strstr(addr[3], ",bb"),
             "String(array) or a template literal over it lost the known pieces of its join");
    const char *nw = NULL; int nt = 1;
    fold_row(&nt, &nw, addr[4][0] && addr[5][0], "NOT REACHED: the nested join or its `+` record is missing");
    fold_row(&nt, &nw, strcmp(addr[4], addr[5]) == 0 && strstr(addr[4], "aa,") && strstr(addr[4], "&bb"),
             "an array element holding the unknown did not compose as `+` does");
    const char *sw = NULL; int st = 1;
    fold_row(&st, &sw, addr[6][0] && addr[7][0], "NOT REACHED: the unknown separator's record or its `+` is missing");
    fold_row(&st, &sw, strcmp(addr[6], addr[7]) == 0 && strstr(addr[6], "aa"),
             "a join over an unknown separator did not compose as `+` does");
    const Probe rows[] = {
        { "join-compose", jt, "/api/jc/join/", SESS_EXPLORE, jw },
        { "join-tostring-compose", tt, "/api/jc/tostr/", SESS_EXPLORE, tw },
        { "join-nested-compose", nt, "/api/jc/nest/", SESS_EXPLORE, nw },
        { "join-separator-compose", st, "/api/jc/sep/", SESS_EXPLORE, sw },
        { "join-const-concrete", cst, "/api/jc/const/", SESS_EXPLORE,
          cst ? NULL : "the all-constant join is not the concrete address aa&cc&bb" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_joincompose);
