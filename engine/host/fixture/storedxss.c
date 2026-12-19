#include "test_forced_rows.h"
#include "solver/engine.h"
#include "core/frame/location_source.h"

/* As s_rooted_source, for a record whose source reads stored value `root` alone: one naming no attacker source
   (the address's components, window.name, a message, the referrer), whose own record carries the delivery. A
   page that reads one stored key out of a value an attacker source wrote has a record of each, in whatever order
   the searches fired. */
static int s_stored_source(const char *js, const char *sink, const char *root, char *out, size_t cap) {
    static const char *const attacker[] = { "{location.", "{window.name}", "{message.", "{document.referrer}" };
    const char *e = NULL, *q, *key;

    while (s_entry(js, e, sink, "", 0, &key)) {
        const char *b = key + strlen("\"sink\":\"\",\"source\":\"") + strlen(sink);
        int ours = 1;

        e = key + 1;
        for (q = b; *q && *q != '"'; q++)
            if (*q == '\\' && q[1]) q++;
        CHECK(*q == '"', "an @S record's source string is not terminated");
        if (!memmem(b, (size_t)(q - b), root, strlen(root))) continue;
        for (size_t a = 0; a < sizeof attacker / sizeof *attacker; a++)
            if (memmem(b, (size_t)(q - b), attacker[a], strlen(attacker[a]))) ours = 0;
        if (!ours) continue;
        CHECK((size_t)(q - b) < cap, "an @S record rooted where the row asks has a source longer than the row's "
                                    "buffer — skipping it would read as NOT REACHED; size the buffer");
        memcpy(out, b, (size_t)(q - b));
        out[q - b] = 0;
        return 1;
    }
    return 0;
}

/* A stored value read with no attacker write behind it: the write is reached, and its record claims no delivery
   and is labelled a precondition. The label is read as text because the @S record has no precondition field. */
static void sx_precondition_rows(const char *js, const char *root, int *reach, const char **reach_why, int *pre,
                                 const char **pre_why) {
    char src[1024] = "";
    int has = s_stored_source(js, "innerHTML", root, src, sizeof src);

    fold_row(reach, reach_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in this stored value, so the read was "
             "not followed to the write");
    fold_row(pre, pre_why, has, "NOT REACHED: there is no record of this stored value to read a precondition from");
    fold_row(pre, pre_why, has && !s_field(js, "innerHTML", src, ",\"delivery\":"),
             "the record claims a delivery, but no attacker act writes this stored value");
    fold_row(pre, pre_why, has && s_field(js, "innerHTML", src, "precondition"),
             "the record is not labelled a precondition");
}

/* The page's own write path from an address component, read back by a later load: a fired PoC rooted in that
   component, stating its delivery, and stating the attacker's open of the same address that makes the second
   load. */
static void sx_write_path_row(const char *js, const char *root, const char *prefix, int *tt, const char **why) {
    static const char open_act[] =
        "{\"kind\":\"open\",\"target\":\"address\",\"type\":\"open\",\"activation\":\"attacker-page\"}";
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", root, src, sizeof src);
    size_t span = 0;
    const char *rec = has ? s_record(js, "innerHTML", src, &span) : NULL;

    fold_row(tt, why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in the address component the page "
             "saved, so the saved value was not followed through storage into the later load's write");
    fold_row(tt, why, has && s_stage(js, "innerHTML", src) == S_FIRED, "the write-path search did not fire a PoC");
    fold_row(tt, why, has && s_field(js, "innerHTML", src, prefix), "the PoC does not state its address delivery");
    fold_row(tt, why, rec && memmem(rec, span, open_act, sizeof open_act - 1) != NULL,
             "the PoC does not state its second act, the attacker opening the address again so a second load "
             "reads the saved value back");
    fold_row(tt, why, rec && !memmem(rec, span, "\"precondition\"", 14),
             "the fired PoC is labelled a precondition, though its chain reaches the address through the open act");
}

