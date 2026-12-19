#include "test_forced_rows.h"

/* The rows of the `mediasrc` document (fixture/mediasrc.h): `loadstart` is queued before attribute mode asks
   anything, the failed arms (the empty string, a urlRecord that is failure, an unusable resource) each run the
   dedicated media source failure steps, and a URL that parses and loads reaches `loadedmetadata`. */
static void probes_mediasrc(const char *js, Probe *tab, int *n) {
    const char *ls_why = NULL, *er_why = NULL, *md_why = NULL;
    int ls_tt = 1, er_tt = 1, md_tt = 1;

    fold_row(&ls_tt, &ls_why, emitted_record_has(js, "/api/ms-loadstart", "\"driven\":false"),
             "NOT REACHED: no `loadstart` listener ran — §4.8.11.5 step 13 queues it in every mode, before "
             "attribute mode asks anything of `src`");
    fold_row(&er_tt, &er_why, param_value_is(js, "/api/ms-error", "code", "4"),
             "no `error` listener read MEDIA_ERR_SRC_NOT_SUPPORTED: the arm where `location.hash.slice(1)` is "
             "the empty string did not reach attribute mode's failed with attribute step");
    fold_row(&md_tt, &md_why, emitted_record_has(js, "/api/ms-meta", "\"driven\":false"),
             "NOT REACHED: no `loadedmetadata` listener ran — the arm where the fragment is a URL that parses "
             "against the document base URL never reached the media data processing steps");
    const Probe rows[] = {
        { "ms-loadstart", ls_tt, "/api/ms-loadstart", SESS_EXPLORE, ls_why },
        { "ms-error", er_tt, "/api/ms-error", SESS_EXPLORE, er_why },
        { "ms-meta", md_tt, "/api/ms-meta", SESS_EXPLORE, md_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mediasrc);
