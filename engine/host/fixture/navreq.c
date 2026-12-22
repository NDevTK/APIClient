#include "test_forced_rows.h"

/* The rows of the `nrcsp`, `nrport` and `nrfork` documents (fixture/navreq.h). */
static void probes_nrcsp(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nc-done", "a", "/nr-ok.html"),
             "NOT REACHED, or the allowed frame does not show its document after the refused submission into it");
    /* The refused frame's document comes from a peer, so a forced world may ask before it has arrived. */
    fold_row(&tt, &why, param_value_only_observed(js, "/api/nc-done", "b", "true"),
             "the frame `frame-src` refuses shows a document its parent can read");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nc-done", "c", "about:srcdoc"), "the srcdoc frame was refused");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nc-done", "load", "1"), "the refused submission loaded");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nc-done", "v",
                                       "form-action|https://x.test/nr-ok.html?q=1|enforce|true,"
                                       "form-action|https://x.test/nr-self.html|enforce|true,"
                                       "frame-src|https://x.test/nr-no.html?q|enforce|true"),
             "the violations are not one for each refused navigation");
    const Probe rows[] = { { "navreq-csp", tt, "/api/nc-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nrcsp);

static void probes_nrport(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    /* As above, of the peer's error document. */
    fold_row(&tt, &why, param_value_only_observed(js, "/api/np-done", "port", "true"),
             "NOT REACHED, or a frame at a bad port shows a document its parent can read");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/np-done", "mixed", "about:blank"),
             "the http frame of an https page did not keep its initial about:blank");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/np-done", "load", "0"),
             "the canceled http frame fired `load`");
    const Probe rows[] = { { "navreq-port-mixed", tt, "/api/np-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nrport);

static void probes_nrfork(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nf-done-open", "null", "false"),
             "the arm that adds no policy has its frame refused");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nf-done-strict", "null", "true"),
             "the arm whose script added a policy loaded the frame it refuses");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/nf-done-strict", "v",
                                                  "frame-src|https://x.test/nf-child.html"),
             "that arm's violation is not the frame's");
    const Probe rows[] = { { "navreq-policy-per-path", tt, "/api/nf-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nrfork);

static void probes_nrhop(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    /* A forced world may ask before a reply has arrived. */
    fold_row(&tt, &why, param_value_only_observed(js, "/api/nh-done", "frames",
                                                  "/nr-other,SecurityError-null,SecurityError-null,blank"),
             "NOT REACHED, or a frame does not show what its redirect's target makes it show");
    fold_row(&tt, &why, param_value_only_observed(js, "/api/nh-done", "v",
                                       "form-action|https://x.test/nr-hop/f?https://other.test/nr-x,"
                                       "frame-src|https://other.test"),
             "the violations are not the form's, at the address it named, and the frame's, at its target's origin");
    const Probe rows[] = { { "navreq-redirect", tt, "/api/nh-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nrhop);
