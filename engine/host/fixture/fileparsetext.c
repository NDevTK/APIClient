#include "test_forced_rows.h"

/* The rows of the `fileparse-text` document (fixture/fileparsetext.h). Reach and taint only; the two
   statements' sources are told apart by the query parameter each composes (`file=` and `doc=`), which the
   attacker's answer to a request names percent-encoded (`file%3D`, core/fetch/reply_source.h). */
static void probes_fileparse_text(const char *js, Probe *tab, int *n) {
    char open_src[1024] = "", pinned_src[1024] = "";
    int has_open = s_rooted_source(js, "eval", "attacker-server:", open_src, sizeof open_src) &&
                   strstr(open_src, "file%3D") != NULL;
    int has_pinned = s_rooted_source(js, "eval", "doc=", pinned_src, sizeof pinned_src) ||
                     s_rooted_source(js, "eval", "doc%3D", pinned_src, sizeof pinned_src);
    const char *so_why = NULL; int so_tt = 1;
    fold_row(&so_tt, &so_why, !!strstr(js, "\"/api/fpt-parsed-open\""),
             "NOT REACHED: there is no /api/fpt-parsed-open record, so the unrestricted statement never walked a "
             "text body to its second line");
    const char *ua_why = NULL; int ua_tt = 1;
    { char ua_src[1024] = "";
      fold_row(&ua_tt, &ua_why, s_rooted_source(js, "request", "file=", ua_src, sizeof ua_src),
               "no request-class record carries the query's `file=`, so the fetch of the file the query names was "
               "not read as a request whose host the attacker decides"); }
    const char *sq_why = NULL; int sq_tt = 1;
    fold_row(&sq_tt, &sq_why, has_open,
             "NOT REACHED: no eval @S record is rooted in the attacker's answer to the fetch of the query's "
             "`file=`, so the reply to an address whose origin the attacker chooses did not reach new Function as "
             "attacker input");
    const char *rf_why = NULL; int rf_tt = 1;
    fold_row(&rf_tt, &rf_why, !!strstr(js, "\"/api/fpt-refused\""),
             "NOT REACHED: there is no /api/fpt-refused record, so no world's `doc=` resolved to another origin: "
             "the origin check over the query did not fork");
    const char *pr_why = NULL; int pr_tt = 1;
    fold_row(&pr_tt, &pr_why, !!strstr(js, "\"/api/fpt-parsed-pinned\""),
             "NOT REACHED: there is no /api/fpt-parsed-pinned record, so the same-origin statement never walked "
             "a text body to its second line");
    const char *pn_why = NULL; int pn_tt = 1;
    fold_row(&pn_tt, &pn_why, !has_pinned,
             "an eval @S record carries a source rooted in the query's `doc=`, but that fetch only reaches this "
             "document's own origin, whose bytes no attacker writes");
    const Probe rows[] = {
        { "fpt-seed-open", so_tt, "/api/fpt-parsed-", SESS_EXPLORE, so_why },
        { "fpt-url-attacker", ua_tt, "fptParam('file')", SESS_EXPLORE, ua_why },
        { "fpt-sink-query", sq_tt, "function fptParse", SESS_EXPLORE, sq_why },
        { "fpt-refused", rf_tt, "/api/fpt-refused", SESS_EXPLORE, rf_why },
        { "fpt-pinned-reached", pr_tt, "'pinned'", SESS_EXPLORE, pr_why },
        { "fpt-pinned-no-query", pn_tt, "fptParam('doc')", SESS_EXPLORE, pn_why, 0, NULL, "fpt-pinned-reached" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fileparse_text);
