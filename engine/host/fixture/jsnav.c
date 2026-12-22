#include "test_forced_rows.h"
#include "core/frame/location_source.h"

#define JSNAV_SRC "{" LOCATION_HASH_SRC "}.slice(1)"

/* The rows of the `jsnavtt`, `jsnavttpol`, `jsnavcsp` and `jsnavfork` documents (fixture/jsnav.h). */
static void probes_jsnavtt(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *swhy = NULL;
    int tt = 1, st = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jt-done", "link", "0"),
             "NOT REACHED, or the link's program ran under `require-trusted-types-for 'script'`");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jt-done", "frame", "0"), "the frame's program ran");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jt-done", "load", "1"),
             "the refused frame's `load` did not fire once (§7.4.2.3.2's null arm)");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jt-done", "v", "require-trusted-types-for/trusted-types-sink/"
                                       "Location href|window.jtLink=1/enforce"),
             "the link's violation is not Trusted Types §4.2.4's");
    fold_row(&st, &swhy, s_field(js, "location", JSNAV_SRC, "\"search\":\"parked\""),
             "no parked search of the fragment at location.href: it fired, or was never detected");
    fold_row(&st, &swhy, s_field(js, "location", JSNAV_SRC, "{\"directive\":\"require-trusted-types-for\""),
             "the search does not state the directive that refused its breakout");
    const Probe rows[] = { { "jsnavtt-refused", tt, "/api/jt-done", SESS_EXPLORE, why },
                           { "jsnavtt-search", st, "jtLoad = 0", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsnavtt);

static void probes_jsnavttpol(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jp-done", "log",
                                       "cb:TrustedScript:Location href,micro,ran,E%41,in255.65"),
             "NOT REACHED, or the default policy's calls and the programs it returned are not Chrome's");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jp-done", "v", "2"),
             "null and an unparseable URL are not the two violations");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jp-done", "err", "0"), "the policy's throw was reported");
    const Probe rows[] = { { "jsnav-default-policy", tt, "/api/jp-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsnavttpol);

static void probes_jsnavcsp(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *swhy = NULL;
    int tt = 1, st = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jc-done", "hash", "A"),
             "NOT REACHED, or the link whose decoded URL the policy hashes did not run");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jc-done", "link", "0"), "the unhashed link ran");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jc-done", "form", "0"), "the form's `javascript:` action ran");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jc-done", "frame", "0") &&
                            param_value_only_undriven(js, "/api/jc-done", "load", "0"),
             "the frame's `javascript:` src ran, or its refusal fired `load`");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jc-done", "v", "script-src-elem/inline/IFRAME,"
                                       "script-src-elem/inline/doc,script-src-elem/inline/doc"),
             "the violations are not one for each refused navigation, the frame's at its element");
    fold_row(&st, &swhy, s_field(js, "location", JSNAV_SRC, "\"search\":\"parked\""),
             "no parked search of the fragment at location.href: it fired, or was never detected");
    fold_row(&st, &swhy, s_field(js, "location", JSNAV_SRC, "{\"directive\":\"script-src-elem\""),
             "the search does not state the directive that refused its breakout");
    const Probe rows[] = { { "jsnavcsp-asked", tt, "/api/jc-done", SESS_EXPLORE, why },
                           { "jsnavcsp-search", st, "jcLoad = 0", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsnavcsp);

static void probes_jsnavfork(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jf-done-open", "ran", "1"),
             "the arm that adds no policy did not run the link");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/jf-done-strict", "ran", "0"),
             "the arm whose script added a policy ran the link");
    const Probe rows[] = { { "jsnav-policy-per-path", tt, "/api/jf-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsnavfork);
