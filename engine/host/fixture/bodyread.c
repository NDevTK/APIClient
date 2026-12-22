#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `bodyread` document (fixture/bodyread.h): each body is recorded as the structure it was composed in,
   every unknown standing in it with its source. */
static void probes_bodyread(const char *js, Probe *tab, int *n) {
#define BR_HOLE "\"root\":\"{" LOCATION_SEARCH_SRC "}[role]\",\"attackerSource\":true,"
    static const char *const JSON[] = { "\"bodyMime\":\"application/json\"",
        "\"body\":{\"encoding\":\"json\",\"nodes\":[{\"type\":\"object\",\"members\":3},{\"name\":\"role\",\"type\":\"string\",\"spans\":[{" BR_HOLE,
        "{\"name\":\"page\",\"type\":\"number\",\"spans\":[{\"text\":\"1\"}]},{\"name\":\"deep\",\"type\":\"object\",\"members\":3},"
        "{\"name\":\"tags\",\"type\":\"array\",\"members\":2},{\"type\":\"string\",\"spans\":[{\"text\":\"a\\n\"}]},{\"type\":\"string\",\"spans\":[{" BR_HOLE,
        "{\"name\":\"on\",\"type\":\"boolean\",\"spans\":[{\"text\":\"true\"}]},{\"name\":\"none\",\"type\":\"null\",\"spans\":[{\"text\":\"null\"}]}]}",
        NULL };
    static const char *const CAT[] = {
        "\"body\":{\"encoding\":\"json\",\"nodes\":[{\"type\":\"object\",\"members\":2},{\"name\":\"id\",\"type\":\"string\",\"spans\":[{\"text\":\"u-\"},{" BR_HOLE,
        "{\"name\":\"n\",\"type\":\"number\",\"spans\":[{\"text\":\"2\"}]}]}", NULL };
    static const char *const FORM[] = {
        "\"body\":{\"encoding\":\"form\",\"nodes\":[{\"type\":\"fields\",\"members\":2},{\"name\":\"a\",\"type\":\"string\",\"spans\":[{\"text\":\"b c!\"}]},"
        "{\"name\":\"who\",\"type\":\"string\",\"spans\":[{" BR_HOLE "\"shape\":\"{" LOCATION_SEARCH_SRC "}[role]\"}]", NULL };
    static const char *const TEXT[] = {
        "\"body\":{\"encoding\":\"text\",\"nodes\":[{\"type\":\"string\",\"spans\":[{\"text\":\"hi \"},{" BR_HOLE, NULL };
    static const char *const WIDTH[] = { "{\"name\":\"w\",\"type\":\"number\",\"spans\":[{\"text\":\"1920\",\"root\":\"screen.width\",", NULL };
    static const char *const UNDEF[] = { "{\"name\":\"gone\",\"type\":\"unknown\",\"spans\":[{\"root\":", NULL };
    static const char *const CLONE[] = { "\"encoding\":\"bytes\",\"nodes\":[{\"type\":\"bytes\",\"spans\":[{\"length\":1,\"base64\":\"Bw==\"},"
        "{\"length\":1,\"base64\":\"gA==\",\"root\":", "},{\"length\":1,\"base64\":\"CQ==\"}]", NULL };
    static const char *const CLONED[] = { "\"name\":\"n\"", NULL };
    static const char *const BROKEN[] = { "\"bodyMime\":\"application/json\",\"bodyBase64\":\"eyJhIjo=\"", NULL };
#undef BR_HOLE
    static const struct { const char *row, *at; const char *const *has; const char *why; } R[] = {
        { "body-json", "/api/br/json", JSON, "JSON.stringify's text is not recorded as the value it was written from" },
        { "body-json-concat", "/api/br/cat", CAT, "a JSON text joined from pieces is not recorded as its value" },
        { "body-form-concat", "/api/br/form", FORM, "a form text is not recorded as its decoded fields" },
        { "body-text", "/api/br/text", TEXT, "a plain text is not recorded as its own bytes and its unknown" },
        { "body-example", "/api/br/width", WIDTH, "an unknown's example does not stand in the body it was put in" },
        { "body-undefined", "/api/br/undef", UNDEF, "a member whose example is undefined states a text JSON.stringify never writes" },
        { "body-clone", "https://x.test/api/br/clone", CLONE, "a cloned request does not state which of its body's bytes are unknown" },
        { "body-clone-read", "/api/br/cloned", CLONED, "a cloned response's body was not read" },
        { "body-not-json", "/api/br/broken", BROKEN, "a text that is no JSON is not recorded as the bytes sent" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const Probe row[] = { { R[i].row, rr_has(js, R[i].at, R[i].has), strstr(R[i].at, "/api/"), SESS_EXPLORE, R[i].why } };

        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_bodyread);
