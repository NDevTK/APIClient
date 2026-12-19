#include "test_forced_rows.h"
#include "solver/concolic.h"

/* Whether the @S record of `sink` searched at a source ending in `member` (a `.member` path off message data)
   states exactly `origins` as its candidate list, read within that record's own object. */
static int s_member_candidates(const char *js, const char *sink, const char *member, const char *origins)
{
    char tail[96];
    const char *at, *key = NULL;

    snprintf(tail, sizeof tail, "}.%s\"", member);
    while ((at = s_entry(js, key ? key + 1 : NULL, sink, "", 0, &key))) {
        size_t len = (size_t)(emitted_rec_end(key, "@S sink", ",\"securityRefires\":") - at) + 1;

        if (memmem(at, len, tail, strlen(tail)) && memmem(at, len, origins, strlen(origins))) return 1;
    }
    return 0;
}

/* The rows of the `msghost` document (fixture/msghost.h): a constant that is no host spells no label of a
   composed origin, so each of the first four listeners' searches delivers the attacker's site alone; the IPv4
   constant's labels join the site, and no candidate is a name the URL parser reads as an address. The JSON
   listener's search fires under a message whose data is a String holding its `kind` beside the payload. */
static void probes_msghost(const char *js, Probe *tab, int *n) {
    static const char *const MEMBER[] = { "atMarkup", "hashMarkup", "portMarkup", "dotsMarkup", "ipMarkup" };
    static const char *const ROW[] = { "mh-at-refused", "mh-hash-refused", "mh-port-refused", "mh-dots-refused",
                                       "mh-ip-domain" };
    static const char *const FN[] = { "function mhAt", "function mhHash", "function mhPort", "function mhDots",
                                      "function mhIp" };
    static const char *const LABELS[] = { "", "", "", "", "10.0.0.1." };
    enum { N = 5 };
    char only[160], sink_src[64];
    int tt[N];
    const char *why[N];
    Probe rows[N];

    for (int i = 0; i < N; i++) {
        tt[i] = 1; why[i] = NULL;
        snprintf(only, sizeof only, "\"origins\":[\"https://%s%s\"]", LABELS[i], concolic_attacker_site());
        snprintf(sink_src, sizeof sink_src, "}.%s\"", MEMBER[i]);
        fold_row(&tt[i], &why[i], !!strstr(js, sink_src),
                 "NOT REACHED: no @S record searches this listener's markup member, so its write was never "
                 "detected");
        fold_row(&tt[i], &why[i], s_member_candidates(js, "innerHTML", MEMBER[i], only),
                 i < 4 ? "the listener's search does not deliver the attacker's site alone: a label was composed "
                         "from a constant that is no host (it carries `@`, `#`, `:` or an empty label), a host the "
                         "page's own check never named"
                       : "the IPv4 listener's search does not deliver exactly the address's labels under the "
                         "attacker's site: a candidate the URL parser reads as an address, or none, was composed");
        rows[i] = (Probe){ ROW[i], tt[i], FN[i], SESS_EXPLORE, why[i] };
    }
    probes_append(tab, n, rows, N);
    {
        static const char *const JSON_FIRED[] = { ".JSON.parse().jsonMarkup\"", "\"handler\":\"mhJson\"",
                                                  "\"data\":\"{", "\\\"kind\\\":\\\"render\\\"" };
        const char *jf_why = NULL;
        int jf_tt = 1;

        fold_row(&jf_tt, &jf_why, !!strstr(js, ".JSON.parse().jsonMarkup\""),
                 "NOT REACHED: no @S record searches the JSON listener's markup member, so its write was never "
                 "detected");
        fold_row(&jf_tt, &jf_why, s_fired_with(js, "innerHTML", JSON_FIRED, 4),
                 "the JSON listener's search fired no PoC whose message data is a String holding `kind` 'render': "
                 "the payload was not placed in the JSON text the page parses, or the text was composed without "
                 "its sibling member");
        const Probe jrow[] = { { "mh-json-fired", jf_tt, "function mhJson", SESS_EXPLORE, jf_why } };
        probes_append(tab, n, jrow, 1);
    }
}

TF_ROWS(probes_msghost);
