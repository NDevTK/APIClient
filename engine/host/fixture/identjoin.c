#include "test_forced_rows.h"

/* Does one param of the statement at `url` carry `piece` inside its `field` array (`excludes`, `predicates`) on
   any record. The param's span runs from its `"name"` to the next param's or the record's end, so a token of a
   sibling param cannot answer. */
static int param_domain_has(const char *js, const char *url, const char *pname, const char *field,
                            const char *piece) {
    EmittedRec r[EMITTED_REC_MAX];
    char pat[160], fpat[64];
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i;
    size_t m = strlen(piece);

    snprintf(pat, sizeof pat, "\"name\":\"%s\",\"location\":", pname);
    snprintf(fpat, sizeof fpat, "\"%s\":[", field);
    for (i = 0; i < cnt; i++) {
        const char *end = r[i].b + r[i].n, *p = strstr(r[i].b, pat), *next, *f, *q;

        if (!p || p >= end) continue;
        next = strstr(p + 1, "{\"name\":\"");
        if (!next || next > end) next = end;
        f = strstr(p, fpat);
        if (!f || f >= next) continue;
        for (q = f; q + m <= next; q++)
            if (memcmp(q, piece, m) == 0) return 1;
    }
    return 0;
}

/* The rows of the identity-join documents (fixture/identjoin.h). Each positive row holds when the param's domain
   carries every token its path compared the value against, whichever spelling the comparison used. */
static void probes_identjoin(const char *js, Probe *tab, int *n) {
    const char *cl_why = NULL, *pa_why = NULL, *pr_why = NULL, *st_why = NULL, *nat_why = NULL, *ov_why = NULL,
               *wr_why = NULL, *cc_why = NULL, *co_why = NULL;
    int cl = !!strstr(js, "\"/api/ijclosure\""), pa = !!strstr(js, "\"/api/ijparam\""),
        pr = !!strstr(js, "\"/api/ijprop\""), st = !!strstr(js, "\"/api/ijstr\""),
        nat = !!strstr(js, "\"/api/ijnative\""), ov = !!strstr(js, "\"/api/ijoverride\""),
        wr = !!strstr(js, "\"/api/ijwrapped\""), cc = !!strstr(js, "\"/api/ijcollidecontrol\""),
        co = !!strstr(js, "\"/api/ijcollide\"");

    fold_row(&cl, &cl_why, cl, "NOT REACHED: there is no /api/ijclosure record");
    fold_row(&cl, &cl_why, param_domain_has(js, "/api/ijclosure", "v", "excludes", "\"#a\""),
             "the first function's check (`v !== '#a'`) is not in the param's excludes");
    fold_row(&cl, &cl_why, param_domain_has(js, "/api/ijclosure", "v", "excludes", "\"#b\""),
             "the check on the closure variable (`ijcSaved !== '#b'`) is not in the param's excludes");
    fold_row(&pa, &pa_why, pa, "NOT REACHED: there is no /api/ijparam record");
    fold_row(&pa, &pa_why, param_domain_has(js, "/api/ijparam", "v", "excludes", "\"#c\""),
             "the caller's parameter check (`a !== '#c'`) is not in the param's excludes");
    fold_row(&pa, &pa_why, param_domain_has(js, "/api/ijparam", "v", "excludes", "\"#d\""),
             "the callee's parameter check (`b !== '#d'`) is not in the param's excludes");
    fold_row(&pr, &pr_why, pr, "NOT REACHED: there is no /api/ijprop record");
    fold_row(&pr, &pr_why, param_domain_has(js, "/api/ijprop", "v", "excludes", "\"#e\""),
             "the check through an object property (`o.k !== '#e'`) is not in the param's excludes");
    fold_row(&pr, &pr_why, param_domain_has(js, "/api/ijprop", "v", "excludes", "\"#f\""),
             "the check through an array element (`a[0] !== '#f'`) is not in the param's excludes");
    fold_row(&st, &st_why, st, "NOT REACHED: there is no /api/ijstr record");
    fold_row(&st, &st_why, param_domain_has(js, "/api/ijstr", "v", "excludes", "\"#g\""),
             "ECMAScript §7.1.19 ToString ( arg ) step 1 returns a String argument itself, and the check on "
             "`String(h)` is not in the excludes of `h`");
    fold_row(&st, &st_why, param_domain_has(js, "/api/ijstr", "v", "excludes", "\"#h\""),
             "`'' + h` is the String `h`, and the check on it is not in the excludes of `h`");
    fold_row(&nat, &nat_why, nat, "NOT REACHED: there is no /api/ijnative record");
    fold_row(&nat, &nat_why, param_domain_has(js, "/api/ijnative", "v", "predicates", "\"startsWith\""),
             "the native startsWith on the query is not in the param's predicates");
    fold_row(&ov, &ov_why, ov, "NOT REACHED: there is no /api/ijoverride record");
    fold_row(&ov, &ov_why, param_domain_has(js, "/api/ijoverride", "v", "predicates", "\"startsWith\""),
             "the native startsWith reached through the page's wrapper is not in the param's predicates");
    fold_row(&wr, &wr_why, wr, "NOT REACHED: there is no /api/ijwrapped record");
    fold_row(&wr, &wr_why, param_domain_has(js, "/api/ijwrapped", "v", "excludes", "\"#w\""),
             "the check ahead of the page's fetch wrapper is not in the param's excludes");
    fold_row(&cc, &cc_why, cc, "NOT REACHED: there is no /api/ijcollidecontrol record");
    fold_row(&cc, &cc_why, param_domain_has(js, "/api/ijcollidecontrol", "v", "excludes", "\"yy\""),
             "the check on `ijSt.c.d` is not in that member's excludes");
    fold_row(&co, &co_why, co, "NOT REACHED: there is no /api/ijcollide record");
    fold_row(&co, &co_why, !param_domain_has(js, "/api/ijcollide", "v", "excludes", "\"zz\""),
             "the check on `ijSt['a.b']` is stated as a fact about `ijSt.a.b`, a different member");
    const Probe rows[] = {
        { "ij-closure", cl, "/api/ijclosure", SESS_EXPLORE, cl_why },
        { "ij-param", pa, "/api/ijparam", SESS_EXPLORE, pa_why },
        { "ij-prop", pr, "/api/ijprop", SESS_EXPLORE, pr_why },
        { "ij-tostring", st, "/api/ijstr", SESS_EXPLORE, st_why },
        { "ij-native", nat, "/api/ijnative", SESS_EXPLORE, nat_why },
        { "ij-override", ov, "/api/ijoverride", SESS_EXPLORE, ov_why },
        { "ij-wrapped", wr, "/api/ijwrapped", SESS_EXPLORE, wr_why },
        { "ij-collide-control", cc, "/api/ijcollidecontrol", SESS_EXPLORE, cc_why },
        { "ij-collide", co, "/api/ijcollide?", SESS_EXPLORE, co_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_identjoin);
