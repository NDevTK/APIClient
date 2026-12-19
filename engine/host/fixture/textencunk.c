#include "test_forced_rows.h"

/* The rows of the `textencunk` document (fixture/textencunk.h): both arms of the gate on the encoder output's
   length and both arms of the gate on its first byte. */
static void probes_textencunk(const char *js, Probe *tab, int *n) {
    const char *ln_why = NULL; int ln_tt = 1;
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/teu-len", "w", "teuLONG") ||
                              param_value_is(js, "/api/teu-len", "w", "teuSHORT"),
             "NOT REACHED: no /api/teu-len record, so encode() over the example-less string did not return");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/teu-len", "w", "teuLONG") &&
                              param_value_is(js, "/api/teu-len", "w", "teuSHORT"),
             "only one arm of the gate on the encoded length ran, so the length was a number and not the "
             "image's unknown");
    const char *by_why = NULL; int by_tt = 1;
    fold_row(&by_tt, &by_why, param_value_is(js, "/api/teu-byte", "w", "teuLT") &&
                              param_value_is(js, "/api/teu-byte", "w", "teuOTHER"),
             "only one arm of the gate on the encoded first byte ran, so that byte was not an unknown derived "
             "from the input");
    const Probe rows[] = {
        { "teu-length-both", ln_tt, "/api/teu-len", SESS_EXPLORE, ln_why },
        { "teu-byte-both", by_tt, "/api/teu-byte", SESS_EXPLORE, by_why, .gate = "teu-length-both" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_textencunk);
