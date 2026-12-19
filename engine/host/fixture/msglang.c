#include "test_forced_rows.h"
#include "core/frame/window_message.h"

/* The rows of the `msglang` document (fixture/msglang.h): the innerHTML <- message.data search fires, under a
   composed message whose suffix member is a String *validate a suffix* accepts. */
static void probes_msglang(const char *js, Probe *tab, int *n) {
    char src[192] = "";
    int has = s_rooted_source(js, "innerHTML", MESSAGE_DATA_SRC, src, sizeof src);
    const char *ms_why = NULL; int ms_tt = 1;
    fold_row(&ms_tt, &ms_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in message.data, so the picker's "
             "SecurityError arm never rendered");
    const char *mp_why = NULL; int mp_tt = 1;
    fold_row(&mp_tt, &mp_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the innerHTML <- message.data search did not fire: the composed message's suffix was not one "
             "*validate a suffix* accepts, so the re-fire took the TypeError arm");
    fold_row(&mp_tt, &mp_why, has && s_field(js, "innerHTML", src, "\"s\":\".txt\""),
             "the fired message does not carry the valid-suffix language's member as its `s`");
    const Probe rows[] = {
        { "ml-sink", ms_tt, "'mlOut'", SESS_EXPLORE, ms_why },
        { "ml-poc", mp_tt, "function mlOnMessage", SESS_EXPLORE, mp_why, .gate = "ml-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msglang);
