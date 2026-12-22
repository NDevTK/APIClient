#include "test_forced_rows.h"

/* The rows of the `inlineact` document (fixture/inlineact.h). */
static void probes_inlineact(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ia/buy", "id", "1"), "no click ran the first button's inline handler");
    fold_row(&tt, &why, param_value_is(js, "/api/ia/buy", "id", "2"),
             "no click ran the second button's inline handler, whose text is the first's");
    fold_row(&tt, &why, param_value_is(js, "/api/ia/form", "s", "k7") && param_value_is(js, "/api/ia/form", "t", "click"),
             "a button's inline handler does not see its form's controls or the click");
    const Probe click[] = { { "inlineact-click", tt, "function iaBuy", SESS_EXPLORE, why } };
    probes_append(tab, n, click, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/ia/typed", "n", "iaText"), "typing ran no `oninput` attribute's handler");
    const Probe typed[] = { { "inlineact-typed", tt, "id='iaText'", SESS_EXPLORE, why } };
    probes_append(tab, n, typed, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, strstr(js, "\"handler\":\"iaBuy(this.value)\"") != NULL,
             "no act states the text of the inline handler it runs");
    fold_row(&tt, &why, !rr_has(js, "/api/ia/error", (const char *const[]){ "\"driven\":false", NULL }),
             "a handler that does not parse was reported in a world where nothing reached it");
    const Probe act[] = { { "inlineact-act", tt, "id='iaBad'", SESS_EXPLORE, why } };
    probes_append(tab, n, act, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/ia/world", "w", "the inline handler a world gave a button", "kept", "changed");
    const Probe world[] = { { "inlineact-world", tt, "iaWorld.setAttribute", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_inlineact);
