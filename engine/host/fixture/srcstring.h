/* The source string document: a parameter of the address that reaches a markup sink through a String replace with a
   function, a hand-written split of the query and a template literal (fixture/srcreach.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCSTRING_H
#define ENGINE_HOST_FIXTURE_SRCSTRING_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SRCSTRING[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr9'></div><div id='sr13'></div><div id='sr17'></div>"
    "<script>"
    TF_SRC_ROW
    "function srSplit(q, k) { var ps = q.split('&');"
    "  for (var i = 0; i < ps.length; i++) { var kv = ps[i].split('=');"
    "    if (kv[0] === k) return decodeURIComponent(kv[1]); } return null; }"
    "srRow('sr9', function () { return '<p>{name}</p>'.replace(/\\{(\\w+)\\}/g, function (m, k) {"
    "  return { name: new URLSearchParams(location.search).get('srh') }[k]; }); });"
    "srRow('sr13', function () { return srSplit(location.search.substring(1), 'srl'); });"
    "srRow('sr17', function () { return `<b>${new URLSearchParams(location.search).get('srp')}</b>`; });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
