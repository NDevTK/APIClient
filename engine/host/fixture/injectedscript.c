#include "test_forced_rows.h"

/* The rows of the `injectedscript` document (fixture/injectedscript.h). */
static void probes_injectedscript(const char *js, Probe *tab, int *n) {
    const char *injsrc_why = NULL;
    int injsrc_tt = 1;
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"/api/injmade\""),
             "NOT REACHED: there is no /api/injmade record at all, so the statement that creates and appends "
             "the `<script src>` never ran. That is the SCHEDULE, and it says nothing whatever about whether "
             "§4.12.1.1's prepare reaches this engine's one injected-script park.");
    fold_row(&injsrc_tt, &injsrc_why, param_value_is(js, "/api/injmade", "d", "ok"),
             "the statement RAN and `s.src = ...` did not reflect to the content attribute: /api/injmade's "
             "`d` is `wrong`, so `s.getAttribute('src')` was not the address this line assigned. §4.12.1.1 "
             "reads the ATTRIBUTE, so prepare would take the no-source arm and park nothing — THAT IS A "
             "DEFECT IN THIS FIXTURE OR IN THE `src` REFLECTION AND NOT IN THE PARK, and it is its own clause "
             "for exactly that reason");
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"https://x.test/chunk/injsrc.js\""),
             "THE ELEMENT WAS CONNECTED WITH A `src` AND NO PARK WAS TAKEN. The two clauses above say the "
             "statement ran and the attribute was there before the append, so §4.12.1.1's post-connection "
             "steps either did not run over this element or `prepare` did not reach the as-soon-as-possible "
             "destination. The endpoint record is emitted by solver/engine.c's one park door, so its absence "
             "is the absence of the park itself and not of a reply — read core/dom/element.c's insertion walk "
             "and `script_block_schedule`, whose FIRST arm this element takes because `force async` is "
             "initially true and nothing here writes `async`");
    fold_row(&injsrc_tt, &injsrc_why, !!strstr(js, "\"/api/injran\""),
             "AN INJECTED `<script src>` PARKED AND ITS REPLY DID NOT BECOME A PROGRAM. The clause above says "
             "the park was taken, so either this host served the address as DATA (`tf_served_at` did not "
             "match, and the delivery compiled `{\"region\":\"us-west-2\"}`, which is not a Script) or "
             "solver/engine.c's FLOW_PENDING_SCRIPT delivery arm did not queue the bytes. THE RUN'S OWN "
             "STREAM SAYS WHICH: the first raises an undeclared page error, so `@PAGEERR "
             "at=https://x.test/chunk/injsrc.js` is printed and matches no `@PAGEERR-STAGED` line, and the "
             "second prints nothing. `/api/injran` is emitted by the served body alone and by no statement of "
             "any document here");
    const char *injel_why = NULL;
    int injel_tt = 1;
    fold_row(&injel_tt, &injel_why, param_value_is(js, "/api/injran", "el", "injel"),
             "§4.12.1.1's classic arm did not answer §3.1.7's `currentScript` for a program fetched off an "
             "injected `<script src>`: /api/injran's `el` is not `injel`. `injhost` is the near-miss and names "
             "the defect — that is the program which INJECTED this one, so the slot was written by the "
             "injecting program rather than by the running one");
    fold_row(&injel_tt, &injel_why, !strstr(js, "\"injnull\""),
             "§4.12.1.1's classic arm left `currentScript` EMPTY for an injected program that ran: some arm "
             "reached the served body with a null slot, which the body reports as `injnull` rather than as a "
             "missing param. Asked of the WHOLE document deliberately — one arm seeing an empty slot is the "
             "finding, and an absence is the only thing that can prove this half — and ARMED by the clause "
             "above, which says the observer ran");
    const Probe rows[] = {
        { "injected-script", injsrc_tt, "/chunk/injsrc.js", SESS_EXPLORE, injsrc_why },
        { "injected-script-el", injel_tt, "/chunk/injsrc.js", SESS_EXPLORE, injel_why,
          .gate = "injected-script" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_injectedscript);
