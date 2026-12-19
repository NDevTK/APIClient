#include "test_forced_rows.h"

static int tf_shown(const char *path);

/* How many distinct pending lines this host was shown for an address ending in `path`. */
static int tf_shown(const char *path)
{
    size_t pl = strlen(path);
    int c = 0;

    for (int i = 0; i < g_tf_seen_n; i++) {
        size_t ul = strlen(g_tf_seen[i].url);
        c += ul >= pl && !strcmp(g_tf_seen[i].url + ul - pl, path);
    }
    return c;
}

/* The rows of the `abort` document. */
static void probes_abort(const char *js, Probe *tab, int *n) {
    /* the controller's `abort` listener actually ran.
       SCOPED: `fired` is a substring of `/api/unkdelay/fired`, the endpoint the §8.7 unknown-timeout statement
       learns from its own timer callback — so a bare `fired` term reads 1 out of THAT record's url and cannot
       tell a listener that ran from one that never did. */
    const char *abortfire_why = NULL;
 int abortfire_tt = 1;
    fold_row(&abortfire_tt, &abortfire_why, !!strstr(js, "\"/api/aborted\""),
             "NOT REACHED: there is no /api/aborted record at all, so this run did not answer the statement");
    fold_row(&abortfire_tt, &abortfire_why, param_value_is(js, "/api/aborted", "v", "fired"),
             "the AbortSignal's `abort` listener did not run as a real event on this flow — `v` is not `fired`");
    /* a DOMString argument coerced through the PAGE's toString (with a loop in it), then used as the real
       event type — the listener firing proves the coerced value was the one it registered under */
    const char *idlcoerce_why = NULL;
 int idlcoerce_tt = 1;
    fold_row(&idlcoerce_tt, &idlcoerce_why, !!strstr(js, "\"/api/idlcoerce\""),
             "NOT REACHED: there is no /api/idlcoerce record at all, so the listener registered under the "
             "coerced type never fired. That is the SCHEDULE");
    fold_row(&idlcoerce_tt, &idlcoerce_why, param_value_is(js, "/api/idlcoerce", "v", "coerced"),
             "the listener FIRED and /api/idlcoerce's `v` is not `coerced` — the DOMString argument was "
             "registered under something other than what the page's own toString returned, so the machine "
             "did not park on step_tostring_run and resume at the exact stage");
    /* DOM §3.2's timeout signal, read in the task that built it, directly, through AbortSignal.any over a
       parking iterator, and through Fetch §5.4 step 30's dependent signal: live every time, because the abort
       happens in a task AbortSignal.timeout step 3 queues. `live` is scoped by its endpoint: it is a substring
       of other statements' values and param names. */
    const char *deadline_why = NULL;
    int deadline_tt = 1;
    fold_value_only(&deadline_tt, &deadline_why, js, "/api/deadline", "v", "live",
                    "NOT REACHED or wrong: a timeout signal read in the task that built it was not live (`v` is not "
                    "only `live`)");
    fold_value_only(&deadline_tt, &deadline_why, js, "/api/anyiter", "v", "itercold",
                    "NOT REACHED or wrong: AbortSignal.any over a parking iterator yielding a live timeout signal did "
                    "not answer a live dependent signal (`v` is not only `itercold`)");
    fold_value_only(&deadline_tt, &deadline_why, js, "/api/reqsigfork", "v", "reqcold",
                    "NOT REACHED or wrong: Fetch §5.4 step 30's dependent signal over a live timeout signal was not "
                    "live (`v` is not only `reqcold`)");
    /* A timeout signal the page outlives: AbortSignal.timeout step 3's task signals abort with a TimeoutError,
       the dependent signal is aborted before the listener runs, and a later timer reads all of it. */
    const char *tsout_why = NULL;
    int tsout_tt = 1;
    fold_row(&tsout_tt, &tsout_why, param_value_only_undriven(js, "/api/tsout", "before", "cold.undefined"),
             "NOT REACHED or wrong: a timeout signal was not live with an undefined reason before its task ran");
    fold_row(&tsout_tt, &tsout_why, param_value_only_undriven(js, "/api/tsout", "ab", "true") &&
                                    param_value_only_undriven(js, "/api/tsout", "rn", "TimeoutError") &&
                                    param_value_only_undriven(js, "/api/tsout", "th", "reason"),
             "a timer queued after a timeout signal's own did not read it aborted with a TimeoutError reason "
             "that throwIfAborted() throws");
    fold_row(&tsout_tt, &tsout_why, param_value_only_undriven(js, "/api/tsout", "ev", "abort.true.true.true") &&
                                    param_value_only_undriven(js, "/api/tsout", "dep", "true"),
             "the timeout signal's `abort` event did not fire once as a trusted event at the signal with its "
             "dependent signal already aborted, or the dependent did not take the signal's reason");
    /* fetch() with a timeout signal: the deadline raced against the reply in flight, both orders. */
    const char *tsfetch_why = NULL;
    int tsfetch_tt = 1;
    const int tsf_r = param_undriven_count(js, "/api/tsfetched", "v", "reply");
    const int tsf_t = param_undriven_count(js, "/api/tsfetched", "v", "TimeoutError");
    fold_row(&tsfetch_tt, &tsfetch_why,
             tsf_r > 0 && tsf_t > 0 && tsf_r + tsf_t == param_undriven_count(js, "/api/tsfetched", "v", NULL),
             "NOT REACHED or wrong: a fetch() with a 50 ms timeout signal did not both answer (`reply`) and reject "
             "with the signal's TimeoutError in the arm whose deadline came first, or an arm answered otherwise");
    /* A signal the page aborts after its response arrived: both requests stay recorded, a body read before
       the abort keeps its bytes and one read after it rejects with the signal's reason, as in Chrome 155. */
    const char *apabort_why = NULL;
    int apabort_tt = 1;
    fold_row(&apabort_tt, &apabort_why, !!strstr(js, "\"/api/apread\"") && !!strstr(js, "\"/api/apunread\""),
             "a request whose signal the page aborted after its response arrived is missing from the record");
    fold_row(&apabort_tt, &apabort_why, param_value_only_all(js, "/api/apabort", "own", "read") &&
                                        param_value_only_all(js, "/api/apabort", "late", "AbortError"),
             "the page's own reads around an abort differ from Chrome 155's: a body read before the abort "
             "must keep its bytes (`own`), and one read after it must reject with an AbortError (`late`)");
    /* A clone teed before the abort reads every byte: §5.6's abort errors only the response's own body, and
       the tee forwards only its source's error to the clone's branch (Streams §4.9.1 ReadableByteStreamTee).
       Chrome 155 rejects the first clone; this row states the spec. */
    fold_value_only(&apabort_tt, &apabort_why, js, "/api/apabort", "clone", "read",
                    "a clone teed before the abort, from a response read to its end, did not read its bytes — Fetch "
                    "§5.6's abort errors only the response's own body, which was closed");
    fold_row(&apabort_tt, &apabort_why, param_value_only_all(js, "/api/apteedab", "own", "AbortError") &&
                                        param_value_only_all(js, "/api/apteedab", "clone", "read"),
             "an abort over a response unread since its clone did not error that response alone — its own "
             "branch must reject with an AbortError (`own`) and the clone's branch must read (`clone`)");
    /* Fetch §5.6 "Fetch methods"' abort steps, as the engine's cancel edge: §4.1 "Main fetch" runs in parallel
       from the call, so a fetch aborted in the task that made it was still handed to the zone, which answers it,
       and the answer reaches no flow that aborted. */
    const char *apcancel_why = NULL;
    int apcancel_tt = 1;
    fold_value_only(&apcancel_tt, &apcancel_why, js, "/api/apcancelled", "v", "AbortError",
                    "NOT REACHED or wrong: a fetch whose signal was aborted while its reply was owed did not reject "
                    "with an AbortError");
    fold_row(&apcancel_tt, &apcancel_why, tf_shown("/api/apcancel") >= 1,
             "a fetch aborted in the task that made it was never shown to the zone — the abort took back a request "
             "the call had already handed over (solver/pending_index.c's pending_index_unref)");
    /* XHR §3.5.6's asynchronous send() fetches in parallel: a zero-delay timer queued after it runs before
       its `load`. */
    const char *xatimer_why = NULL;
    int xatimer_tt = 1;
    fold_row(&xatimer_tt, &xatimer_why, param_value_only_undriven(js, "/api/xaorder", "v", "timer-load"),
             "NOT REACHED or wrong: a zero-delay timer queued after an asynchronous send() did not run before "
             "that send's load event (`timer-load`), or the send never loaded");
    /* §3.5.7 abort() mid-send: step 1 aborts the controller, and the send §3.5.6 handed over in parallel stays
       with the zone (solver/engine.c's host_send_hand), so it is shown though the abort ran in the task that
       sent it; step 2's request error steps are the page's answer. */
    const char *xaabort_why = NULL;
    int xaabort_tt = 1;
    fold_row(&xaabort_tt, &xaabort_why, param_value_only_all(js, "/api/xaaborted", "v", "abort-loadend") &&
                                        param_value_only_all(js, "/api/xaaborted", "rs", "0"),
             "abort() during an asynchronous send did not answer locally with `abort` then `loadend` and no "
             "`load` or `error`, leaving readyState 0");
    fold_row(&xaabort_tt, &xaabort_why, tf_seen_content("/api/xaabort\"", "\"GET\""),
             "an asynchronous send aborted in the task that made it was never shown to the zone — the abort took "
             "back a request §3.5.6 had already handed over");
    /* §3.5.1 open() mid-send: step 10 terminates the controller the same way, and fires nothing. */
    const char *xaopen_why = NULL;
    int xaopen_tt = 1;
    fold_row(&xaopen_tt, &xaopen_why, param_value_only_all(js, "/api/xareopened", "v", "none") &&
                                      param_value_only_all(js, "/api/xareopened", "rs", "1"),
             "open() during an asynchronous send did not end it silently, leaving readyState 1 with no event");
    fold_row(&xaopen_tt, &xaopen_why, tf_seen_content("/api/xaopen\"", "\"GET\""),
             "an asynchronous send that open() terminated in the task that made it was never shown to the zone");
    /* The same ordering for fetch(): its response is a task from its arrival, not from the call. */
    const char *xftimer_why = NULL;
    int xftimer_tt = 1;
    fold_row(&xftimer_tt, &xftimer_why, param_value_only_undriven(js, "/api/xforder", "v", "timer-reply"),
             "NOT REACHED or wrong: a zero-delay timer queued after fetch() did not run before the response "
             "settled its promise (`timer-reply`)");
    /* A fetch() reply ordered by its arrival against a port message posted before it arrived. */
    const char *xfmsg_why = NULL;
    int xfmsg_tt = 1;
    /* `reply` is right in a timeline whose answer arrived before postMessage(); a call stamp gives it in every
       timeline, since the park is pushed before the message task, so `message-reply` somewhere is the claim. */
    const int xfm_mr = param_undriven_count(js, "/api/xfmorder", "v", "message-reply");
    const int xfm_r = param_undriven_count(js, "/api/xfmorder", "v", "reply");
    fold_row(&xfmsg_tt, &xfmsg_why, xfm_mr > 0 && xfm_mr + xfm_r == param_undriven_count(js, "/api/xfmorder", "v", NULL),
             "NOT REACHED or wrong: no timeline ran a port message posted after fetch() and before its reply "
             "arrived ahead of that reply (`message-reply`), or one recorded an order that is neither");
    /* XHR §3.5.6's timeout: it fires for a send nothing answered in time, and an answer beats it. */
    const char *xatime_why = NULL;
    int xatime_tt = 1;
    const int xat_t = param_undriven_count(js, "/api/xatimedout", "v", "timeout-loadend");
    const int xat_e = param_undriven_count(js, "/api/xatimedout", "v", "error-loadend");
    fold_row(&xatime_tt, &xatime_why, xat_t > 0 && xat_t + xat_e == param_undriven_count(js, "/api/xatimedout", "v", NULL),
             "NOT REACHED or wrong: a declined asynchronous send with a 1 ms timeout did not end in `timeout` then "
             "`loadend` in the arm still waiting on the zone, or an arm ended in neither that nor the failure "
             "arm's `error` then `loadend`");
    const char *xabeat_why = NULL;
    int xabeat_tt = 1;
    /* The answer can win; the deadline-first arm of the race is admitted. */
    const int xab_l = param_undriven_count(js, "/api/xabeat", "v", "load-loadend");
    const int xab_t = param_undriven_count(js, "/api/xabeat", "v", "timeout-loadend");
    fold_row(&xabeat_tt, &xabeat_why, xab_l > 0 && xab_l + xab_t == param_undriven_count(js, "/api/xabeat", "v", NULL),
             "NOT REACHED or wrong: no timeline ended a send with a long timeout in `load` then `loadend` when the "
             "answer came first, or one ended in neither that nor the timeout arm's `timeout` then `loadend`");
    /* An inserted script's response runs after every task queued before its fetch started. */
    const char *xsrow_why = NULL;
    int xsrow_tt = 1;
    fold_row(&xsrow_tt, &xsrow_why, param_value_only_undriven(js, "/api/xsrow", "n", "200"),
             "NOT REACHED or wrong: an inserted script ran before all 200 message tasks queued ahead of its fetch, "
             "or never ran");
    const Probe rows[] = {
        { "script-after-tasks", xsrow_tt, "/chunk/xsrow.js", SESS_EXPLORE, xsrow_why },
        { "xhr-timeout", xatime_tt, "/api/xatimedout", SESS_EXPLORE, xatime_why },
        { "xhr-timeout-beaten", xabeat_tt, "/api/xabeat", SESS_EXPLORE, xabeat_why },
        { "fetch-timer", xftimer_tt, "/api/xforder", SESS_EXPLORE, xftimer_why },
        { "fetch-message", xfmsg_tt, "/api/xfmorder", SESS_EXPLORE, xfmsg_why },
        { "xhr-timer", xatimer_tt, "/api/xaorder", SESS_EXPLORE, xatimer_why },
        { "xhr-abort", xaabort_tt, "/api/xaaborted", SESS_EXPLORE, xaabort_why },
        { "xhr-open", xaopen_tt, "/api/xareopened", SESS_EXPLORE, xaopen_why },
        { "abort-cancel", apcancel_tt, "/api/apcancelled", SESS_EXPLORE, apcancel_why },
        { "abort-after-answer", apabort_tt, "/api/apabort", SESS_EXPLORE, apabort_why },
        { "abort", abortfire_tt, "/api/aborted", SESS_EXPLORE, abortfire_why },
        { "deadline", deadline_tt, "/api/deadline", SESS_EXPLORE, deadline_why },
        { "timeout-outlived", tsout_tt, "/api/tsout", SESS_EXPLORE, tsout_why },
        { "timeout-fetch", tsfetch_tt, "/api/tsfetched", SESS_EXPLORE, tsfetch_why },
        { "idl", idlcoerce_tt, "/api/idlcoerce", SESS_EXPLORE, idlcoerce_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_abort);
