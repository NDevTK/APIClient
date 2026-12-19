#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"

/* `protobody`'s reply (fixture/protobody.h): built from the trusted zone's two halves as qjs_provide builds them. */
#define TF_PROTO_BODY_URL "https://x.test/api/pb-owed"
static JSValue tf_proto_body(JSContext *ctx) {
    static const char json[] = "{\"status\":200,\"statusText\":\"OK\",\"headers\":[[\"x-echo-method\",\"GET\"]],"
                               "\"urlList\":[\"" TF_PROTO_BODY_URL "\"],\"computedType\":\"text/plain\","
                               "\"type\":\"basic\"}";
    static const uint8_t body[] = "pb-bytes";

    return engine_reply_record(ctx, json, body, sizeof body - 1);
}

static JSValue protobody_reply(JSContext *ctx, const TfAsk *a) {
    return !strcmp(a->abs, TF_PROTO_BODY_URL) ? tf_proto_body(ctx) : JS_UNINITIALIZED;
}

/* The rows of the `protobody` document (fixture/protobody.h). proto-body-record-own: the reply's record was built
   and read without calling the accessors the page put on Object.prototype, and the page read the whole body.
   proto-body-dict-own: the Blob's converted bag was read without calling `endings`' getter a second time.
   proto-body-event-slots: constructing the two events ran no trap of the Proxy in their prototype chains, and
   each event reads back what it was constructed with. */
static void probes_protobody(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int ok = 1;

    fold_row(&ok, &why, param_value_is(js, "/api/pb-done", "b", "8"),
             "NOT REACHED: no /api/pb-done?b=8 record, so the page did not read the reply's whole body");
    fold_row(&ok, &why, param_value_is(js, "/api/pb-done", "s", "0"),
             "the setter the page put on Object.prototype ran: the engine wrote the reply record's body by [[Set]]");
    fold_row(&ok, &why, param_value_is(js, "/api/pb-done", "g", "0"),
             "the getter the page put on Object.prototype ran: the engine read the reply record's body by [[Get]]");
    fold_row(&ok, &why, param_value_is(js, "/api/pb-done", "t", "0"),
             "the `stream` getter the page put on Object.prototype ran: the engine read the reply record's absent "
             "`stream` field through the record's prototype");
    int dict_ok = param_value_is(js, "/api/pb-done", "e", "1") && param_value_is(js, "/api/pb-done", "z", "2");
    int ev_ok = param_value_is(js, "/api/pb-done", "p", "0") && param_value_is(js, "/api/pb-done", "c", "3") &&
                param_value_is(js, "/api/pb-done", "m", "7");
    const Probe rows[] = {
        { "proto-body-record-own", ok, "pbSets", SESS_EXPLORE, why },
        { "proto-body-dict-own", dict_ok, "pbEndings", SESS_EXPLORE,
          dict_ok ? NULL : "the `endings` getter on Object.prototype did not run exactly once, or the Blob is not 2 "
                           "bytes: Web IDL §3.2.17 reads the bag once, so a second call is a read of the converted "
                           "dictionary through its prototype" },
        { "proto-body-event-slots", ev_ok, "pbTraps", SESS_EXPLORE,
          ev_ok ? NULL : "a [[Set]] trap of the Proxy in an event's prototype chain ran while the event was "
                         "constructed, or `detail` or `data` did not read back 3 and 7: the engine hung a slot "
                         "record on the event by [[Set]]" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_protobody);
TF_HOST(protobody, .docs = TF_HOST_DOCS("protobody"), .reply = protobody_reply);
