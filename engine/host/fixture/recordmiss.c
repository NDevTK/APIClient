#include "test_forced_rows.h"

/* The rows of the `recordmiss` document (fixture/recordmiss.h): a member a published record lacks is unknown
   with its absence as the example, so a built-in's protocol read of it takes the observed arm in the observed
   world; a field the served record lacks still forks; a member the page deleted reads as deleted in its unit. */
static void probes_recordmiss(const char *js, Probe *tab, int *n) {
    const char *j_why = NULL; int j_tt = 1;
    fold_row(&j_tt, &j_why, emitted_record_graded_has(js, "/api/rm-json", "derived", "\"door\":\"fetch\"") &&
                            emitted_record_graded_has(js, "/api/rm-parse", "derived", "\"door\":\"fetch\""),
             "NOT REACHED: no derived /api/rm-json or /api/rm-parse, so the observed world did not finish the script");
    fold_row(&j_tt, &j_why, !emitted_record_graded_has(js, "/api/rm-json", "derived", "toJSON") &&
                            !emitted_record_graded_has(js, "/api/rm-parse", "derived", "toJSON"),
             "the observed world's records derive from a call of `toJSON`: step 2.b answered IsCallable over the "
             "absent member's unknown, whose example is undefined, as true");
    fold_row(&j_tt, &j_why, emitted_record_graded_has(js, "/api/rm-json", "forced", "IsCallable"),
             "no forced /api/rm-json stands on step 2.b's callable arm: the absent `toJSON` of a published record "
             "is unknown, and a world where the server wrote one was not explored");
    fold_row(&j_tt, &j_why, !emitted_record_graded_has(js, "/api/rm-nostr", "derived", "\"door\":\"fetch\""),
             "a derived /api/rm-nostr: JSON.stringify of a concrete record answered other than a String in a world "
             "that did not call `toJSON`");
    const char *c_why = NULL; int c_tt = 1;
    fold_row(&c_tt, &c_why, emitted_record_graded_has(js, "/api/rm-cfg-admin", "forced", "\"door\":\"fetch\"") &&
                            emitted_record_graded_has(js, "/api/rm-cfg-user", "derived", "\"door\":\"fetch\""),
             "a field the served `__RMCONFIG__` lacks did not fork: its truthy arm is the logged-in visitor's");
    const char *d_why = NULL; int d_tt = 1;
    fold_row(&d_tt, &d_why, emitted_record_graded_has(js, "/api/rm-del-same-f", "derived", "\"door\":\"fetch\"") &&
                            !strstr(js, "\"/api/rm-del-same-t\""),
             "a member the page deleted was read as an assumed unknown in the unit that deleted it, where "
             "run-to-completion leaves no code that could have written it back");
    fold_row(&d_tt, &d_why, emitted_record_graded_has(js, "/api/rm-del-later-t", "forced", "\"door\":\"fetch\"") &&
                            !!strstr(js, "as the page deleted it in an earlier task"),
             "a member deleted in an earlier task lost its assumed arm, or the arm's source does not name the "
             "delete it assumes unobserved code undid");
    const Probe rows[] = {
        { "recordmiss-tojson", j_tt, "/api/rm-json", SESS_EXPLORE, j_why },
        { "recordmiss-config", c_tt, "/api/rm-cfg-admin", SESS_EXPLORE, c_why },
        { "recordmiss-deleted", d_tt, "/api/rm-del-same-f", SESS_EXPLORE, d_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_recordmiss);
