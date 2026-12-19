#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `tuplegate` document (fixture/tuplegate.h): the fragment sink behind the `m` tuple fires, its
   PoC stating the query its path's facets compose (the tuple present, its value beginning `on`), and the sink
   behind an `n` value no string spells never fires. */
static void probes_tuplegate(const char *js, Probe *tab, int *n) {
    const char *fd_why = NULL, *fr_why = NULL, *ng_why = NULL;
    int fd_tt = 1, fr_tt = 1, ng_tt = 1;
    char on_src[1024] = "", ng_src[1024] = "";
    int has_on = s_rooted_source(js, "innerHTML", "slice(1)", on_src, sizeof on_src);
    int has_ng = s_rooted_source(js, "innerHTML", "slice(2)", ng_src, sizeof ng_src);

    fold_row(&fd_tt, &fd_why, has_on,
             "NOT REACHED: no innerHTML record is rooted in the fragment behind the `m` tuple, so the arm where "
             "the query carries it never ran");
    fold_row(&fr_tt, &fr_why, has_on && s_stage(js, "innerHTML", on_src) == S_FIRED,
             "the fragment sink behind the `m` tuple did not fire: its delivery did not compose the query its "
             "path's facets need");
    fold_row(&fr_tt, &fr_why,
             has_on && s_field(js, "innerHTML", on_src,
                               "{\"source\":\"" LOCATION_QUERY_SRC "\",\"equals\":\"m=on&\",\"delivery\":\"address\","
                               "\"deliveryPrefix\":\"?\"}"),
             "the PoC does not state the query component `m=on&` its path's tuple facet and value facet compose");
    fold_row(&ng_tt, &ng_why, !(has_ng && s_stage(js, "innerHTML", ng_src) == S_FIRED),
             "the fragment sink behind an `n` value beginning with both `a` and `b` fired, which no query "
             "delivers");
    const Probe rows[] = {
        { "tg-found", fd_tt, "tgOut", SESS_EXPLORE, fd_why },
        { "tg-fired", fr_tt, "tgOut", SESS_EXPLORE, fr_why, .gate = "tg-found" },
        { "tg-impossible-unfired", ng_tt, "tgNo", SESS_EXPLORE, ng_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tuplegate);
