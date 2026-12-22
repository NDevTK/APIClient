#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `linkfollow` and `linkunk` documents (fixture/linkfollow.h). */
static void probes_linkfollow(const char *js, Probe *tab, int *n) {
    static const char *const PING[] = { "\"door\":\"ping\"", "\"bodyBase64\":\"UElORw==\"", "\"Ping-To\"",
                                        "\"Ping-From\"", "text/ping", NULL },
                      *const FAR[] = { "\"door\":\"ping\"", NULL },
                      *const DOWN[] = { "\"door\":\"download\"", NULL };
    static char said[3][1200];
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, rr_has(js, "https://x.test/api/lf/ping1", PING),
             rr_why(js, "https://x.test/api/lf/ping1", "NOT REACHED: the link's first ping is not recorded as one", said[0],
                    sizeof said[0]));
    fold_row(&tt, &why, rr_has(js, "http://y.test/api/lf/ping2", FAR),
             "the link's second ping, to another origin, is not recorded");
    const Probe ping[] = { { "linkfollow-ping", tt, "id='lfPing'", SESS_EXPLORE, why } };
    probes_append(tab, n, ping, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, rr_has(js, "https://x.test/api/lf/file", DOWN),
             rr_why(js, "https://x.test/api/lf/file", "NOT REACHED: the download is not recorded as one", said[1], sizeof said[1]));
    fold_row(&tt, &why, strstr(js, "/api/lf/stopped") == NULL,
             "a download whose navigate event the page canceled was requested");
    fold_row(&tt, &why, param_value_is(js, "/api/lf/log", "l",
                                       "lfPing_null_push_true.lfDown_a.txt_push_false.lfStop__push_false") &&
                        param_value_is(js, "/api/lf/log", "h", "lf"),
             "the navigate events of the three clicks, or the address after them, are not Chrome's");
    const Probe down[] = { { "linkfollow-download", tt, "id='lfDown'", SESS_EXPLORE, why } };
    probes_append(tab, n, down, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/lf/world", "h", "the link's fragment and the address its click left", "lf_lf", "other_other");
    fold_row(&tt, &why, param_value_count_of(js, "/api/lf/world", "h", "lf_other") == 0 &&
                        param_value_count_of(js, "/api/lf/world", "h", "other_lf") == 0,
             "a click moved one world's address by the other's link");
    const Probe world[] = { { "linkfollow-world", tt, "lfPing.hash = 'other'", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

static void probes_linkunk(const char *js, Probe *tab, int *n) {
    static const char *const PAGE[] = { "\"door\":\"navigation\"", "\"name\":\"q\"", NULL };
    static const char *const HASH[] = { LOCATION_HASH_SRC };
    static char said[2][1200];
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, rr_has(js, "https://x.test/api/lu/page", PAGE),
             rr_why(js, "https://x.test/api/lu/page", "following a link whose href holds unknown input recorded no "
                                                      "navigation to the page's path with its parameter", said[0],
                    sizeof said[0]));
    const Probe page[] = { { "linkunk-page", tt, "luGo.click()", SESS_EXPLORE, why } };
    probes_append(tab, n, page, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/lu/any", "r", "ran"),
             "the program did not run on past a link to an unknown");
    fold_row(&tt, &why, s_fired_with(js, "location", HASH, 1), "no `javascript:` PoC of the hash fired");
    const Probe any[] = { { "linkunk-any", tt, "luAny.click()", SESS_EXPLORE, why } };
    probes_append(tab, n, any, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/lu/parts", "p", "/api/lu/set") &&
                        param_value_is(js, "/api/lu/parts", "h", "z"),
             rr_why(js, "/api/lu/parts", "the setter lost a part of the href the page's bytes decide", said[1],
                    sizeof said[1]));
    fold_row(&tt, &why, rr_has(js, "/api/lu/parts", (const char *const[]){ "location.hash", NULL }),
             "the setter wrote the example back, so the search names no source");
    const Probe parts[] = { { "linkunk-parts", tt, "luSet.hash = 'z'", SESS_EXPLORE, why } };
    probes_append(tab, n, parts, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/lu/world", "h", "the fragment set on a link with an unknown href", "z", "w");
    const Probe world[] = { { "linkunk-world", tt, "luSet.hash = 'w'", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_linkfollow);
TF_ROWS(probes_linkunk);
