#include "test_forced_rows.h"

/* The rows of the `srcdoc` document. */
static void probes_srcdoc(const char *js, Probe *tab, int *n) {
    /* §4.8.5's SRCDOC DOCUMENTS — the class §2.4.3 step 1 is about, and the class this fixture could not build
       until the markup above existed. The rows are ordered so that an earlier one surviving localises a later
       one's absence; see that markup for what each separates. */
    const char *sdrun_why = NULL;
 int sdrun_tt = 1;
    fold_row(&sdrun_tt, &sdrun_why, !!strstr(js, "\"https://x.test/api/sdrun\""),
             "NOT REACHED: there is no /api/sdrun record at all, and that address is ABSOLUTE — it depends on "
             "no base resolution, so its absence is not §2.4.3 answering wrongly. Either the `<iframe srcdoc>` "
             "built no Document or that Document's own script never ran, and every srcdoc row below this one "
             "is unscored rather than failing");
    fold_row(&sdrun_tt, &sdrun_why, param_value_is(js, "https://x.test/api/sdrun", "v", "ran"),
             "the srcdoc Document's script ran and /api/sdrun's `v` is not `ran`, which is a literal in the "
             "document — so the request was composed from something other than the constant beside it");
    /* §2.4.3's FALLBACK BASE URL, asked of the one class whose step 1 is an assert. The resolution is Fetch
       §5.4 step 5's parse of `sdbase` against the API base URL, read in the frame through `Request.url` — the
       endpoint surface reports a fetch's address as the page wrote it, so it cannot carry this. */
    const char *sdbase_why = NULL;
 int sdbase_tt = 1;
    fold_row(&sdbase_tt, &sdbase_why, !!strstr(js, "\"https://x.test/api/sdbase\""),
             "there is no /api/sdbase record: the ONLY relative reference in the srcdoc Document resolved to "
             "nothing, so §4.2.3's freeze of `/api/` against §2.4.3's fallback base URL did not produce a "
             "usable base. `about:srcdoc` has an opaque path and can be no base, so this is what a NULL about "
             "base URL looks like from the page — read /api/sdrun first: if that row stands, the Document was "
             "built and ran, and the about base URL is the thing that was missing when its tree was walked");
    fold_row(&sdbase_tt, &sdbase_why, param_value_is(js, "https://x.test/api/sdbase", "v", "rel"),
             "/api/sdbase's `v` is not `rel`: `new Request('sdbase').url` inside the srcdoc frame is not "
             "https://x.test/api/sdbase, so the frame's base URL is not `/api/` frozen against its about base "
             "URL (the parent's https://x.test/p)");
    /* §4.8.5's CLASS IS NOT ITS ADDRESS — a Document built INSIDE the frame by an algorithm that is not a
       navigation takes its source's URL and gets no about base URL, so it is addressed `about:srcdoc` with a
       legitimately null one. A step 1 keyed on the address asserted on it, which is a page-reachable abort. */
    const char *sdclone_why = NULL;
 int sdclone_tt = 1;
    fold_row(&sdclone_tt, &sdclone_why, !!strstr(js, "\"https://x.test/api/sdclone\""),
             "there is no /api/sdclone record: `document.cloneNode(true)` inside the srcdoc frame did not "
             "reach its fetch. If /api/sdrun stands, the frame ran and this statement is where it stopped — "
             "which is the shape a §2.4.3 step 1 keyed on the ADDRESS rather than on §4.8.5's class produces, "
             "since the copy is addressed `about:srcdoc` and no clone is a navigation");
    fold_row(&sdclone_tt, &sdclone_why, param_value_is(js, "https://x.test/api/sdclone", "v", "cloned"),
             "the clone ran and /api/sdclone's `v` is not `cloned` — the copy is the same object as the "
             "Document it was made from, which no reading of DOM §4.4's clone produces");
    const char *sdparse_why = NULL;
 int sdparse_tt = 1;
    fold_row(&sdparse_tt, &sdparse_why, !!strstr(js, "\"https://x.test/api/sdparse\""),
             "there is no /api/sdparse record: `new DOMParser().parseFromString(...)` inside the srcdoc frame "
             "did not reach its fetch. Read /api/sdclone first — it is the SAME creation reached by the other "
             "of its two callers, so the pair says whether this is the creation or the member");
    fold_row(&sdparse_tt, &sdparse_why, param_value_is(js, "https://x.test/api/sdparse", "v", "built"),
             "the parse ran and /api/sdparse's `v` is not `built` — the parsed Document does not contain the "
             "element its own markup names");
    /* AND THE OTHER DIRECTION: `<iframe src=\"about:srcdoc\">` takes §4.8.5's `Otherwise` arm, so it is NOT of
       the class, while §7.4.2.2 gives it an about base URL regardless. §2.4.3 must therefore reach step 3 and
       answer its OWN address. `initial` is ACCEPTED by both rows: the navigation not having landed is a fact
       about the schedule, and the claim here is only that the creator's base URL is never the answer. */
    const char *sdsync_why = NULL;
 int sdsync_tt = 1;
    fold_row(&sdsync_tt, &sdsync_why, !!strstr(js, "\"/api/sdsync\""),
             "there is no /api/sdsync record: the parent never read through the `about:srcdoc` frame at all, "
             "so both rows of this pair are unscored rather than failing");
    fold_row(&sdsync_tt, &sdsync_why,
             param_value_is(js, "/api/sdsync", "v", "ownaddr") ||
             param_value_is(js, "/api/sdsync", "v", "initial"),
             "the parent read through the `about:srcdoc` frame and got neither `ownaddr` nor `initial`. "
             "`inherited` is the retired answer — §2.4.3 returning the CREATOR's base URL for a Document that "
             "is not an iframe srcdoc document, which is what an address-shaped step 1 answers and what "
             "§4.8.5's `Otherwise` arm forbids; `otheraddr` is a third address no reading predicts");
    const char *sdother_why = NULL;
 int sdother_tt = 1;
    fold_row(&sdother_tt, &sdother_why, !!strstr(js, "\"/api/sdotherwise\""),
             "there is no /api/sdotherwise record: the timer that re-reads the `about:srcdoc` frame never "
             "fired. That is the SCHEDULE and not §2.4.3");
    fold_row(&sdother_tt, &sdother_why,
             param_value_is(js, "/api/sdotherwise", "v", "ownaddr") ||
             param_value_is(js, "/api/sdotherwise", "v", "initial"),
             "the timer re-read the `about:srcdoc` frame and got neither `ownaddr` nor `initial` — see "
             "/api/sdsync's row for what the two remaining tokens mean");
    /* A FLOW'S FIRST CREATION BESIDE THE BASELINE'S: the baseline names its parse-created frames under a history
       no flow's can begin with (solver/world.c's world_mint_doc), so the boot flow's script-created frame is a
       document of its own and not one of theirs under a shared name. */
    const char *sdmint_why = NULL;
 int sdmint_tt = 1;
    fold_row(&sdmint_tt, &sdmint_why, !!strstr(js, "\"/api/sdmint\""),
             "there is no /api/sdmint record: the parent's script never reached the fetch after creating its own "
             "frame. Read /api/sdsync, the next statement's row, to tell the creation from the schedule");
    fold_row(&sdmint_tt, &sdmint_why, param_value_is(js, "/api/sdmint", "v", "own"),
             "/api/sdmint's `v` is not `own`: the frame the boot flow created answered with the Window of a frame "
             "the baseline created, or its document is not its initial about:blank — one name, two creations");
    /* HTML §8.1.6.4: a rejection's and a handling's global is the running script's settings object's, whatever
       realm the builtin that rejected or handled belongs to. */
    const char *sdrej_why = NULL;
    int sdrej_tt = 1;
    fold_row(&sdrej_tt, &sdrej_why, param_undriven_count(js, "https://x.test/api/sdrej", "v", "child") > 0,
             "there is no undriven /api/sdrej?v=child record: the frame's own rejection was not notified at the "
             "frame's global. Read /api/sdrun first: if the frame ran, its list is not the one its realm names");
    fold_row(&sdrej_tt, &sdrej_why, param_undriven_count(js, "https://x.test/api/sdrej", "v", "rh3") > 0,
             "there is no undriven /api/sdrej?v=rh3 record: a promise the frame notified and its own script later "
             "handled fired no `rejectionhandled` at the frame. Read `child` first: if that is absent, nothing "
             "reached the frame's outstanding weak set");
    fold_row(&sdrej_tt, &sdrej_why, param_undriven_count(js, "https://x.test/api/sdrej", "v", "rh2") == 0,
             "an undriven /api/sdrej?v=rh2 record: the parent's script handled the frame's notified promise through "
             "the frame's own `catch` and the frame's weak set was asked. §8.1.6.4 asks the running script's "
             "global, the parent's, so the tracker took the realm of the builtin rather than the active script's");
    /* An orphan drive of the parent's listener reaches its fetch with no event behind it, so only an undriven
       parent record is a notification. */
    fold_row(&sdrej_tt, &sdrej_why, param_undriven_count(js, "/api/sdrej", "v", NULL) == 0,
             "the parent was notified of the frame's rejection (an undriven /api/sdrej?v=parent): the list was "
             "chosen by the realm of the builtin that rejected rather than by the running script's");
    const Probe rows[] = {
        /* §4.8.5's srcdoc documents. `srcdoc-fallback-base` is KEYED ON THE FETCH'S OWN ARGUMENT and not on
           the address it produces, because the address is what the ENGINE composes out of the frame's
           `<base href>` and this literal — the key names a statement the document makes, exactly as
           `realm-reclaim` above does. */
        { "srcdoc-script-ran", sdrun_tt, "/api/sdrun", SESS_EXPLORE, sdrun_why },
        { "srcdoc-fallback-base", sdbase_tt, "/api/sdbase", SESS_EXPLORE, sdbase_why },
        { "srcdoc-clone-not-class", sdclone_tt, "/api/sdclone", SESS_EXPLORE, sdclone_why },
        { "srcdoc-domparser-not-class", sdparse_tt, "/api/sdparse", SESS_EXPLORE, sdparse_why },
        { "srcdoc-otherwise-sync", sdsync_tt, "/api/sdsync", SESS_EXPLORE, sdsync_why },
        { "srcdoc-otherwise-timer", sdother_tt, "/api/sdotherwise", SESS_EXPLORE, sdother_why },
        { "srcdoc-script-child-own", sdmint_tt, "/api/sdmint", SESS_EXPLORE, sdmint_why },
        { "rejection-global-is-running-script", sdrej_tt, "https://x.test/api/sdrej", SESS_EXPLORE, sdrej_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_srcdoc);
