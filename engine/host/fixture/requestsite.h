/* Where a request was composed (quickjs.h's JS_RunningRequestPathHash): a page that sends everything through one async
   function names each caller, which waits for it past the stack's end. */
#ifndef ENGINE_HOST_FIXTURE_REQUESTSITE_H
#define ENGINE_HOST_FIXTURE_REQUESTSITE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REQUESTSITE[] =
    "<!doctype html><html><head></head><body><script>\n"
    "async function rqSiteTok() { return 't'; }\n"
    "async function rqSiteSend(p) { await rqSiteTok(); return fetch(p); }\n"
    "async function rqSiteMid(p) { return await rqSiteSend(p); }\n"
    "async function rqSiteUsers() { return (await rqSiteMid('/rs/users')).status; }\n"
    "async function rqSiteOrders() { var r = await rqSiteMid('/rs/orders'); return r.status; }\n"
    "async function rqSiteItems() { for (var k = 1; k < 3; k++) await rqSiteMid('/rs/item' + k); }\n"
    "rqSiteUsers(); rqSiteOrders(); rqSiteItems();\n"
    "function rqSiteThen(p) { return rqSiteTok().then(function () { return fetch(p); }); }\n"
    "rqSiteThen('/rs/ta').then(function (r) { return r.status; });\n"
    "rqSiteThen('/rs/tb').then(function (r) { return r.ok; });\n"
    "var rqSiteA, rqSiteB = new Promise(function (r) { rqSiteA = r; }).then(function () { return fetch('/rs/loop').then(function () {}); });\n"
    "rqSiteA(); rqSiteB.then(function () { return rqSiteB; });\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
