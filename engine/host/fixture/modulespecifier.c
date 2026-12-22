#include "test_forced_rows.h"

/* The rows of the `modulespecifier` document (fixture/modulespecifier.h). */
static void probes_modulespecifier(const char *js, Probe *tab, int *n) {
    const char *mod_typeask_why = NULL;
    int mod_typeask = 1;
    fold_row(&mod_typeask, &mod_typeask_why, param_value_is(js, "/api/modtypeask", "w", "mtASK"),
             "NOT REACHED: there is no /api/modtypeask record, so the statement that imports the "
             "`application/json`-served module never ran and the MIME gate was never asked");
    const char *mod_type_why = NULL;
    int mod_type = 1;
    fold_row(&mod_type, &mod_type_why, param_value_is(js, "/api/modtype", "w", "TypeError"),
             "the import of an `application/json`-served module did not reject with a TypeError. "
             "`SyntaxError` is a COMPILE of the bytes, which is HTML §8.1.4.2's gate not being asked; "
             "`mtLOADED` is the module having loaded and evaluated, which is that gate inverted");
    fold_row(&mod_type, &mod_type_why, !strstr(js, "\"/api/modbadran\""),
             "the `application/json`-served module's BODY RAN — /api/modbadran is in the document, so this "
             "engine compiled and evaluated a reply a browser refuses before any source text exists. That is "
             "the half a status or a parse error cannot report, and it is why this row is a conjunction");
    const char *ms_bare_ask_why = NULL;
    int ms_bare_ask = 1;
    fold_row(&ms_bare_ask, &ms_bare_ask_why, param_value_is(js, "/api/modbareask", "w", "msASK"),
             "NOT REACHED: there is no /api/modbareask record, so the bare-specifier statement never ran");
    const char *ms_bare_why = NULL;
    int ms_bare = 1;
    fold_row(&ms_bare, &ms_bare_why, param_value_is(js, "/api/modbare", "w", "TypeError")
                                     && param_value_count_of(js, "/api/modbare", "w", "msLOADED") == 0,
             "`import('chunk/mdmod.js')` did not reject with step 14's TypeError alone — `msLOADED` is the "
             "bare specifier fetched as a document-relative address, which no import map remapped");
    const char *ms_same_ask_why = NULL;
    int ms_same_ask = 1;
    fold_row(&ms_same_ask, &ms_same_ask_why, param_value_is(js, "/api/modsameask", "w", "muASK"),
             "NOT REACHED: there is no /api/modsameask record, so the two-spelling statement never ran");
    const char *ms_same_why = NULL;
    int ms_same = 1;
    fold_row(&ms_same, &ms_same_why, param_value_is(js, "/api/modsame", "w", "muSAME")
                                     && param_value_count_of(js, "/api/modsame", "w", "muTWO") == 0,
             "`/chunk/mdmod.js` and `./chunk/../chunk/mdmod.js` did not answer one namespace — `muTWO` is a "
             "module map keyed by the specifier rather than by the URL resolve a module specifier returns; an "
             "error name is a load of one spelling failing");
    const char *ms_handler_ask_why = NULL;
    int ms_handler_ask = 1;
    fold_row(&ms_handler_ask, &ms_handler_ask_why, param_value_is(js, "/api/modhandlerask", "w", "ehASK"),
             "NOT REACHED: there is no /api/modhandlerask record, so the dispatched click ran no handler body");
    const char *ms_handler_why = NULL;
    int ms_handler = 1;
    fold_row(&ms_handler, &ms_handler_why, param_value_is(js, "/api/modhandler", "w", "ehDEF"),
             "an `import()` inside an event handler, whose referrer is null, did not load the module its API "
             "base URL names");
    const char *ms_eval_ask_why = NULL;
    int ms_eval_ask = 1;
    fold_row(&ms_eval_ask, &ms_eval_ask_why, param_value_is(js, "/api/modevalask", "w", "meASK"),
             "NOT REACHED: there is no /api/modevalask record, so the dynamic-function statement never ran");
    const char *ms_eval_why = NULL;
    int ms_eval = 1;
    fold_row(&ms_eval, &ms_eval_why, param_value_is(js, "/api/modeval", "w", "meDEF"),
             "an `import()` inside a dynamic function's body did not load the module — its referrer is "
             "JS_EVAL_SCRIPT_NAME, which module_loader.c resolves against the API base URL");
    const char *thengetter_why = NULL;
    int thengetter_tt = 1;
    fold_row(&thengetter_tt, &thengetter_why, param_value_is(js, "/api/tgetter", "w", "tgOK"),
             "a promise resolved with a thenable whose `then` is a getter did not fulfil with `tgOK` — no "
             "/api/tgetter record means the getter, its rest-parameter call or the reaction did not run");
    const char *impunk_why = NULL;
    int impunk_tt = 1;
    fold_row(&impunk_tt, &impunk_why, param_value_is(js, "/api/impunk", "w", "iuRES"),
             "no arm of `import()` over an unknown specifier fulfilled — a `TypeError` value is the rejection "
             "arm alone, and no record means the resolve never ran");
    const Probe rows[] = {
        { "mod-typeask", mod_typeask, "/api/modtypeask", SESS_EXPLORE, mod_typeask_why },
        { "mod-type", mod_type, "/api/modtype", SESS_EXPLORE, mod_type_why, .gate = "mod-typeask" },
        { "mod-spec-bare-ask", ms_bare_ask, "/api/modbareask", SESS_EXPLORE, ms_bare_ask_why },
        { "mod-spec-bare", ms_bare, "/api/modbareask", SESS_EXPLORE, ms_bare_why, .gate = "mod-spec-bare-ask" },
        { "mod-spec-same-ask", ms_same_ask, "/api/modsameask", SESS_EXPLORE, ms_same_ask_why },
        { "mod-spec-same", ms_same, "/api/modsameask", SESS_EXPLORE, ms_same_why, .gate = "mod-spec-same-ask" },
        { "mod-spec-handler-ask", ms_handler_ask, "/api/modhandlerask", SESS_EXPLORE, ms_handler_ask_why },
        { "mod-spec-handler", ms_handler, "/api/modhandlerask", SESS_EXPLORE, ms_handler_why,
          .gate = "mod-spec-handler-ask" },
        { "mod-spec-eval-ask", ms_eval_ask, "/api/modevalask", SESS_EXPLORE, ms_eval_ask_why },
        { "mod-spec-eval", ms_eval, "/api/modevalask", SESS_EXPLORE, ms_eval_why, .gate = "mod-spec-eval-ask" },
        { "then-getter", thengetter_tt, "/api/tgetter", SESS_EXPLORE, thengetter_why },
        { "import-unknown", impunk_tt, "/api/impunk", SESS_EXPLORE, impunk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_modulespecifier);
