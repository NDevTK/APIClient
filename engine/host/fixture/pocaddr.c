#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `pocaddr` document (fixture/pocaddr.h): each fired PoC's attack opens the document's address
   with the bytes its reads answered placed in their components, the gate's beside the payload's. */
static void probes_pocaddr(const char *js, Probe *tab, int *n) {
    char hs[1024] = "", qs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    int hq = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, qs, sizeof qs);
    const char *hf_why = NULL, *ha_why = NULL, *hn_why = NULL, *qf_why = NULL, *qa_why = NULL;
    int hf_tt = 1, ha_tt = 1, hn_tt = 1, qf_tt = 1, qa_tt = 1;

    fold_row(&hf_tt, &hf_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so paHash's write never fired");
    fold_row(&ha_tt, &ha_why, hh && s_field(js, "innerHTML", hs, "\"attack\":[{\"step\":\"open\",\"address\":"
                                                                 "\"https://x.test/p#%3C"),
             "the fragment PoC's attack does not open https://x.test/p with the payload's `<` percent-encoded in "
             "the fragment, as the engine's read of location.hash answered it");
    fold_row(&hn_tt, &hn_why, hh && !s_field(js, "innerHTML", hs, "https://x.test/moved"),
             "the fragment PoC's attack opens the address the page's pushState wrote before the fire, not the one "
             "its navigation answered");
    fold_row(&qf_tt, &qf_why, hq && s_stage(js, "innerHTML", qs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.search, so paQuery's write behind the "
             "fragment's gate never fired");
    fold_row(&qa_tt, &qa_why, hq && s_field(js, "innerHTML", qs, "\"address\":\"https://x.test/p?q=") &&
                                  s_field(js, "innerHTML", qs, "#dev\",\"notAsked\":[{\"what\":\"query\"}]}]"),
             "the query PoC's attack does not open https://x.test/p with the payload's `q` tuple in the query and "
             "the gate's `#dev` in the fragment");
    char ns[1024] = "";
    int hn_name = s_rooted_source(js, "innerHTML", "window.name", ns, sizeof ns);
    const char *nf_why = NULL, *na_why = NULL;
    int nf_tt = 1, na_tt = 1;

    fold_row(&nf_tt, &nf_why, hn_name && s_stage(js, "innerHTML", ns) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in window.name, so paName's write never fired");
    fold_row(&na_tt, &na_why, hn_name && s_field(js, "innerHTML", ns, "\"address\":\"https://x.test/p\",\"name\":\"<"),
             "the window-name PoC's attack does not open https://x.test/p under the payload as the window's name, "
             "as the engine's read of window.name answered it");
    char rs[1024] = "";
    int hr = s_rooted_source(js, "innerHTML", "document.referrer", rs, sizeof rs);
    const char *rf_why = NULL, *ra_why = NULL;
    int rf_tt = 1, ra_tt = 1;

    fold_row(&rf_tt, &rf_why, hr && s_stage(js, "innerHTML", rs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in document.referrer, so paRef's write never fired");
    fold_row(&ra_tt, &ra_why, hr && s_field(js, "innerHTML", rs, "\"referrer\":\"https://attacker.test/%3C"),
             "the referrer PoC's attack does not open the victim from the attacker page whose address holds the "
             "payload with its `<` percent-encoded, as the engine's read of document.referrer answered it");
    const Probe rows[] = {
        { "pa-ref-fired", rf_tt, "paRef", SESS_EXPLORE, rf_why },
        { "pa-ref-attack", ra_tt, "paRef", SESS_EXPLORE, ra_why, .gate = "pa-ref-fired" },
        { "pa-name-fired", nf_tt, "paName", SESS_EXPLORE, nf_why },
        { "pa-name-attack", na_tt, "paName", SESS_EXPLORE, na_why, .gate = "pa-name-fired" },
        { "pa-hash-fired", hf_tt, "paHash", SESS_EXPLORE, hf_why },
        { "pa-hash-attack", ha_tt, "paHash", SESS_EXPLORE, ha_why, .gate = "pa-hash-fired" },
        { "pa-hash-navigation", hn_tt, "paHash", SESS_EXPLORE, hn_why, .gate = "pa-hash-fired" },
        { "pa-query-fired", qf_tt, "paQuery", SESS_EXPLORE, qf_why },
        { "pa-query-attack", qa_tt, "paQuery", SESS_EXPLORE, qa_why, .gate = "pa-query-fired" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pocaddr);
