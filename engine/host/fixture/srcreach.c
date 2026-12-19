#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* Whether the markup @S record whose source is `token` (holds it, unless `exact`) is fire-verified: 1 when it
   carries a PoC, 0 when it is parked, -1 when there is none. */
static int sr_fired(const char *js, const char *token, int exact) {
    char src[1024];
    size_t span = 0;
    const char *rec;

    if (exact) snprintf(src, sizeof src, "%s", token);
    else if (!s_rooted_source(js, "innerHTML", token, src, sizeof src)) return -1;
    if (!(rec = s_record(js, "innerHTML", src, &span))) return -1;
    return memmem(rec, span, "\"poc\":\"", 7) != NULL;
}

/* The rows of the `srcreach` and `srcreachneg` documents (fixture/srcreach.h). A row of the first is answered when
   its value arm ran and an @S markup record's source identity holds the token its derivation spells, or is
   exactly that token where `exact` is set. The two address reads that serialize both components (`href`,
   `document.URL`) derive under the query's identity, so they share one record, and the fragment's element of
   `String(location)` is a slice of its piece, the fragment's serialization, whose identity is the fragment's. */
static void probes_srcreach(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *arm, *token; int exact; } SR[] = {
        { "sr1-search-params", "/api/sr1-arm", "{location.search}[sra]", 1 },
        { "sr2-url-href", "/api/sr2-arm", LOCATION_QUERY_SRC, 1 },
        { "sr3-hash-params", "/api/sr3-arm", "{location.hash}.slice(1)[src]", 1 },
        { "sr4-hash-decode", "/api/sr4-arm", "{location.hash}.slice(1)", 1 },
        { "sr5-hash-match", "/api/sr5-arm", "{location.hash}.match(", 0 },
        { "sr6-hash-exec", "/api/sr6-arm", "RegExp.exec({location.hash}, ", 0 },
        { "sr7-hash-json", "/api/sr7-arm", ".JSON.parse().srf", 0 },
        { "sr8-array-join", "/api/sr8-arm", "{location.search}[srg]", 1 },
        { "sr9-replace-fn", "/api/sr9-arm", "{location.search}[srh]", 1 },
        { "sr10-map", "/api/sr10-arm", "{location.search}[sri]", 1 },
        { "sr11-set", "/api/sr11-arm", "{location.search}[srj]", 1 },
        { "sr12-message", "/api/sr12-arm", "}.srk", 0 },
        { "sr13-split", "/api/sr13-arm", "{location.search}.substring(1).split(", 0 },
        { "sr14-object", "/api/sr14-arm", "{location.search}[srm]", 1 },
        { "sr15-document-url", "/api/sr15-arm", LOCATION_QUERY_SRC, 1 },
        { "sr16-url-parts", "/api/sr16-arm", "[sro]", 0 },
        { "sr17-template", "/api/sr17-arm", "{location.search}[srp]", 1 },
        { "sr18-window-name", "/api/sr18-arm", "window.name", 1 },
        { "sr19-referrer", "/api/sr19-arm", "document.referrer", 1 },
        { "sr20-location-string", "/api/sr20-arm", LOCATION_FRAGMENT_SRC, 1 },
    };
    static char why[COUNTOF(SR)][160];
    Probe rows[COUNTOF(SR) + 4];
    long reached = sr_census(js, "_sinkReached"), tainted = sr_census(js, "_sinkTainted");
    const char *ng_why = NULL; int ng_tt = 1;

    for (size_t i = 0; i < COUNTOF(SR); i++) {
        char q[48], src[1024];
        int arm, rec;

        snprintf(q, sizeof q, "\"%s\"", SR[i].arm);
        arm = !!strstr(js, q);
        if (SR[i].exact) {
            const char *key;

            rec = s_entry(js, NULL, "innerHTML", SR[i].token, 1, &key) != NULL;
        } else {
            rec = s_rooted_source(js, "innerHTML", SR[i].token, src, sizeof src);
        }
        snprintf(why[i], sizeof why[i], arm ? "the value arm ran and no markup @S record carries `%s`"
                                            : "NOT REACHED: the value arm %s never ran", arm ? SR[i].token : SR[i].arm);
        rows[i] = (Probe){ SR[i].row, arm && rec, "srRow('sr1'", SESS_EXPLORE, arm && rec ? NULL : why[i] };
    }
    fold_row(&ng_tt, &ng_why, reached > 0, "NOT REACHED: the constant markup write never reached the sink");
    fold_row(&ng_tt, &ng_why, tainted == 0, "a constant markup write after two source reads counted as tainted");
    rows[COUNTOF(SR)] = (Probe){ "srn-untainted", ng_tt, "srn-constant", SESS_EXPLORE, ng_why };
    /* A fire belongs to the search whose own write it fired through. sr5, sr6 and sr20 write the fragment without
       decoding it, and the fragment percent-encode set (URL §1.3) holds `<`, so their writes never parse an
       element; sr4 decodes the same bytes into its write. Every candidate over the fragment reaches sr4. */
    {
        int f4 = sr_fired(js, "{location.hash}.slice(1)", 1);
        int f5 = sr_fired(js, "{location.hash}.match(", 0), f6 = sr_fired(js, "RegExp.exec({location.hash}, ", 0);
        int f20 = sr_fired(js, LOCATION_FRAGMENT_SRC, 1);
        const char *fo_why = NULL; int fo_tt = 1;

        fold_row(&fo_tt, &fo_why, f4 >= 0, "NOT REACHED: no markup @S record is keyed `{location.hash}.slice(1)`");
        fold_row(&fo_tt, &fo_why, f4 != 0, "the decoded fragment's own write (sr4) has no fire-verified record");
        fold_row(&fo_tt, &fo_why, f5 != 1 && f6 != 1 && f20 != 1,
                 "a search whose own write receives only the percent-encoded fragment (sr5, sr6 or sr20) is recorded "
                 "fired: a fire through another search's write was credited to the running candidate's search");
        rows[COUNTOF(SR) + 1] = (Probe){ "sr-fire-own-write", fo_tt, "srRow('sr4'", SESS_EXPLORE, fo_why };
    }
    /* sr7's write receives a member of ParseJSON's value, so its search fires only through a delivery whose
       fragment, sliced and decoded, is a JSON text holding the payload at that member. */
    {
        int f7 = sr_fired(js, ".JSON.parse().srf", 0);
        const char *fj_why = NULL; int fj_tt = 1;

        fold_row(&fj_tt, &fj_why, f7 >= 0, "NOT REACHED: no markup @S record's source holds `.JSON.parse().srf`");
        fold_row(&fj_tt, &fj_why, f7 != 0, "the JSON member's own write (sr7) has no fire-verified record");
        rows[COUNTOF(SR) + 2] = (Probe){ "sr7-fire-json", fj_tt, "srRow('sr7'", SESS_EXPLORE, fj_why };
    }
    /* sr5's write receives the fragment undecoded, so the delivery probe measures `<` not arriving and the
       derivation holds no escape: the search parks naming the source's transform, and no escape runs. */
    {
        char src[1024];
        int has = s_rooted_source(js, "innerHTML", "{location.hash}.match(", src, sizeof src);
        const char *se_why = NULL; int se_tt = 1, enc;

        fold_row(&se_tt, &se_why, has, "NOT REACHED: no markup @S record's source holds `{location.hash}.match(`");
        enc = has && s_field(js, "innerHTML", src, "\"noBreakout\":\"source-encodes\"");
        fold_row(&se_tt, &se_why, enc, "sr5's search does not state that the source's transform refuses every escape");
        fold_row(&se_tt, &se_why, enc && s_num(js, "innerHTML", src, "tried") <= s_num(js, "innerHTML", src, "probes"),
                 "sr5's search ran an escape the measured delivery cannot carry");
        rows[COUNTOF(SR) + 3] = (Probe){ "sr5-source-encodes", se_tt, "srRow('sr5'", SESS_EXPLORE, se_why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_srcreach);
