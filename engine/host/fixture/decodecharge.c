#include "test_forced_rows.h"

/* The row of the `decodecharge` document (fixture/decodecharge.h): text()'s answer reached its record, and the
   process's decode spans counted the body's 1,000,000 bytes, so Encoding §6's UTF-8 decode is charged as decode
   work like §6.1's decode. */
static void probes_decodecharge(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"twDecodeBytes\":");
    long bytes = at ? strtol(at + strlen("\"twDecodeBytes\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/dec-charge\""), "NOT REACHED: text()'s record is absent");
    fold_row(&tt, &why, param_value_is(js, "/api/dec-charge", "n", "1000000"),
             "text() did not answer the body's 1,000,000 characters");
    fold_row(&tt, &why, bytes >= 0, "the result document carries no `twDecodeBytes`");
    fold_row(&tt, &why, bytes >= 1000000,
             "the decode spans counted fewer bytes than text()'s body: Encoding §6's UTF-8 decode ran uncharged");
    const Probe rows[] = { { "decode-charged", tt, "/api/dec-charge", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_decodecharge);
