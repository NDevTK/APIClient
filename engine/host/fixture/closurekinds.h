/* The closurekinds document: an API client built in loops, whose methods are closures of two bodies over the resource's
   name, and of one body over a resource object. The page calls one method and nothing calls the rest. A last body has
   three closures whose captures hold nothing it reads.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLOSUREKINDS_H
#define ENGINE_HOST_FIXTURE_CLOSUREKINDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLOSUREKINDS[] =
    "<!doctype html><html><body>"
    "<script>"
    "const ckClient = {};"
    "for (const t of ['orders', 'users', 'invoices', 'teams']) {"
    "  ckClient['list_' + t] = function (page) { return fetch('/api/ck-list/' + t + '?page=' + page); };"
    "  ckClient['get_' + t] = function (id) { return fetch('/api/ck-get/' + t + '/' + id); };"
    "}"
    "ckClient.list_orders(1);"
    "ckClient.of = [{ path: 'alpha' }, { path: 'beta' }].map(r => ({ go: () => fetch('/api/ck-of/' + r.path) }));"
    "ckClient.same = [1, 2, 3].map(() => { const s = { n: Math }; return id => fetch('/api/ck-same/' + s.n + id); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
