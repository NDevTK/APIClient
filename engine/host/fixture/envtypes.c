#include "test_forced_rows.h"

static long tf_fork_rows(const char *js, const char *a, const char *b) { return tf_fork_walk(js, a, b, 0); }

/* The rows of the `envtypes` document (fixture/envtypes.h). The equality and typeof tests name a type the
   environment value's declaration excludes, so each has one arm; the ordering and the search keep both. */
static void probes_envtypes(const char *js, Probe *tab, int *n) {
    const char *eq_why = NULL; int eq_tt = 1;
    const char *open_why = NULL; int open_tt = 1;

    fold_row(&eq_tt, &eq_why, emitted_record_has(js, "/api/envtype", "etUaString"),
             "NOT REACHED: /api/envtype has no record carrying the user agent test's String arm");
    fold_row(&eq_tt, &eq_why, !emitted_record_has(js, "/api/envtype", "etUaAbsent"),
             "`navigator.userAgent == undefined` ran its holding arm: Navigator's userAgent is a DOMString, so "
             "Web IDL §3.2.10 DOMString leaves that equality one answer");
    fold_row(&eq_tt, &eq_why, !emitted_record_has(js, "/api/envtype", "etSwNull"),
             "`screen.width == null` ran its holding arm: Screen's width is a long, a Number in every world");
    fold_row(&eq_tt, &eq_why, !emitted_record_has(js, "/api/envtype", "etLangAbsent"),
             "`typeof navigator.language === \"undefined\"` ran its holding arm: the member is a DOMString, so "
             "ECMAScript §13.5.3.1's row is \"string\"");
    fold_row(&eq_tt, &eq_why, !emitted_record_has(js, "/api/envtype", "etMaxAbsent"),
             "`Math.max(…) == undefined` ran its holding arm: ECMAScript §21.3.2.25 Math.max ( ...args ) returns a "
             "Number");
    fold_row(&eq_tt, &eq_why,
             tf_fork_rows(js, "u9:undefined", NULL) == 0 &&
                 tf_fork_rows(js, "z4:null", NULL) == tf_fork_rows(js, "etInjected", "z4:null"),
             "the fork census holds a row comparing an environment value against undefined or null, so one of the "
             "four tests forked and its second arm reached no fetch");
    fold_row(&eq_tt, &eq_why, tf_fork_rows(js, "typeof", NULL) == 0,
             "the fork census holds a typeof row: `typeof navigator.language` was minted as an unknown");
    fold_row(&open_tt, &open_why,
             emitted_record_graded_has(js, "/api/envtypewide", "derived", "etWide") &&
                 emitted_record_graded_has(js, "/api/envtypewide", "forced", "etNarrow"),
             "/api/envtypewide does not stand at both arms of `screen.width > 1000`: a Number admits both");
    fold_row(&open_tt, &open_why,
             emitted_record_graded_has(js, "/api/envtypemob", "derived", "etDesktop") &&
                 emitted_record_graded_has(js, "/api/envtypemob", "forced", "etMobile"),
             "/api/envtypemob does not stand at both arms of the user agent search: a String admits both");
    const char *gone_why = NULL; int gone_tt = 1;

    fold_row(&gone_tt, &gone_why, emitted_record_has(js, "/api/envtypegone", "etGoneAbsent"),
             "NOT REACHED: /api/envtypegone has no record of the arm where ApplicationCache is absent");
    fold_row(&gone_tt, &gone_why,
             !emitted_record_has(js, "/api/envtypegone", "etGonePresent") &&
                 tf_fork_rows(js, "ApplicationCache", NULL) == 0,
             "`window.ApplicationCache == null` forked: HTML5 (W3C Recommendation, 28 October 2014) defined the "
             "interface and no live standard does, so the name is absent in every browser");
    fold_row(&gone_tt, &gone_why,
             emitted_record_has(js, "/api/envtypeapp", "etAppAbsent") &&
                 emitted_record_has(js, "/api/envtypeapp", "etAppPresent"),
             "`window.etInjected == null` did not run both arms: a name no standard defined is application state");
    const char *re_why = NULL; int re_tt = 1;

    fold_row(&re_tt, &re_why, emitted_record_has(js, "/api/envtypere", "etReNotIe"),
             "NOT REACHED: /api/envtypere has no record of the first expression failing on the user agent");
    fold_row(&re_tt, &re_why, emitted_record_has_both(js, "/api/envtypere", "etReNotIe", "etReMoz"),
             "no record holds the first expression failing and the second holding, the answers ECMAScript "
             "§22.2.6.16 RegExp.prototype.test ( S ) gives over the example: the second test was answered by "
             "the first one's arm, so the two expressions share one predicate identity");
    fold_row(&re_tt, &re_why, emitted_record_graded_has(js, "/api/envtypere", "derived", "etReMoz"),
             "the record of both tests' example answers is not derived: the flow on the example's arms was "
             "marked forced, so the page's own run has no member");
    const char *once_why = NULL; int once_tt = 1;

    fold_row(&once_tt, &once_why, emitted_record_graded_has(js, "/api/envtypeonce", "derived", "etOnceNn"),
             "NOT REACHED: /api/envtypeonce has no derived record of the literal failing on the user agent at "
             "both calls");
    fold_row(&once_tt, &once_why, emitted_record_graded_has(js, "/api/envtypeonce", "forced", "etOnceIi"),
             "/api/envtypeonce has no forced record of the literal holding at both calls, the arm the first test "
             "of that expression forks");
    fold_row(&once_tt, &once_why,
             !emitted_record_has(js, "/api/envtypeonce", "etOnceNi") &&
                 !emitted_record_has(js, "/api/envtypeonce", "etOnceIn"),
             "a record holds one literal failing at one call and holding at the other over one user agent: "
             "ECMAScript §13.2.7.3 Runtime Semantics: Evaluation made an object of the literal at each call, the "
             "objects were named apart, and the later test forked into a world no user agent produces");
    const char *g_why = NULL; int g_tt = 1;

    fold_row(&g_tt, &g_why, emitted_record_has(js, "/api/envtypeg", "etGY"),
             "NOT REACHED: /api/envtypeg has no record of the global expression matching the user agent");
    fold_row(&g_tt, &g_why, emitted_record_graded_has(js, "/api/envtypeg", "derived", "etGYn"),
             "no derived record holds the global expression matching and then failing, the answers ECMAScript "
             "§22.2.7.2 RegExpBuiltinExec ( regexp, string ) gives over the example from lastIndex 0 and from "
             "the first match's end: the second call was answered by the first one's arm, so two values of "
             "lastIndex share one name");
    const Probe rows[] = {
        { "env-type-equality-decided", eq_tt, "/api/envtype?", SESS_EXPLORE, eq_why },
        { "env-type-open-arms-fork", open_tt, "/api/envtypewide", SESS_EXPLORE, open_why },
        { "env-removed-global-decided", gone_tt, "/api/envtypegone", SESS_EXPLORE, gone_why },
        { "env-regexp-tests-apart", re_tt, "/api/envtypere", SESS_EXPLORE, re_why },
        { "env-regexp-literal-decides-once", once_tt, "/api/envtypeonce", SESS_EXPLORE, once_why },
        { "env-regexp-global-calls-apart", g_tt, "/api/envtypeg", SESS_EXPLORE, g_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envtypes);
