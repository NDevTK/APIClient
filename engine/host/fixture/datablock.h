/* The data block document: HTML §4.12.1's `script` elements the page parses itself (core/loader/data_block.h). A
   gate over a member of a served block forks (`dbk` by its id, the second by its position, which the script inserted
   before both does not move), as does one over a block in a reply the page parses with DOMParser. A text the page
   wrote, into a script it created or over a served block, is its own bytes: `db-own` reads both of the first one's,
   and `db-bad` is never asked for.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DATABLOCK_H
#define ENGINE_HOST_FIXTURE_DATABLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DATABLOCK[] =
    "<!doctype html><html><body>"
    "<script type=application/json id=dbk>{\"admin\":false}</script>"
    "<script type=application/json>{\"n\":1}</script>"
    "<script>"
    "var dbq = document.querySelectorAll('script[type]'), dbs = document.createElement('script'), dba;"
    "dbs.type = 'text/plain'; document.body.insertBefore(dbs, dbq[0]);"
    "dbs.textContent = 'x1'; dba = dbs.textContent; dbs.textContent = 'x2';"
    "fetch('/api/db-own?a=' + dba + '&b=' + dbs.textContent);"
    "if (JSON.parse(dbq[0].textContent).admin) fetch('/api/db-admin');"
    "if (JSON.parse(dbq[1].textContent).n === 2) fetch('/api/db-second');"
    "dbq[1].textContent = '{\"n\":5}';"
    "if (JSON.parse(dbq[1].textContent).n === 2) fetch('/api/db-bad');"
    "</script><script>"
    "fetch('/files/db.html').then(function (r) { return r.text(); }).then(function (t) {"
    "  var d = new DOMParser().parseFromString(t, 'text/html');"
    "  if (JSON.parse(d.querySelector('script').textContent).beta) fetch('/api/db-beta');"
    "  fetch('/api/db-done');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
