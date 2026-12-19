#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* One index-gate row: an innerHTML record rooted in `root` fired, and its PoC begins with `head`, the value the
   gate's facets composed. */
static void ig_row(const char *js, const char *root, const char *head, int *tt, const char **why)
{
    char src[1024];
    int has = s_rooted_source(js, "innerHTML", root, src, sizeof src);

    fold_row(tt, why, has, "NOT REACHED: no innerHTML @S record is rooted in the gated component");
    fold_row(tt, why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the gated sink fired no PoC: the delivery did not satisfy the occurrence-index gate");
    fold_row(tt, why, has && s_poc(js, "innerHTML", src, head),
             "the fired PoC does not begin with the head the gate's facets compose");
}

/* The rows of the index-gate documents (fixture/indexgate.h). */
static void probes_indexgate(const char *js, Probe *tab, int *n) {
    const char *q_why = NULL, *f_why = NULL, *r_why = NULL;
    int q_tt = 1, f_tt = 1, r_tt = 1;

    ig_row(js, LOCATION_SEARCH_SRC, "q=", &q_tt, &q_why);
    ig_row(js, LOCATION_HASH_SRC, "k=", &f_tt, &f_why);
    /* The control: `> 5` proves the token occurs at index 6 or later, not that it starts the fragment. */
    ig_row(js, LOCATION_HASH_SRC, "xxxxxk=", &r_tt, &r_why);
    /* Two more spellings of the occurring set, one row each, and the exact index. */
    const char *nl_why = NULL, *nm_why = NULL, *e3_why = NULL, *n3_why = NULL;
    int nl_tt = 1, nm_tt = 1, e3_tt = 1, n3_tt = 1;
    char nsrc[1024];
    int nhas;

    ig_row(js, LOCATION_SEARCH_SRC, "q=", &nl_tt, &nl_why);
    ig_row(js, LOCATION_HASH_SRC, "k=", &nm_tt, &nm_why);
    ig_row(js, LOCATION_SEARCH_SRC, "xxq=", &e3_tt, &e3_why);
    /* The negative control: `!== 3` keeps -1 in the set, so nothing is filed and nothing composed. */
    nhas = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, nsrc, sizeof nsrc);
    fold_row(&n3_tt, &n3_why, nhas && s_stage(js, "innerHTML", nsrc) == S_FIRED,
             "NOT REACHED: the ungated fragment's sink fired no PoC, so the control is unscored");
    fold_row(&n3_tt, &n3_why, nhas && !s_poc(js, "innerHTML", nsrc, "x") && !s_poc(js, "innerHTML", nsrc, "k="),
             "a set that keeps -1 composed a head: a facet was filed where the gate proves nothing");
    /* Searches from a position: each is its own question, beside the search of the whole String. */
    const char *fa_why = NULL, *lb_why = NULL;
    int fa_tt = 1, lb_tt = 1;

    ig_row(js, LOCATION_HASH_SRC, "k=", &fa_tt, &fa_why);
    ig_row(js, LOCATION_SEARCH_SRC, "xxxq=", &lb_tt, &lb_why);
    const Probe rows[] = {
        { "ig-from-absent-poc", fa_tt, "'igFromAbs'", SESS_EXPLORE, fa_why },
        { "ig-last-before-poc", lb_tt, "'igLastBefore'", SESS_EXPLORE, lb_why },
        { "ig-not-lt-poc", nl_tt, "'igNotLt'", SESS_EXPLORE, nl_why },
        { "ig-ne-minus-poc", nm_tt, "'igNeMinus'", SESS_EXPLORE, nm_why },
        { "ig-eq3-poc", e3_tt, "'igEq3'", SESS_EXPLORE, e3_why },
        { "ig-ne3-none", n3_tt, "'igNe3'", SESS_EXPLORE, n3_why },
        { "ig-ge-poc", q_tt, "'igQuery'", SESS_EXPLORE, q_why },
        { "ig-lt-false-poc", f_tt, "'igFrag'", SESS_EXPLORE, f_why },
        { "ig-gt5-far-poc", r_tt, "'igFar'", SESS_EXPLORE, r_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_indexgate);
