#include "test_forced_rows.h"
#include "solver/engine.h"

/* Whether the zone was shown a request for /api/ssr/`name`. */
static int ss_asked(const char *name)
{
    char url[64];
    int n = snprintf(url, sizeof url, "https://x.test/api/ssr/%s", name);

    CHECK(n > 0 && (size_t)n < sizeof url, "a shadow tree's image address did not fit its buffer");
    return tf_seen_line(url, PENDING_PINNED_NO, NULL) || tf_seen_line(url, PENDING_PINNED_YES, NULL);
}

/* The rows of the `shadowstyle` document (fixture/shadowstyle.h). */
static void probes_shadowstyle(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "start", "animationstart%3Aai%20transitionrun%3Aaf%20transitionrun%3Aas%20transitionrun%3Afe%20transitionr"
          "un%3Anp%20transitionrun%3Ap%20transitionrun%3As%7Cas%2Caf%3Bp%2Cs%2Cfe%2Cai%3Bnp%7Cas%7C11011101" },
        { "unslot", "transitioncancel%3Aas%7Caf%3Bp%2Cs%2Cfe%2Cai%3Bnp%7C0.6" },
        { "none", "transitioncancel%3Ap%20transitioncancel%3As%20transitioncancel%3Afe%20animationcancel%3Aai%20tra"
          "nsitioncancel%3Anp%7Caf%3B%3B" },
    };
    static const char *const ASKED[] = { "shadow", "mask", "slotted", "fallback", "nested", "fallback-hidden" };
    static const char *const NOT_ASKED[] = { "unslotted", "under" };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R) + 1];
    const char *aw = NULL;
    int a = 1;

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "shadow-style-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/ss/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]),
                 "the transitions and animations that start or end across the shadow trees are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ss/", SESS_EXPLORE, w };
    }
    for (size_t i = 0; i < COUNTOF(ASKED); i++)
        fold_row(&a, &aw, ss_asked(ASKED[i]), "an image of a shadow tree's style Chrome asks for was not asked for");
    for (size_t i = 0; i < COUNTOF(NOT_ASKED); i++)
        fold_row(&a, &aw, !ss_asked(NOT_ASKED[i]), "an image of an element in no flat tree was asked for");
    rows[COUNTOF(R)] = (Probe){ "shadow-style-images", a, "/api/ssr/shadow", SESS_EXPLORE, aw };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shadowstyle);
