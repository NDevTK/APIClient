#include "test_forced_rows.h"

/* The gapsite document is a member of the release build only: its page crosses DFAIL constructs. */
#if !APICLIENT_DEV
/* The row of the document's `_instanceGaps` that states a construct of gapSite's file (tf_gap_site_file) and ends
   in `tail` (the row's bytes from its `"message"` key through its closing brace), or NULL: the tail is followed
   by the next row or by the list's close. No message here holds a brace. */
static const char *tf_gap_row(const char *js, const char *tail) {
    const char *g = strstr(js, "\"_instanceGaps\":["), *row;
    char open[512];

    if (!g) return NULL;
    snprintf(open, sizeof open, "{\"siteFile\":\"%s\",\"siteLine\":", tf_gap_site_file);
    for (row = strstr(g, open); row; row = strstr(row + 1, open)) {
        const char *m = strstr(row, tail), *after = m ? m + strlen(tail) : NULL, *next = strstr(row + 1, open);

        if (m && (next == NULL || m < next) && (*after == ']' || strncmp(after, ",{\"siteFile\":", 13) == 0))
            return row;
    }
    return NULL;
}

/* The rows of the `gapsite` document (fixture/gapsite.h): the page went on past five DFAIL constructs, and the
   result document lists each by file and message with its count, in the order they were first reached. */
static void probes_gapsite(const char *js, Probe *tab, int *n) {
    const char *first = tf_gap_row(js, "\"message\":\"" TF_GAP_FIRST "\",\"composed\":false,\"reached\":2}");
    const char *second = tf_gap_row(js, "\"message\":\"" TF_GAP_SECOND "\",\"composed\":false,\"reached\":1}");
    const char *c_why = NULL, *g_why = NULL, *l_why = NULL, *o_why = NULL, *f_why = NULL, *t_why = NULL;
    const char *d_why = NULL, *u_why = NULL;
    int u_tt = 1;
    int c_tt = 1, g_tt = 1, l_tt = 1, o_tt = 1, f_tt = 1, t_tt = 1, d_tt = 1;

    fold_row(&c_tt, &c_why, !!strstr(js, "\"/api/gap-continued\""),
             "NOT REACHED: there is no /api/gap-continued record, so the page did not go on past its gap sites");
    fold_row(&g_tt, &g_why, !!strstr(js, "\"_instanceGaps\":["),
             "the result document carries no `_instanceGaps` array: a release run that crossed DFAIL constructs "
             "states none of them");
    fold_row(&l_tt, &l_why, first != NULL,
             "`_instanceGaps` has no row for gapSite(0) with this file, its literal and a count of 2");
    fold_row(&o_tt, &o_why, first != NULL && second != NULL && first < second,
             "gapSite(0)'s row does not stand before gapSite(1)'s: the list is not in first-reach order");
    fold_row(&f_tt, &f_why,
             !!tf_gap_row(js, "\"message\":\"" TF_GAP_FORMAT "\",\"composed\":false,\"reached\":1}"),
             "the DFAILF construct is not listed by its format string");
    fold_row(&t_tt, &t_why,
             !!tf_gap_row(js, "\"message\":\"" TF_GAP_COMPOSED "\",\"composed\":true,\"reached\":1}"),
             "the construct handed a composed text is not listed by that text and marked composed");
    fold_row(&d_tt, &d_why,
             !!tf_gap_row(js, "\"message\":\"" TF_GAP_DETAIL "\",\"composed\":false,\"reached\":3,\"details\":["
                              "{\"detail\":\"gap\",\"reached\":2},{\"detail\":\"object-fit\",\"reached\":1}],"
                              "\"detailsUnkept\":0}"),
             "the DFAILF_DETAIL construct is not listed once by its format with its three crossings tallied as "
             "`gap` twice and `object-fit` once, in first-reach order");
    fold_row(&u_tt, &u_why, !!strstr(js, "\"details\":[{\"detail\":\"dominant-baseline\",") && !strstr(js, "\"detail\":\"column-fill\""),
             "a declaration of a property nothing applies is not listed, or one that asks for its initial value is");
    const Probe rows[] = {
        { "gap-continued", c_tt, "gapArm", SESS_EXPLORE, c_why },
        { "gap-field", g_tt, "gapArm", SESS_EXPLORE, g_why },
        { "gap-listed-with-count", l_tt, "gapArm", SESS_EXPLORE, l_why, .gate = "gap-field" },
        { "gap-first-reach-order", o_tt, "gapArm", SESS_EXPLORE, o_why, .gate = "gap-listed-with-count" },
        { "gap-format-identity", f_tt, "gapArm", SESS_EXPLORE, f_why, .gate = "gap-field" },
        { "gap-composed-text", t_tt, "gapArm", SESS_EXPLORE, t_why, .gate = "gap-field" },
        { "gap-unapplied-property", u_tt, "gapArm", SESS_EXPLORE, u_why, .gate = "gap-field" },
        { "gap-detail-tally", d_tt, "gapArm", SESS_EXPLORE, d_why, .gate = "gap-field" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gapsite);
#endif