/* The rows of the `storedxss` document (fixture/storedxss.h). */
static void probes_storedxss(const char *js, Probe *tab, int *n) {
    const char *lr_why = NULL, *ls_why = NULL, *lp_why = NULL, *cr_why = NULL, *cs_why = NULL, *cp_why = NULL;
    int lr_tt = 1, ls_tt = 1, lp_tt = 1, cr_tt = 1, cs_tt = 1, cp_tt = 1;
    const char *ds_why = NULL, *dw_why = NULL, *dp_why = NULL, *ts_why = NULL, *tw_why = NULL, *tp_why = NULL;
    int ds_tt = 1, dw_tt = 1, dp_tt = 1, ts_tt = 1, tw_tt = 1, tp_tt = 1;

    fold_row(&lr_tt, &lr_why, !!strstr(js, "\"/api/sx-ls-read\""),
             "NOT REACHED: there is no /api/sx-ls-read record, so the arm where localStorage holds sxNote never ran");
    sx_precondition_rows(js, "sxNote", &ls_tt, &ls_why, &lp_tt, &lp_why);
    fold_row(&cr_tt, &cr_why, !!strstr(js, "\"/api/sx-ck-read\""),
             "NOT REACHED: there is no /api/sx-ck-read record, so the arm where the cookie holds sxBanner never ran");
    sx_precondition_rows(js, "sxBanner", &cs_tt, &cs_why, &cp_tt, &cp_why);
    fold_row(&ds_tt, &ds_why, !!strstr(js, "\"/api/sx-draft-saved\""),
             "NOT REACHED: there is no /api/sx-draft-saved record, so the load that saves the fragment never ran");
    fold_row(&dw_tt, &dw_why, !!strstr(js, "\"/api/sx-draft-shown\""),
             "NOT REACHED: there is no /api/sx-draft-shown record, so the load that shows sxDraft never ran");
    sx_write_path_row(js, LOCATION_HASH_SRC, "\"deliveryPrefix\":\"#\"", &dp_tt, &dp_why);
    fold_row(&ts_tt, &ts_why, !!strstr(js, "\"/api/sx-theme-saved\""),
             "NOT REACHED: there is no /api/sx-theme-saved record, so the load that saves `?theme=` never ran");
    fold_row(&tw_tt, &tw_why, !!strstr(js, "\"/api/sx-theme-shown\""),
             "NOT REACHED: there is no /api/sx-theme-shown record, so the load that shows the sxTheme cookie never ran");
    sx_write_path_row(js, LOCATION_SEARCH_SRC, "\"deliveryPrefix\":\"?\"", &tp_tt, &tp_why);
    /* `storedread`: a key the page reads and never wrote stays a precondition, and nothing offers the open. */
    const char *sr_why = NULL, *srp_why = NULL, *sro_why = NULL;
    int sr_tt = 1, srp_tt = 1, sro_tt = 1;
    EngineStepUnitRuns sr_runs;

    engine_step_unit_runs(&sr_runs);
    fold_row(&sr_tt, &sr_why, !!strstr(js, "\"/api/rd-read\""),
             "NOT REACHED: there is no /api/rd-read record, so the arm where localStorage holds rdNote never ran");
    sx_precondition_rows(js, "rdNote", &sr_tt, &sr_why, &srp_tt, &srp_why);
    fold_row(&sro_tt, &sro_why, sr_runs.arms[STEP_UNIT_OPEN_AGAIN] == 0,
             "a flow of a page that writes no user-agent-wide state was opened again — the act's precondition "
             "(engine_note_persistent_write) is a write that survives a load, and without one a second load is "
             "the first");
    /* `storedidb`: the fragment's write path through an IndexedDB store. */
    const char *is_why = NULL, *iw_why = NULL, *ip_why = NULL;
    int is_tt = 1, iw_tt = 1, ip_tt = 1;

    fold_row(&is_tt, &is_why, !!strstr(js, "\"/api/si-memo-saved\""),
             "NOT REACHED: there is no /api/si-memo-saved record, so the load that puts the fragment in IndexedDB "
             "never committed");
    fold_row(&iw_tt, &iw_why, !!strstr(js, "\"/api/si-memo-shown\""),
             "NOT REACHED: there is no /api/si-memo-shown record, so no load read the memo back out of IndexedDB");
    sx_write_path_row(js, LOCATION_HASH_SRC, "\"deliveryPrefix\":\"#\"", &ip_tt, &ip_why);
    const Probe rows[] = {
        { "sx-ls-read", lr_tt, "/api/sx-ls-read", SESS_EXPLORE, lr_why },
        { "sx-ls-sink", ls_tt, "'sxLs'", SESS_EXPLORE, ls_why },
        { "sx-ls-precondition", lp_tt, "'sxNote'", SESS_EXPLORE, lp_why },
        { "sx-ck-read", cr_tt, "/api/sx-ck-read", SESS_EXPLORE, cr_why },
        { "sx-ck-sink", cs_tt, "'sxCk'", SESS_EXPLORE, cs_why },
        { "sx-ck-precondition", cp_tt, "'sxBanner'", SESS_EXPLORE, cp_why },
        { "sx-draft-saved", ds_tt, "/api/sx-draft-saved", SESS_EXPLORE, ds_why },
        { "sx-draft-shown", dw_tt, "/api/sx-draft-shown", SESS_EXPLORE, dw_why },
        { "sx-draft-poc", dp_tt, "'sxDraftView'", SESS_EXPLORE, dp_why },
        { "sx-theme-saved", ts_tt, "/api/sx-theme-saved", SESS_EXPLORE, ts_why },
        { "sx-theme-shown", tw_tt, "/api/sx-theme-shown", SESS_EXPLORE, tw_why },
        { "sx-theme-poc", tp_tt, "'sxThemeView'", SESS_EXPLORE, tp_why },
        { "rd-read", sr_tt, "rdNote", SESS_EXPLORE, sr_why },
        { "rd-precondition", srp_tt, "rdNote", SESS_EXPLORE, srp_why },
        { "rd-no-open", sro_tt, "rdNote", SESS_EXPLORE, sro_why, .reach = "rd-read" },
        { "si-memo-saved", is_tt, "/api/si-memo-saved", SESS_EXPLORE, is_why },
        { "si-memo-shown", iw_tt, "/api/si-memo-shown", SESS_EXPLORE, iw_why },
        { "si-memo-poc", ip_tt, "'siView'", SESS_EXPLORE, ip_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storedxss);
