#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `hostappend` document (fixture/hostappend.h). */
static void probes_hostappend(const char *js, Probe *tab, int *n) {
    /* A request whose host a value continues: its search's source, and whether that request left for the attacker. */
    static const struct { const char *src, *row, *key, *why; } FIRED[] = {
        { LOCATION_HASH_SRC, "ha-script-fired", "hapTo", "the script request whose host the fragment continues" },
        { "[f]", "ha-fetch-fired", "hapF", "the fetch whose host a query value continues" },
        { "[o]", "ha-port-fired", "hapO", "the image request whose port a query value supplies" },
        { "[u]", "ha-user-fired", "hapU", "the image request whose host a query value supplies after an `@`" },
    };
    /* An address an origin check chose, and whether some world makes it. */
    static const struct { const char *url; int made; } CHECKED[] = {
        { "/ha-open-same", 1 },   { "/ha-open-other", 1 },  { "/ha-slash-same", 1 },
        { "/ha-slash-other", 0 }, { "/ha-path-same", 1 },   { "/ha-path-other", 0 },
    };
    const char *ev_why = NULL, *px_why = NULL, *or_why = NULL;
    int ev_tt = 1, px_tt = 1, or_tt = 1, np = 0;
    char src[1024] = "";
    int has_ev = s_rooted_source(js, "eval", "attacker-server:", src, sizeof src);
    Probe rows[COUNTOF(FIRED) + 3];

    fold_row(&ev_tt, &ev_why, has_ev,
             "NOT REACHED: no eval record is rooted in the attacker's answer to that script request");
    fold_row(&ev_tt, &ev_why, has_ev && s_stage(js, "eval", src) == S_FIRED,
             "the program the attacker's server answers that script request with did not post the marker");
    for (size_t i = 0; i < COUNTOF(FIRED); i++) {
        int ok = s_rooted_source(js, "request", FIRED[i].src, src, sizeof src) &&
                 s_stage(js, "request", src) == S_FIRED;

        rows[np++] = (Probe){ FIRED[i].row, ok, FIRED[i].key, SESS_EXPLORE, ok ? NULL : FIRED[i].why };
    }
    fold_row(&px_tt, &px_why,
             emitted_record_has(js, "https://x.test/{location.search[p]}/ha-path.js", "\"kind\":\"asset\""),
             "a script on this origin's own path is no API record");
    fold_row(&px_tt, &px_why, strstr(js, "/ha-num.png") && !s_rooted_source(js, "request", "[n]", src, sizeof src),
             "a Number after the port's `:` was read as the attacker's host, or its request is not recorded");
    for (size_t i = 0; i < COUNTOF(CHECKED); i++)
        fold_row(&or_tt, &or_why, emitted_record_has(js, CHECKED[i].url, "\"kind\":\"call\"") == CHECKED[i].made,
                 CHECKED[i].made ? "an origin check over an address whose host is open lost one of its answers, or "
                                   "one over an address whose authority has ended lost its own"
                                 : "an origin check over an address whose authority has ended had a second answer");
    rows[np++] = (Probe){ "ha-program-fired", ev_tt, "hapTo", SESS_EXPLORE, ev_why };
    rows[np++] = (Probe){ "ha-host-kept", px_tt, "hapP", SESS_EXPLORE, px_why };
    rows[np++] = (Probe){ "ha-origin-check", or_tt, "hapSame", SESS_EXPLORE, or_why };
    DCHECK(np == (int)COUNTOF(rows), "hostappend: a row was declared and not filled");
    probes_append(tab, n, rows, np);
}

TF_ROWS(probes_hostappend);
