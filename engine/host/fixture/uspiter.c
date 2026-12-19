#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* How many lines whose address begins with `prefix` were shown with the address class `address`. */
static int tf_seen_address(const char *prefix, const char *address) {
    int n = 0;

    for (int i = 0; i < g_tf_seen_n; i++)
        if (!strncmp(g_tf_seen[i].url, prefix, strlen(prefix)) && !strcmp(g_tf_seen[i].address, address)) n++;
    return n;
}

/* The rows of the `uspiter` document (fixture/uspiter.h): walks and mutations over a URLSearchParams whose
   pairs derive from the query. */
static void probes_uspiter(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, src, sizeof src);
    const char *ik_why = NULL; int ik_tt = 1;
    fold_row(&ik_tt, &ik_why, !!strstr(js, "\"/api/uspi-key\""),
             "NOT REACHED: there is no /api/uspi-key record, so no for-of world yielded a pair whose name could be "
             "`next`: the iterated names do not derive from the query");
    const char *ic_why = NULL; int ic_tt = 1;
    fold_row(&ic_tt, &ic_why, !!strstr(js, "\"/api/uspi-done\""),
             "NOT REACHED: there is no /api/uspi-done record, so no for-of walk over the parsed query ended");
    fold_row(&ic_tt, &ic_why, param_value_is(js, "/api/uspi-done", "n", "0"),
             "no world ended the for-of walk with no pair: the world where the query holds no tuple is missing");
    fold_row(&ic_tt, &ic_why, param_value_is(js, "/api/uspi-done", "n", "1"),
             "no world ended the for-of walk after one pair: the walk did not fork per index");
    const char *fe_why = NULL; int fe_tt = 1;
    fold_row(&fe_tt, &fe_why, !!strstr(js, "\"/api/uspf-val\""),
             "NOT REACHED: there is no /api/uspf-val record, so no forEach world handed the callback a value that "
             "could be `on`");
    const char *ky_why = NULL; int ky_tt = 1;
    fold_row(&ky_tt, &ky_why, param_value_is(js, "/api/uspk-first", "done", "yes"),
             "no world's keys().next() answered done: the empty query's world is missing");
    fold_row(&ky_tt, &ky_why, param_value_is(js, "/api/uspk-first", "done", "no"),
             "no world's keys().next() answered a key: the walk did not fork at index 0");
    const char *mg_why = NULL; int mg_tt = 1;
    fold_row(&mg_tt, &mg_why, !!strstr(js, "\"/api/uspm-get\""),
             "NOT REACHED: there is no /api/uspm-get record, so a read after append/delete/set did not derive "
             "from the query");
    const char *ms_why = NULL; int ms_tt = 1;
    fold_row(&ms_tt, &ms_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.search, so the read after "
             "the mutations lost the query's provenance");
    const char *ub_why = NULL; int ub_tt = 1;
    fold_row(&ub_tt, &ub_why, !!strstr(js, "\"/api/uspb\""),
             "NOT REACHED: there is no /api/uspb record, so the mutated list was never sent as a body");
    fold_row(&ub_tt, &ub_why, emitted_record_has(js, "/api/uspb", "URLSearchParams.toString()") &&
                              emitted_record_has(js, "/api/uspb", LOCATION_SEARCH_SRC),
             "Fetch §5.2's URLSearchParams arm: the body is not the serialization derived from the query, so the "
             "list's example parse was sent as concrete bytes");
    const char *ue_why = NULL; int ue_tt = 1;
    fold_row(&ue_tt, &ue_why, param_value_is(js, "/api/uspe", "k", "v"),
             "URL §6.2's absent init is the empty list: the list built with no init, appended `k=v`, did not "
             "serialize to the concrete query `k=v`");
    /* A known list holding an unknown half, written to a URL's query (URL §6.2's update steps) and extracted as
       a body (Fetch §5.2). A fetch of a URL object records the URL's serialization, so those keys are absolute. */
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
    /* The pending line's address class: the example's address reads `example`, and the control beside it, a
       literal address, reads `concrete`. */
    fold_row(&uv_tt, &uv_why, tf_seen_address("https://x.test/api/uspa-ex?lang=en-US", "example") >= 1 &&
                              tf_seen_address("https://x.test/api/uspa-ex?lang=en-US", "concrete") == 0,
             "the request whose address is its unknown's example was not shown to the zone with the address class "
             "`example`: the pending line states `concrete`, or the request was never listed");
    fold_row(&uv_tt, &uv_why, tf_seen_address("https://x.test/api/uspm-get", "concrete") >= 1 &&
                              tf_seen_address("https://x.test/api/uspm-get", "example") == 0,
             "the control's address, a literal of the page's text, was not shown with the address class `concrete`");
    fold_row(&uv_tt, &uv_why, !!strstr(js, "\"validValues\":[\"https://x.test/api/uspa-ex?lang=en-US\"]"),
             "the URL whose appended value has an example was not fetched at the address that example "
             "serializes to: its query holds the value's display shape, or nothing");
    const char *uw_why = NULL; int uw_tt = 1;
    fold_row(&uw_tt, &uw_why, !!strstr(js, "\"/api/uspa-body\""),
             "NOT REACHED: there is no /api/uspa-body record, so the list given the fragment was never sent as a "
             "body");
    fold_row(&uw_tt, &uw_why, emitted_record_has(js, "/api/uspa-body", "URLSearchParams.toString("),
             "Fetch §5.2's URLSearchParams arm: a list holding an unknown half was extracted as known bytes, so "
             "the body is the half's display shape and not the unknown the list's serialization derives");
    /* A fetch() of a URL object whose record is unknown: the address is the unknown the URL serializes to. */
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
        { "usp-url-unaddressed-record", ur_tt, "uspUn++", SESS_EXPLORE, ur_why },
        { "usp-url-attacker-root", uh_tt, "/api/uspa-hash", SESS_EXPLORE, uh_why },
        { "usp-url-append-unknown", uu_tt, "/api/uspa-url", SESS_EXPLORE, uu_why },
        { "usp-url-append-example", uv_tt, "/api/uspa-ex", SESS_EXPLORE, uv_why },
        { "usp-body-append-unknown", uw_tt, "/api/uspa-body", SESS_EXPLORE, uw_why },
        { "usp-iter-key", ik_tt, "/api/uspi-key", SESS_EXPLORE, ik_why },
        { "usp-iter-counts", ic_tt, "/api/uspi-done", SESS_EXPLORE, ic_why },
        { "usp-foreach-value", fe_tt, "/api/uspf-val", SESS_EXPLORE, fe_why },
        { "usp-keys-fork", ky_tt, "/api/uspk-first", SESS_EXPLORE, ky_why },
        { "usp-mutate-read", mg_tt, "/api/uspm-get", SESS_EXPLORE, mg_why },
        { "usp-mutate-sink", ms_tt, "'uspOut'", SESS_EXPLORE, ms_why },
        { "usp-body-unknown", ub_tt, "/api/uspb", SESS_EXPLORE, ub_why },
        { "usp-empty-init", ue_tt, "/api/uspe", SESS_EXPLORE, ue_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspiter);
