#include "test_forced_rows.h"

/* The rows of the `envmix` document (fixture/envmix.h): the arm against an environment unknown's example is one
   priced decision whatever shares its root (solver/decide.c's dec_subject_environment), and an attacker source's
   arms cost nothing. */
static void probes_envmix(const char *js, Probe *tab, int *n) {
    static const char *const env[] = { "\"kind\":\"environment-arm\"", "!\"assumes\":[[]", NULL };
    static const char *const free_[] = { "\"assumes\":[[]]", NULL };
    static const struct { const char *row, *at, *const *want, *why; } t[] = {
        { "envmix-free", "/api/mxfree", free_, "NOT REACHED, or the request behind a branch over window.name alone "
          "states a priced decision — an attacker source's arms cost nothing" },
        { "envmix-attacker-priced", "/api/mxatk", env, "the request behind the arm against Math.random()'s example, "
          "whose root window.name shares, does not state one environment-arm on every path to it" },
        { "envmix-absent-priced", "/api/mxck", env, "the request behind the arm against Math.random()'s example, whose "
          "root the absent cookies share, does not state one environment-arm on every path to it" },
    };
    Probe rows[COUNTOF(t)];
    static char whys[COUNTOF(t)][1024];

    for (size_t i = 0; i < COUNTOF(t); i++) {
        int ok = rr_has(js, t[i].at, t[i].want);
        rows[i] = (Probe){ t[i].row, ok, t[i].at, SESS_EXPLORE,
                           ok ? NULL : rr_why(js, t[i].at, t[i].why, whys[i], sizeof whys[i]),
                           .gate = i ? "envmix-free" : NULL };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envmix);
