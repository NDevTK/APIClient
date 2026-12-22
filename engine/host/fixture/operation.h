/* A request's operations (solver/operation.h): each is an endpoint of its own at one address, earns as one, and is part of
   its record, so the values two operations send are never merged. */
#ifndef ENGINE_HOST_FIXTURE_OPERATION_H
#define ENGINE_HOST_FIXTURE_OPERATION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OPERATION[] =
    "<!doctype html><html><head></head><body><script>\n"
    "function oprSend(b) { return fetch('/opr/gql', { method: 'POST', body: JSON.stringify(b) }); }\n"
    "oprSend({ operationName: 'oprA', variables: { v: 1 } }); oprSend({ operationName: 'oprA', variables: { v: 2 } });\n"
    "oprSend({ operationName: 'oprB', variables: { v: 3 } });\n"
    "oprSend([{ operationName: 'oprA' }, { operationName: 'oprB' }]);\n"
    "oprSend({ query: 'query oprC($query: Int) { a }' });\n"
    "oprSend({ extensions: { persistedQuery: { version: 1, sha256Hash: 'oprhash' } } });\n"
    "oprSend({ jsonrpc: '2.0', method: 'opr_rpc', id: 1 });\n"
    "fetch('/opr/gql?operationName=oprGet');\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
