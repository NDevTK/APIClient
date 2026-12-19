#include "test_forced_rows.h"

/* The rows of the `bodystream` document (fixture/bodystream.h): the stream of a body that is an unknown. */
static void probes_bodystream(const char *js, Probe *tab, int *n) {
    const char *rd_why = NULL; int rd_tt = 1;
    fold_row(&rd_tt, &rd_why, !!strstr(js, "\"/api/bsread\""),
             "NOT REACHED: no /api/bsread record, so the unknown body's stream was not read to its end");
    fold_row(&rd_tt, &rd_why, param_value_is(js, "/api/bsread", "k", "bsU8") &&
                              param_value_is(js, "/api/bsread", "d1", "false") &&
                              param_value_is(js, "/api/bsread", "d2", "true"),
             "the unknown body's stream did not answer one Uint8Array chunk and then done — Fetch §5.2's "
             "string arm enqueues the UTF-8 encoding of its object and the stream closes");
    const char *tx_why = NULL; int tx_tt = 1;
    fold_row(&tx_tt, &tx_why, param_value_is(js, "/api/bstext", "w", "string") &&
                              param_value_is(js, "/api/bstext", "s", "true"),
             "text() over an unknown body whose stream was handed out but never read did not answer a string");
    const char *lk_why = NULL; int lk_tt = 1;
    /* The page's own run only: the fulfilment handler it never calls is driven as uncalled code, and its record
       (`driven`) holds bsREAD with no claim about text(). */
    fold_row(&lk_tt, &lk_why, param_value_only_undriven(js, "/api/bslock", "w", "TypeError"),
             "text() over an unknown body whose stream is locked to a reader did not reject with a TypeError — "
             "§5.3's consume body refuses an unusable body");
    const Probe rows[] = {
        { "body-stream-unknown-read", rd_tt, "/api/bsread", SESS_EXPLORE, rd_why },
        { "body-stream-unknown-text", tx_tt, "/api/bstext", SESS_EXPLORE, tx_why },
        { "body-stream-unknown-locked", lk_tt, "/api/bslock", SESS_EXPLORE, lk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bodystream);
