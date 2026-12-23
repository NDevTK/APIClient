#include "test_forced_rows.h"

/* The rows of the `recordkind` document (fixture/recordkind.h). */
static void probes_recordkind(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *kind, *why; } KIND[] = {
        { "/rk/data.js", "\"kind\":\"call\"", "a fetch() answered with JSON is no call, or its address decided it" },
        { "/rk/pixel", "\"kind\":\"call\"", "a fetch() is no call because its reply is an image" },
        { "/rk/style", "\"kind\":\"call\"", "a fetch() is no call because its reply is a style sheet" },
        { "/rk/code", "\"kind\":\"call\"", "a fetch() is no call because its reply is a script" },
        { "/rk/api", "\"kind\":\"asset\"", "an <img>'s address is no asset" },
        { "/rk/both.png", "\"kind\":\"call\"", "an address the page's code also fetches stayed the preload's asset" },
        { "https://x.test/rk/frame", "\"kind\":\"page\"", "a frame's address is no page" },
        { "https://x.test/rk/search", "\"kind\":\"page\"", "a form's GET names no page" },
        { "https://x.test/rk/route/7", "\"kind\":\"page\"", "an address pushState made the document's own is no page" },
        { "https://x.test/rk/login", "\"kind\":\"call\"", "a form's POST is no call" },
    };
    const char *why = NULL;
    int ok = 1;

    for (size_t i = 0; i < COUNTOF(KIND); i++)
        fold_row(&ok, &why, emitted_record_has(js, KIND[i].url, KIND[i].kind), KIND[i].why);
    /* The page's second child document, whose name is minted below the page's (world_mint_doc). */
    fold_row(&ok, &why, emitted_record_has(js, "/rk/two", ".2-"),
             "a request a page and its frame both made does not state the frame's document");
    fold_row(&ok, &why, strstr(js, "\"kind\":\"undetermined\"") != NULL,
             "a driven function's own argument as the whole address names an endpoint");
    const Probe rows[] = { { "record-kind", ok, "/rk/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_recordkind);
