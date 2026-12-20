#include "test_forced_rows.h"

/* The rows of the `hdrclass` document (fixture/hdrclass.h): what a host is shown for each header value. */
static void probes_hdrclass(const char *js, Probe *tab, int *n) {
    const char *fi_why = NULL; int fi_tt = 1;
    fold_row(&fi_tt, &fi_why, !!strstr(js, "\"/api/hc-ex\"") && !!strstr(js, "\"/api/hc-unk\""),
             "NOT REACHED: there is no /api/hc-ex or no /api/hc-unk record, so the init-record requests never ran");
    fold_row(&fi_tt, &fi_why, tf_seen_content("https://x.test/api/hc-own ", "[\"X-Own\",\"literal\",\"concrete\"]"),
             "the control's header, a literal of the page's text, was not shown as its bytes with the class "
             "`concrete`");
    fold_row(&fi_tt, &fi_why, tf_seen_content("https://x.test/api/hc-ex ", "[\"X-Lang\",\"en-US\",\"example\"]"),
             "a header value that is an unknown with an example was not shown as the example's bytes with the "
             "class `example`: Fetch §5.1's fill wrote the display shape and stated no class");
    fold_row(&fi_tt, &fi_why, tf_seen_content("https://x.test/api/hc-hash ", "[\"X-Frag\",\"\",\"example\"]"),
             "a header value that is the document's fragment was not shown as the empty fragment this document "
             "has, with the class `example`");
    fold_row(&fi_tt, &fi_why,
             tf_seen_content("https://x.test/api/hc-unk ", "[\"X-Lang\",\"{navigator.language}\",\"unknown\"]"),
             "a header value whose unknown has no example on its path was not shown as the display shape with "
             "the class `unknown`: a value with no bytes was stated as bytes a host may send");
    const char *me_why = NULL; int me_tt = 1;
    fold_row(&me_tt, &me_why, !!strstr(js, "/api/hc-members\""),
             "NOT REACHED: there is no /api/hc-members record, so the Request with a written Headers never ran");
    /* The control: bytes appended to the Request's Headers object reach the request at all. */
    fold_row(&me_tt, &me_why, tf_seen_content("https://x.test/api/hc-members ", "[\"X-Own\",\"bytes\",\"concrete\"]"),
             "a header appended to a Request's Headers object after construction was not shown on the request "
             "fetch() made from that Request: Fetch §5.4 step 12's copy of the input request's header list, "
             "which is the list its Headers object writes (step 31), did not reach the fetch");
    fold_row(&me_tt, &me_why, tf_seen_content("https://x.test/api/hc-members ", "[\"X-Lang\",\"en-US\",\"example\"]"),
             "Fetch §5.1's set over an unknown with an example did not carry the example's bytes and the class "
             "`example` to the request whose Headers object it wrote");
    /* A Headers object given as an init is read back through its iterator (Fetch §5.1's fill over a sequence). */
    const char *rd_why = NULL; int rd_tt = 1;
    fold_row(&rd_tt, &rd_why, !!strstr(js, "\"/api/hc-read\""),
             "NOT REACHED: there is no /api/hc-read record, so the Headers object's request never ran");
    fold_row(&rd_tt, &rd_why, tf_seen_content("https://x.test/api/hc-read ", "[\"x-lang\",\"en-US\",\"example\"]"),
             "a Headers object's iterator handed the page the display shape of an unknown value as a string, so "
             "the request filled from it states the shape as bytes with the class `concrete`: the read members "
             "of Fetch §5.1 (get, the iterator, getSetCookie) owe the page the unknown itself");
    /* A read answers the unknown: a comparison of it forks, and a combined read is derived from its parts. */
    const char *gt_why = NULL; int gt_tt = 1;
    fold_row(&gt_tt, &gt_why, !!strstr(js, "\"/api/hc-get-other\"") && !!strstr(js, "\"/api/hc-get-join\""),
             "NOT REACHED: there is no /api/hc-get-other or no /api/hc-get-join record, so the script that reads "
             "a Headers object back never ran");
    fold_row(&gt_tt, &gt_why, !!strstr(js, "\"/api/hc-get-fr\""),
             "there is no /api/hc-get-fr record: Fetch §5.1's get() of a value written from an unknown answered "
             "bytes, so comparing it with a literal the unknown's domain admits pruned the arm instead of "
             "forking");
    fold_row(&gt_tt, &gt_why,
             tf_seen_content("https://x.test/api/hc-get-join ", "[\"X-Join\",\"en-US, q\",\"example\"]"),
             "Fetch §2.2.2's get over an unknown and bytes of one name did not answer a value derived from "
             "both, whose example is the two joined by `, `: the request written from it does not state "
             "`en-US, q` with the class `example`");
    /* Fetch §2.2.2 append takes the first header's spelling; set replaces the first header's value in place. */
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why, !!strstr(js, "/api/hc-spell\""),
             "NOT REACHED: there is no /api/hc-spell record, so the Request whose Headers spell names never ran");
    fold_row(&sp_tt, &sp_why,
             tf_seen_content("https://x.test/api/hc-spell ",
                             "[[\"X-Sp\",\"a\",\"concrete\"],[\"X-Sp\",\"b\",\"concrete\"],"
                             "[\"X-Pos\",\"2\",\"concrete\"],[\"X-Tail\",\"t\",\"concrete\"]]"),
             "the request's header list is not X-Sp: a, X-Sp: b, X-Pos: 2, X-Tail: t in that order: Fetch §2.2.2 "
             "append did not adopt the first header's spelling, or set did not replace the first header's value "
             "in its place");
    const char *xh_why = NULL; int xh_tt = 1;
    fold_row(&xh_tt, &xh_why, !!strstr(js, "/api/hc-xhr\"") && !!strstr(js, "/api/hc-xhr-unk\""),
             "NOT REACHED: there is no /api/hc-xhr or no /api/hc-xhr-unk record, so an XMLHttpRequest was never "
             "sent");
    fold_row(&xh_tt, &xh_why, tf_seen_content("/api/hc-xhr\"", "[\"X-Lang\",\"en-US\",\"example\"]"),
             "XHR §3.5.2's setRequestHeader over an unknown with an example did not state the example's bytes "
             "and the class `example` on the xhr.send record");
    fold_row(&xh_tt, &xh_why, tf_seen_content("/api/hc-xhr\"", "[\"X-Both\",\"a, en-US\",\"example\"]"),
             "Fetch §5.1's combine of bytes with an unknown that has an example did not state the combined "
             "example `a, en-US` with the class `example`");
    fold_row(&xh_tt, &xh_why,
             tf_seen_content("/api/hc-xhr-unk\"", "[\"X-Both\",\"a, {navigator.language}\",\"unknown\"]"),
             "Fetch §5.1's combine of bytes with an unknown that has no example did not state the class "
             "`unknown`: a value half of which has no bytes was shown as bytes");
    const Probe rows[] = {
        { "hdrclass-fill", fi_tt, "/api/hc-unk", SESS_EXPLORE, fi_why },
        { "hdrclass-members", me_tt, "/api/hc-members", SESS_EXPLORE, me_why },
        { "hdrclass-read", rd_tt, "/api/hc-read", SESS_EXPLORE, rd_why },
        { "hdrclass-get", gt_tt, "/api/hc-get-other", SESS_EXPLORE, gt_why },
        { "hdrclass-spell", sp_tt, "/api/hc-spell", SESS_EXPLORE, sp_why },
        { "hdrclass-xhr", xh_tt, "/api/hc-xhr", SESS_EXPLORE, xh_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hdrclass);
