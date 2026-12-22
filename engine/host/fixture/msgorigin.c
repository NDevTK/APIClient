#include "test_forced_rows.h"
#include "solver/concolic.h"

/* Whether a fired `sink` record states, among its acts, a message act for `handler` whose own text holds `data`.
   An act is the text from its `{"kind":` to the next act's or the record's end; a record's earlier acts are the
   messages its world delivered before the one that fired, so a handler named there need not be the one that
   wrote. */
static int s_fired_act(const char *js, const char *sink, const char *handler, const char *data)
{
    char h[96];
    const char *at, *key = NULL;

    snprintf(h, sizeof h, "\"handler\":\"%s\"", handler);
    while ((at = s_entry(js, key ? key + 1 : NULL, sink, "", 0, &key))) {
        const char *end = emitted_rec_end(key, "@S sink", ",\"securityRefires\":") + 1;
        size_t len = (size_t)(end - at);

        if (!memmem(at, len, "\"poc\":", 6)) continue;
        for (const char *a = memmem(at, len, "{\"kind\":", 8); a && a < end;) {
            const char *b = memmem(a + 1, (size_t)(end - a - 1), "{\"kind\":", 8), *ae = b ? b : end;

            if (memmem(a, (size_t)(ae - a), h, strlen(h)) && memmem(a, (size_t)(ae - a), data, strlen(data)))
                return 1;
            a = b;
        }
    }
    return 0;
}

/* The rows of the `msgorigin` document (fixture/msgorigin.h): an origin a substring or a bare suffix check
   admits is composed and fires; a dotted suffix, an exact match on another site's origin, or a chain whose
   messages need two different origins never does. */
static void probes_msgorigin(const char *js, Probe *tab, int *n) {
    /* moSub's own constant `trusted.example` composes exactly a subdomain of the attacker's site and a
       registered domain (message_compose_origins); a candidate list holding any other listener's constant
       was composed from another flow's tests. Either candidate firing is a valid PoC. */
    char own[192];
    snprintf(own, sizeof own, "\"origins\":[\"https://trusted.example.%s\",\"https://xtrusted.example\"]",
             concolic_attacker_site());
    const char *const SUB[] = { "\"handler\":\"moSub\"", "\"kind\":\"show\"", own };
    const char *ms_why = NULL; int ms_tt = 1;
    fold_row(&ms_tt, &ms_why, !!strstr(js, "\"/api/mo-sub-entered\""),
             "NOT REACHED: there is no /api/mo-sub-entered record, so moSub was never driven");
    fold_row(&ms_tt, &ms_why, s_fired_with(js, "innerHTML", SUB, 3),
             "no fired innerHTML record states a moSub message with data whose kind is 'show' under exactly the "
             "origin candidates moSub's own `trusted.example` composes: the candidates were composed from "
             "another listener's constants, or neither fired");
    const char *me_why = NULL; int me_tt = 1;
    fold_row(&me_tt, &me_why, !!strstr(js, "\"/api/mo-exact-entered\""),
             "NOT REACHED: there is no /api/mo-exact-entered record, so moExact was never driven");
    fold_row(&me_tt, &me_why, !s_fired_act(js, "innerHTML", "moExact", "\"kind\":\"show\""),
             "a fired innerHTML record states a moExact message whose data's kind is 'show': its exact check "
             "admits only another site's origin, which no sender the attacker owns presents");
    static const char *const SUFFIX[] = { "\"handler\":\"moSuffix\"", "trusted.example", "\"kind\":\"show\"" };
    const char *mf_why = NULL; int mf_tt = 1;
    fold_row(&mf_tt, &mf_why, !!strstr(js, "\"/api/mo-suffix-entered\""),
             "NOT REACHED: there is no /api/mo-suffix-entered record, so moSuffix was never driven");
    fold_row(&mf_tt, &mf_why, s_fired_with(js, "innerHTML", SUFFIX, 3),
             "no fired innerHTML record states a moSuffix message posted from an origin ending in `trusted.example` "
             "— a registrable domain of the attacker's own ending in the string was not composed and fired");
    const char *md_why = NULL; int md_tt = 1;
    fold_row(&md_tt, &md_why, !!strstr(js, "\"/api/mo-dotsuffix-entered\""),
             "NOT REACHED: there is no /api/mo-dotsuffix-entered record, so moDotSuffix was never driven");
    fold_row(&md_tt, &md_why, !s_fired_act(js, "innerHTML", "moDotSuffix", "\"kind\":\"show\""),
             "a fired innerHTML record states a moDotSuffix message whose data's kind is 'show': its check admits "
             "only subdomains of another site, which no sender the attacker owns presents");
    static const char *const TWIN[] = { ".twinMarkup\"" };
    const char *mt_why = NULL; int mt_tt = 1;
    fold_row(&mt_tt, &mt_why, !!strstr(js, "\"/api/mo-twin-armed\""),
             "NOT REACHED: there is no /api/mo-twin-armed record, so no drive of moTwin ran a message after the "
             "one that arms it");
    fold_row(&mt_tt, &mt_why, !!strstr(js, ".twinMarkup\""),
             "NOT REACHED: no @S record searches moTwin's markup sink, so the chain was never detected at it");
    fold_row(&mt_tt, &mt_why, !s_fired_with(js, "innerHTML", TWIN, 1),
             "a fired innerHTML record states moTwin's chain: its two messages need origins ending in "
             "`alpha.example` and in `beta.example`, which no one window presents");
    const char *mk_why = NULL; int mk_tt = 1;
    fold_row(&mk_tt, &mk_why, strstr(js, "\"/api/mo-same\"") && strstr(js, "\"/api/mo-other\""),
             "a second message's origin compared with the first's did not run both arms: two windows present two origins");
    const Probe rows[] = {
        { "mo-kept-origin", mk_tt, "function moFirst", SESS_EXPLORE, mk_why },
        { "mo-sub-poc", ms_tt, "function moSub", SESS_EXPLORE, ms_why },
        { "mo-suffix-poc", mf_tt, "function moSuffix", SESS_EXPLORE, mf_why },
        { "mo-dotsuffix-nopoc", md_tt, "function moDotSuffix", SESS_EXPLORE, md_why },
        { "mo-exact-nopoc", me_tt, "function moExact", SESS_EXPLORE, me_why },
        { "mo-twowin-nopoc", mt_tt, "function moTwin", SESS_EXPLORE, mt_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgorigin);
