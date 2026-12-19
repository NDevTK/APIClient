#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `witnessclass` document (fixture/witnessclass.h): the engine fires the witness's own bytes,
   so a filter refusing a character outside them leaves the PoC standing and one refusing a digit of the
   marker's class refuses it. */
static void probes_witnessclass(const char *js, Probe *tab, int *n) {
    char hs[1024] = "", qs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    int hq = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, qs, sizeof qs);
    const char *of_why = NULL, *ow_why = NULL, *ir_why = NULL, *in_why = NULL;
    int of_tt = 1, ow_tt = 1, ir_tt = 1, in_tt = 1;

    fold_row(&of_tt, &of_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so wcOut's write behind a filter "
             "refusing `z` never fired");
    fold_row(&ow_tt, &ow_why, hh && s_field(js, "innerHTML", hs, TF_WITNESS),
             "wcOut's fired PoC does not carry the witness with this host's marker, so the bytes it proved are "
             "not the bytes live verify sends");
    fold_row(&ir_tt, &ir_why, hq, "NOT REACHED: no innerHTML search is rooted in location.search, so wcIn's write "
                                  "behind a filter refusing `7` was never detected");
    fold_row(&in_tt, &in_why, hq && s_stage(js, "innerHTML", qs) != S_FIRED,
             "wcIn's search fired through a filter refusing `7`, a digit the witness's marker holds, so the fire "
             "was not of the witness's bytes");
    const Probe rows[] = {
        { "wc-outside-fired", of_tt, "wcOut", SESS_EXPLORE, of_why },
        { "wc-outside-witness", ow_tt, "wcOut", SESS_EXPLORE, ow_why, .gate = "wc-outside-fired" },
        { "wc-inside-reached", ir_tt, "wcIn", SESS_EXPLORE, ir_why },
        { "wc-inside-refused", in_tt, "wcIn", SESS_EXPLORE, in_why, .gate = "wc-inside-reached" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_witnessclass);
