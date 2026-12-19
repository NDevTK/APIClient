#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `ttsink` document (fixture/ttsink.h). Each negative row is a statement only while the
   positive row it names reads 1: an unreached write fires nothing either. */
static void probes_ttsink(const char *js, Probe *tab, int *n) {
    char safe[1024] = "", raw[1024] = "";
    int has_safe = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, safe, sizeof safe);
    int has_raw = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, raw, sizeof raw);
    const char *ss_why = NULL; int ss_tt = 1;
    fold_row(&ss_tt, &ss_why, has_safe,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.search, so the write through "
             "appPolicy was never reached tainted");
    const char *sn_why = NULL; int sn_tt = 1;
    fold_row(&sn_tt, &sn_why, !(has_safe && s_stage(js, "innerHTML", safe) == S_FIRED),
             "a PoC fired through appPolicy, whose createHTML replaces every `<`: a markup breakout cannot survive it");
    const char *rb_why = NULL; int rb_tt = 1;
    fold_row(&rb_tt, &rb_why, param_value_is(js, "/api/tt-raw-blocked", "e", "TypeError"),
             "NOT REACHED: the raw write did not throw a TypeError, so the required Trusted Types check was not "
             "applied to a plain string");
    fold_row(&rb_tt, &rb_why, !strstr(js, "\"/api/tt-raw-wrote\""),
             "the raw write of a plain string completed under `require-trusted-types-for 'script'` with no default "
             "policy");
    const char *rn_why = NULL; int rn_tt = 1;
    fold_row(&rn_tt, &rn_why, !(has_raw && s_stage(js, "innerHTML", raw) == S_FIRED),
             "a PoC fired through a write Trusted Types refuses, so no breakout could ever be parsed");
    const Probe rows[] = {
        { "tt-policy-sink", ss_tt, "'ttSafe'", SESS_EXPLORE, ss_why },
        { "tt-policy-no-poc", sn_tt, "ttPolicy.createHTML(", SESS_EXPLORE, sn_why, 0, NULL, "tt-policy-sink" },
        { "tt-raw-blocked", rb_tt, "/api/tt-raw-blocked", SESS_EXPLORE, rb_why },
        { "tt-raw-no-poc", rn_tt, "'ttRaw'", SESS_EXPLORE, rn_why, 0, NULL, "tt-raw-blocked" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ttsink);
