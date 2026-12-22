#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `clickhash` document: a click listener nothing fires, writing the decoded fragment. */
static void probes_clickhash(const char *js, Probe *tab, int *n) {
    char src[192];
    int st = s_stage_prefix(js, "innerHTML", "{" LOCATION_HASH_SRC, src, sizeof src);
    const char *click_why = NULL, *sink_why = NULL, *poc_why = NULL;
    int click = 1, sink = 1, poc = 1;

    if (st == S_UNSEEN)
        st = s_stage_prefix(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    fold_row(&click, &click_why, param_value_is(js, "/api/chclick", "v", "chRAN"),
             "NOT REACHED: the click listener was never driven");
    fold_row(&sink, &sink_why, st >= S_SEEN, "NOT REACHED: the markup sink has no @S record over location.hash");
    /* The click comes first; an act the firing path performed after it follows. */
    fold_row(&poc, &poc_why, st == S_FIRED, "the markup sink's search over location.hash did not fire a PoC");
    fold_row(&poc, &poc_why,
             st == S_FIRED && s_field(js, "innerHTML", src,
                                      "\"acts\":[{\"kind\":\"click\",\"target\":\"#chgo\",\"type\":\"click\"}"),
             "the PoC fired but its envelope states no click on #chgo: the fire was verified under an engine act "
             "(the listener's drive), and loading the address alone does not run that listener in a browser");
    const Probe rows[] = {
        { "ch-click-driven", click, "/api/chclick", SESS_EXPLORE, click_why },
        { "ch-click-sink", sink, "getElementById('chout').innerHTML", SESS_EXPLORE, sink_why },
        { "ch-click-poc", poc, "getElementById('chout').innerHTML", SESS_EXPLORE, poc_why,
          .gate = "ch-click-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clickhash);
