#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/frame/location_source.h"

/* The rows of the `secondpage` document (fixture/secondpage.h). */
static void probes_secondpage(const char *js, Probe *tab, int *n) {
    char src[1024] = "", other[1024] = "";
    const char *at_why = NULL, *open_why = NULL, *frag_why = NULL, *seed_why = NULL;
    int at = 1, open = 1, frag = 1, seed = 1;

    fold_row(&at, &at_why, param_value_only_all(js, "/api/sp-second", "p", "/secondpage-b") &&
                               param_value_only_all(js, "/api/sp-second", "f", "spFrag"),
             "NOT REACHED, or the second page's address is not what the first navigated to");
    fold_row(&open, &open_why, s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, src, sizeof src) &&
                                   s_stage(js, "innerHTML", src) == S_FIRED,
             "NOT REACHED: the query the first page handed on did not fire in the second");
    fold_row(&open, &open_why, src[0] && s_field(js, "innerHTML", src, "\"address\":\"https://x.test/p?%3C"),
             "the attack does not open the first page with the payload in its query");
    fold_row(&frag, &frag_why, !s_rooted_source(js, "outerHTML", LOCATION_HASH_SRC, other, sizeof other),
             "a fragment the first page wrote is stated as the attacker's");
    fold_row(&seed, &seed_why, g_seed_second_page, "the second page was not declared one of the application's");
    const Probe rows[] = { { "second-page-address", at, "/api/sp-first", SESS_EXPLORE, at_why },
                           { "second-page-attack", open, "/secondpage-b", SESS_EXPLORE, open_why },
                           { "second-page-own", frag, "#spFrag", SESS_EXPLORE, frag_why },
                           { "second-page-declared", seed, "/api/sp-first", SESS_EXPLORE, seed_why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_secondpage);
