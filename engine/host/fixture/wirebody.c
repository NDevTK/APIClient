#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"

static JSValue wirebody_reply(JSContext *ctx, const TfAsk *a) {
    static const char json[] = "{\"status\":200,\"statusText\":\"OK\",\"headers\":[[\"content-type\",\"application/json\"]],"
                               "\"urlList\":[\"https://x.test/api/wire-me\"],\"computedType\":\"application/json\","
                               "\"type\":\"basic\"}";
    static const uint8_t body[] = "{\"user\":{\"id\":300,\"name\":\"ann\"}}";

    return !strcmp(a->abs, "https://x.test/api/wire-me") ? engine_reply_record(ctx, json, body, sizeof body - 1)
                                                         : JS_UNINITIALIZED;
}

/* Whether one record of `url` holds every one of `part`, a list ended by NULL. The address is asked by its records
   and not as one statement: a forced path cuts the body elsewhere, so its fields make another record. */
static int record_holds(const char *js, const char *url, const char *const *part) {
    EmittedRec r[64];
    char pat[64];
    const int k = snprintf(pat, sizeof pat, "\"url\":\"%s\"", url);
    const int n = emitted_records_by(js, pat, (size_t)k, r, (int)COUNTOF(r));

    for (int i = 0; i < n; i++) {
        int held = 0;

        while (part[held] && memmem(r[i].b, r[i].n, part[held], strlen(part[held]))) held++;
        if (!part[held]) return 1;
    }
    return 0;
}

/* The two fields the reply's user is written as: an unknown's value is its example, and its name the member's. */
#define USER_ID "{\"field\":1,\"wire\":\"varint\",\"type\":\"number\",\"spans\":[{\"text\":\"300\",\"root\":"
#define USER_NAME "\"member\":\"id\"},{\"field\":2,\"wire\":\"len\",\"type\":\"string\",\"spans\":[{\"text\":\"ann\",\"root\":"
/* What follows them in the longer message, which the page's code fixes. */
#define USER_REST "{\"field\":3,\"wire\":\"len\",\"type\":\"message\",\"members\":2},"                               \
    "{\"field\":1,\"wire\":\"len\",\"type\":\"string\",\"spans\":[{\"text\":\"a plain word\"}]},"                    \
    "{\"field\":2,\"wire\":\"varint\",\"type\":\"number\",\"spans\":[{\"text\":\"7\"}]},"                            \
    "{\"field\":4,\"wire\":\"len\",\"type\":\"bytes\",\"spans\":[{\"length\":4,\"base64\":\"AawCAw==\"}],"           \
    "\"packed\":[\"1\",\"300\",\"3\"]},"                                                                             \
    "{\"field\":5,\"wire\":\"i32\",\"type\":\"bytes\",\"spans\":[{\"length\":4,\"base64\":\"AACAPw==\"}]}]}"

/* The rows of the `wirebody` document (fixture/wirebody.h). */
static void probes_wirebody(const char *js, Probe *tab, int *n) {
    static const char *const FIXED[] = {
        "\"encoding\":\"protobuf\",\"nodes\":[{\"type\":\"message\",\"members\":5},"
        "{\"field\":1,\"wire\":\"varint\",\"type\":\"number\",\"spans\":[{\"text\":\"150\"}]},"
        "{\"field\":2,\"wire\":\"len\",\"type\":\"string\",\"spans\":[{\"text\":\"bo l\"}]}," USER_REST, NULL };
    static const char *const FRAMES[] = {
        "\"encoding\":\"grpc\",\"nodes\":[{\"type\":\"frames\",\"members\":1},"
        "{\"flags\":0,\"type\":\"message\",\"members\":5}," USER_ID, USER_NAME, "\"member\":\"name\"}," USER_REST, NULL };
    static const char *const MESSAGE[] = {
        "\"encoding\":\"protobuf\",\"nodes\":[{\"type\":\"message\",\"members\":2}," USER_ID, USER_NAME,
        "\"member\":\"name\"}]}", NULL };
    static const char *const TEXT[] = {
        "\"encoding\":\"grpc-text\",\"nodes\":[{\"type\":\"frames\",\"members\":1},"
        "{\"flags\":0,\"type\":\"message\",\"members\":1},"
        "{\"field\":1,\"wire\":\"len\",\"type\":\"bytes\",\"spans\":[{\"length\":2,\"base64\":\"aGk=\"}],\"text\":\"hi\","
        "\"packed\":[\"104\",\"105\"]}]}", NULL };
    static const char *const JSPB[] = { "\"encoding\":\"json\",\"nodes\":[{\"type\":\"array\",\"members\":2},",
                                        "\"member\":\"id\"}", "\"member\":\"name\"}", NULL };
    static const char *const UNTYPED[] = { "\"encoding\":\"bytes\",\"nodes\":[{\"type\":\"bytes\",", NULL };
    static const char *const CUT[] = { "\"bodyBase64\":\"CgVoaQ==\"", NULL };
    const struct { const char *name, *url; const char *const *part; const char *why; } ROW[] = {
        { "wire-fixed", "/wire/fixed", FIXED, "a message the page's code fixes is not stated by its fields" },
        { "wire-frames", "/wire.Users/Set", FRAMES,
          "a length-prefixed message written of a reply's values is not stated by its fields, their examples and names" },
        { "wire-message", "/wire/message", MESSAGE,
          "a message written unit by unit is not stated by its fields, their examples and names" },
        { "wire-text", "/wire/text", TEXT, "a frame sent as base64 is not stated, or an ambiguous field is not both" },
        { "wire-jspb", "/wire/jspb", JSPB, "a message sent as an array does not name the members its items are read from" },
        { "wire-untyped", "/wire/untyped", UNTYPED, "bytes under a type that names no format are stated as one" },
        { "wire-cut", "/wire/cut", CUT, "bytes that are not wholly a message are not stated as the bytes they are" },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const int ok = record_holds(js, ROW[i].url, ROW[i].part);

        rows[i] = (Probe){ ROW[i].name, ok, ROW[i].url, SESS_EXPLORE, ok ? NULL : ROW[i].why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_wirebody);
TF_HOST(wirebody, .docs = TF_HOST_DOCS("wirebody"), .reply = wirebody_reply);
