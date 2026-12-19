#include "test_forced_rows.h"

/* The rows of the `pagewrite` document: a published record's member the page itself wrote reads as that value in
   the unit that wrote it, keeps a named assumed arm across a task boundary, and a served member it only reads
   still forks (solver/absent.c's absent_present_hook). */
static void probes_pagewrite(const char *js, Probe *tab, int *n) {
    const char *same_why = NULL, *cross_why = NULL, *served_why = NULL;
    int same_tt = 1, cross_tt = 1, served_tt = 1;

    fold_row(&same_tt, &same_why, emitted_record_graded_has(js, "/api/pw-b3", "derived", "\"door\":\"fetch\""),
             "NOT REACHED: no derived /api/pw-b3, so the script writing and reading `s.b` did not finish");
    fold_row(&same_tt, &same_why, !strstr(js, "\"/api/pw-a3\""),
             "a /api/pw-a3 record exists: `s.b` was read as an assumed unknown in the unit that wrote it, where "
             "run-to-completion leaves no code that could have changed it");
    fold_row(&same_tt, &same_why,
             emitted_record_graded_has(js, "/api/pw-b4", "derived", "\"door\":\"fetch\"") &&
                 !strstr(js, "\"/api/pw-a4\""),
             "two listeners of one `load` dispatch did not read as one unit: /api/pw-a4 exists or no derived "
             "/api/pw-b4 — HTML dispatches an event's listeners inside one task");
    fold_row(&cross_tt, &cross_why,
             emitted_record_graded_has(js, "/api/pw-b1", "derived", "\"door\":\"fetch\"") &&
                 emitted_record_graded_has(js, "/api/pw-b2", "derived", "\"door\":\"fetch\""),
             "NOT REACHED: no derived /api/pw-b1 or /api/pw-b2, so the observed world did not pass a listener's "
             "guard over a member another listener wrote");
    fold_row(&cross_tt, &cross_why,
             emitted_record_graded_has(js, "/api/pw-a1", "forced", "\"door\":\"fetch\"") &&
                 emitted_record_graded_has(js, "/api/pw-a2", "forced", "\"door\":\"fetch\"") &&
                 !!strstr(js, "as the page wrote 1 in an earlier task"),
             "a member written in an earlier task lost its assumed arm, or the arm's source does not name the "
             "write it assumes unobserved code changed");
    fold_row(&served_tt, &served_why, emitted_record_graded_has(js, "/api/pw-flagadmin", "forced", "\"door\":\"fetch\""),
             "the served `__PWFLAGS.admin`, read with no program write, did not fork its truthy arm");
    const Probe rows[] = {
        { "pagewrite-same-unit", same_tt, "__PWFLAGS", SESS_EXPLORE, same_why },
        { "pagewrite-cross-task", cross_tt, "__PWFLAGS", SESS_EXPLORE, cross_why },
        { "pagewrite-served", served_tt, "__PWFLAGS", SESS_EXPLORE, served_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pagewrite);
