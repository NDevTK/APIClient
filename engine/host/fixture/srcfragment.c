#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `srcfragment` document (fixture/srcfragment.h). */
static void probes_srcfragment(const char *js, Probe *tab, int *n) {
    static const SrcReach t[] = {
        { "sr4-hash-decode", "/api/sr4-arm", "{location.hash}.slice(1)", 1, "srRow('sr4'" },
        { "sr5-hash-match", "/api/sr5-arm", "{location.hash}.match(", 0, "srRow('sr5'" },
        { "sr6-hash-exec", "/api/sr6-arm", "RegExp.exec({location.hash}, ", 0, "srRow('sr6'" },
        { "sr20-location-string", "/api/sr20-arm", LOCATION_FRAGMENT_SRC, 1, "srRow('sr20'" },
    };

    src_reach_rows(js, t, (int)COUNTOF(t), tab, n);
    /* A fire belongs to the search whose own write it fired through, and every candidate over the fragment reaches sr4. */
    {
        int f4 = src_fired(js, "{location.hash}.slice(1)", 1);
        int f5 = src_fired(js, "{location.hash}.match(", 0), f6 = src_fired(js, "RegExp.exec({location.hash}, ", 0);
        int f20 = src_fired(js, LOCATION_FRAGMENT_SRC, 1);
        const char *fo_why = NULL; int fo_tt = 1;

        fold_row(&fo_tt, &fo_why, f4 >= 0, "NOT REACHED: no markup @S record is keyed `{location.hash}.slice(1)`");
        fold_row(&fo_tt, &fo_why, f4 != 0, "the decoded fragment's own write (sr4) has no fire-verified record");
        fold_row(&fo_tt, &fo_why, f5 != 1 && f6 != 1 && f20 != 1,
                 "a search whose own write receives only the percent-encoded fragment (sr5, sr6 or sr20) is recorded "
                 "fired: a fire through another search's write was credited to the running candidate's search");
        const Probe rows[] = {
            { "sr-fire-own-write", fo_tt, "srRow('sr4'", SESS_EXPLORE, fo_why },
        };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
    /* sr5's write receives the fragment undecoded, so the delivery probe measures `<` not arriving and no escape runs. */
    {
        char src[1024];
        int has = s_rooted_source(js, "innerHTML", "{location.hash}.match(", src, sizeof src);
        const char *se_why = NULL; int se_tt = 1, enc;

        fold_row(&se_tt, &se_why, has, "NOT REACHED: no markup @S record's source holds `{location.hash}.match(`");
        enc = has && s_field(js, "innerHTML", src, "\"why\":\"source-encodes\"");
        fold_row(&se_tt, &se_why, enc, "sr5's search does not state that the source's transform refuses every escape");
        /* Each of the search's routes has its probes. */
        fold_row(&se_tt, &se_why, enc && s_num(js, "innerHTML", src, "tried") <=
                                             s_num(js, "innerHTML", src, "probes") * s_num(js, "innerHTML", src, "writes"),
                 "sr5's search ran an escape the measured delivery cannot carry");
        const Probe rows[] = {
            { "sr5-source-encodes", se_tt, "srRow('sr5'", SESS_EXPLORE, se_why },
        };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_srcfragment);
