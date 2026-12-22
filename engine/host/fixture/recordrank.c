#include "test_forced_rows.h"

/* The rows of the `recordrank` document (fixture/recordrank.h): the facts each record states beside its mark. */
static void probes_recordrank(const char *js, Probe *tab, int *n) {
    static const char *const post[] = { "\"credentials\":[\"include\"]", "\"destinations\":[\"same-origin\"]",
                                        "\"attackerNeeds\":{\"common\":true,\"deliveries\":[{\"victimAct\":false,"
                                        "\"sources\":[{\"source\":\"{location.search}[q]\",\"delivery\":\"address\"",
                                        NULL };
    static const char *const third[] = { "\"credentials\":[\"omit\"]", "\"destinations\":[\"cross-origin\"]",
                                         "\"attackerNeeds\":{\"common\":true", NULL };
    static const char *const me[] = { "\"kind\":\"absent-arm\",\"name\":\"", "__rrUser", NULL };
    static const char *const me_none[] = { "\"assumes\":[[]", NULL };
    static const char *const acct[] = { "\"kind\":\"absent-arm\",\"name\":\"", "__rrAcct", NULL };
    static const char *const plain[] = { "\"assumes\":[[]]", "\"attackerNeeds\":false", NULL };
    static const char *const name[] = { "\"common\":false", "\"delivery\":\"navigable-name\"",
                                        "!\"delivery\":\"address\"", NULL };
    static const char *const ref[] = { "\"common\":false", "\"delivery\":\"referring-address\"",
                                       "!\"delivery\":\"address\"", NULL };
    static const char *const msg[] = { "\"common\":false", "\"victimAct\":false},\"credentials\"",
                                       "\"victimAct\":false,\"sources\"", "\"delivery\":\"cross-document-message\"",
                                       "\"messageRoutes\":[\"frame\",\"opener\"]", NULL };
    static const char *const both_addr[] = { "\"driven\":false", "\"common\":true", "\"delivery\":\"address\"",
                                             NULL };
    static const char *const both_msg[] = { "\"driven\":true", "\"common\":false",
                                            "\"delivery\":\"cross-document-message\"", NULL };
    static const struct { const char *row, *at, *const *want, *why; int absent; } t[] = {
        { "rr-post-facts", "/api/rr-post", post, "the credentialed POST to the page's own origin whose address `?q=` "
          "roots does not state include, same-origin and its delivery through the address" },
        { "rr-third-facts", "https://rr-third.test/c", third, "the uncredentialed GET to another origin carrying the "
          "document's address does not state omit and cross-origin" },
        { "rr-me-assumes", "/api/rr-me", me, "the request behind `window.__rrUser` does not state the arm that took "
          "the absent global as present" },
        { "rr-me-not-free", "/api/rr-me", me_none, "the request behind `window.__rrUser` states a path that "
          "assumed nothing, though every path to it takes the absent global as present", 1 },
        { "rr-acct-assumes", "/api/rr-acct", acct, "the request composed from `__rrAcct` does not state the arm "
          "that took it as present" },
        { "rr-plain-free", "/api/rr-plain", plain, "the request every path sends does not state a path that "
          "assumed nothing, or is marked" },
        { "rr-name-only", "/api/rr-name", name, "the request rooted only in window.name does not state window.name "
          "as its only delivery" },
        { "rr-ref-only", "/api/rr-ref", ref, "the request rooted only in the referrer does not state the referrer "
          "as its only delivery" },
        { "rr-msg-opener", "/api/rr-msg", msg, "the request rooted only in a message's data, on a page served "
          "with no opener policy and no framing refusal, does not state the frame and opener routes, or states "
          "the attacker's post as a victim act" },
        { "rr-both-address", "/api/rr-both", both_addr, "the page's own record of the request sent from `?q=` and "
          "from a message's data does not read common with the address delivery" },
        { "rr-both-message", "/api/rr-both", both_msg, "the message drive's record of the request sent from `?q=` and "
          "from a message's data does not state the message delivery; lib/learn.js folds the two into one method" },
    };
    Probe rows[COUNTOF(t)];
    static char whys[COUNTOF(t)][1024];
    size_t i;

    for (i = 0; i < COUNTOF(t); i++) {
        int ok = rr_has(js, t[i].at, t[i].want);
        rows[i] = (Probe){ t[i].row, t[i].absent ? !ok : ok, t[i].at, SESS_EXPLORE,
                           (t[i].absent ? !ok : ok) ? NULL : rr_why(js, t[i].at, t[i].why, whys[i], sizeof whys[i]),
                           .reach = t[i].absent ? "rr-me-assumes" : NULL };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
    {
        /* A finding states the state its fired path assumed: the fragment's request behind `__rrUser` fires only
           on the arm that took the absent global as present. */
        char src[1024] = "";
        int has = s_rooted_source(js, "request", "location.hash", src, sizeof src);
        const char *fired_why = NULL, *as_why = NULL;
        int fired = 1, as = 1;

        fold_row(&fired, &fired_why, has && s_stage(js, "request", src) == S_FIRED,
                 "NOT REACHED: the fragment's request behind `window.__rrUser` did not fire");
        fold_row(&as, &as_why,
                 has && s_field(js, "request", src, "\"assumes\":[{\"kind\":\"absent-arm\",\"name\":\"") &&
                     s_field(js, "request", src, "__rrUser"),
                 "the finding behind `window.__rrUser` does not state the arm that took the absent global as present");
        const Probe found[] = {
            { "rr-me-finding-fired", fired, "__rrUser) fetch(location.hash", SESS_EXPLORE, fired_why },
            { "rr-me-finding-assumes", as, "__rrUser) fetch(location.hash", SESS_EXPLORE, as_why,
              .gate = "rr-me-finding-fired" },
        };
        probes_append(tab, n, found, (int)COUNTOF(found));
    }
}

TF_ROWS(probes_recordrank);

/* The rows of the `recordrankframe` document: no route reaches its message listener, so no record of the request
   that listener sends states a message route. Its own plain request is the reach control. */
static void probes_recordrankframe(const char *js, Probe *tab, int *n) {
    static const char *const routes[] = { "\"messageRoutes\":[\"", NULL };
    static const char *const plain[] = { "\"attackerNeeds\":false", NULL };
    int reached = rr_has(js, "/api/rrf-plain", plain);
    int routed = rr_has(js, "/api/rrf-msg", routes);
    const Probe rows[] = {
        { "rrf-plain-reached", reached, "/api/rrf-plain", SESS_EXPLORE,
          reached ? NULL : "NOT REACHED: there is no plain record of /api/rrf-plain" },
        { "rrf-msg-no-route", !routed, "/api/rrf-msg", SESS_EXPLORE,
          !routed ? NULL : "a record of the request a message listener sends states a message route, on a page whose "
                           "opener policy severs an opener and whose X-Frame-Options refuses framing",
          .reach = "rrf-plain-reached" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_recordrankframe);
