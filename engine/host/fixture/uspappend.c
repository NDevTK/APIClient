#include "test_forced_rows.h"

/* How many lines whose address begins with `prefix` were shown with the address class `address`. */
static int tf_seen_address(const char *prefix, const char *address) {
    int n = 0;

    for (int i = 0; i < g_tf_seen_n; i++)
        if (!strncmp(g_tf_seen[i].url, prefix, strlen(prefix)) && !strcmp(g_tf_seen[i].address, address)) n++;
    return n;
}

/* The rows of the `uspappend` document (fixture/uspappend.h). */
static void probes_uspappend(const char *js, Probe *tab, int *n) {
    const char *ue_why = NULL; int ue_tt = 1;
    fold_row(&ue_tt, &ue_why, param_value_is(js, "/api/uspe", "k", "v"),
             "URL §6.2's absent init is the empty list: the list built with no init, appended `k=v`, did not "
             "serialize to the concrete query `k=v`");
    const char *uu_why = NULL; int uu_tt = 1;
    fold_row(&uu_tt, &uu_why, param_value_is(js, "/api/uspa-done", "n", "1"),
             "NOT REACHED: no world appended a pair of the query to the URL's searchParams and ran past its fetch");
    fold_row(&uu_tt, &uu_why, !strstr(js, "{\"name\":\"URLSearchParams.pairName("),
             "a request parameter is named by an unknown pair's display shape: URL §6.2's update steps wrote the "
             "shape into the URL's query as bytes, so the fetch of that URL is recorded, and sent, as an address "
             "the run determined");
    const char *uv_why = NULL; int uv_tt = 1;
    fold_row(&uv_tt, &uv_why, !!strstr(js, "https://x.test/api/uspa-ex"),
             "NOT REACHED: no record names /api/uspa-ex, so the URL given `lang` was never fetched");
    fold_row(&uv_tt, &uv_why, tf_seen_address("https://x.test/api/uspa-ex?lang=en-US", "example") >= 1 &&
                              tf_seen_address("https://x.test/api/uspa-ex?lang=en-US", "concrete") == 0,
             "the request whose address is its unknown's example was not shown to the zone with the address class "
             "`example`: the pending line states `concrete`, or the request was never listed");
    fold_row(&uv_tt, &uv_why, tf_seen_address("https://x.test/api/uspa-lit", "concrete") >= 1 &&
                              tf_seen_address("https://x.test/api/uspa-lit", "example") == 0,
             "the control's address, a literal of the page's text, was not shown with the address class `concrete`");
    fold_row(&uv_tt, &uv_why, param_value_is(js, "https://x.test/api/uspa-ex", "lang", "en-US"),
             "the parameter whose appended value has an example is not recorded under its name with that example");
    const char *uw_why = NULL; int uw_tt = 1;
    fold_row(&uw_tt, &uw_why, !!strstr(js, "\"/api/uspa-body\""),
             "NOT REACHED: there is no /api/uspa-body record, so the list given the fragment was never sent as a "
             "body");
    fold_row(&uw_tt, &uw_why, emitted_record_has(js, "/api/uspa-body", "{\"type\":\"fields\",\"members\":1},{\"name\":\"h\",\"type\":\"string\",\"spans\":[{") &&
                              emitted_record_has(js, "/api/uspa-body", "location.hash"),
             "Fetch §5.2's URLSearchParams arm: a list holding an unknown half is not recorded as its entries");
    const char *ur_why = NULL; int ur_tt = 1;
    fold_row(&ur_tt, &ur_why, param_value_is(js, "/api/uspa-done", "n", "1"),
             "NOT REACHED: no world appended a pair of the query to the URL's searchParams and ran past its fetch");
    fold_row(&ur_tt, &ur_why, !!strstr(js, "URLSearchParams.toString(URLSearchParams.pairName("),
             "the fetch of a URL whose query is an unknown with no example left no record: a request that is not "
             "sent is still a record, with the unknown's shape as its address");
    const char *uh_why = NULL; int uh_tt = 1;
    fold_row(&uh_tt, &uh_why, !!strstr(js, "uspa-hash"),
             "NOT REACHED: no record names /api/uspa-hash, so the URL given the fragment was never fetched");
    fold_row(&uh_tt, &uh_why, !!strstr(js, "\"attackerRooted\":{\"address\":\"location.hash\""),
             "no record's address is rooted in location.hash: the fetch of a URL object ran on the example of "
             "the URL's serialization, so the fragment appended to its query is recorded as bytes the run "
             "determined");
    const Probe rows[] = {
        { "usp-empty-init", ue_tt, "/api/uspe", SESS_EXPLORE, ue_why },
        { "usp-url-append-unknown", uu_tt, "/api/uspa-url", SESS_EXPLORE, uu_why },
        { "usp-url-append-example", uv_tt, "/api/uspa-ex", SESS_EXPLORE, uv_why },
        { "usp-body-append-unknown", uw_tt, "/api/uspa-body", SESS_EXPLORE, uw_why },
        { "usp-url-unaddressed-record", ur_tt, "uspUn++", SESS_EXPLORE, ur_why },
        { "usp-url-attacker-root", uh_tt, "/api/uspa-hash", SESS_EXPLORE, uh_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspappend);
