#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"

static JSValue tacount_reply(JSContext *ctx, const TfAsk *a) {
    static const char json[] = "{\"status\":200,\"statusText\":\"OK\",\"headers\":[[\"content-type\",\"application/json\"]],"
                               "\"urlList\":[\"https://x.test/api/tac-in\"],\"computedType\":\"application/json\","
                               "\"type\":\"basic\"}";
    static const uint8_t body[] = "{\"count\":5,\"list\":[1,2,3],\"name\":\"ann\"}";

    return !strcmp(a->abs, "https://x.test/api/tac-in") ? engine_reply_record(ctx, json, body, sizeof body - 1)
                                                        : JS_UNINITIALIZED;
}

/* The rows of the `tacount` document (fixture/tacount.h), each a length on the path the reply's own values take. */
static void probes_tacount(const char *js, Probe *tab, int *n) {
    const int count = param_value_is(js, "/api/tac-count", "len", "5");
    const int list = param_value_is(js, "/api/tac-list", "len", "3");
    const int text = param_value_is(js, "/api/tac-text", "len", "5") && param_value_is(js, "/api/tac-text", "first", "97");
    const Probe rows[] = {
        { "ta-count", count, "/api/tac-count", SESS_EXPLORE,
          count ? NULL : "a typed array of a number whose type nothing states does not have that many elements" },
        { "ta-list", list, "/api/tac-list", SESS_EXPLORE,
          list ? NULL : "a typed array of an array whose type nothing states does not hold its elements" },
        { "ta-text", text, "/api/tac-text", SESS_EXPLORE,
          text ? NULL : "a buffer sized by an encoded text's length does not hold the text" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tacount);
TF_HOST(tacount, .docs = TF_HOST_DOCS("tacount"), .reply = tacount_reply);
