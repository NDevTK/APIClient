#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `domunknown` document (fixture/domunknown.h). */
static void probes_domunknown(const char *js, Probe *tab, int *n) {
    /* DOM §7.1 Interface DOMTokenList: a token that is the location's hash is contained or not, and the answer names it;
       a concrete one beside it is decided. */
    int clunk_ran_tt = param_value_only_all(js, "/api/clunknown", "c", "true");
    int clunk_src_tt = param_value_is(js, "/api/clunknown", "h", LOCATION_HASH_SHAPE);
    int clunk_tt     = emitted_record_has(js, "/api/clunknown",
                                          "\"name\":\"v\",\"location\":\"query\",\"valueClass\":\"unknown\"") &&
                       param_value_is(js, "/api/clunknown", "v", "false");
    /* DOM §2.7 flatten more options, and Web IDL §3.2.3 boolean at an argument, a reflected attribute and a step machine's
       argument; the last, a boolean the page determined, does not fork. */
    const char *aelunk_why = NULL;
    int aelunk_tt = 1;

    FORK_ROW(js, &aelunk_tt, &aelunk_why, "/api/aelunk", "v",
             "DOM §2.7's flatten-options step 2 reading `capture` off an UNKNOWN options bag, which is one "
             "registration that must be both a capturing listener and a bubbling one",
             "aelcapturing", "aelbubbling");
    const char *boolarg_why = NULL;
    int boolarg_tt = 1;

    FORK_ROW(js, &boolarg_tt, &boolarg_why, "/api/boolarg", "v",
             "Web IDL §3.2.3 boolean at a TYPE-LIST ARGUMENT position over an unknown — ECMAScript §7.1.2 "
             "ToBoolean answers true for every concolic, so a single world is the collapse",
             "boolon", "booloff");
    const char *boolattr_why = NULL;
    int boolattr_tt = 1;

    FORK_ROW(js, &boolattr_tt, &boolattr_why, "/api/boolattr", "v",
             "Web IDL §3.2.3 boolean at a [Reflect]ed CONTENT ATTRIBUTE's setter over an unknown",
             "attrset", "attrclear");
    const char *boolclone_why = NULL;
    int boolclone_tt = 1;

    FORK_ROW(js, &boolclone_tt, &boolclone_why, "/api/boolclone", "v",
             "Web IDL §3.2.3 boolean at an argument of a STEP MACHINE (cloneNode's `deep`) over an unknown",
             "clonedeep", "cloneshallow");
    const char *boolctl_why = NULL;
    int boolctl_tt = 1;

    fold_row(&boolctl_tt, &boolctl_why, !!strstr(js, "\"/api/boolctl\""),
             "NOT REACHED: there is no /api/boolctl record at all, so the negative control did not run and "
             "says nothing about §3.2.3. That is the SCHEDULE");
    fold_row(&boolctl_tt, &boolctl_why, param_value_is(js, "/api/boolctl", "v", "ctlon"),
             "the statement RAN and /api/boolctl's `v` does not carry `ctlon` — `toggle('bctl', true)` did "
             "not put the class on, so the control asserts nothing about the conversion");
    fold_row(&boolctl_tt, &boolctl_why, !strstr(js, "ctloff"),
             "§3.2.3 forked a CONCRETE boolean: `ctloff` is in the document, so the conversion forks values "
             "the page determined and every positive boolean row above is passing for the wrong reason. "
             "Deliberately asked of the WHOLE document — that world existing anywhere is the finding");
    const Probe rows[] = {
        { "cl-unknown-ran", clunk_ran_tt, "/api/clunknown", SESS_EXPLORE },
        { "cl-unknown-src", clunk_src_tt, "/api/clunknown", SESS_EXPLORE },
        { "cl-unknown", clunk_tt, "/api/clunknown", SESS_EXPLORE },
        { "listener-options", aelunk_tt, "/api/aelunk", SESS_EXPLORE, aelunk_why },
        { "bool-arg", boolarg_tt, "/api/boolarg", SESS_EXPLORE, boolarg_why },
        { "bool-reflect", boolattr_tt, "/api/boolattr", SESS_EXPLORE, boolattr_why },
        { "bool-stepmachine", boolclone_tt, "/api/boolclone", SESS_EXPLORE, boolclone_why },
        { "bool-concrete", boolctl_tt, "/api/boolctl", SESS_EXPLORE, boolctl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_domunknown);
